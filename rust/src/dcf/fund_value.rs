//! `fa dcf fund TICKER`: the look-through value of an ETF (ticket `T-20261119-evaluator-etf-fund`). The holdings of the
//! newest N-PORT report that was public on the date, the automatic model of each holding (`fa dcf screen`), and the
//! weighted sum. A screen, not a reviewed valuation. No network. Method: `docs/models/fund-lookthrough.md`; records A-054.

use super::auto::{close_on_or_before, price_series};
use super::auto_cli::{as_of_of, cache_dir, e, jobs_of, load_table, map_inputs_pit, screen_rows, table_path, Opts, ScreenConfig, ScreenRow};
use super::DcfError;
use crate::market::fund_attribution::{parse_map, MAP_PRICE_TOLERANCE};
use crate::market::fund_holdings::{read_cached_reports, select_reports, series_of, Holding, Loaded, Report};
use crate::market::splits::{split_factor, Split};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The covered share below which the output is "not a fund value" (A-054).
pub const COVERED_MIN: f64 = 0.75;
/// Long lines that are not cash and not derivative, as a share of net assets, above this: a leveraged fund (A-054).
pub const LEVERAGE_MAX: f64 = 1.05;
/// Derivative notional plus short lines above this share of net assets: refused (A-054).
pub const DERIVATIVE_MAX: f64 = 0.05;
/// Written options with a market value above this share of net assets: refused (A-054). The value is the measure because an
/// option line gives no notional amount.
pub const WRITTEN_OPTION_MAX: f64 = 0.001;
/// Long lines that are not equity, cash or derivative above this share: a bond, loan, private or commodity fund (A-054).
pub const OTHER_MAX: f64 = 0.10;
/// Equity lines below this share of net assets: not an equity fund (A-054).
pub const EQUITY_MIN: f64 = 0.50;

pub const USAGE: &str = "\
fa dcf fund TICKER [OPTIONS]
  The look-through value of an ETF: the weighted sum of the automatic model values (`fa dcf screen`) of its holdings,
  from the newest SEC N-PORT report that was public on the date. A screen, not a reviewed valuation. No network.
  --as-of D       date (default today): the report filed on or before D, the company facts filed on or before D, the
                  last close on or before D
  --cache DIR     default data/raw: TICKER/nport (fa fund holdings TICKER), _sec/company_tickers.json, company facts, prices
  --nav X --nav-date D2   the net asset value per share of the fund on D2 (N-PORT has no share count): premium of the
                  close of D2 to X
  --out FILE      one CSV row for each line of the report
  --sims N (4000) --seed S (7) --jobs N --table FILE   as `fa dcf screen`
  --top N (15)    the lines shown";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Equity,
    Cash,
    Derivative,
    Short,
    Other,
}

pub fn kind(h: &Holding) -> Kind {
    let c = h.asset_cat.as_str();
    if matches!(c, "DE" | "DCO" | "DCR" | "DFE" | "DIR" | "DO") {
        Kind::Derivative
    } else if h.payoff == "Short" || h.val_usd < 0.0 {
        Kind::Short
    } else if matches!(c, "STIV" | "RA") {
        Kind::Cash
    } else if matches!(c, "EC" | "EP") && h.units == "NS" && h.balance > 0.0 {
        Kind::Equity
    } else {
        Kind::Other
    }
}

/// The exposure of the derivative lines in US dollars: the notional amount (in the line currency, so divided by the
/// exchange rate), else the size of the value. `xml` is the text of the report.
pub fn derivative_exposure(xml: &str) -> f64 {
    let Ok(rep) = crate::market::fund_holdings::parse_report(xml) else { return 0.0 };
    xml.split("<invstOrSec>")
        .skip(1)
        .zip(&rep.holdings)
        .filter(|(_, h)| kind(h) == Kind::Derivative)
        .map(|(part, h)| {
            let item = part.split("</invstOrSec>").next().unwrap_or(part);
            let notional = item
                .split("<notionalAmt>")
                .nth(1)
                .and_then(|t| t.split('<').next())
                .and_then(|t| t.trim().parse::<f64>().ok())
                .filter(|x| x.is_finite());
            match notional {
                Some(n) => n.abs() / h.exchange_rt.filter(|r| *r > 0.0).unwrap_or(1.0),
                None => h.val_usd.abs(),
            }
        })
        .sum()
}

/// The market value (size) of the written options in US dollars: a derivative line with `writtenOrPur` = Written, or an
/// option line with a negative value.
pub fn written_options(xml: &str) -> f64 {
    let Ok(rep) = crate::market::fund_holdings::parse_report(xml) else { return 0.0 };
    xml.split("<invstOrSec>")
        .skip(1)
        .zip(&rep.holdings)
        .filter(|(part, h)| {
            let item = part.split("</invstOrSec>").next().unwrap_or(part);
            let written = item.split("<writtenOrPur>").nth(1).is_some_and(|x| x.trim_start().starts_with("Written"));
            kind(h) == Kind::Derivative && (written || (item.contains("<optionSwaptionWarrantDeriv") && h.val_usd < 0.0))
        })
        .map(|(_, h)| h.val_usd.abs())
        .sum()
}

/// The note of an as-of date before today: the two ticker maps are not those of that date.
pub fn not_point_in_time(as_of: &str, today: &str, ticker_file_date: &str) -> Option<String> {
    (as_of < today).then(|| format!("not point in time: the ticker map is of {ticker_file_date} (file date of _sec/company_tickers.json; the ISIN map is that of the program)"))
}

/// The newest report (by report date) with a filing date on or before `as_of`. A report with no filing date is not read.
pub fn newest_public(all: Vec<Loaded>, as_of: &str) -> Option<Loaded> {
    let public = all.into_iter().filter(|l| !l.filed.is_empty() && l.filed.as_str() <= as_of && l.report.report_date.as_str() <= as_of).collect();
    select_reports(public).0.pop()
}

/// The model of one holding, per share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub mean: f64,
    pub price: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub kind: Kind,
    /// valUSD / net assets at the report date.
    pub weight: f64,
    pub ticker: Option<String>,
    /// The company (lines of one company are one unit of the independence limit).
    pub company: String,
    /// Close on the as-of date over close on the report date.
    pub rel: Option<f64>,
    pub model: Option<Model>,
    /// Why there is no model (empty when there is one).
    pub reason: String,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FundValue {
    /// The weights moved to the as-of date.
    pub moved: bool,
    /// The weight of each line at the date of the weights (the order of the input).
    pub weights: Vec<f64>,
    /// Net assets at the as-of date over net assets at the report date (1 when not moved).
    pub nav_factor: f64,
    pub covered: f64,
    pub equity: f64,
    /// sum(w a) / c of the modelled lines; `None` with no modelled line.
    pub covered_ratio: Option<f64>,
    /// Value over net asset value (all other lines at 1).
    pub ratio: f64,
    pub full: (f64, f64),
    /// Centred on `mean_ratio`, not on `ratio`.
    pub independent: (f64, f64),
    /// The ratio with the mean of each model in place of its P50.
    pub mean_ratio: f64,
    /// Modelled lines with a negative P50 (counted as 0).
    pub floored: usize,
}

impl FundValue {
    pub fn is_fund_value(&self) -> bool {
        self.covered >= COVERED_MIN
    }
}

/// The reason to refuse the fund, from the lines at the report date. `derivatives`: the exposure over net assets;
/// `written`: the value of the written options over net assets.
pub fn refusal(lines: &[Line], derivatives: f64, written: f64) -> Option<String> {
    let sum = |k: Kind| lines.iter().filter(|l| l.kind == k).map(|l| l.weight.abs()).sum::<f64>();
    let (equity, other, short) = (sum(Kind::Equity), sum(Kind::Other), sum(Kind::Short));
    let pc = |x: f64| format!("{:.1}%", x * 100.0);
    if written > WRITTEN_OPTION_MAX {
        Some(format!("written options have a value of {:.2}% of net assets (limit {}): the upside of the holdings is sold", written * 100.0, pc(WRITTEN_OPTION_MAX)))
    } else if derivatives + short > DERIVATIVE_MAX {
        Some(format!("derivatives (notional {}) and short positions ({}) are above {} of net assets", pc(derivatives), pc(short), pc(DERIVATIVE_MAX)))
    } else if other > OTHER_MAX {
        Some(format!("{} of net assets is not equity and not cash (limit {}): a bond, loan, private or commodity fund", pc(other), pc(OTHER_MAX)))
    } else if equity + other > LEVERAGE_MAX {
        Some(format!("long investments are {} of net assets (limit {}): a leveraged fund", pc(equity + other), pc(LEVERAGE_MAX)))
    } else if equity < EQUITY_MIN {
        Some(format!("equity is {} of net assets (limit {}): not an equity fund", pc(equity), pc(EQUITY_MIN)))
    } else {
        None
    }
}

/// The weighted sum. The lines must pass `refusal`.
pub fn value(lines: &[Line]) -> FundValue {
    let moved = lines.iter().filter(|l| l.kind == Kind::Equity).all(|l| l.rel.is_some());
    let at_date = |l: &Line| match l.rel {
        Some(rel) if moved && l.kind == Kind::Equity => l.weight * rel,
        _ => l.weight,
    };
    let nav_factor = 1.0 + lines.iter().map(|l| at_date(l) - l.weight).sum::<f64>();
    let weights: Vec<f64> = lines.iter().map(|l| at_date(l) / nav_factor).collect();
    let (mut covered, mut equity, mut wa, mut d10, mut d90, mut dmean, mut floored) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0);
    // by company: the half width (P90 - P10) / 2 of the independence limit
    let mut company: BTreeMap<&str, f64> = BTreeMap::new();
    for (l, &w) in lines.iter().zip(&weights) {
        if l.kind != Kind::Equity {
            continue;
        }
        equity += w;
        let Some(m) = l.model else { continue };
        let a = |v: f64| v.max(0.0) / m.price;
        floored += usize::from(m.p50 < 0.0);
        covered += w;
        wa += w * a(m.p50);
        d10 += w * (a(m.p10) - 1.0);
        d90 += w * (a(m.p90) - 1.0);
        dmean += w * (a(m.mean) - 1.0);
        *company.entry(l.company.as_str()).or_default() += w * (a(m.p90) - a(m.p10)) / 2.0;
    }
    let ratio = 1.0 + wa - covered;
    let mean_ratio = 1.0 + dmean;
    let half = company.values().map(|h| h.powi(2)).sum::<f64>().sqrt();
    FundValue {
        moved,
        nav_factor,
        covered,
        equity,
        covered_ratio: (covered > 0.0).then(|| wa / covered),
        ratio,
        full: (1.0 + d10, 1.0 + d90),
        independent: (mean_ratio - half, mean_ratio + half),
        mean_ratio,
        floored,
        weights,
    }
}

/// The words of a company name with no punctuation, no legal form and no share class; letters that stand alone are
/// one word ("D R" = "D.R." = "DR"). The price check of the report date (`map_line`) refuses a wrong match.
fn name_words(name: &str) -> Vec<String> {
    const DROP: [&str; 20] = ["THE", "AND", "INC", "INCORPORATED", "CORP", "CORPORATION", "CO", "COS", "COMPANY", "COMPANIES", "PLC", "LTD", "LIMITED", "NV", "SA", "AG", "LP", "LLC", "DEL", "NEW"];
    // the state of the SEC name, for example "/DE/" or "\DE\"
    let base = name.split(['/', '\\']).next().unwrap_or(name).to_uppercase();
    let clean: String = base.chars().filter(|c| !matches!(c, '.' | '\'' | '\u{2019}')).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let clean = format!(" {clean} ").replace(" PUBLIC LTD ", " ").replace(" PUBLIC LIMITED ", " ");
    let mut out: Vec<String> = Vec::new();
    let mut tokens = clean.split_whitespace().peekable();
    let mut letters = false;
    while let Some(t) = tokens.next() {
        if matches!(t, "CLASS" | "CL" | "SERIES") && tokens.peek().is_some_and(|n| n.len() == 1) {
            tokens.next();
            continue;
        }
        if DROP.contains(&t) {
            letters = false;
            continue;
        }
        match out.last_mut() {
            Some(last) if letters && t.len() == 1 => last.push_str(t),
            _ => out.push(t.to_string()),
        }
        letters = t.len() == 1;
    }
    out
}

/// The key of the name match: the words with no space.
pub fn name_key(name: &str) -> String {
    name_words(name).concat()
}

/// The key with the words in alphabetical order, for the form "surname first" of the SEC ("HORTON D R INC"). It is used
/// only when the first key finds no ticker.
fn sorted_key(name: &str) -> String {
    let mut w = name_words(name);
    w.sort();
    format!("~{}", w.join(" "))
}

/// The tickers of `_sec/company_tickers.json` by name key: (ticker, CIK), in the order of the file (by size).
pub fn name_index(json: &str) -> Result<HashMap<String, Vec<(String, u64)>>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("company_tickers.json: {e}"))?;
    let rows = v.as_object().ok_or("company_tickers.json: not an object")?;
    let mut order: Vec<(u64, &serde_json::Value)> = rows.iter().filter_map(|(k, r)| Some((k.parse().ok()?, r))).collect();
    order.sort_by_key(|r| r.0);
    let mut out: HashMap<String, Vec<(String, u64)>> = HashMap::new();
    for (_, r) in order {
        let (Some(title), Some(ticker), Some(cik)) = (r["title"].as_str(), r["ticker"].as_str(), r["cik_str"].as_u64()) else { continue };
        if !name_key(title).is_empty() {
            for key in [name_key(title), sorted_key(title)] {
                out.entry(key).or_default().push((ticker.to_string(), cik));
            }
        }
    }
    Ok(out)
}

/// The closes `(date, close)` of a ticker.
pub type Series<'a> = dyn Fn(&str) -> Option<Vec<(String, f64)>> + 'a;

pub struct Mapping<'a> {
    pub isin: &'a HashMap<String, String>,
    pub names: &'a HashMap<String, Vec<(String, u64)>>,
    pub splits: &'a [Split],
    pub series: &'a Series<'a>,
}

/// One line of the report with its ticker (checked against the price of the report date) and the move of its price.
/// Returns the line and the close on the as-of date.
pub fn map_line(h: &Holding, net_assets: f64, report_date: &str, as_of: &str, m: &Mapping) -> (Line, Option<f64>) {
    let kind = kind(h);
    let mut line = Line { name: h.name.clone(), kind, weight: h.val_usd / net_assets, ticker: None, company: h.name.clone(), rel: None, model: None, reason: String::new(), template: String::new() };
    if kind != Kind::Equity {
        line.reason = "not an equity line".into();
        return (line, None);
    }
    let by_name = m.names.get(&name_key(&h.name)).or_else(|| m.names.get(&sorted_key(&h.name))).map(Vec::as_slice).unwrap_or(&[]);
    let by_isin = m.isin.get(&h.isin).map(|t| (t.clone(), by_name.iter().find(|c| c.0 == *t).map(|c| c.1)));
    let candidates: Vec<(String, Option<u64>)> = by_isin.into_iter().chain(by_name.iter().map(|c| (c.0.clone(), Some(c.1)))).collect();
    if candidates.is_empty() {
        line.reason = "no ticker for the name".into();
        return (line, None);
    }
    let price = h.val_usd / h.balance;
    line.reason = "no price file or no close at the report date".into();
    for (ticker, cik) in candidates {
        let Some(series) = (m.series)(&ticker) else { continue };
        let Some((_, c0)) = close_on_or_before(&series, report_date) else { continue };
        let to = series.iter().map(|x| x.0.as_str()).max().unwrap_or("");
        let raw = c0 * split_factor(m.splits, &ticker, report_date, to);
        if (raw / price - 1.0).abs() > MAP_PRICE_TOLERANCE {
            line.reason = "the price of the ticker is not the price of the line".into();
            continue;
        }
        let now = close_on_or_before(&series, as_of).map(|x| x.1);
        line.company = cik.map_or_else(|| ticker.clone(), |c| c.to_string());
        line.ticker = Some(ticker);
        line.rel = now.map(|p| p / c0);
        line.reason = if now.is_none() { "no close on the as-of date".into() } else { String::new() };
        return (line, now);
    }
    (line, None)
}

/// Put the screen rows on the lines (`closes`: the close on the as-of date by ticker).
pub fn attach(lines: &mut [Line], rows: &[ScreenRow], closes: &HashMap<String, f64>) {
    let by: HashMap<&str, &ScreenRow> = rows.iter().map(|r| (r.ticker.as_str(), r)).collect();
    for l in lines.iter_mut() {
        let Some(t) = l.ticker.as_deref() else { continue };
        let (Some(row), Some(&price)) = (by.get(t), closes.get(t)) else { continue };
        l.template = row.template.clone();
        match &row.outcome {
            Ok(v) if [v.p10, v.p50, v.p90, v.mean].iter().all(|x| x.is_finite()) => l.model = Some(Model { p10: v.p10, p50: v.p50, p90: v.p90, mean: v.mean, price }),
            Ok(_) => l.reason = "no model: a number that is not finite".into(),
            Err((key, _)) => l.reason = format!("no model: {key}"),
        }
    }
}

/// The premium of the price to the net asset value, or why it is not known.
pub fn premium(nav: Option<f64>, nav_date: Option<&str>, as_of: &str, closes: Option<&[(String, f64)]>) -> Result<(f64, f64), String> {
    let (Some(nav), Some(date)) = (nav, nav_date) else {
        return Err("N-PORT gives net assets and no share count, so there is no net asset value per share (give --nav and --nav-date)".into());
    };
    if date > as_of {
        return Err(format!("the date of the net asset value {date} is after the as-of date"));
    }
    let close = closes.and_then(|s| s.iter().find(|r| r.0.get(..10) == Some(date))).map(|r| r.1).ok_or_else(|| format!("no close of the fund on {date} in the price cache"))?;
    Ok((close, close / nav - 1.0))
}

/// `fa dcf fund`. Returns the exit code: 0 a fund value, 3 no fund value, 2 an error.
pub fn run(repo: &Path, args: &[String]) -> u8 {
    match run_inner(repo, args) {
        Ok(code) => code,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

/// The screen rows of the tickers, with their closes on the as-of date.
type Models<'a> = dyn Fn(&[String], &HashMap<String, f64>) -> R<Vec<ScreenRow>> + 'a;

fn run_inner(repo: &Path, args: &[String]) -> R<u8> {
    run_with(repo, args, None)
}

/// `run_inner` with the models of a test in place of the automatic model.
fn run_with(repo: &Path, args: &[String], models: Option<&Models>) -> R<u8> {
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let o = Opts::parse(args, &["--as-of", "--cache", "--nav", "--nav-date", "--out", "--sims", "--seed", "--jobs", "--table", "--top"], &[])?;
    let [ticker] = &o.positional[..] else { return e("fa dcf fund needs one TICKER") };
    let ticker = ticker.to_uppercase();
    if !crate::market::fund_holdings::valid_ticker(&ticker) {
        return e(format!("{ticker}: not a ticker"));
    }
    let cache = cache_dir(repo, &o);
    let (as_of, as_of_day) = as_of_of(&o)?;
    let nav = match o.get("--nav") {
        Some(v) => Some(v.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0).ok_or_else(|| DcfError(format!("bad value for --nav: '{v}'")))?),
        None => None,
    };
    let sims: usize = o.num("--sims", 4000)?;
    let seed: u64 = o.num("--seed", 7)?;
    let top: usize = o.num("--top", 15)?;
    if sims == 0 {
        return e("--sims must be positive");
    }
    let jobs = jobs_of(&o)?;

    let series_id = std::fs::read_to_string(cache.join("_sec").join("company_tickers_mf.json")).ok().and_then(|t| series_of(&t, &ticker).ok()).map(|s| s.series_id);
    let names_path = cache.join("_sec").join("company_tickers.json");
    let file_date = std::fs::metadata(&names_path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let file_date = file_date.map_or_else(|| "an unknown date".to_string(), |d| {
        let (y, m, day) = crate::curve::civil_from_days((d.as_secs() / 86_400) as i64);
        format!("{y:04}-{m:02}-{day:02}")
    });
    let note = not_point_in_time(&as_of, &crate::market::today_iso(), &file_date);
    let Some(loaded) = newest_public(read_cached_reports(&cache, &ticker, series_id.as_deref()), &as_of) else {
        if let Some(n) = &note {
            println!("{n}");
        }
        println!("{ticker}: no value. No N-PORT report that was public on {as_of} in {}/{ticker}/nport (fa fund holdings {ticker}; a commodity trust files none).", cache.display());
        return Ok(3);
    };
    let report: &Report = &loaded.report;
    let Some(net) = report.net_assets.filter(|x| *x > 0.0) else { return e(format!("{}: no net assets in the report", loaded.accession)) };
    if report.bad_numbers > 0 {
        return e(format!("{}: {} values are missing or not numbers", loaded.accession, report.bad_numbers));
    }
    let path = cache.join(&ticker).join("nport").join(format!("{}.xml", loaded.accession));
    let xml = std::fs::read_to_string(&path).map_err(|x| DcfError(format!("{}: {x}", path.display())))?;
    let derivatives = derivative_exposure(&xml) / net;
    let written = written_options(&xml) / net;
    let age = as_of_day - mapcheck::dates::parse(&report.report_date).ok_or_else(|| DcfError("bad report date".into()))?;
    println!("{ticker}  LOOK-THROUGH VALUE as of {as_of}. A screen, not a reviewed valuation.");
    if let Some(n) = &note {
        println!("{n}");
    }
    println!("report: {} (report date {}, {age} days old; filed {}); {} lines; net assets ${:.3} bn", loaded.accession, report.report_date, loaded.filed, report.holdings.len(), net / 1e9);

    let names = name_index(&std::fs::read_to_string(&names_path).map_err(|x| DcfError(format!("{}: {x}", names_path.display())))?).map_err(DcfError)?;
    let isin = parse_map(include_str!("../market/fund_ticker_map.csv"));
    let splits = super::share_basis::load_or_warn(&cache);
    let series = |t: &str| price_series(&cache, t);
    let mapping = Mapping { isin: &isin, names: &names, splits: &splits, series: &series };
    let mut closes: HashMap<String, f64> = HashMap::new();
    let mut lines: Vec<Line> = report
        .holdings
        .iter()
        .map(|h| {
            let (line, close) = map_line(h, net, &report.report_date, &as_of, &mapping);
            if let (Some(t), Some(c)) = (&line.ticker, close) {
                closes.insert(t.clone(), c);
            }
            line
        })
        .collect();
    if let Some(why) = refusal(&lines, derivatives, written) {
        println!("REFUSED: {why}. No look-through value.");
        return Ok(3);
    }

    let mut tickers: Vec<String> = closes.keys().cloned().collect();
    tickers.sort();
    let rows = match models {
        Some(f) => f(&tickers, &closes)?,
        None => {
            let (table, fade) = load_table(&table_path(repo, &o))?;
            let (inputs, _) = map_inputs_pit(&cache, &tickers, &as_of, as_of_day, jobs)?;
            let cfg = ScreenConfig { table: &table, fade: &fade, rules: Default::default(), sims, seed, implied_rate: false };
            screen_rows(&inputs, &cache, &as_of, &closes, &cfg, jobs)?.0
        }
    };
    attach(&mut lines, &rows, &closes);
    let v = value(&lines);

    let pc = |x: f64| format!("{:.1}%", x * 100.0);
    let count = |f: &dyn Fn(&Line) -> bool| lines.iter().filter(|l| f(l)).count();
    println!("models: {sims} paths, seed {seed}, company facts filed on or before {as_of}");
    if v.moved {
        println!("weights: moved to {as_of} with the closes of all equity lines (net assets x {:.4})", v.nav_factor);
    } else {
        let stuck: f64 = lines.iter().filter(|l| l.kind == Kind::Equity && l.rel.is_none()).map(|l| l.weight).sum();
        println!(
            "weights: those of the report date {}, not of {as_of} ({} equity lines, {} of net assets, have no close at both dates; the move needs all lines)",
            report.report_date,
            count(&|l| l.kind == Kind::Equity && l.rel.is_none()),
            pc(stuck)
        );
    }
    println!("lines: {} equity, {} of them with a model; covered share {} of net assets (equity {})", count(&|l| l.kind == Kind::Equity), count(&|l| l.model.is_some()), pc(v.covered), pc(v.equity));
    if derivatives > 0.0 {
        println!("derivatives: notional {} of net assets (counted at the market value)", pc(derivatives));
    }

    // the weight with no model, by reason and by template
    let mut by: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    let mut templates: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for (l, &w) in lines.iter().zip(&v.weights) {
        if l.model.is_none() {
            let key = if l.kind == Kind::Equity { l.reason.clone() } else { format!("{:?} line", l.kind) };
            let x = by.entry(key).or_default();
            (x.0, x.1) = (x.0 + 1, x.1 + w);
            if l.kind == Kind::Equity && !l.template.is_empty() && l.template != "standard" {
                let x = templates.entry(l.template.clone()).or_default();
                (x.0, x.1) = (x.0 + 1, x.1 + w);
            }
        }
    }
    println!("\nNO MODEL (counted at the market value)");
    let mut list: Vec<(&String, &(usize, f64))> = by.iter().collect();
    list.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (k, (n, w)) in list {
        println!("  {:>7}  {n:>4} lines  {k}", pc(*w));
    }
    let t: Vec<String> = templates.iter().map(|(k, (n, w))| format!("{k} {} ({n})", pc(*w))).collect();
    println!("  of this, in templates that are not standard: {}", if t.is_empty() { "none".into() } else { t.join(", ") });

    if lines.iter().any(|l| l.kind == Kind::Cash) {
        println!("  cash lines can hold the collateral of securities lending; the fund owes it back (a liability), so it adds nothing to the value");
    }

    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| v.weights[b].total_cmp(&v.weights[a]));
    println!("\nLARGEST LINES\n  {:<34} {:<7} {:>7} {:>9}", "name", "ticker", "weight", "P50/price");
    for &i in order.iter().take(top) {
        let l = &lines[i];
        let a = l.model.map_or_else(|| l.reason.clone(), |m| format!("{:.3}", m.p50.max(0.0) / m.price));
        println!("  {:<34} {:<7} {:>7} {:>9}", l.name.chars().take(34).collect::<String>(), l.ticker.as_deref().unwrap_or("-"), pc(v.weights[i]), a);
    }

    println!("\nRESULT");
    if let Some(r) = v.covered_ratio {
        println!("  covered part alone ({} of net assets): value / market value = {r:.3}", pc(v.covered));
    }
    if v.is_fund_value() {
        println!("  value / net asset value: {:.3}  (the {} with no model at 1)", v.ratio, pc(1.0 - v.covered));
        println!("  look-through value of the fund: ${:.3} bn against net assets ${:.3} bn", v.ratio * net * v.nav_factor / 1e9, net * v.nav_factor / 1e9);
        println!("  P10 to P90, limit of full dependence: {:.3} to {:.3}", v.full.0, v.full.1);
        println!("  P10 to P90, limit of independence:    {:.3} to {:.3} (approximation; centre = sum of the means {:.3}, not the sum of the P50)", v.independent.0, v.independent.1, v.mean_ratio);
    } else {
        println!("  not a fund value: the covered share {} is below {} (A-054)", pc(v.covered), pc(COVERED_MIN));
    }
    if v.covered_ratio.is_some() {
        println!("  a low ratio is the known level of the automatic model against the market; it is not evidence that the fund is expensive");
    }
    if v.floored > 0 {
        println!("  {} models have a P50 below 0 and count as 0", v.floored);
    }
    match premium(nav, o.get("--nav-date"), &as_of, price_series(&cache, &ticker).as_deref()) {
        Ok((close, p)) => println!("  premium of the price ${close:.2} to the net asset value ${:.2} of {}: {:+.2}%", nav.unwrap_or(f64::NAN), o.get("--nav-date").unwrap_or(""), p * 100.0),
        Err(why) => println!("  premium of the price to the net asset value: not known ({why})"),
    }

    if let Some(out) = o.get("--out") {
        let mut text = note.as_ref().map_or_else(String::new, |n| format!("# {n}\n"));
        text.push_str("name,kind,ticker,weight_report,weight,rel,p10,p50,p90,mean,price,template,reason\n");
        for (l, w) in lines.iter().zip(&v.weights) {
            let m = l.model.map_or(",,,,".to_string(), |m| format!("{:.4},{:.4},{:.4},{:.4},{:.4}", m.p10, m.p50, m.p90, m.mean, m.price));
            text.push_str(&format!(
                "{},{:?},{},{:.8},{:.8},{},{m},{},{}\n",
                l.name.replace(',', ";"),
                l.kind,
                l.ticker.as_deref().unwrap_or(""),
                l.weight,
                w,
                l.rel.map_or(String::new(), |r| format!("{r:.6}")),
                l.template,
                l.reason.replace(',', ";")
            ));
        }
        std::fs::write(out, text).map_err(|x| DcfError(format!("{out}: {x}")))?;
    }
    Ok(if v.is_fund_value() { 0 } else { 3 })
}

#[cfg(test)]
#[path = "fund_value_tests.rs"]
mod tests;
