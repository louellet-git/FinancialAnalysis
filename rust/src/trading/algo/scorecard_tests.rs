//! The tests of `scorecard.rs`.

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
