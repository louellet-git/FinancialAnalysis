//! The scorecard of a paper sleeve (`docs/QUALITY-STANDARDS.md` section 8, "Paper sleeve evaluation"): the value of the sleeve each day, its return since the
//! sleeve start, the SPY total return over the same days with the same start capital, the difference, the largest fall from a peak, and the costs.
//! It reads fills and prices that the caller gives. It reads nothing and sends nothing. It is a measurement, not a limit: it never makes a BREACH.
//!
//! Method (stated, simple):
//! - The sleeve starts on the date of its first order. Its start capital is the capital share of the sleeve times the account equity on that date.
//! - The value of a day is the start capital, plus the cash flow of the fills up to that day, plus each open position at the close of that day: the
//!   stock at the raw close of the day, an option at its daily close (the indicative feed); a day with no option close keeps the last known price
//!   (the last fill price, or the close before).
//! - The benchmark is the SPY close of the Alpaca daily bars adjusted for splits and dividends, from the start day, with the same start capital.
//!   A sleeve fills during its first day, the benchmark starts at the close of that day: the first day is not a clean comparison.
//! - A fill is dated by the date in its client id (a day order fills on its day).

use std::collections::BTreeMap;

/// The reads of `docs/QUALITY-STANDARDS.md` section 8, "Paper sleeve evaluation", point 3: the size of the record, not a date.
pub const SAFETY_DAYS: usize = 60;
pub const SAFETY_TRADES: usize = 15;
pub const DECISION_DAYS: usize = 120;
pub const DECISION_TRADES: usize = 30;

/// One fill of the sleeve.
#[derive(Debug, Clone, PartialEq)]
pub struct SleeveFill {
    pub date: String,
    pub symbol: String,
    /// Positive for a buy, negative for a sell.
    pub qty: i64,
    pub price: f64,
    /// Shares for each unit: 1 for a stock, 100 for an option contract.
    pub mult: i64,
}

/// The prices that the scorecard needs. The dates are New York dates.
#[derive(Debug, Clone, Default)]
pub struct Prices {
    /// SPY raw close, for a stock position.
    pub spy_raw: Vec<(String, f64)>,
    /// SPY close adjusted for dividends: the total return benchmark.
    pub spy_total: Vec<(String, f64)>,
    /// `(contract, date, close)` of the daily option bars.
    pub option_close: Vec<(String, String, f64)>,
    /// S3: `(ticker, date, raw close)` of the daily stock bars of the names of dcf-stocks and of its benchmark lists.
    pub stock_close: Vec<(String, String, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub lines: Vec<String>,
    pub days: usize,
    pub closed_trades: usize,
    pub sleeve_return_pct: Option<f64>,
    pub benchmark_return_pct: Option<f64>,
}

/// The scorecard of one sleeve up to `upto`. `capital` is the start capital in USD, `costs` the spread paid in USD from the journal (`None` without it).
pub fn scorecard(name: &str, capital: f64, fills: &[SleeveFill], prices: &Prices, upto: &str, costs: Option<f64>) -> Card {
    let mut f: Vec<&SleeveFill> = fills.iter().filter(|x| x.date.as_str() <= upto && x.qty != 0).collect();
    f.sort_by(|a, b| a.date.cmp(&b.date));
    let mut lines = vec![];
    let Some(start) = f.first().map(|x| x.date.clone()) else {
        lines.push(format!("  scorecard {name}: no fill up to {upto}, so no sleeve start yet"));
        return Card { lines, days: 0, closed_trades: 0, sleeve_return_pct: None, benchmark_return_pct: None };
    };
    let closed = f.iter().filter(|x| x.qty < 0).count();
    let raw: BTreeMap<&str, f64> = prices.spy_raw.iter().map(|(d, p)| (d.as_str(), *p)).collect();
    let total: BTreeMap<&str, f64> = prices.spy_total.iter().map(|(d, p)| (d.as_str(), *p)).collect();
    let days: Vec<&str> = total.keys().copied().filter(|d| *d >= start.as_str() && *d <= upto).collect();
    let (Some(first), Some(&bench0)) = (days.first(), days.first().and_then(|d| total.get(d))) else {
        lines.push(format!("  scorecard {name}: the SPY daily prices from {start} are not available, so the value of each day is not computed (fills: {}, closed trades: {closed})", f.len()));
        return Card { lines, days: 0, closed_trades: closed, sleeve_return_pct: None, benchmark_return_pct: None };
    };
    let _ = first;
    let mut last_price: BTreeMap<String, f64> = BTreeMap::new();
    let mut rows: Vec<(String, f64, f64)> = vec![];
    let mut gaps = 0usize;
    for d in &days {
        let mut cash = 0.0;
        let mut pos: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
        for x in f.iter().filter(|x| x.date.as_str() <= *d) {
            cash -= x.qty as f64 * x.price * x.mult as f64;
            let e = pos.entry(x.symbol.as_str()).or_insert((0, x.mult));
            e.0 += x.qty;
            if x.date.as_str() == *d {
                last_price.insert(x.symbol.clone(), x.price);
            }
        }
        let mut held = 0.0;
        for (sym, (q, mult)) in &pos {
            if *q == 0 {
                continue;
            }
            let px = if *mult == 1 {
                raw.get(d).copied()
            } else {
                prices.option_close.iter().find(|(s, dd, _)| s == sym && dd == d).map(|(_, _, p)| *p)
            };
            let px = match px {
                Some(p) => {
                    last_price.insert(sym.to_string(), p);
                    p
                }
                None => {
                    gaps += 1;
                    last_price.get(*sym).copied().unwrap_or(0.0)
                }
            };
            held += *q as f64 * px * *mult as f64;
        }
        let bench = capital * total[d] / bench0;
        rows.push((d.to_string(), capital + cash + held, bench));
    }
    let (mut peak, mut max_dd, mut bpeak, mut bench_dd) = (capital, 0.0f64, capital, 0.0f64);
    for (_, v, bm) in &rows {
        peak = peak.max(*v);
        max_dd = max_dd.max((peak - v) / peak);
        bpeak = bpeak.max(*bm);
        bench_dd = bench_dd.max((bpeak - bm) / bpeak);
    }
    let (_, v_end, b_end) = rows.last().cloned().unwrap_or((String::new(), capital, capital));
    let (r, b) = ((v_end / capital - 1.0) * 100.0, (b_end / capital - 1.0) * 100.0);
    lines.push(format!("  scorecard {name}: start {start}, start capital {capital:.2} USD, {} market days, {} fills, {closed} closed trades (a read needs 120 days and 30 closed trades: below that no conclusion is permitted)", rows.len(), f.len()));
    for (d, v, bm) in &rows {
        lines.push(format!("    {d}: sleeve value {v:.2} USD, SPY total return value {bm:.2} USD"));
    }
    lines.push(format!("    return since the start {r:+.2}%, SPY total return {b:+.2}%, difference {:+.2} points; the largest fall from a peak {:.2}%", r - b, max_dd * 100.0));
    lines.push(drawdown_line(max_dd, bench_dd));
    lines.push(match costs {
        Some(c) => format!("    costs: spread paid against the decision mid {c:.2} USD (from the journal of the day); no commission and no regulatory fee on the paper account"),
        None => "    costs: spread paid is not known (no journal on this machine); no commission and no regulatory fee on the paper account".to_string(),
    });
    lines.push(format!("    trading days since the start {}, closed trades {closed}", rows.len()));
    lines.push(if rows.len() >= SAFETY_DAYS || closed >= SAFETY_TRADES { "    safety read due".to_string() } else { format!("    safety read not due (at {SAFETY_DAYS} trading days or {SAFETY_TRADES} closed trades)") });
    lines.push(if rows.len() >= DECISION_DAYS && closed >= DECISION_TRADES { "    decision read due".to_string() } else { format!("    decision read not due (at {DECISION_DAYS} trading days and {DECISION_TRADES} closed trades)") });
    if gaps > 0 {
        lines.push(format!("    note: {gaps} day(s) with no close for an open position: the last known price is used"));
    }
    Card { lines, days: rows.len(), closed_trades: closed, sleeve_return_pct: Some(r), benchmark_return_pct: Some(b) }
}

/// One fill of the sleeve dcf-stocks: `(date, ticker, signed units, price)` (`paper::UNITS_PER_SHARE` units a share).
pub type UnitFill = (String, String, i64, f64);

/// The scorecard of the sleeve dcf-stocks (S3; Quality and Risk, 2026-12-01):
/// - each rebalance (a targets file) has its order day and the next 3 market days; for each of them the names not filled and the cash share;
/// - the first build is reported and NOT scored: the forward test and the benchmark start at the close of the day the build is complete (each
///   target name held), or after the 3 extra days with the line "build incomplete" and the names still open;
/// - each later rebalance IS scored: the benchmark rebalances at the close of the rebalance date; the sleeve fills over its order days;
/// - the benchmark (rule 6): the equal weight of the names of the benchmark list of the rebalance at the close of its date, the same value as the
///   sleeve at the start, marked each day at the daily closes (a name with no close that day keeps its last close); without a valid list for each
///   rebalance: "benchmark list not available" and SPY only;
/// - each day: the cash part of the sleeve and TWO excess rows: the excess over the benchmark (the result), and the excess over the benchmark scaled
///   to the sleeve's invested share (the stock choice without the cash drag; it explains the first). SPY total return is information.
pub fn dcf_scorecard(capital: f64, fills: &[UnitFill], targets: &[(String, Vec<String>)], benchmarks: &[(String, Vec<String>)], prices: &Prices, upto: &str) -> Vec<String> {
    use crate::trading::calendar::{iso, parse_iso, session_offset};
    const U: f64 = 10_000.0;
    let mut lines = vec![];
    let mut rebs: Vec<&(String, Vec<String>)> = targets.iter().filter(|(d, _)| d.as_str() <= upto).collect();
    rebs.sort_by(|a, b| a.0.cmp(&b.0));
    let Some(first) = rebs.first() else {
        lines.push("  scorecard dcf-stocks: no targets file up to this date, so no build yet".into());
        return lines;
    };
    let closes: BTreeMap<(&str, &str), f64> = prices.stock_close.iter().map(|(s, d, c)| ((s.as_str(), d.as_str()), *c)).collect();
    let spy: BTreeMap<&str, f64> = prices.spy_total.iter().map(|(d, p)| (d.as_str(), *p)).collect();
    let days: Vec<&str> = spy.keys().copied().filter(|d| *d >= first.0.as_str() && *d <= upto).collect();
    if days.is_empty() {
        lines.push(format!("  scorecard dcf-stocks: the daily prices from {} are not available", first.0));
        return lines;
    }
    let mut last: BTreeMap<String, f64> = BTreeMap::new();
    let mut gaps = 0usize;
    // The sleeve each day: (units by name, cash, value).
    let mut state: BTreeMap<&str, (BTreeMap<String, i64>, f64, f64)> = BTreeMap::new();
    for d in &days {
        let mut held: BTreeMap<String, i64> = BTreeMap::new();
        let mut cash = capital;
        for (fd, sym, u, p) in fills.iter().filter(|f| f.0.as_str() <= *d) {
            *held.entry(sym.clone()).or_insert(0) += u;
            cash -= *u as f64 / U * p;
            if fd.as_str() == *d {
                last.insert(sym.clone(), *p);
            }
        }
        let mut value = cash;
        for (sym, u) in held.iter().filter(|(_, u)| **u != 0) {
            let px = match closes.get(&(sym.as_str(), *d)) {
                Some(c) => {
                    last.insert(sym.clone(), *c);
                    *c
                }
                None => {
                    gaps += 1;
                    last.get(sym).copied().unwrap_or(0.0)
                }
            };
            value += *u as f64 / U * px;
        }
        state.insert(d, (held, cash, value));
    }
    // The order days of each rebalance: the names not filled and the cash share after each day; the day the build is complete.
    let mut starts: Vec<(String, String, bool)> = vec![];
    for (k, (rdate, names)) in rebs.iter().enumerate() {
        let r = parse_iso(rdate).unwrap_or(0);
        let mut done = None;
        for j in 0..=super::targets::EXTRA_ORDER_DAYS {
            let od = iso(session_offset(r, j, true));
            let Some((held, cash, value)) = state.get(od.as_str()) else { continue };
            let open: Vec<&String> = names.iter().filter(|n| held.get(*n).copied().unwrap_or(0) <= 0).collect();
            lines.push(format!("  dcf-stocks {} {rdate}, day {j} ({od}): {} name(s) not filled{}, cash share {:.1}%", if k == 0 { "first build" } else { "rebalance" }, open.len(), if open.is_empty() { String::new() } else { format!(" ({})", open.iter().take(10).map(|s| s.as_str()).collect::<Vec<_>>().join(",")) }, cash / value * 100.0));
            if open.is_empty() && done.is_none() {
                done = Some(od.clone());
            }
            if j == super::targets::EXTRA_ORDER_DAYS && done.is_none() {
                // (S3 gate b) The forward test starts anyway after the 3 extra days; it never waits on a name (an ALERTed name included).
                lines.push(format!("  dcf-stocks {rdate}: build incomplete: {} names not bought ({}); cash share {:.1}%; the forward test starts anyway", open.len(), open.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(","), cash / value * 100.0));
                done = Some(od.clone());
            }
        }
        if let Some(dn) = done {
            starts.push((rdate.clone(), dn, k == 0));
        }
    }
    let Some((_, start, _)) = starts.first().cloned() else {
        lines.push("  scorecard dcf-stocks: the first build is not over yet: the build days are reported and not scored".into());
        return lines;
    };
    lines.push(format!("  scorecard dcf-stocks: the first build days are reported, not scored; the forward test starts at the close of {start}"));
    lines.push(format!("    the targets come from the engine of commit {TARGETS_SOURCE_COMMIT} and the benchmark list from commit {}; the benchmark list is before the exclusions: its count equals the sleeve's eligible count only on a date with no exclusion; the benchmark keeps all its names; both excess rows are linked daily (geometric) from the scored start", super::targets::BENCHMARK_SOURCE_COMMIT));
    let bench_of = |d: &str| benchmarks.iter().find(|(b, _)| b == d).map(|(_, n)| n);
    let spy0 = spy.get(start.as_str()).copied();
    let mut bshares: BTreeMap<String, f64> = BTreeMap::new();
    let mut blast: BTreeMap<String, f64> = BTreeMap::new();
    let mark = |sh: &BTreeMap<String, f64>, d: &str, blast: &mut BTreeMap<String, f64>| -> f64 {
        sh.iter()
            .map(|(n, q)| {
                let c = closes.get(&(n.as_str(), d)).copied();
                if let Some(c) = c {
                    blast.insert(n.clone(), c);
                }
                q * c.or_else(|| blast.get(n).copied()).unwrap_or(0.0)
            })
            .sum()
    };
    let v0 = state.get(start.as_str()).map_or(capital, |x| x.2);
    // The benchmark has the value of the sleeve at the scored start. `bench_ok`: every rebalance so far has its list (S3 gate c: else no excess row
    // from that rebalance on until the list is committed; SPY stays an information row).
    let (mut b, mut bench_ok, mut bcash) = (v0, true, 0.0f64);
    let (mut prev_v, mut prev_b) = (v0, v0);
    // The cash share at the previous close: the share that earned the return of the day (gate cycle 2).
    let mut prev_c = state.get(start.as_str()).map_or(1.0, |x| if x.2 > 0.0 { x.1 / x.2 } else { 0.0 });
    let (mut cum_ex, mut cum_scaled) = (0.0f64, 0.0f64);
    let (mut peak, mut dd, mut bpeak, mut bdd) = (v0, 0.0f64, v0, 0.0f64);
    for d in days.iter().filter(|d| **d >= start.as_str()) {
        let (_, cash, v) = state.get(d).cloned().unwrap_or_default();
        let c = if v > 0.0 { cash / v } else { 0.0 };
        if bench_ok && !bshares.is_empty() {
            b = mark(&bshares, d, &mut blast) + bcash;
        }
        // The benchmark rebalances at the close of a rebalance date (the first: at the close of the scored start).
        let reb = if *d == start.as_str() { Some(rebs[0].0.as_str()) } else { rebs.iter().find(|(r, _)| r.as_str() == *d).map(|(r, _)| r.as_str()) };
        if let Some(r) = reb {
            match bench_of(r) {
                Some(names) if bench_ok => {
                    // A name with no close at the rebalance: its last close (a gap, as for the sleeve); with no close at all, its part stays cash.
                    let each = b / names.len() as f64;
                    let (mut gaps_here, mut no_price) = (0usize, 0usize);
                    bshares.clear();
                    bcash = 0.0;
                    for n in names {
                        match closes.get(&(n.as_str(), *d)).copied().or_else(|| {
                            gaps_here += 1;
                            blast.get(n).copied()
                        }) {
                            Some(c) => {
                                bshares.insert(n.clone(), each / c);
                            }
                            None => {
                                no_price += 1;
                                bcash += each;
                            }
                        }
                    }
                    if gaps_here > 0 {
                        lines.push(format!("    benchmark rebalance {r}: {gaps_here} name(s) with no close on {d}: the last close is used (a gap); {no_price} with no close at all: their part stays cash"));
                    }
                }
                Some(_) => {}
                None => {
                    if bench_ok {
                        lines.push(format!("    benchmark list missing for rebalance {r}: no excess row from this rebalance on until the list is committed"));
                    }
                    bench_ok = false;
                }
            }
        }
        peak = peak.max(v);
        dd = dd.max((peak - v) / peak);
        let spy_r = spy0.and_then(|s0| spy.get(d).map(|x| x / s0 - 1.0));
        let spy_text = spy_r.map_or("not known".into(), |x| format!("{:+.2}%", x * 100.0));
        if *d != start.as_str() && bench_ok {
            // The daily returns, linked geometrically from the scored start: the excess, and the excess scaled to the invested share at the
            // PREVIOUS close, the share that earned the return of the day (the sleeve return less (1 - the cash share of the previous close) x
            // the benchmark return).
            let (rs, rb) = (v / prev_v - 1.0, b / prev_b - 1.0);
            cum_ex = (1.0 + cum_ex) * (1.0 + rs - rb) - 1.0;
            cum_scaled = (1.0 + cum_scaled) * (1.0 + rs - (1.0 - prev_c) * rb) - 1.0;
        }
        if bench_ok {
            bpeak = bpeak.max(b);
            bdd = bdd.max((bpeak - b) / bpeak);
            lines.push(format!("    {d}: sleeve {v:.2} USD ({:+.2}%), benchmark {b:.2} USD ({:+.2}%), cash part {:.1}%; excess (linked daily, geometric) {:+.2}%; excess scaled to the invested share (linked daily, geometric) {:+.2}%; SPY total return {spy_text} (information)", (v / v0 - 1.0) * 100.0, (b / v0 - 1.0) * 100.0, c * 100.0, cum_ex * 100.0, cum_scaled * 100.0));
        } else {
            lines.push(format!("    {d}: sleeve {v:.2} USD ({:+.2}%), cash part {:.1}%; no excess row (benchmark list missing); SPY total return {spy_text} (information)", (v / v0 - 1.0) * 100.0, c * 100.0));
        }
        (prev_v, prev_b, prev_c) = (v, b, c);
    }
    lines.push(format!("    the largest fall of the sleeve {:.2}%", dd * 100.0));
    if bench_ok {
        lines.push(drawdown_line(dd, bdd));
    }
    if gaps > 0 {
        lines.push(format!("    note: {gaps} name-day(s) with no close: the last close is used"));
    }
    lines
}

/// The engine commit of the targets of the sleeve dcf-stocks (main refuses the v1 rule file since PR 402): the targets come only from it.
pub const TARGETS_SOURCE_COMMIT: &str = super::targets::TARGETS_SOURCE_COMMIT;

/// The 1.5x test of the evaluation rule (section 8, "Paper sleeve evaluation", point 2): the largest fall of the sleeve is not more than 1.5 times
/// that of the benchmark in the same days.
pub fn drawdown_line(sleeve_dd: f64, bench_dd: f64) -> String {
    let pass = sleeve_dd <= 1.5 * bench_dd + 1e-12;
    format!("    the largest fall of the benchmark {:.2}%; the 1.5x test (the sleeve's largest fall at most 1.5 times the benchmark's): {}", bench_dd * 100.0, if pass { "met" } else { "not met" })
}

#[cfg(test)]
#[path = "scorecard_tests.rs"]
mod tests;
