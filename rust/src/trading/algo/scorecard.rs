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
    let (mut peak, mut max_dd) = (capital, 0.0f64);
    for (_, v, _) in &rows {
        peak = peak.max(*v);
        max_dd = max_dd.max((peak - v) / peak);
    }
    let (_, v_end, b_end) = rows.last().cloned().unwrap_or((String::new(), capital, capital));
    let (r, b) = ((v_end / capital - 1.0) * 100.0, (b_end / capital - 1.0) * 100.0);
    lines.push(format!("  scorecard {name}: start {start}, start capital {capital:.2} USD, {} market days, {} fills, {closed} closed trades (a read needs 120 days and 30 closed trades: below that no conclusion is permitted)", rows.len(), f.len()));
    for (d, v, bm) in &rows {
        lines.push(format!("    {d}: sleeve value {v:.2} USD, SPY total return value {bm:.2} USD"));
    }
    lines.push(format!("    return since the start {r:+.2}%, SPY total return {b:+.2}%, difference {:+.2} points; the largest fall from a peak {:.2}%", r - b, max_dd * 100.0));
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
        let prices = Prices { spy_raw: days.clone(), spy_total: days.clone(), option_close: vec![] };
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
}
