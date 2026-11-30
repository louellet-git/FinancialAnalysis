//! `fa dcf sleeve --rule FILE --date D`: the target list of the paper sleeve `dcf-sleeve-paper-v1` for one rebalance
//! date (the rule: `trading/hypotheses/dcf-sleeve-paper-v1.toml`). The order task of Quant Research reads the CSV.
//!
//! The numbers of the rule are constants here; the command refuses a rule file with another id (a change of the rule is a
//! new id and new code). The data cut is the trading day before the date (the last SPY close before it).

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

/// Rules 1 to 3: the eligible names, ranked by P50 / close (highest first, a tie by ticker), the first `NAMES`.
pub fn select(c: &[Candidate]) -> Vec<Pick> {
    let mut ok: Vec<(&Candidate, f64, f64)> = c
        .iter()
        .filter_map(|x| {
            let (p50, close) = (x.p50?, x.close?);
            let liquid = x.dollar_volume.is_some_and(|v| v >= MIN_DOLLAR_VOLUME);
            (p50 > 0.0 && x.base_revenue < MAX_REVENUE && close >= MIN_CLOSE && liquid).then_some((x, p50, close))
        })
        .collect();
    ok.sort_by(|a, b| (b.1 / b.2).total_cmp(&(a.1 / a.2)).then_with(|| a.0.ticker.cmp(&b.0.ticker)));
    let n = ok.len().min(NAMES);
    ok.into_iter().take(n).enumerate().map(|(i, (x, p50, close))| Pick { ticker: x.ticker.clone(), rank: i + 1, p50, close, ratio: p50 / close, base_revenue: x.base_revenue, weight: 1.0 / NAMES as f64 }).collect()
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

const USAGE: &str = "usage: fa dcf sleeve --rule trading/hypotheses/dcf-sleeve-paper-v1.toml --date YYYY-MM-DD [--cache DIR] [--out FILE] [--exclude T1,T2]";

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}\n{USAGE}");
            2
        }
    }
}

fn run(repo: &Path, args: &[String]) -> R<()> {
    let (mut rule, mut date, mut cache, mut out, mut exclude) = (None, None, repo.join("data").join("raw"), None, Vec::<String>::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| DcfError(format!("{a} needs a value")));
        match a.as_str() {
            "--rule" => rule = Some(val()?),
            "--date" => date = Some(val()?),
            "--cache" => cache = val()?.into(),
            "--out" => out = Some(val()?),
            "--exclude" => exclude = val()?.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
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
    let mut closes: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    for t in &tickers {
        let pts = crate::market::prices::read_cache(&crate::market::prices::cache_path(&cache, t)).unwrap_or_default();
        closes.insert(t.clone(), close_and_volume(&pts, &cut));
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
    // rule 7: the names with a confirmed data fault
    let cands: Vec<Candidate> = cands.into_iter().filter(|c| !exclude.contains(&c.ticker)).collect();
    let picks = select(&cands);
    let body = csv(&date, &picks);
    let eligible = cands.iter().filter(|c| c.p50.is_some_and(|p| p > 0.0) && c.base_revenue < MAX_REVENUE && c.close.is_some_and(|x| x >= MIN_CLOSE) && c.dollar_volume.is_some_and(|v| v >= MIN_DOLLAR_VOLUME)).count();
    eprintln!("# {RULE_ID}: rebalance {date}, data cut {cut}; {} tickers, {} with a standard-template value, {eligible} eligible; {} picks; excluded (data fault, rule 7): {}", tickers.len(), cands.iter().filter(|c| c.p50.is_some()).count(), picks.len(), if exclude.is_empty() { "none".to_string() } else { exclude.join(",") });
    if let Some(o) = out {
        std::fs::write(&o, &body).map_err(|x| DcfError(format!("{o}: {x}")))?;
    }
    print!("{body}");
    Ok(())
}
