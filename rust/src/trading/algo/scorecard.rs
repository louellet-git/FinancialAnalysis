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
mod tests {
    use super::*;

    fn p(d: &str, x: f64) -> (String, f64) {
        (d.to_string(), x)
    }

    fn prices() -> Prices {
        Prices {
            spy_raw: vec![p("2026-12-01", 700.0), p("2026-12-02", 707.0), p("2026-12-03", 693.0)],
            spy_total: vec![p("2026-12-01", 700.0), p("2026-12-02", 707.0), p("2026-12-03", 693.0)],
            option_close: vec![("SPY261221C00700000".into(), "2026-12-01".into(), 10.0), ("SPY261221C00700000".into(), "2026-12-02".into(), 12.0)],
            stock_close: vec![],
        }
    }

    fn fill(date: &str, sym: &str, qty: i64, price: f64, mult: i64) -> SleeveFill {
        SleeveFill { date: date.into(), symbol: sym.into(), qty, price, mult }
    }

    #[test]
    fn a_stock_sleeve_is_valued_each_day_and_compared_with_spy() {
        // Buy 1 share at 700 on day 1, hold. Capital 5000. Values: 5000 (700 - 700), 5007, 4993.
        let c = scorecard("spy-a", 5000.0, &[fill("2026-12-01", "SPY", 1, 700.0, 1)], &prices(), "2026-12-03", Some(0.05));
        assert_eq!((c.days, c.closed_trades), (3, 0));
        assert!(c.lines.iter().any(|l| l.contains("2026-12-02: sleeve value 5007.00 USD, SPY total return value 5050.00 USD")), "{:?}", c.lines);
        assert!(c.lines.iter().any(|l| l.contains("2026-12-03: sleeve value 4993.00")));
        // Return -0.14%, SPY -1.00% (693/700), difference +0.86 points; the largest fall from the peak 5007 to 4993 is 0.28%.
        let l = c.lines.iter().find(|l| l.contains("return since the start")).unwrap();
        assert!(l.contains("-0.14%") && l.contains("-1.00%") && l.contains("+0.86 points") && l.contains("0.28%"), "{l}");
        assert!(c.lines.iter().any(|l| l.contains("costs: spread paid against the decision mid 0.05 USD")));
        // The benchmark falls from 5,050 to 4,950 (1.98%); the sleeve 0.28%: the 1.5x test is met.
        assert!(c.lines.iter().any(|l| l.contains("the largest fall of the benchmark 1.98%") && l.contains("met")), "{:?}", c.lines);
        assert!(drawdown_line(0.031, 0.02).ends_with("not met") && drawdown_line(0.03, 0.02).ends_with("met"));
        assert!((c.sleeve_return_pct.unwrap() + 0.14).abs() < 1e-9 && (c.benchmark_return_pct.unwrap() + 1.0).abs() < 1e-9);
    }

    #[test]
    fn an_option_sleeve_uses_the_option_close_and_counts_closed_trades() {
        // Buy at 10.40 (1,040 USD) on day 1; the close of day 1 is 10.00 (value 4,960); day 2 the close is 12.00 (5,160); sold on day 3 at 11.00 (5,060).
        let fills = [fill("2026-12-01", "SPY261221C00700000", 1, 10.4, 100), fill("2026-12-03", "SPY261221C00700000", -1, 11.0, 100)];
        let c = scorecard("spy-opt-b", 5000.0, &fills, &prices(), "2026-12-03", None);
        assert_eq!((c.days, c.closed_trades), (3, 1));
        let text = c.lines.join("\n");
        assert!(text.contains("2026-12-01: sleeve value 4960.00") && text.contains("2026-12-02: sleeve value 5160.00") && text.contains("2026-12-03: sleeve value 5060.00"), "{text}");
        assert!(text.contains("return since the start +1.20%") && text.contains("spread paid is not known"), "{text}");
        // The largest fall: from the peak 5,160 on day 2 to 5,060 on day 3 is 1.94% (the first day, 5,000 to 4,960, is 0.80%).
        assert!(text.contains("the largest fall from a peak 1.94%"), "{text}");
    }

    #[test]
    fn a_day_with_no_option_close_keeps_the_last_known_price_and_says_so() {
        let fills = [fill("2026-12-01", "SPY261221C00700000", 1, 10.4, 100)];
        let c = scorecard("spy-opt-b", 5000.0, &fills, &prices(), "2026-12-03", None);
        assert!(c.lines.iter().any(|l| l.contains("2026-12-03: sleeve value 5160.00")), "{:?}", c.lines);
        assert!(c.lines.iter().any(|l| l.contains("1 day(s) with no close")));
    }

    #[test]
    fn the_safety_and_the_decision_reads_come_from_the_size_of_the_record() {
        let days: Vec<(String, f64)> = (0..130).map(|i| (crate::trading::calendar::iso(20_000 + i), 700.0)).collect();
        let prices = Prices { spy_raw: days.clone(), spy_total: days.clone(), option_close: vec![], stock_close: vec![] };
        let start = days[0].0.clone();
        let buys = |n: usize| -> Vec<SleeveFill> { (0..n).map(|_| fill(&start, "SPY", 1, 700.0, 1)).chain((0..n).map(|_| fill(&start, "SPY", -1, 700.0, 1))).collect() };
        let text = |upto: &str, f: &[SleeveFill]| scorecard("spy-a", 5000.0, f, &prices, upto, None).lines.join("\n");
        // 10 days and 1 closed trade: neither read.
        let t = text(&days[9].0, &buys(1));
        assert!(t.contains("trading days since the start 10, closed trades 1") && t.contains("safety read not due") && t.contains("decision read not due"), "{t}");
        // 15 closed trades: the safety read (not the decision read).
        let t = text(&days[9].0, &buys(15));
        assert!(t.contains("safety read due") && t.contains("decision read not due"), "{t}");
        // 60 trading days: the safety read.
        let t = text(&days[59].0, &buys(1));
        assert!(t.contains("safety read due") && !t.contains("decision read due"), "{t}");
        // 120 days and 30 trades: the decision read; 120 days and 29 trades: not.
        assert!(text(&days[119].0, &buys(30)).contains("decision read due"));
        assert!(text(&days[119].0, &buys(29)).contains("decision read not due"));
        assert!(text(&days[118].0, &buys(30)).contains("decision read not due"));
    }

    #[test]
    fn no_fill_and_no_prices_give_a_clear_line_and_no_number() {
        let c = scorecard("spy-a", 5000.0, &[], &prices(), "2026-12-03", None);
        assert!(c.lines[0].contains("no fill") && c.sleeve_return_pct.is_none());
        let c = scorecard("spy-a", 5000.0, &[fill("2026-12-01", "SPY", 1, 700.0, 1)], &Prices::default(), "2026-12-03", None);
        assert!(c.lines[0].contains("not available") && c.sleeve_return_pct.is_none());
        // A fill after the report date is not counted.
        let c = scorecard("spy-a", 5000.0, &[fill("2026-12-03", "SPY", 1, 693.0, 1)], &prices(), "2026-12-02", None);
        assert!(c.sleeve_return_pct.is_none() && c.lines[0].contains("no fill"));
    }

    #[test]
    fn the_dcf_scorecard_reports_the_build_days_unscored_and_scores_from_the_complete_build() {
        // Invented: capital 10,000; targets of 2027-03-22: AAA and BBB. Day 0 AAA fills (BBB open), day 1 BBB fills: the build is complete on day 1.
        let days = ["2027-03-22", "2027-03-23", "2027-03-24", "2027-03-25", "2027-03-29"];
        let mut stock_close = vec![];
        for (k, d) in days.iter().enumerate() {
            stock_close.push(("AAA".to_string(), d.to_string(), 100.0 + k as f64));
            stock_close.push(("BBB".to_string(), d.to_string(), 50.0));
            stock_close.push(("CCC".to_string(), d.to_string(), 20.0 - k as f64));
        }
        let spy: Vec<(String, f64)> = days.iter().map(|d| (d.to_string(), 700.0)).collect();
        let prices = Prices { spy_raw: spy.clone(), spy_total: spy, option_close: vec![], stock_close };
        let fills: Vec<UnitFill> = vec![("2027-03-22".into(), "AAA".into(), 50_000, 100.0), ("2027-03-23".into(), "BBB".into(), 100_000, 50.0)];
        let targets = vec![("2027-03-22".to_string(), vec!["AAA".to_string(), "BBB".to_string()])];
        // The benchmark list has CCC too (excluded from the choice, kept in the benchmark).
        let bench = vec![("2027-03-22".to_string(), vec!["AAA".to_string(), "BBB".to_string(), "CCC".to_string()])];
        let l = dcf_scorecard(10_000.0, &fills, &targets, &bench, &prices, "2027-03-25").join("\n");
        assert!(l.contains("first build 2027-03-22, day 0 (2027-03-22): 1 name(s) not filled (BBB), cash share 95.0%"), "{l}");
        assert!(l.contains("day 1 (2027-03-23): 0 name(s) not filled"), "{l}");
        assert!(l.contains("the forward test starts at the close of 2027-03-23"), "{l}");
        assert!(!l.contains("2027-03-22: sleeve"), "the build day before the complete build is not scored: {l}");
        assert!(l.contains("excess scaled to the invested share") && l.contains("SPY total return") && l.contains("b6109ad") && l.contains("515ad217f0a8446a9114e0c63319a539137ec773") && l.contains("before the exclusions"), "{l}");
        assert!(l.contains("the 1.5x test"), "{l}");
        // A build that is not complete after the 3 extra days.
        let l = dcf_scorecard(10_000.0, &fills[..1], &targets, &bench, &prices, "2027-03-29").join("\n");
        assert!(l.contains("build incomplete: 1 names not bought (BBB); cash share") && l.contains("the forward test starts anyway") && l.contains("the forward test starts at the close of 2027-03-25"), "{l}");
        // (S3 gate c) Without the list of the rebalance: "benchmark list missing for rebalance D" and no excess row (no switch to SPY; SPY stays information).
        let l = dcf_scorecard(10_000.0, &fills, &targets, &[], &prices, "2027-03-25").join("\n");
        assert!(l.contains("benchmark list missing for rebalance 2027-03-22") && !l.contains("excess (linked") && l.contains("no excess row (benchmark list missing)") && l.contains("SPY total return"), "{l}");
        // A later rebalance with no list: excess rows until it, none from it on.
        let targets2 = vec![targets[0].clone(), ("2027-03-25".to_string(), vec!["AAA".to_string(), "BBB".to_string()])];
        let l = dcf_scorecard(10_000.0, &fills, &targets2, &bench, &prices, "2027-03-29").join("\n");
        assert!(l.contains("2027-03-24: sleeve") && l.lines().find(|x| x.contains("2027-03-24: sleeve")).unwrap().contains("excess (linked daily, geometric)"), "{l}");
        assert!(l.contains("benchmark list missing for rebalance 2027-03-25") && l.lines().find(|x| x.contains("2027-03-29: sleeve")).unwrap().contains("no excess row"), "{l}");
        // The two excess rows on the day after the build: the sleeve 5,005 + 5,000 + cash 0... (values from the closes); the scaled row differs from
        // the plain one by the cash part times the benchmark return.
        let l = dcf_scorecard(10_000.0, &fills, &targets, &bench, &prices, "2027-03-24").join("\n");
        assert!(l.contains("2027-03-24: sleeve"), "{l}");
    }

    #[test]
    fn the_excess_rows_are_linked_daily_geometrically_from_the_scored_start() {
        // Invented: the sleeve holds 100 AAA (the whole capital 10,000) from day 0; the benchmark is AAA and BBB at equal weight.
        // AAA: 100, 110, 99; BBB: 50, 50, 55. Sleeve returns: +10%, -10%. Benchmark: day 1 +5% (5,500 + 5,000 = 10,500), day 2 (4,950 + 5,500 =
        // 10,450) -0.476%. Excess linked: (1 + 0.10 - 0.05) x (1 - 0.10 + 0.00476) - 1.
        let days = ["2027-03-22", "2027-03-23", "2027-03-24"];
        let (a, bb) = ([100.0, 110.0, 99.0], [50.0, 50.0, 55.0]);
        let mut stock_close = vec![];
        for (k, d) in days.iter().enumerate() {
            stock_close.push(("AAA".to_string(), d.to_string(), a[k]));
            stock_close.push(("BBB".to_string(), d.to_string(), bb[k]));
        }
        let spy: Vec<(String, f64)> = days.iter().map(|d| (d.to_string(), 700.0)).collect();
        let prices = Prices { spy_raw: spy.clone(), spy_total: spy, option_close: vec![], stock_close };
        let fills: Vec<UnitFill> = vec![("2027-03-22".into(), "AAA".into(), 1_000_000, 100.0)];
        let targets = vec![("2027-03-22".to_string(), vec!["AAA".to_string()])];
        let bench = vec![("2027-03-22".to_string(), vec!["AAA".to_string(), "BBB".to_string()])];
        let l = dcf_scorecard(10_000.0, &fills, &targets, &bench, &prices, "2027-03-24");
        let rb2 = 10_450.0 / 10_500.0 - 1.0;
        let want = ((1.0 + 0.10 - 0.05) * (1.0 + -0.10 - rb2) - 1.0) * 100.0;
        let last = l.iter().find(|x| x.contains("2027-03-24: sleeve")).unwrap();
        assert!(last.contains(&format!("excess (linked daily, geometric) {want:+.2}%")), "{want:+.2} in {last}");
        // A simple difference of the cumulative returns would be (-1% - 4.5%) = -5.50%: not the linked number.
        assert!(!last.contains("excess (linked daily, geometric) -5.50%"));
        // No cash: the scaled row equals the plain row.
        assert!(last.contains(&format!("excess scaled to the invested share (linked daily, geometric) {want:+.2}%")), "{last}");
    }

    #[test]
    fn the_scaled_row_uses_the_cash_share_of_the_previous_close_and_a_benchmark_gap_is_counted() {
        // Invented: capital 10,000; 50 AAA bought at 100 on day 0 (half the sleeve; cash share 50%). AAA 100, 110, 99; BBB 50, 50, 55.
        let days = ["2027-03-22", "2027-03-23", "2027-03-24"];
        let (a, bb) = ([100.0, 110.0, 99.0], [50.0, 50.0, 55.0]);
        let mut stock_close = vec![];
        for (k, d) in days.iter().enumerate() {
            stock_close.push(("AAA".to_string(), d.to_string(), a[k]));
            stock_close.push(("BBB".to_string(), d.to_string(), bb[k]));
        }
        let spy: Vec<(String, f64)> = days.iter().map(|d| (d.to_string(), 700.0)).collect();
        let prices = Prices { spy_raw: spy.clone(), spy_total: spy, option_close: vec![], stock_close: stock_close.clone() };
        let fills: Vec<UnitFill> = vec![("2027-03-22".into(), "AAA".into(), 500_000, 100.0)];
        let targets = vec![("2027-03-22".to_string(), vec!["AAA".to_string()])];
        let bench = vec![("2027-03-22".to_string(), vec!["AAA".to_string(), "BBB".to_string()])];
        let l = dcf_scorecard(10_000.0, &fills, &targets, &bench, &prices, "2027-03-24");
        // Day 1: sleeve 5,000 + 5,500 = 10,500 (+5%), cash share 5,000 / 10,500; benchmark +5%. Day 2: sleeve 5,000 + 4,950 = 9,950; benchmark
        // 10,450 (-0.476%). Scaled: (1 + 0.05 - (1 - c0) x 0.05) x (1 + rs2 - (1 - c1) x rb2) - 1, with the cash share of the PREVIOUS close
        // (c0 = 0.5 at the close of day 0, c1 = 5,000 / 10,500 at the close of day 1): the share that earned the return of the day.
        let (c0, c1) = (0.5, 5_000.0 / 10_500.0);
        let (rs2, rb2) = (9_950.0 / 10_500.0 - 1.0, 10_450.0 / 10_500.0 - 1.0);
        let want = ((1.0 + 0.05 - (1.0 - c0) * 0.05) * (1.0 + rs2 - (1.0 - c1) * rb2) - 1.0) * 100.0;
        // The cash share of the end of the day gives another number (the test can see the difference).
        let c2 = 5_000.0 / 9_950.0;
        let other = ((1.0 + 0.05 - (1.0 - c1) * 0.05) * (1.0 + rs2 - (1.0 - c2) * rb2) - 1.0) * 100.0;
        assert_ne!(format!("{want:+.2}"), format!("{other:+.2}"));
        let last = l.iter().find(|x| x.contains("2027-03-24: sleeve")).unwrap();
        assert!(last.contains(&format!("excess scaled to the invested share (linked daily, geometric) {want:+.2}%")), "{want:+.2} in {last}");
        // A benchmark name with no close at the rebalance: counted and treated as a gap (its part stays cash with no close at all).
        let no_bbb: Vec<(String, String, f64)> = stock_close.into_iter().filter(|x| !(x.0 == "BBB" && x.1 == "2027-03-22")).collect();
        let prices2 = Prices { stock_close: no_bbb, ..prices };
        let l = dcf_scorecard(10_000.0, &fills, &targets, &bench, &prices2, "2027-03-24").join("\n");
        assert!(l.contains("1 name(s) with no close on 2027-03-22") && l.contains("1 with no close at all: their part stays cash"), "{l}");
    }
}

