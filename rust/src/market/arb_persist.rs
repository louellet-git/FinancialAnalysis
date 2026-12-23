//! `fa arb run --from D --to D`: the register checks on each stored date of a symbol, and the breaks that stay.
//!
//! One file for each date (the last file of the date). A break is the same break on two dates when it has the same check
//! and the same contracts. "In a row" means on consecutive stored dates; weekdays with no file are counted and printed.
//! The report holds counts and contract symbols only: no quote, no size, no Cboe value.

use super::arb_run;
use super::option_arb::{Report, CHECK_IDS};
use super::options::{self, OptionChainSnapshot};
use super::vix_replication;
use crate::trading::calendar::{parse_iso, weekday};
use std::collections::BTreeMap;
use std::path::Path;

/// Check index and the contract symbols (sorted).
pub type Key = (usize, Vec<String>);

/// The keys of the breaks of one report.
pub fn keys(rep: &Report) -> Vec<Key> {
    let mut v: Vec<Key> = rep
        .breaks
        .iter()
        .map(|b| {
            let mut s = b.symbols.clone();
            s.sort();
            (b.check, s)
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    /// The longest run of consecutive dates.
    pub len: usize,
    /// The first and last index of that run (the first one, if two runs have the same length).
    pub first: usize,
    pub last: usize,
}

/// For each break its longest run over the dates (`days[i]` = the keys of date i).
pub fn longest_runs(days: &[Vec<Key>]) -> BTreeMap<Key, Run> {
    let mut open: BTreeMap<&Key, usize> = BTreeMap::new(); // key -> first index of the run that is open
    let mut best: BTreeMap<Key, Run> = BTreeMap::new();
    for (i, day) in days.iter().enumerate() {
        let mut now = BTreeMap::new();
        for k in day {
            let first = open.get(k).copied().unwrap_or(i);
            now.insert(k, first);
            let run = Run { len: i - first + 1, first, last: i };
            let b = best.entry(k.clone()).or_insert(run);
            if run.len > b.len {
                *b = run;
            }
        }
        open = now;
    }
    best
}

/// Weekdays between the first and the last date that have no file (holidays are in this count).
pub fn weekdays_without_file(dates: &[String]) -> usize {
    let days: Vec<i64> = dates.iter().filter_map(|d| parse_iso(d).map(|x| x as i64)).collect();
    match (days.first(), days.last()) {
        (Some(&a), Some(&b)) => (a..=b).filter(|d| weekday(*d as _) < 5 && !days.contains(d)).count(),
        _ => 0,
    }
}

const SHORT: [&str; 7] = ["monot", "slope", "bfly", "calen", "parity", "intr", "bound"];
const LISTED: usize = 20;

/// The report over the dates of `from..=to`. `load` gives the snapshot of a date.
pub fn report(
    ticker: &str,
    dates: &[String],
    load: &mut dyn FnMut(&str) -> Result<OptionChainSnapshot, String>,
    rate: &mut dyn FnMut(&str, f64) -> Result<f64, String>,
    rate_text: &str,
) -> Result<String, String> {
    if dates.len() < 2 {
        return Err(format!("persistence needs 2 stored dates or more; {ticker} has {} in the range", dates.len()));
    }
    let mut days: Vec<Vec<Key>> = Vec::new();
    let mut s = format!(
        "arb persistence {ticker} {} to {}: {} stored dates, {} weekdays in the range with no file, rate {rate_text}\n",
        dates[0],
        dates[dates.len() - 1],
        dates.len(),
        weekdays_without_file(dates)
    );
    s.push_str("breaks on each date; 'again' = breaks that were also on the stored date before; 'dropped' = dropped quotes\n");
    s.push_str(&format!("{:<10} {:<5} {:>7} {:>8}", "date", "time", "quotes", "dropped"));
    for n in SHORT {
        s.push_str(&format!(" {n:>7}"));
    }
    s.push_str(&format!(" {:>7}\n", "again"));
    let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
    let mut vix = String::new();
    for d in dates {
        let snap = load(d)?;
        let (rep, _) = arb_run::run_chain(&snap, ticker, rate)?;
        let k = keys(&rep);
        let again = days.last().map(|prev| k.iter().filter(|x| prev.binary_search(x).is_ok()).count());
        for (reason, n) in arb_run::dropped_list(&rep.dropped) {
            *reasons.entry(reason).or_default() += n;
        }
        let time = snap.snapshot_time.as_deref().and_then(|t| t.get(11..16)).unwrap_or("-");
        s.push_str(&format!("{d:<10} {time:<5} {:>7} {:>8}", rep.quotes_total, rep.dropped.total()));
        for i in 0..CHECK_IDS.len() {
            s.push_str(&format!(" {:>7}", k.iter().filter(|x| x.0 == i).count()));
        }
        s.push_str(&format!(" {:>7}\n", again.map_or("-".to_string(), |n| n.to_string())));
        if ticker == "SPX" {
            let text = match vix_replication::replicate(&snap, rate) {
                Ok(r) => format!("{:.2}", r.value),
                Err(why) => format!("not tested: {why}"),
            };
            vix.push_str(&format!("  {d} {text}\n"));
        }
        days.push(k);
    }
    let why: Vec<String> = reasons.iter().filter(|x| *x.1 > 0).map(|(r, n)| format!("{r}: {n}")).collect();
    s.push_str(&format!("dropped quotes, all dates: {}\n", if why.is_empty() { "none".to_string() } else { why.join(", ") }));

    let runs = longest_runs(&days);
    s.push_str(&format!("\n{:<18} {:>9} {:>14} {:>8}\n", "id", "distinct", "2+ in a row", "longest"));
    for (i, id) in CHECK_IDS.iter().enumerate() {
        let of: Vec<&Run> = runs.iter().filter(|(k, _)| k.0 == i).map(|x| x.1).collect();
        s.push_str(&format!("{id:<18} {:>9} {:>14} {:>8}\n", of.len(), of.iter().filter(|r| r.len >= 2).count(), of.iter().map(|r| r.len).max().unwrap_or(0)));
    }
    let mut stay: Vec<(&Key, &Run)> = runs.iter().filter(|x| x.1.len >= 2).collect();
    stay.sort_by(|a, b| b.1.len.cmp(&a.1.len).then_with(|| a.0.cmp(b.0)));
    s.push_str(&format!("\nbreaks on 2 or more dates in a row: {} (the {} longest follow)\n", stay.len(), stay.len().min(LISTED)));
    for (k, r) in stay.iter().take(LISTED) {
        s.push_str(&format!("  {:>3} dates {} to {}  {}  {}\n", r.len, dates[r.first], dates[r.last], CHECK_IDS[k.0], k.1.join(" ")));
    }
    if !vix.is_empty() {
        s.push_str(&format!("\n{} (our value from the SPX chain, VIX points; a model computation, not the published index)\n{vix}", vix_replication::ID));
    }
    s.push_str("\nA break on an indicative feed (Alpaca, not OPRA) measures the feed. It is not an arbitrage and not a tradable price.\n");
    s.push_str("A break that stays can be a quote that the feed keeps. The quotes of one file are not at one time.\n");
    Ok(s)
}

/// The command: stored dates from the cache; the report goes to the screen and to `out` (default data/processed/arb/<last date>/).
pub fn run(repo: &Path, ticker: &str, from: &str, to: &str, flat: Option<f64>, out: Option<&str>) -> Result<i32, String> {
    for d in [from, to] {
        parse_iso(d).ok_or_else(|| format!("bad date {d}"))?;
    }
    let cache = super::price_cli::cache_dir(repo);
    let dates: Vec<String> = options::list_snapshots(&cache, ticker).into_iter().filter(|d| d.as_str() >= from && d.as_str() <= to).collect();
    let mut rate = arb_run::cached_rate_fn(&cache, flat);
    let rate_text = flat.map_or("Treasury par curve (cache)".to_string(), |r| format!("flat {r}"));
    let mut load = |d: &str| options::load_snapshot(&cache, ticker, Some(d));
    let text = report(ticker, &dates, &mut load, &mut rate, &rate_text)?;
    print!("{text}");
    let last = dates.last().map_or(to, String::as_str);
    let out = out.map_or_else(|| repo.join("data").join("processed").join("arb").join(last).join(format!("{ticker}-persistence-from-{}.txt", dates[0])), std::path::PathBuf::from);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("written {}", out.display());
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::options::OptionQuote;

    fn k(c: usize, s: &str) -> Key {
        (c, vec![s.to_string()])
    }

    /// Dates 0..4. A is on 0,1,2 and 4: longest 3 (0 to 2). B is on 1 and 3: longest 1. C is on 3 and 4: longest 2.
    #[test]
    fn runs_need_consecutive_dates() {
        let (a, b, c) = (k(0, "A"), k(1, "B"), k(2, "C"));
        let r = longest_runs(&[vec![a.clone()], vec![a.clone(), b.clone()], vec![a.clone()], vec![b.clone(), c.clone()], vec![a.clone(), c.clone()]]);
        assert_eq!(r[&a], Run { len: 3, first: 0, last: 2 });
        assert_eq!(r[&b].len, 1);
        assert_eq!(r[&c], Run { len: 2, first: 3, last: 4 });
    }

    #[test]
    fn missing_weekdays_are_counted() {
        // 2026-11-20 is a Friday; 11-23 to 11-27 have no file.
        let d: Vec<String> = ["2026-11-20", "2026-11-30"].map(String::from).to_vec();
        assert_eq!(weekdays_without_file(&d), 5);
    }

    /// One butterfly break (7.0 above 6.05) on two dates and not on the third; one crossed quote on each date.
    #[test]
    fn report_counts_a_break_that_stays() {
        let q = |k: f64, bid: f64, ask: f64| OptionQuote { contract_symbol: format!("XYZ260116C{:08}", (k * 1000.0) as i64), option_type: "call".into(), expiry: "2026-01-16".into(), strike: k, last_price: None, bid: Some(bid), ask: Some(ask), volume: None, open_interest: None, implied_volatility: None, in_the_money: None };
        let mut load = |d: &str| {
            let mid = if d == "2026-01-07" { 5.0 } else { 7.0 };
            let quotes = vec![q(90.0, 10.9, 11.0), q(100.0, mid, mid + 0.1), q(110.0, 1.0, 1.1), q(120.0, 2.0, 1.0)];
            Ok(OptionChainSnapshot { ticker: "XYZ".into(), snapshot_date: d.into(), spot_price: Some(100.0), quotes, source: None, feed: None, quote_kind: None, note: None, snapshot_time: None })
        };
        let dates: Vec<String> = ["2026-01-05", "2026-01-06", "2026-01-07"].map(String::from).to_vec();
        let text = report("XYZ", &dates, &mut load, &mut |_, _| Ok(0.0), "flat 0").unwrap();
        let line = |start: &str| text.lines().find(|l| l.starts_with(start)).unwrap().split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(line("2026-01-05"), "2026-01-05 - 4 1 0 0 1 0 0 0 0 -");
        assert_eq!(line("2026-01-06"), "2026-01-06 - 4 1 0 0 1 0 0 0 0 1");
        assert_eq!(line("2026-01-07"), "2026-01-07 - 4 1 0 0 0 0 0 0 0 0");
        assert_eq!(line("OPT-BUTTERFLY"), "OPT-BUTTERFLY 1 1 2");
        assert!(text.contains("ask below bid: 3") && text.contains("measures the feed"), "{text}");
        assert!(!text.contains("6.05") && !text.contains("10.9"), "no quote and no size in the report: {text}");
        assert!(report("XYZ", &dates[..1], &mut load, &mut |_, _| Ok(0.0), "flat 0").is_err());
    }
}
