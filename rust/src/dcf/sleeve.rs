//! `fa dcf sleeve --rule FILE --date D`: the target list of the paper sleeve `dcf-sleeve-paper-v1` for one rebalance
//! date (the rule: `trading/hypotheses/dcf-sleeve-paper-v1.toml`). The order task of Quant Research reads the CSV.
//!
//! The numbers of the rule are constants here; the command refuses a rule file with another id (a change of the rule is a
//! new id and new code; a test checks that the numbers here are the numbers of the rule text). The data cut is the trading
//! day before the date (the last SPY close before it). The rebalance dates belong to the order task (rule 4), and
//! `cost_bp` is a parameter of a backtest: this command reads neither.

use super::auto::*;
use super::auto_cli::{load_table, map_inputs_pit, screen_rows, ScreenConfig};
use super::DcfError;
use std::collections::HashMap;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

pub const RULE_ID: &str = "dcf-sleeve-paper-v1";
pub const NAMES: usize = 20;
pub const MAX_REVENUE: f64 = 30e9;
pub const MIN_CLOSE: f64 = 5.0;
pub const MIN_DOLLAR_VOLUME: f64 = 10e6;
pub const VOLUME_DAYS: usize = 20;

/// One name of the universe at the data cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub ticker: String,
    /// The P50 a share, `None` when the model refuses or the template is not standard.
    pub p50: Option<f64>,
    pub base_revenue: f64,
    /// The close of the data-cut day (`None`: no close on that day).
    pub close: Option<f64>,
    /// The median dollar volume of the last `VOLUME_DAYS` trading days up to the cut (`None`: fewer days).
    pub dollar_volume: Option<f64>,
}

/// One name of the target list.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub ticker: String,
    pub rank: usize,
    pub p50: f64,
    pub close: f64,
    pub ratio: f64,
    pub base_revenue: f64,
    pub weight: f64,
}

/// Rules 1 to 3: the eligible names, ranked by P50 / close (highest first, a tie by ticker), the first `NAMES`. No data
/// check (see `select_checked`).
pub fn select(c: &[Candidate]) -> Vec<Pick> {
    select_checked(c, &|_| Vec::new(), &|_| true).picks
}

/// The most flagged names of the checked part of the rank before the date refuses (rule 7).
pub const MAX_FLAGS: usize = 3;

/// The most picks with the price basis not checked before the date refuses (rule 7): the check must see enough.
pub const MAX_UNCHECKED: usize = 10;

/// A 10-K cover share count older than this (days before the last cover count) is not "the last 10-K" (15 months).
pub const STALE_10K_DAYS: i64 = 456;

/// The result of rules 1 to 3 and 7 for one date.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub picks: Vec<Pick>,
    /// The names skipped by the data check: ticker, rank in the eligible list, the reasons.
    pub skipped: Vec<(String, usize, Vec<String>)>,
    /// The picks with the price basis not checked (no float, close or share count near the float date).
    pub unchecked: usize,
    /// A reason not to trade this date: more than `MAX_FLAGS` flags, more than `MAX_UNCHECKED` picks with the price
    /// basis not checked, or fewer than `NAMES` names.
    pub refuse: Option<String>,
}

/// Rules 1 to 3 and 7: the eligible names in the order of the rank; a name with a data flag (`check` gives its reasons)
/// is skipped and the next name takes its place, until `NAMES` names. The ranks of the picks are 1 to `NAMES`.
pub fn select_checked(c: &[Candidate], check: &dyn Fn(&str) -> Vec<String>, price_checked: &dyn Fn(&str) -> bool) -> Selection {
    let mut ok: Vec<(&Candidate, f64, f64)> = c
        .iter()
        .filter_map(|x| {
            let (p50, close) = (x.p50?, x.close?);
            let liquid = x.dollar_volume.is_some_and(|v| v >= MIN_DOLLAR_VOLUME);
            (p50 > 0.0 && x.base_revenue < MAX_REVENUE && close >= MIN_CLOSE && liquid).then_some((x, p50, close))
        })
        .collect();
    ok.sort_by(|a, b| (b.1 / b.2).total_cmp(&(a.1 / a.2)).then_with(|| a.0.ticker.cmp(&b.0.ticker)));
    let (mut picks, mut skipped, mut unchecked) = (Vec::new(), Vec::new(), 0usize);
    for (i, (x, p50, close)) in ok.into_iter().enumerate() {
        if picks.len() == NAMES {
            break;
        }
        let flags = check(&x.ticker);
        if !flags.is_empty() {
            skipped.push((x.ticker.clone(), i + 1, flags));
            continue;
        }
        if !price_checked(&x.ticker) {
            unchecked += 1;
        }
        picks.push(Pick { ticker: x.ticker.clone(), rank: picks.len() + 1, p50, close, ratio: p50 / close, base_revenue: x.base_revenue, weight: 1.0 / NAMES as f64 });
    }
    let refuse = if skipped.len() > MAX_FLAGS {
        Some(format!("{} names flagged by the data check (more than {MAX_FLAGS}): no trade on this date", skipped.len()))
    } else if unchecked > MAX_UNCHECKED {
        Some(format!("{unchecked} of the picks with the price basis not checked (more than {MAX_UNCHECKED}): no trade on this date"))
    } else if picks.len() < NAMES {
        Some(format!("{} names after the data check (fewer than {NAMES}): no trade on this date", picks.len()))
    } else {
        None
    };
    Selection { picks, skipped, unchecked, refuse }
}

/// The limits of the data check of rule 7.
pub const FLOAT_RATIO: (f64, f64) = (0.1, 1.25);
pub const SHARE_CHANGE: (f64, f64) = (0.8, 1.25);

/// The values of a `dei` fact (unit `unit`) filed on or before `cut`: (end, value, form).
fn dei_values(facts: &serde_json::Value, name: &str, unit: &str, cut: &str) -> Vec<(String, f64, String)> {
    facts["facts"]["dei"][name]["units"][unit]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|f| f["filed"].as_str().is_some_and(|d| d <= cut))
        .filter_map(|f| Some((f["end"].as_str()?.to_string(), f["val"].as_f64()?, f["form"].as_str().unwrap_or("").to_string())))
        .collect()
}

/// Rule 7, the data check of one name from its SEC facts and its price points, with the data up to `cut` only.
/// 1. Price basis: the public float of the last 10-K cover (`dei:EntityPublicFloat`, at least 1 million US$) over the
///    close on or before its date (at most 10 days older) times the cover share count nearest to that date (at most 120
///    days away); a ratio outside `FLOAT_RATIO` is a flag (the float is at most the market value; a controlled company
///    can have a float of 18% of it, for example PPC).
/// 2. A split, a merger or a large issue since the last 10-K: the last cover share count over the cover share count of
///    the last 10-K, outside `SHARE_CHANGE`, is a flag.
///
/// No data for a part: that part gives no flag (the log says "not checked").
pub fn check_facts(facts: &serde_json::Value, points: &[crate::market::prices::PricePoint], cut: &str) -> (Vec<String>, Vec<String>) {
    let (mut flags, mut notes) = (Vec::new(), Vec::new());
    let shares = dei_values(facts, "EntityCommonStockSharesOutstanding", "shares", cut);
    let days = |d: &str| crate::curve::parse_iso(d.get(..10).unwrap_or(d));
    let float = dei_values(facts, "EntityPublicFloat", "USD", cut).into_iter().filter(|f| f.1 >= 1e6).max_by(|a, b| a.0.cmp(&b.0));
    match float {
        Some((end, fv, _)) => {
            let e = days(&end);
            let close = points.iter().filter(|p| p.date.get(..10).is_some_and(|d| d <= end.as_str()) && p.close > 0.0).max_by(|a, b| a.date.cmp(&b.date)).filter(|p| matches!((days(&p.date), e), (Some(a), Some(b)) if b - a <= 10));
            let sh = shares.iter().filter_map(|s| Some((((days(&s.0)?) - e?).abs(), s.1))).filter(|(gap, v)| *gap <= 120 && *v > 0.0).min_by_key(|(gap, _)| *gap);
            match (close, sh) {
                (Some(c), Some((_, n))) => {
                    let r = fv / (c.close * n);
                    if !(FLOAT_RATIO.0..=FLOAT_RATIO.1).contains(&r) {
                        flags.push(format!("price basis: public float / (close x shares) = {r:.2} on {end} (limit {} to {})", FLOAT_RATIO.0, FLOAT_RATIO.1));
                    }
                }
                _ => notes.push(format!("price basis not checked: no close or no share count near {end}")),
            }
        }
        None => notes.push("price basis not checked: no public float on or before the cut".to_string()),
    }
    let last = shares.iter().max_by(|a, b| a.0.cmp(&b.0));
    let at_10k = shares.iter().filter(|s| s.2.starts_with("10-K")).max_by(|a, b| a.0.cmp(&b.0));
    // a 10-K count much older than the last count is not the last 10-K (a company with more than one class of shares
    // has no plain count on its newer 10-K covers): not checked
    let stale = |l: &(String, f64, String), k: &(String, f64, String)| matches!((days(&l.0), days(&k.0)), (Some(a), Some(b)) if a - b > STALE_10K_DAYS);
    match (last, at_10k) {
        (Some(l), Some(k)) if stale(l, k) => notes.push(format!("share change not checked: the last 10-K cover count ({}) is more than 15 months before the last count ({})", k.0, l.0)),
        (Some(l), Some(k)) if k.1 > 0.0 => {
            let r = l.1 / k.1;
            if !(SHARE_CHANGE.0..=SHARE_CHANGE.1).contains(&r) {
                flags.push(format!("share count since the last 10-K: {r:.2} times ({} to {}; limit {} to {})", k.0, l.0, SHARE_CHANGE.0, SHARE_CHANGE.1));
            }
        }
        _ => notes.push("share change not checked: no cover share count".to_string()),
    }
    (flags, notes)
}

/// The data cut: the last date of `index` before `date` (the trading day before the rebalance).
pub fn data_cut(index: &[(String, f64)], date: &str) -> Option<String> {
    index.iter().map(|(d, _)| d.get(..10).unwrap_or(d)).filter(|d| *d < date).max().map(|d| d.to_string())
}

/// The close of the cut day and the median dollar volume of the last `VOLUME_DAYS` days up to the cut, from the price
/// points of a ticker. Points after the cut are not read.
pub fn close_and_volume(points: &[crate::market::prices::PricePoint], cut: &str) -> (Option<f64>, Option<f64>) {
    let mut upto: Vec<&crate::market::prices::PricePoint> = points.iter().filter(|p| p.date.get(..10).is_some_and(|d| d <= cut)).collect();
    upto.sort_by(|a, b| a.date.cmp(&b.date));
    let close = upto.last().filter(|p| p.date.get(..10) == Some(cut) && p.close > 0.0).map(|p| p.close);
    if upto.len() < VOLUME_DAYS {
        return (close, None);
    }
    let mut dv: Vec<f64> = upto[upto.len() - VOLUME_DAYS..].iter().map(|p| p.close * p.volume as f64).collect();
    dv.sort_by(|a, b| a.total_cmp(b));
    (close, Some(0.5 * (dv[VOLUME_DAYS / 2 - 1] + dv[VOLUME_DAYS / 2])))
}

pub const CSV_HEADER: &str = "rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight";

pub fn csv(date: &str, picks: &[Pick]) -> String {
    let mut s = String::from(CSV_HEADER);
    s.push('\n');
    for p in picks {
        s.push_str(&format!("{date},{},{},{:.4},{:.4},{:.6},{:.0},{:.4}\n", p.ticker, p.rank, p.p50, p.close, p.ratio, p.base_revenue, p.weight));
    }
    s
}

#[derive(serde::Deserialize)]
struct RuleFile {
    id: String,
    universe: String,
    params: RuleParams,
}

#[derive(serde::Deserialize)]
struct RuleParams {
    paths: usize,
    seed: u64,
    table: String,
}

const USAGE: &str = "usage: fa dcf sleeve --rule trading/hypotheses/dcf-sleeve-paper-v1.toml --date YYYY-MM-DD [--cache DIR] [--out FILE] [--log FILE] [--exclude T1,T2] [--eligible-out FILE]\n\
  --eligible-out FILE: the names that pass rule 1 (a) to (e), the benchmark of rule 6 (rebalance_date,ticker; one ticker a\n\
  line, in alphabetical order; no price; before --exclude and before the data check of rule 7, which the benchmark does not have:\n\
  the benchmark is computed, not traded, so it keeps a name that the choice skips; the count of eligible names on stderr is\n\
  after --exclude, so it equals the count of this file only on a date with no --exclude)\n\
exit 0: the list; exit 3: REFUSE (no trade on this date; the reason is on stderr and in the log); exit 2: an error";

/// Rule 1 (a) to (e): a standard-template value above 0, a base revenue below the cut, a close and a dollar volume at
/// or above the floor of the envelope. The same test as the count of the stderr line.
pub fn is_eligible(c: &Candidate) -> bool {
    c.p50.is_some_and(|p| p > 0.0) && c.base_revenue < MAX_REVENUE && c.close.is_some_and(|x| x >= MIN_CLOSE) && c.dollar_volume.is_some_and(|v| v >= MIN_DOLLAR_VOLUME)
}

/// The eligible names (rule 1 (a) to (e)) in alphabetical order: the benchmark of rule 6.
pub fn eligible_list(c: &[Candidate]) -> Vec<String> {
    let mut v: Vec<String> = c.iter().filter(|x| is_eligible(x)).map(|x| x.ticker.clone()).collect();
    v.sort();
    v
}

/// The file of `--eligible-out`: `rebalance_date,ticker`, one name a line, no price.
pub fn eligible_csv(date: &str, names: &[String]) -> String {
    let mut s = String::from("rebalance_date,ticker\n");
    for t in names {
        s.push_str(&format!("{date},{t}\n"));
    }
    s
}

/// The fixed place of the log of the data check (rule 7), from the repository root.
pub const LOG: &str = "trading/runs/dcf-sleeve-paper-v1/data_checks.csv";
pub const LOG_HEADER: &str = "rebalance_date,data_cut,ticker,rank,check,detail,action";

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(true) => 0,
        Ok(false) => 3,
        Err(x) => {
            eprintln!("fa: {x}\n{USAGE}");
            2
        }
    }
}

fn read_facts(cache: &Path, ticker: &str) -> Option<serde_json::Value> {
    let f = std::fs::File::open(cache.join(ticker).join("company_facts.json.gz")).ok()?;
    serde_json::from_reader(flate2::read::GzDecoder::new(f)).ok()
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `Ok(true)`: the list; `Ok(false)`: REFUSE.
fn run(repo: &Path, args: &[String]) -> R<bool> {
    let (mut rule, mut date, mut cache, mut out, mut log, mut exclude) = (None, None, repo.join("data").join("raw"), None, repo.join(LOG), Vec::<String>::new());
    let mut eligible_out: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| DcfError(format!("{a} needs a value")));
        match a.as_str() {
            "--rule" => rule = Some(val()?),
            "--date" => date = Some(val()?),
            "--cache" => cache = val()?.into(),
            "--out" => out = Some(val()?),
            "--log" => log = val()?.into(),
            "--exclude" => exclude = val()?.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
            "--eligible-out" => eligible_out = Some(val()?),
            other => return e(format!("unknown option {other}")),
        }
    }
    let (Some(rule), Some(date)) = (rule, date) else { return e("--rule and --date are necessary") };
    if crate::curve::parse_iso(&date).is_none() {
        return e(format!("bad date '{date}'"));
    }
    let text = std::fs::read_to_string(&rule).map_err(|x| DcfError(format!("{rule}: {x}")))?;
    let r: RuleFile = toml::from_str(&text).map_err(|x| DcfError(format!("{rule}: {x}")))?;
    if r.id != RULE_ID {
        return e(format!("{rule}: id {} is not {RULE_ID} (this command has the numbers of {RULE_ID} only)", r.id));
    }
    let tickers: Vec<String> = std::fs::read_to_string(repo.join(&r.universe)).map_err(|x| DcfError(format!("{}: {x}", r.universe)))?.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect();
    let index = index_from_cache(&cache).ok_or_else(|| DcfError("no SPY series in the cache".into()))?;
    let cut = data_cut(&index, &date).ok_or_else(|| DcfError(format!("no trading day before {date} in the SPY series")))?;
    let cut_day = mapcheck::dates::parse(&cut).ok_or_else(|| DcfError(format!("bad cut {cut}")))?;
    let (table, fade) = load_table(&repo.join(&r.params.table))?;
    let (inputs, _) = map_inputs_pit(&cache, &tickers, &cut, cut_day, None)?;
    let mut rows_log: Vec<String> = Vec::new();
    let mut logrow = |t: &str, rank: String, check: &str, detail: &str, action: &str| rows_log.push(format!("{date},{cut},{t},{rank},{check},{},{action}", csv_field(detail)));
    let mut points: HashMap<String, Vec<crate::market::prices::PricePoint>> = HashMap::new();
    let mut closes: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    for t in &tickers {
        let pts = match crate::market::prices::read_cache(&crate::market::prices::cache_path(&cache, t)) {
            Ok(p) => p,
            Err(x) => {
                // a data fault, not a silent "no close": the name is not eligible and the log says why
                logrow(t, String::new(), "price file", &x, "not eligible");
                Vec::new()
            }
        };
        closes.insert(t.clone(), close_and_volume(&pts, &cut));
        points.insert(t.clone(), pts);
    }
    let prices: HashMap<String, f64> = closes.iter().filter_map(|(t, (c, _))| c.map(|c| (t.clone(), c))).collect();
    let cfg = ScreenConfig { table: &table, fade: &fade, rules: Rules::default(), sims: r.params.paths, seed: r.params.seed, implied_rate: false };
    let (rows, _) = screen_rows(&inputs, &cache, &cut, &prices, &cfg, None)?;
    let cands: Vec<Candidate> = rows
        .iter()
        .map(|row| {
            let (close, dollar_volume) = closes.get(&row.ticker).copied().unwrap_or((None, None));
            let v = row.outcome.as_ref().ok().filter(|_| row.template == "standard");
            Candidate { ticker: row.ticker.clone(), p50: v.map(|v| v.p50), base_revenue: v.map_or(f64::INFINITY, |v| v.base_revenue), close, dollar_volume }
        })
        .collect();
    // rule 7: the manual list is only for a fault that the check cannot see; it is logged
    for t in &exclude {
        logrow(t, String::new(), "manual", "a data fault that the automatic check cannot see (--exclude)", "skipped");
    }
    // the benchmark of rule 6: all names that pass rule 1 (a) to (e), before --exclude and the data check of rule 7
    if let Some(o) = &eligible_out {
        std::fs::write(o, eligible_csv(&date, &eligible_list(&cands))).map_err(|x| DcfError(format!("{o}: {x}")))?;
    }
    let cands: Vec<Candidate> = cands.into_iter().filter(|c| !exclude.contains(&c.ticker)).collect();
    let notes = std::cell::RefCell::new(Vec::<(String, String)>::new());
    let check = |t: &str| -> Vec<String> {
        let Some(facts) = read_facts(&cache, t) else {
            return vec!["no SEC facts file for the check".to_string()];
        };
        let (flags, n) = check_facts(&facts, points.get(t).map(Vec::as_slice).unwrap_or(&[]), &cut);
        notes.borrow_mut().extend(n.into_iter().map(|x| (t.to_string(), x)));
        flags
    };
    let price_checked = |t: &str| !notes.borrow().iter().any(|(x, n)| x == t && n.starts_with("price basis not checked"));
    let sel = select_checked(&cands, &check, &price_checked);
    for (t, rank, reasons) in &sel.skipped {
        logrow(t, rank.to_string(), "data check", &reasons.join("; "), "skipped");
    }
    for (t, n) in notes.borrow().iter() {
        if sel.picks.iter().any(|p| &p.ticker == t) {
            logrow(t, String::new(), "data check", n, "kept (part not checked)");
        }
    }
    if let Some(why) = &sel.refuse {
        logrow("", String::new(), "refuse", why, "no trade");
    }
    let eligible = cands.iter().filter(|c| is_eligible(c)).count();
    eprintln!("# {RULE_ID}: rebalance {date}, data cut {cut}; {} tickers, {} with a standard-template value, {eligible} eligible; {} picks; skipped by the data check: {}; manual: {}; log: {}", tickers.len(), cands.iter().filter(|c| c.p50.is_some()).count(), sel.picks.len(), if sel.skipped.is_empty() { "none".to_string() } else { sel.skipped.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(",") }, if exclude.is_empty() { "none".to_string() } else { exclude.join(",") }, log.display());
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir).map_err(|x| DcfError(format!("{}: {x}", dir.display())))?;
    }
    let mut text_log = if log.exists() { std::fs::read_to_string(&log).map_err(|x| DcfError(format!("{}: {x}", log.display())))? } else { format!("{LOG_HEADER}\n") };
    for row in &rows_log {
        text_log.push_str(row);
        text_log.push('\n');
    }
    std::fs::write(&log, text_log).map_err(|x| DcfError(format!("{}: {x}", log.display())))?;
    if let Some(why) = sel.refuse {
        eprintln!("REFUSE: {why}");
        return Ok(false);
    }
    let body = csv(&date, &sel.picks);
    if let Some(o) = out {
        std::fs::write(&o, &body).map_err(|x| DcfError(format!("{o}: {x}")))?;
    }
    print!("{body}");
    Ok(true)
}
