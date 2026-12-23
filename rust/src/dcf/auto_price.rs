//! `fa dcf price TICKER`: the two values of one stock and the one page for a price request (story E3.S6; the design
//! `analysis/priors/mark_to_market_design_2026-11-30.md`).
//!
//! One model from the newest data gives the value at the means two times: at our equity risk premium (the internal
//! value) and at the premium for which the median value / price of the list WITHOUT the stock is 1, on the price date,
//! in the same run (the mark-to-market value). The mark-to-market value is a measurement: its premium comes from the
//! prices of the list. It never becomes an input of the internal value, of the T1 test, or of a model choice.

use super::auto::*;
use super::auto_cli::{cache_dir, jobs_of, load_table, map_inputs_pit, table_path, Opts};
use super::auto_implied::{bases_of, groups_of, list_members, list_ratio, market_premium_skip, median, point_at_premium, Bound, Found, ImpliedConfig};
use super::paths::{Mods, PathEngine};
use super::process::PathsSpec;
use super::DcfError;
use std::collections::HashMap;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

/// Below this width (the higher value less the lower value, as a share of the price) the page gives no position.
pub const NARROW: f64 = 0.02;

/// The smallest number of other stocks with a value and a price for a market premium.
pub const MIN_LIST: usize = 30;

/// The two values of one stock and the numbers of its page.
#[derive(Debug, Clone, PartialEq)]
pub struct TwoValues {
    pub ticker: String,
    pub sector: String,
    pub price: f64,
    /// The value at the means at our premium (a share).
    pub internal: f64,
    pub premium_model: f64,
    /// The value at the means at the premium of the list without the stock; `None`: the engine has no value there.
    pub mtm: Option<f64>,
    /// The premium of the list without the stock and the number of stocks in its median.
    pub premium_list: Found,
    pub n_list: usize,
    /// The median of value / price at that premium over the other stocks of the sector, and their number.
    pub sector_median: Option<f64>,
    pub n_sector: usize,
    /// P10, P25, P50, P75, P90 of the path model at our premium.
    pub band: Option<[f64; 5]>,
    /// The paths of the band (for the words of the page).
    pub paths: usize,
    /// The model warns "large acquirer" (V2): the low end of the free cash flow range is too high in a year with a large deal.
    pub large_acquirer: bool,
}

/// Where the price is between the two values.
#[derive(Debug, Clone, PartialEq)]
pub enum Position {
    /// (price - lower) / (higher - lower), with the names of the lower and the higher value.
    At { x: f64, lower: &'static str, higher: &'static str },
    /// The two values differ by less than `NARROW` of the price.
    Narrow,
    /// No mark-to-market value.
    None,
}

impl TwoValues {
    pub fn position(&self) -> Position {
        let Some(m) = self.mtm else { return Position::None };
        if (m - self.internal).abs() < NARROW * self.price {
            return Position::Narrow;
        }
        let (lo, hi, lower, higher) = if self.internal <= m { (self.internal, m, "internal", "mark-to-market") } else { (m, self.internal, "mark-to-market", "internal") };
        Position::At { x: (self.price - lo) / (hi - lo), lower, higher }
    }
}

/// The two values of `ticker`. `inputs` is the list with the ticker in it; the premium is solved on the list without it.
pub fn two_values(ticker: &str, inputs: &[AutoInputs], market_of: &(dyn Fn(&str) -> Market + Sync), groups: &HashMap<String, (String, String)>, cfg: &ImpliedConfig, paths: usize, seed: u64) -> R<TwoValues> {
    let bases = bases_of(inputs, market_of, cfg);
    let Some(i) = bases.iter().position(|b| b.inp.ticker == ticker) else { return e(format!("{ticker}: no facts in the cache")) };
    let target = &bases[i];
    let point = match &target.base {
        Ok((p, _)) => *p,
        Err(f) => return e(format!("{ticker}: the model has no value ({f:?})")),
    };
    let Some(price) = target.market.price else { return e(format!("{ticker}: no close on the price date")) };
    let Some(mp) = market_premium_skip(&bases, Some(i), cfg)? else { return e("no other stock of the list has a value and a price") };
    if mp.n < MIN_LIST {
        return e(format!("the list has {} other stocks with a value and a price; a market premium needs at least {MIN_LIST}", mp.n));
    }
    let x = mp.found.x;
    let named = |t: &str, r: R<Option<super::auto_implied::Point>>| r.map_err(|x| DcfError(format!("{t}: {}", x.0)));
    let mtm = if x.is_finite() && mp.found.bound == Bound::Exact { named(ticker, point_at_premium(target.inp, cfg, &target.market, x))?.map(|p| p.value) } else { None };
    let (sector, _) = groups_of(ticker, groups, cfg.cache);
    let mut ratios = Vec::new();
    if !sector.is_empty() && x.is_finite() {
        // the same members as the list search (`list_members`), and the same ratio (`list_ratio`)
        for (b, p) in list_members(&bases, Some(i)) {
            if groups_of(&b.inp.ticker, groups, cfg.cache).0 == sector {
                ratios.push(list_ratio(named(&b.inp.ticker, point_at_premium(b.inp, cfg, &b.market, x))?, p));
            }
        }
    }
    let n_sector = ratios.len();
    let sector_median = if n_sector >= 3 { Some(median(ratios)) } else { None };
    let built = build(target.inp, cfg.table, cfg.fade, &target.market, &cfg.rules, BuildOptions::default()).ok();
    let large_acquirer = built.as_ref().is_some_and(|m| m.warnings.iter().any(|w| w.starts_with("large acquirer")));
    let band = built
        .and_then(|m| PathsSpec::from_toml(&m.toml).ok())
        .and_then(|s| PathEngine::new(&s).ok())
        .and_then(|eng| eng.simulate_one_thread(paths, seed, &Mods::default(), false).ok())
        .map(|sim| sim.quantiles());
    Ok(TwoValues { ticker: ticker.to_string(), sector, price, internal: point.value, premium_model: cfg.rules.erp.0, mtm, premium_list: mp.found, n_list: mp.n, sector_median, n_sector, band, paths, large_acquirer })
}

/// The facts and the versions that the page names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageMeta {
    pub price_date: String,
    /// The close that the market input took ("close of D (last on or before E)").
    pub close: String,
    /// The name of the list of the market premium ("S&P 500", or the file).
    pub list: String,
    /// The rule of the equity weight is the fixed point of the model (A-039): the close does not enter the two values.
    pub weight_fixed_point: bool,
    /// The curve: its source (GSW, or the par fit), its date and the 10-year zero yield.
    pub curve: String,
    /// The date of the curve, when it is later than the close of the page.
    pub curve_after_close: Option<String>,
    pub fiscal_end: String,
    pub filed: String,
    pub balance: String,
    /// The base of the model of the stock (`Rules::base_roll`); the premium of the page has the same rule.
    pub base: String,
    /// The rule set of the two values and of the premium of the list (the weekly premium series has its own rule set).
    pub rules: String,
    pub engine: String,
    pub store: String,
    /// The close of the page is the newest row of the price file of the stock, and that row is older than the day of the run:
    /// the page says why it is not on a newer close.
    pub newest_close_old: bool,
}

/// The base of the model in words, with the state of the rule. Only the standard model rolls (a utility has its own evaluator).
pub(super) fn base_text(inp: Option<&AutoInputs>, rules: &Rules) -> String {
    let fiscal = |why: String| format!("the last fiscal year ({why})");
    if !rules.base_roll {
        return fiscal("rule base_roll off".into());
    }
    let Some(i) = inp.filter(|i| i.template == "standard") else {
        return fiscal("rule base_roll on; it applies to the standard model only".into());
    };
    match super::auto_roll::roll(&i.years, &i.ytd, rules.min_years, &rules.roll_limits, &super::auto::chain_len) {
        Ok(y) => format!("the four quarters to {} (rule base_roll on)", y.last().map_or("", |y| &y.end)),
        Err(why) => fiscal(format!("rule base_roll on; {}", why.text())),
    }
}

/// The close label without the repeat: "close of D (last on or before D)" becomes "close of D".
pub fn close_label(source: &str) -> String {
    if let (Some(a), Some(b)) = (source.strip_prefix("close of ").and_then(|x| x.get(..10)), source.split("last on or before ").nth(1).and_then(|x| x.get(..10))) {
        if a == b {
            return format!("close of {a}");
        }
    }
    source.to_string()
}

/// The Fama-French 12 sector in words.
pub fn sector_words(code: &str) -> String {
    let w = match code {
        "NoDur" => "consumer non-durables",
        "Durbl" => "consumer durables",
        "Manuf" => "manufacturing",
        "Enrgy" => "energy",
        "Chems" => "chemicals",
        "BusEq" => "business equipment",
        "Telcm" => "telecommunications",
        "Utils" => "utilities",
        "Shops" => "shops (retail and wholesale)",
        "Hlth" => "health care",
        "Money" => "finance",
        "Other" => "other",
        _ => return code.to_string(),
    };
    format!("{w} ({code})")
}

/// "7% above" or "12% below": the price against a value.
fn against(price: f64, value: f64) -> String {
    let r = price / value - 1.0;
    if r >= 0.0 { format!("{:.0}% above", r * 100.0) } else { format!("{:.0}% below", -r * 100.0) }
}

fn usd(x: f64) -> String {
    if x < 0.0 { format!("-US${:.2}", -x) } else { format!("US${x:.2}") }
}

/// The one page (Markdown) in the form of `chiefs/louellet-git/staff/memory/owner-report-style.md`.
pub fn page_text(v: &TwoValues, m: &PageMeta) -> String {
    let t = &v.ticker;
    let (answer, see) = match v.position() {
        Position::At { x, lower, higher } => {
            let place = if x < 0.0 {
                format!("below both values**: {:.0}% of the gap between the two values below the lower value", -x * 100.0)
            } else if x <= 1.0 {
                format!("between the two values**: {:.0}% of the way from the {lower} value to the {higher} value", x * 100.0)
            } else {
                format!("above both values**: {:.0}% of the gap between the two values above the higher value", (x - 1.0) * 100.0)
            };
            let plain = match (x > 1.0, x < 0.0, v.mtm) {
                (true, _, Some(m)) => format!("At this close the engine gives no reason to buy: the price is {} the value at the market's own premium and {} our internal value. A measurement, not a recommendation.", against(v.price, m), against(v.price, v.internal)),
                (_, true, Some(m)) => format!("At this close the price is {} the value at the market's own premium and {} our internal value. A measurement, not a recommendation: the model is a screen, not a reviewed valuation.", against(v.price, m), against(v.price, v.internal)),
                (_, _, Some(m)) => format!("At this close the price is {} the value at the market's own premium and {} our internal value. A measurement, not a recommendation.", against(v.price, m), against(v.price, v.internal)),
                _ => "A measurement, not a recommendation.".to_string(),
            };
            (format!("The price of {t} ({}) is **{place}.\n\n{plain}", usd(v.price)), format!("the {lower} value is the lower one; the order depends on the market premium against {:.2}%", v.premium_model * 100.0))
        }
        Position::Narrow => (format!("The two values differ by less than {:.0}% of the price: **band too narrow** for a position.", NARROW * 100.0), "the two premiums are almost equal".to_string()),
        Position::None => (format!("The engine gives {t} no value at the market premium: no position."), "only the internal value has a number".to_string()),
    };
    let mtm = v.mtm.map_or("no value".to_string(), usd);
    let mut s = String::new();
    s.push_str(&format!("# Price Check: {t}\n\n"));
    let close = close_label(&m.close);
    s.push_str(&format!("*Our internal value and the mark-to-market value of {t} against its {close}, from the newest filing, rate and price.*\n\n"));
    let short = close.split(" (last on").next().unwrap_or(&close);
    if m.newest_close_old {
        s.push_str(&format!("The page is on the {short}, the last close in the data store.\n\n"));
    }
    if let Some(d) = &m.curve_after_close {
        s.push_str(&format!("The yield curve is of {d}, later than the {short}: the values and the price have different dates.\n\n"));
    }
    s.push_str(&format!(
        "You asked for the price of {t}. The engine made one model from the newest data and gave its value two times: at our own equity risk premium, and at the premium at which the median {} stock (without {t}) is worth its price.\n\n",
        m.list
    ));
    s.push_str(&format!("{answer}\n\n"));
    s.push_str(&format!("**Table 1: The two values and the price (a share).**\nSee: {see}.\n\n| | Premium | Value |\n|---|---:|---:|\n"));
    s.push_str(&format!("| Internal value | {:.2}% (ours) | {} |\n", v.premium_model * 100.0, usd(v.internal)));
    s.push_str(&format!("| Mark-to-market value | {}{:.2}% (the list, {} stocks) | {mtm} |\n", v.premium_list.sign(), v.premium_list.x * 100.0, v.n_list));
    s.push_str(&format!("| Price, {close} | | {} |\n\n", usd(v.price)));
    s.push_str("The market premium comes from the closes of the list on that day, so it moves from day to day with the prices, on the same engine.\n\n");
    s.push_str(&format!("**Table 2: The stock against the median of the list, and the range of our model.**\nSee: 1.00 is the median {} stock at the market premium.\n\n| Measure | Number |\n|---|---:|\n", m.list));
    s.push_str(&format!("| Mark-to-market value / price | {} |\n", v.mtm.map_or("-".to_string(), |x| format!("{:.2}", x / v.price))));
    s.push_str(&format!("| The same, median of its sector ({}, {} stocks; the sector by the SIC code of today, not point in time) | {} |\n", if v.sector.is_empty() { "no sector".to_string() } else { sector_words(&v.sector) }, v.n_sector, v.sector_median.map_or("-".to_string(), |x| format!("{x:.2}"))));
    match v.band {
        Some(q) => s.push_str(&format!("| Our model, P10 / P50 / P90 (our premium) | {} / {} / {} |\n\n", usd(q[0]), usd(q[2]), usd(q[4]))),
        None => s.push_str("| Our model, P10 / P50 / P90 | no paths |\n\n"),
    }
    if let (Some(m), Some(med)) = (v.mtm, v.sector_median) {
        let r = m / v.price;
        let (side, priced) = if r >= med { ("above", "lower") } else { ("below", "higher") };
        s.push_str(&format!("A higher number is more value for each dollar of price. {t} ({r:.2}) is {side} the median of its sector ({med:.2}): against the model, {t} is priced {priced} than the median stock of its sector.\n\n"));
    }
    if let Some(q) = v.band {
        let side = if v.internal >= q[2] { "above" } else { "below" };
        s.push_str(&format!(
            "**The internal value and the P50.** The internal value ({}) is the value of one path with each input at its mean. The P50 ({}) is the middle of {} simulated paths, where each path draws its own growth, margin and discount rate. The two differ because the value is not a straight-line function of the inputs: growth and margin compound over ten years and into the terminal value, so a draw below the mean and a draw above it do not move the value by the same amount. Here the internal value is {side} the P50.\n\n",
            usd(v.internal),
            usd(q[2]),
            v.paths
        ));
        s.push_str(&format!("**Why the range is wide.** The P10 to P90 ({} to {}) is wide because each path draws its inputs and the value compounds them over ten years and a terminal value.", usd(q[0]), usd(q[4])));
        if v.large_acquirer {
            s.push_str(&format!(" The model also warns \"large acquirer\": {t} spent more than 5% of its revenue on acquisitions in a year of the last five. The model charges an average spend each year, but in a year with a large deal the real cash flow pays the whole deal, so the true low end can be lower than the P10."));
        }
        s.push_str("\n\n");
    }
    s.push_str(&format!("**Limits.** The P10 to P90 is the range of the paths of the engine, not a value. {} The mark-to-market value is a measurement: its premium comes from the prices of the list, and it never becomes an input of our value. This is the automatic model of the engine, not a reviewed valuation, and not a trade view.\n\n", if m.weight_fixed_point { "The weight of the equity in the cost of capital comes from the model's own equity value (A-039), so the close of the stock does not enter the two values." } else { "The close of the stock enters both values through the weight of the equity in the cost of capital." }));
    s.push_str(&format!(
        "Status: facts of the fiscal year to {} (filed {}), balance sheet {}; base: {}; rules: {}; curve {}; engine {}, data store {}; no review of the model validator or the auditor.\n",
        m.fiscal_end, m.filed, m.balance, m.base, m.rules, m.curve, m.engine, m.store
    ));
    s
}

const USAGE: &str = "fa dcf price TICKER [OPTIONS]
  The internal value and the mark-to-market value of one stock, and the one page for a price request (design
  analysis/priors/mark_to_market_design_2026-11-30.md). Both are the value at the means of one model: at our premium,
  and at the premium for which the median value / price of the list WITHOUT the stock is 1 on the price date. A
  market-implied value is a measurement, never an input of the model. No network: run `fa sync` first.
  --cache DIR       as for `fa dcf auto`
  --price-date D    the close of D (default: today); the facts are those public on D, the curve and the beta of D
  --tickers-file F  the list of the market premium (default rust/mapcheck/universe/sp500.txt)
  --table FILE      parameter table          --rules K=V,..  rules of the builder (fa dcf auto --help)
  --paths N (2000)  paths of our P10 to P90  --seed S (7)
  --out FILE        write the page (Markdown) to FILE
  --jobs N          threads";

/// The short commit of a git folder, with "+local changes" when files of it differ from the commit.
fn git_short(dir: &Path) -> String {
    let run = |a: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    match run(&["rev-parse", "--short", "HEAD"]) {
        Some(h) if run(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty()) => format!("{h}+local changes"),
        Some(h) => h,
        None => "unknown".into(),
    }
}

/// `fa dcf price`. Returns the exit code.
pub fn command(repo: &Path, args: &[String]) -> u8 {
    match command_inner(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa dcf price: {x}");
            1
        }
    }
}

fn command_inner(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let o = Opts::parse(args, &["--cache", "--price-date", "--tickers-file", "--table", "--rules", "--paths", "--seed", "--out", "--jobs"], &[])?;
    let Some(ticker) = o.positional.first().map(|t| t.to_uppercase()) else { return e("give one TICKER") };
    let cache = cache_dir(repo, &o);
    let (table, fade) = load_table(&table_path(repo, &o))?;
    let date = match o.get("--price-date") {
        Some(d) if mapcheck::dates::parse(d).is_some() => d.to_string(),
        Some(d) => return e(format!("--price-date '{d}' is not YYYY-MM-DD")),
        None => crate::market::today_iso(),
    };
    let day = mapcheck::dates::parse(&date).ok_or_else(|| DcfError(format!("bad date {date}")))?;
    let list_file = o.get("--tickers-file").map(String::from).unwrap_or_else(|| repo.join("rust/mapcheck/universe/sp500.txt").display().to_string());
    let mut tickers = mapcheck::cli::read_ticker_file(&list_file).map_err(DcfError)?;
    if !tickers.contains(&ticker) {
        tickers.push(ticker.clone());
    }
    let paths: usize = o.get("--paths").map_or(Ok(2000), |v| v.parse().map_err(|_| DcfError(format!("bad --paths '{v}'"))))?;
    let seed: u64 = o.get("--seed").map_or(Ok(7), |v| v.parse().map_err(|_| DcfError(format!("bad --seed '{v}'"))))?;
    let rules = super::auto_pit::parse_rules(o.get("--rules").unwrap_or(""))?;
    let jobs = jobs_of(&o)?;
    let (inputs, _) = map_inputs_pit(&cache, &tickers, &date, day, jobs)?;
    // the curve rule of `fa dcf premium-series` (GSW at most 3 days older than the date, else the par fit of the date),
    // so the page and the weekly series of the market premium use the same curve (design, decision 3)
    let gsw = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let (curve, source) = super::auto_premium::cache_curve(&cache, gsw.as_ref(), &date)?;
    let index = index_from_cache(&cache);
    let market_of = |t: &str| -> Market { market_at(&cache, t, &date, None, Some(&date), &rules, Some(&curve), index.as_deref()) };
    let cfg = ImpliedConfig { table: &table, fade: &fade, rules: rules.clone(), cache: Some(&cache) };
    let v = two_values(&ticker, &inputs, &market_of, &HashMap::new(), &cfg, paths, seed)?;
    let inp = inputs.iter().find(|i| i.ticker == ticker);
    let last = inp.and_then(|i| i.years.last());
    let meta = PageMeta {
        price_date: market_of(&ticker).as_of,
        close: market_of(&ticker).price_source,
        list: if o.get("--tickers-file").is_none() { "S&P 500".into() } else { format!("list ({list_file})") },
        weight_fixed_point: rules.ew_fixed_point,
        curve: format!("{} {} (10-year zero {:.2}%)", source.name(), curve.date, curve.zero10 * 100.0),
        curve_after_close: None,
        fiscal_end: last.map_or("-".into(), |y| y.end.clone()),
        filed: last.map_or("-".into(), |y| y.filed.clone()),
        balance: inp.and_then(|i| i.balance.as_ref()).map_or("-".into(), |b| format!("{} ({})", b.end, b.form)),
        base: base_text(inp, &rules),
        rules: o.get("--rules").filter(|r| !r.is_empty()).map_or("default".into(), |r| format!("default with {r}")),
        engine: git_short(repo),
        store: git_short(&cache),
        newest_close_old: false,
    };
    // the close of the page is the newest row of the price file, and that row is older than the day of the run
    let close_day = meta.close.strip_prefix("close of ").and_then(|x| x.get(..10)).map(str::to_string);
    let last_row = std::fs::read_to_string(cache.join(&ticker).join("prices.meta.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j["last_date"].as_str().map(str::to_string));
    let curve_after_close = close_day.as_deref().is_some_and(|c| c < curve.date.as_str()).then(|| curve.date.clone());
    let meta = PageMeta { curve_after_close, newest_close_old: close_day.is_some() && close_day == last_row && close_day.as_deref() < Some(crate::market::today_iso().as_str()), ..meta };
    let text = page_text(&v, &meta);
    print!("{text}");
    if let Some(path) = o.get("--out") {
        std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "auto_price_tests.rs"]
mod tests;
