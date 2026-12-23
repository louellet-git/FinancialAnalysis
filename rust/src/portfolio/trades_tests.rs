//! The tests of `trades.rs`.

use super::*;

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

fn bar(day: &str, o: f64, h: f64, l: f64, c: f64) -> Bar {
    Bar { day: d(day), o, h, l, c }
}

/// A panel row with the value bundle P10 50, P25 80, P50 100, P75 120, P90 150, mean 105, on `date` with the close `close`.
fn row(date: &str, close: f64) -> PanelRow {
    row_of("X", date, close)
}

fn row_of(ticker: &str, date: &str, close: f64) -> PanelRow {
    PanelRow {
        date: d(date),
        ticker: ticker.into(),
        close_day: d(date) - 1,
        close,
        p50: 100.0,
        score: 100.0 / close,
        accession: String::new(),
        fcf_yield: None,
        earnings_yield: None,
        book_to_price: None,
        p10: Some(50.0),
        p25: Some(80.0),
        p75: Some(120.0),
        p90: Some(150.0),
        mean: Some(105.0),
        base_revenue: None,
        dollar_volume_med20: None,
    }
}

fn rule(side: Side, target: Target, stop: Option<f64>, weeks: u32) -> Rule {
    Rule { id: "r".into(), side, entry_q: if side == Side::Long { 1 } else { 3 }, target, stop, max_weeks: weeks, cost_bp: 0.0, borrow_bp: 0.0 }
}

fn ew_of(data: &[TickerData]) -> EwIndex {
    EwIndex::new(data)
}

fn run_rule(r: &Rule, rows: Vec<PanelRow>, bars: Vec<Bar>) -> RuleRun {
    let mut m = BTreeMap::new();
    m.insert("X".to_string(), bars);
    let data = build_data(rows, &m);
    simulate_rule(r, &data, &ew_of(&data))
}

// Fixture days: 2020-01-03 is a Friday; the entry is Monday 2020-01-06.
fn flat_then(extra: Vec<Bar>) -> Vec<Bar> {
    let mut v = vec![bar("2020-01-02", 70.0, 71.0, 69.0, 70.0), bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 70.0, 71.0, 69.0, 70.0)];
    v.extend(extra);
    v
}

#[test]
fn the_entry_is_the_open_of_the_first_trading_day_after_the_panel_date() {
    // close of the Friday row 70 <= P25 80: long. The Friday open (70) is not the entry; the Monday open (72) is.
    let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 72.0, 73.0, 71.0, 72.0), bar("2020-01-07", 72.0, 130.0, 71.0, 125.0)];
    let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
    assert_eq!(run.trades.len(), 1);
    let t = &run.trades[0];
    assert_eq!((t.entry_day, t.entry_px, t.signal), (d("2020-01-06"), 72.0, d("2020-01-03")));
    // the target is the P50 of the entry row (100): the day high 130 reaches it on 2020-01-07: exit at 100
    assert_eq!((t.exit_day, t.exit_px, t.reason), (d("2020-01-07"), 100.0, Reason::Target));
}

#[test]
fn no_entry_when_the_next_bar_is_more_than_7_days_later() {
    let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-20", 70.0, 200.0, 69.0, 70.0)];
    let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
    assert!(run.trades.is_empty() && run.no_room == 0 && run.unresolved == 0);
}

#[test]
fn a_long_exits_at_the_target_the_stop_or_the_time_limit() {
    let rowv = vec![row("2020-01-03", 70.0)];
    // target 15%: entry 70 -> 80.5; the high of 01-08 is 81: exit at 80.5
    let bars = flat_then(vec![bar("2020-01-07", 70.0, 75.0, 68.0, 72.0), bar("2020-01-08", 72.0, 81.0, 71.0, 80.0)]);
    let r = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), rowv.clone(), bars.clone());
    assert_eq!((r.trades[0].exit_day, r.trades[0].exit_px, r.trades[0].reason), (d("2020-01-08"), 70.0 * 1.15, Reason::Target));
    // a stop of 2% is 68.6: the low of 01-07 (68) touches it: exit at the stop price 68.6, the target (105) is not reached
    let r = run_rule(&rule(Side::Long, Target::Pct(0.50), Some(0.02), 13), rowv.clone(), bars.clone());
    assert_eq!((r.trades[0].exit_day, r.trades[0].reason), (d("2020-01-07"), Reason::Stop));
    assert!((r.trades[0].exit_px - 68.6).abs() < 1e-9);
    // time limit: 1 week from the entry day 01-06 is 01-13: the first bar on or after it closes the trade at its close
    let bars = flat_then(vec![bar("2020-01-10", 70.0, 71.0, 69.0, 70.5), bar("2020-01-13", 70.0, 71.0, 69.0, 71.0), bar("2020-01-14", 70.0, 71.0, 69.0, 99.0)]);
    let r = run_rule(&rule(Side::Long, Target::Pct(0.50), None, 1), rowv, bars);
    assert_eq!((r.trades[0].exit_day, r.trades[0].exit_px, r.trades[0].reason), (d("2020-01-13"), 71.0, Reason::Time));
}

#[test]
fn a_gap_at_the_open_leaves_at_the_open_price_both_ways() {
    let rowv = vec![row("2020-01-03", 70.0)];
    // long, entry 70, stop 10% = 63, target 15% = 80.5. Gap down: the next open 60 is below the stop: exit at 60, not at 63.
    let bars = flat_then(vec![bar("2020-01-07", 60.0, 62.0, 58.0, 61.0)]);
    let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), rowv.clone(), bars);
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (60.0, Reason::Stop));
    // gap up: the open 85 is above the target 80.5: exit at 85, not at 80.5
    let bars = flat_then(vec![bar("2020-01-07", 85.0, 90.0, 84.0, 88.0)]);
    let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), rowv, bars);
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (85.0, Reason::Target));
    // short (close 130 >= P75 120), entry 130 (the open of 01-06), stop 10% = 143, target 15% = 110.5.
    let srow = vec![row("2020-01-03", 130.0)];
    let sb = |next: Bar| vec![bar("2020-01-02", 130.0, 131.0, 129.0, 130.0), bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), next];
    // gap up through the stop: open 150: exit at 150 (stop)
    let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), srow.clone(), sb(bar("2020-01-07", 150.0, 155.0, 149.0, 152.0)));
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (150.0, Reason::Stop));
    // gap down through the target: open 100: exit at 100 (target)
    let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), srow, sb(bar("2020-01-07", 100.0, 105.0, 99.0, 101.0)));
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (100.0, Reason::Target));
}

#[test]
fn a_day_that_touches_both_the_stop_and_the_target_is_the_stop() {
    // long: entry 70, stop 10% = 63, target 15% = 80.5; the day of 01-07 has low 60 and high 90, open 70
    let bars = flat_then(vec![bar("2020-01-07", 70.0, 90.0, 60.0, 80.0)]);
    let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), vec![row("2020-01-03", 70.0)], bars);
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (63.0, Reason::Stop));
    // short: entry 130, stop 143, target 110.5; high 150 and low 100 the same day
    let sbars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), bar("2020-01-07", 130.0, 150.0, 100.0, 120.0)];
    let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), vec![row("2020-01-03", 130.0)], sbars);
    assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (143.0, Reason::Stop));
}

#[test]
fn the_entry_day_range_counts_for_the_exit() {
    // the entry day itself touches the target (high 81 >= 80.5): exit the same day
    let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 70.0, 81.0, 69.0, 75.0)];
    let r = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), vec![row("2020-01-03", 70.0)], bars);
    assert_eq!((r.trades[0].entry_day, r.trades[0].exit_day, r.trades[0].reason), (d("2020-01-06"), d("2020-01-06"), Reason::Target));
}

#[test]
fn cost_and_borrow_arithmetic_has_fixed_answers() {
    // long: 100 -> 110 with 10 bp on each side: 110 * 0.999 / (100 * 1.001) - 1
    let want = 110.0 * 0.999 / (100.0 * 1.001) - 1.0;
    assert!((trade_return(true, 100.0, 110.0, 10.0, 50.0, 73) - want).abs() < 1e-15);
    assert!((want - 0.097_802_197_802_197_8).abs() < 1e-12);
    // no borrow fee for a long, whatever the days
    assert!((trade_return(true, 100.0, 110.0, 0.0, 500.0, 365) - 0.1).abs() < 1e-12);
    // short: 100 -> 90, 10 bp on each side, 50 bp a year for 73 days (a fifth of a year): 0.0981 - 0.001
    let got = trade_return(false, 100.0, 90.0, 10.0, 50.0, 73);
    assert!((got - (0.0981 - 0.001)).abs() < 1e-12, "{got}");
    // the mark of an open trade: the cost of the entry side and the borrow fee, no exit cost
    assert!((mark_return(true, 100.0, 110.0, 10.0, 50.0, 73) - (110.0 / 100.1 - 1.0)).abs() < 1e-15);
    assert!((mark_return(false, 100.0, 90.0, 10.0, 50.0, 73) - ((99.9 - 90.0) / 100.0 - 0.001)).abs() < 1e-12);
    // the mark and the return of a closed trade differ by the exit cost only (a long)
    let closed = trade_return(true, 100.0, 110.0, 10.0, 0.0, 10);
    assert!((closed - (mark_return(true, 100.0, 110.0 * 0.999, 10.0, 0.0, 10))).abs() < 1e-15);
}

#[test]
fn the_cost_and_the_borrow_fee_reach_the_trade_row() {
    let mut r = rule(Side::Short, Target::Pct(0.10), None, 13);
    r.cost_bp = 10.0;
    r.borrow_bp = 365.0; // 1% for each 3.65 days: 1 bp for each 0.365 days; 4 days held: 4 / 365 * 0.0365 ... fixed below
    let bars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), bar("2020-01-10", 130.0, 131.0, 116.0, 120.0)];
    let run = run_rule(&r, vec![row("2020-01-03", 130.0)], bars);
    let t = &run.trades[0];
    // entry 130, target 117, exit at 117 on 2020-01-10 (4 days after the entry day 2020-01-06)
    assert_eq!((t.exit_px, t.exit_day - t.entry_day), (117.0, 4));
    let want = (130.0 * 0.999 - 117.0 * 1.001) / 130.0 - 0.0365 * 4.0 / 365.0;
    assert!((t.ret - want).abs() < 1e-12, "{} {want}", t.ret);
}

#[test]
fn a_target_that_the_entry_open_has_already_passed_is_no_room() {
    // close 70 <= P25 80: long; the target P50 100; the entry open 105 is above it: no trade, one no_room
    let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 105.0, 106.0, 104.0, 105.0), bar("2020-01-07", 105.0, 106.0, 104.0, 105.0)];
    let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
    assert!(run.trades.is_empty());
    assert_eq!((run.no_room, run.unresolved, run.no_target), (1, 0, 0));
    // a short: close 130 >= P75; the target P50 100; the entry open 95 is below it
    let bars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 95.0, 96.0, 94.0, 95.0)];
    let run = run_rule(&rule(Side::Short, Target::P50, None, 13), vec![row("2020-01-03", 130.0)], bars);
    assert_eq!((run.trades.len(), run.no_room), (0, 1));
}

#[test]
fn a_trade_with_no_exit_before_the_data_ends_is_unresolved() {
    let bars = flat_then(vec![bar("2020-01-07", 70.0, 72.0, 68.0, 71.0)]);
    let run = run_rule(&rule(Side::Long, Target::Pct(0.50), None, 52), vec![row("2020-01-03", 70.0)], bars);
    assert!(run.trades.is_empty());
    assert_eq!((run.unresolved, run.no_room), (1, 0));
}

#[test]
fn a_row_with_the_quantile_or_the_target_missing_gives_no_signal() {
    let bars = flat_then(vec![bar("2020-01-07", 70.0, 200.0, 68.0, 71.0)]);
    let mut r1 = row("2020-01-03", 70.0);
    r1.p25 = None;
    let run = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), vec![r1], bars.clone());
    assert!(run.trades.is_empty() && run.no_room == 0 && run.unresolved == 0);
    // the mean is the target and it is missing: no trade
    let mut r2 = row("2020-01-03", 70.0);
    r2.mean = None;
    let run = run_rule(&rule(Side::Long, Target::Mean, None, 13), vec![r2], bars.clone());
    assert!(run.trades.is_empty());
    assert_eq!(run.no_target, 1, "a missing mean is counted in no_target");
    // a P50 of 0 or less is not a target price: counted, no trade
    let mut r3 = row("2020-01-03", 70.0);
    r3.p50 = -5.0;
    let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![r3], bars);
    assert_eq!((run.trades.len(), run.no_target), (0, 1));
}

#[test]
fn one_trade_at_a_time_for_each_ticker_and_rule() {
    // three Fridays with a signal. The first trade enters on 01-06 and exits on 01-15 (target 15% = 80.5, the high of 01-15).
    // The signal of 01-10 comes while it is open: skipped. The signal of 01-17 enters on 01-20, after the exit: a second trade.
    let bars = vec![
        bar("2020-01-03", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-06", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-10", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-13", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-15", 70.0, 82.0, 69.0, 80.0),
        bar("2020-01-17", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-20", 70.0, 71.0, 69.0, 70.0),
        bar("2020-01-22", 70.0, 90.0, 69.0, 85.0),
    ];
    let rows = vec![row("2020-01-03", 70.0), row("2020-01-10", 70.0), row("2020-01-17", 70.0)];
    let run = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), rows, bars);
    let got: Vec<(i64, i64)> = run.trades.iter().map(|t| (t.signal, t.exit_day)).collect();
    assert_eq!(got, vec![(d("2020-01-03"), d("2020-01-15")), (d("2020-01-17"), d("2020-01-22"))]);
}

#[test]
fn the_equal_weight_return_and_the_excess_have_fixed_answers() {
    // three names with a row on 2020-01-03: A (the trade), B, C. Entry day 01-06, exit day 01-08.
    // A: open 100 -> close 110 (+10%); B: 50 -> 45 (-10%); C: 20 -> 21 (+5%); D has a bar but no row: not in the weight.
    // The equal weight: (0.10 - 0.10 + 0.05) / 3 = 1/60
    let mk = |t: &str, o: f64, c: f64| {
        let v = vec![bar("2020-01-03", o, o, o, o), bar("2020-01-06", o, o, o, o), bar("2020-01-08", c, c, c, c)];
        (t.to_string(), v)
    };
    let mut bars: BTreeMap<String, Vec<Bar>> = [mk("A", 100.0, 110.0), mk("B", 50.0, 45.0), mk("C", 20.0, 21.0), mk("D", 10.0, 30.0)].into_iter().collect();
    // E has a row but no bar on the exit day: left out of the weight
    bars.insert("E".into(), vec![bar("2020-01-03", 5.0, 5.0, 5.0, 5.0), bar("2020-01-06", 5.0, 5.0, 5.0, 5.0)]);
    let rows = vec![row_of("A", "2020-01-03", 70.0), row_of("B", "2020-01-03", 200.0), row_of("C", "2020-01-03", 200.0), row_of("E", "2020-01-03", 200.0)];
    let data = build_data(rows, &bars);
    let ew = EwIndex::new(&data);
    let got = ew.ret(d("2020-01-03"), d("2020-01-06"), d("2020-01-08")).unwrap();
    assert!((got - 0.05 / 3.0).abs() < 1e-12, "{got}");
    // a date with no row, or a day with no bar: no value
    assert_eq!(ew.ret(d("2020-02-07"), d("2020-01-06"), d("2020-01-08")), None);
    assert_eq!(ew.ret(d("2020-01-03"), d("2020-01-06"), d("2020-01-09")), None);
    // the rule: A is a long (close 70 <= P25 80), target 5% = 105: the bar of 01-08 opens at 110 (a gap): exit at 110
    let run = simulate_rule(&rule(Side::Long, Target::Pct(0.05), None, 13), &data, &ew);
    assert_eq!(run.trades.len(), 1);
    let t = &run.trades[0];
    assert_eq!((data[t.ticker].ticker.as_str(), t.entry_px, t.exit_px, t.exit_day, t.reason), ("A", 100.0, 110.0, d("2020-01-08"), Reason::Target));
    assert!((t.ew - 0.05 / 3.0).abs() < 1e-12);
    // the excess of a long: 0.10 - 1/60; of a short with the same return: 0.10 + 1/60
    assert!((t.excess() - (t.ret - 0.05 / 3.0)).abs() < 1e-15);
    assert!((excess(false, 0.10, 0.05 / 3.0) - (0.10 + 0.05 / 3.0)).abs() < 1e-15);
    assert!(excess(true, 0.1, f64::NAN).is_nan());
}

#[test]
fn the_placebo_permutes_the_value_ratios_across_the_names_and_keeps_the_prices() {
    let mk = |t: &str, close: f64, p50: f64| {
        let mut r = row_of(t, "2020-01-03", close);
        // ratios to the close: p10 0.5 p50, p25 .8 p50 ... only p50 differs by name
        r.p50 = p50;
        r.p10 = Some(p50 * 0.5);
        r.p25 = Some(p50 * 0.8);
        r.p75 = Some(p50 * 1.2);
        r.p90 = Some(p50 * 1.5);
        r.mean = Some(p50 * 1.05);
        r
    };
    let base = vec![mk("A", 10.0, 20.0), mk("B", 100.0, 100.0), mk("C", 1000.0, 500.0), mk("D", 50.0, 25.0)];
    let mut a = base.clone();
    shuffle_values(&mut a, 7);
    let mut b = base.clone();
    shuffle_values(&mut b, 7);
    assert_eq!(a, b, "same seed, same result");
    // the closes stay with their rows; the ratio p50 / close is a permutation of the original ratios
    let mut want: Vec<f64> = base.iter().map(|r| r.p50 / r.close).collect();
    let mut got: Vec<f64> = a.iter().map(|r| r.p50 / r.close).collect();
    want.sort_by(f64::total_cmp);
    got.sort_by(f64::total_cmp);
    for (x, y) in want.iter().zip(&got) {
        assert!((x - y).abs() < 1e-12);
    }
    assert_eq!(a.iter().map(|r| r.close).collect::<Vec<_>>(), base.iter().map(|r| r.close).collect::<Vec<_>>());
    // the bundle moves whole: p25 / p50 is 0.8 on every row, and the score is p50 / close
    assert!(a.iter().all(|r| (r.p25.unwrap() / r.p50 - 0.8).abs() < 1e-12 && (r.score - r.p50 / r.close).abs() < 1e-12));
    // the permutation is the one of `shuffle_permutation(4, 7, date)`: the row k gets the ratios of row perm[k]
    let perm = shuffle_permutation(4, 7, d("2020-01-03"));
    for (k, src) in perm.iter().enumerate() {
        let want = base[*src].p50 / base[*src].close * base[k].close;
        assert!((a[k].p50 - want).abs() < 1e-9);
    }
    assert_ne!(a, base, "the seed 7 moves at least one name");
    // another seed gives another day stream
    let mut c = base;
    shuffle_values(&mut c, 8);
    assert_ne!(a, c);
}

#[test]
fn only_the_weekly_days_are_signal_days() {
    // a calendar of weekdays of January 2020 without Friday 2020-01-10 (a holiday): the week of 01-06 ends on Thursday 01-09
    let cal: Vec<i64> = (d("2020-01-01")..=d("2020-01-24")).filter(|x| (x + 3).rem_euclid(7) < 5 && *x != d("2020-01-10")).collect();
    let days = rebalance_days(&cal, d("2020-01-01"), d("2020-01-24"), Rebalance::Weekly);
    let text: Vec<String> = days.iter().map(|x| mapcheck::dates::format(*x)).collect();
    assert_eq!(text, ["2020-01-03", "2020-01-09", "2020-01-17", "2020-01-24"]);
    let rows = vec![row("2020-01-03", 1.0), row("2020-01-06", 1.0), row("2020-01-09", 1.0), row("2020-01-20", 1.0)];
    let kept: Vec<i64> = weekly_rows(rows, &days).iter().map(|r| r.date).collect();
    assert_eq!(kept, vec![d("2020-01-03"), d("2020-01-09")]);
}

#[test]
fn the_summary_has_fixed_figures() {
    let t = |ret: f64, ew: f64, days: i64| TradeRow { ticker: 0, long: true, signal: 0, entry_day: 100, entry_px: 1.0, exit_day: 100 + days, exit_px: 1.0, reason: Reason::Time, ret, ew };
    let run = RuleRun { trades: vec![t(0.10, 0.02, 10), t(-0.05, 0.01, 30)], no_room: 2, no_target: 1, unresolved: 3 };
    let s = summarize(&run);
    assert_eq!((s.n, s.no_room, s.no_target, s.unresolved), (2, 2, 1, 3));
    assert!((s.mean - 0.025).abs() < 1e-15 && (s.hit - 0.5).abs() < 1e-15 && (s.mean_days - 20.0).abs() < 1e-15);
    // the excess: 0.08 and -0.06: mean 0.01
    assert!((s.mean_excess - 0.01).abs() < 1e-15);
    // a year of capital: 365 * 0.05 / 40
    assert!((s.per_year - 365.0 * 0.05 / 40.0).abs() < 1e-12);
    assert!(summarize(&RuleRun::default()).mean.is_nan());
}

#[test]
fn the_rules_parser_reads_the_fields_and_refuses_a_wrong_rule() {
    let ok = "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"mean\"\nstop=0.15\nmax_weeks=26\ncost_bp=10\n\n[[rule]]\nid=\"s\"\nside=\"short\"\nentry_short_q=\"P90\"\ntarget=0.3\nmax_weeks=13\ncost_bp=10\nborrow_bp=70\n";
    let r = parse_rules(ok, 50.0).unwrap();
    assert_eq!((r[0].id.as_str(), r[0].entry_q, r[0].target, r[0].stop, r[0].borrow_bp), ("r0001", 0, Target::Mean, Some(0.15), 50.0));
    assert_eq!((r[1].side, r[1].entry_q, r[1].target, r[1].stop, r[1].borrow_bp), (Side::Short, 4, Target::Pct(0.3), None, 70.0));
    for bad in [
        "[[rule]]\nside=\"long\"\nentry_long_q=\"P90\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
        "[[rule]]\nside=\"long\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
        "[[rule]]\nside=\"short\"\nentry_long_q=\"P10\"\nentry_short_q=\"P75\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
        "[[rule]]\nside=\"both\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
        "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=-1\nmax_weeks=13\ncost_bp=10\n",
    ] {
        assert!(parse_rules(bad, 50.0).is_err(), "{bad}");
    }
    assert!(parse_rules("", 50.0).is_err());
}

/// The rules file of the hypothesis trade-walkforward-v1: 144 rules, each combination of the grid once.
#[test]
fn the_rules_file_of_the_hypothesis_has_the_144_rules_of_the_grid_each_once() {
    let text = include_str!("../../../trading/hypotheses/data/trade-walkforward-v1-rules.toml");
    let rules = parse_rules(text, 0.0).unwrap();
    assert_eq!(rules.len(), 144);
    let mut seen = std::collections::BTreeSet::new();
    for r in &rules {
        let stop = r.stop.map_or("none".to_string(), |s| s.to_string());
        let target = match r.target {
            Target::P50 => "p50".to_string(),
            Target::Mean => "mean".to_string(),
            Target::Pct(x) => x.to_string(),
        };
        assert_eq!((r.cost_bp, r.borrow_bp), (10.0, 50.0), "{}", r.id);
        assert!(seen.insert((r.side == Side::Long, r.entry_q, target, stop, r.max_weeks)), "a combination twice: {}", r.id);
    }
    // the full product: 2 sides x 2 quantiles x 4 targets x 3 stops x 3 limits
    let mut want = 0;
    for long in [true, false] {
        for q in if long { [0, 1] } else { [3, 4] } {
            for t in ["p50", "mean", "0.15", "0.3"] {
                for s in ["none", "0.15", "0.3"] {
                    for w in [13, 26, 52] {
                        assert!(seen.contains(&(long, q, t.to_string(), s.to_string(), w)), "missing {long} {q} {t} {s} {w}");
                        want += 1;
                    }
                }
            }
        }
    }
    assert_eq!((want, seen.len()), (144, 144));
    assert_eq!(rules.iter().filter(|r| r.side == Side::Long).count(), 72);
    let ids: std::collections::BTreeSet<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), 144);
}

#[test]
fn the_header_and_the_head_lines_read_back() {
    let mut m = Meta::default();
    m.0.insert("code_key".into(), "abc".into());
    m.0.insert("panel_start".into(), "2018-01-05".into());
    assert_eq!(Meta::parse(&m.line()).unwrap(), m);
    assert!(Meta::parse("# fa-panel v2 a=b").is_err());
    let rules = parse_rules("[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n", 50.0).unwrap();
    let head = head_lines(&m, &rules);
    assert_eq!(head.lines().count(), HEAD_LINES);
    assert!(head.contains("# rule_ids r0001\n# rule_cost_borrow_bp 10:50\n"));
    assert!(head.ends_with(&format!("{TRADE_COLUMNS}\n")));
    assert_eq!(TRADE_COLUMNS.split(',').count(), N_TRADE_COLUMNS);
    // the panel keys of a trades header
    assert_eq!(m.as_panel_header().get("start"), "2018-01-05");
}

#[test]
fn a_file_with_a_code_key_that_is_not_the_current_one_is_refused() {
    let mut m = Meta::default();
    for (k, v) in [("code_key", "old"), ("store", "s1"), ("store_dirty", "false"), ("splits_sha256", "x"), ("splits_commit", "y"), ("panel_start", "2018-01-05"), ("panel_end", "2020-01-03"), ("panel_paths", "1000"), ("panel_seed", "7"), ("panel_tickers_sha256", "t"), ("panel_table_sha256", "u")] {
        m.0.insert(k.into(), v.into());
    }
    let now = Provenance { code_key: "new".into(), store: "s1".into(), store_dirty: "false".into(), splits_sha256: "x".into(), splits_commit: "y".into(), live_closes: String::new() };
    let e = check_fresh(&m.as_panel_header(), &now).unwrap_err();
    assert!(e.contains("code_key"), "{e}");
    let same = Provenance { code_key: "old".into(), ..now };
    assert_eq!(check_fresh(&m.as_panel_header(), &same), Ok(()));
}
