//! The tests of `walkforward.rs`.

use super::*;

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

const FREE: RuleCost = RuleCost { cost_bp: 0.0, borrow_bp: 0.0 };

/// A trade of ticker 0 with a signal, an entry the next day and an exit.
fn t(rule: u32, signal: &str, exit: &str, ret: f64) -> WfTrade {
    WfTrade { rule, ticker: 0, long: true, signal: d(signal), entry: d(signal) + 3, entry_px: 100.0, exit: d(exit), reason: Reason::Time, ret, excess: ret, line: 0 }
}

/// A mark that reads no bar: no open trade is counted.
fn no_mark() -> impl Fn(u32, i64) -> Option<(i64, f64)> {
    |_, _| None
}

/// Rule 0 wins (+10%) and rule 1 loses (-10%) on the trades of 2020-01-03; both close on 2020-01-10.
fn base() -> Vec<WfTrade> {
    vec![
        t(0, "2020-01-03", "2020-01-10", 0.10),
        t(1, "2020-01-03", "2020-01-10", -0.10),
        t(0, "2020-01-10", "2020-01-20", 0.0),
        t(1, "2020-01-10", "2020-01-20", 0.0),
        t(0, "2020-01-17", "2020-01-30", 0.05),
        t(1, "2020-01-17", "2020-01-30", 0.0),
    ]
}

fn chosen(w: &Walk) -> Vec<(String, Option<u32>)> {
    w.dates.iter().map(|x| mapcheck::dates::format(*x)).zip(w.chosen.iter().copied()).collect()
}

fn at(w: &Walk, day: &str) -> Option<u32> {
    w.chosen[w.dates.iter().position(|x| *x == d(day)).unwrap()]
}

fn bar(day: &str, c: f64) -> Bar {
    Bar { day: d(day), o: c, h: c, l: c, c }
}

#[test]
fn a_closed_trade_counts_only_after_its_exit_day() {
    let w = walk_forward(&base(), &[FREE, FREE], 1, &no_mark());
    // 01-03: nothing closed. 01-10: the trades of 01-03 exit ON 01-10: not before it, still nothing.
    // 01-17: they have closed (rule 0 +10%, rule 1 -10%); the trades of 01-10 (exit 01-20) are open and have no mark here.
    assert_eq!(chosen(&w), [("2020-01-03".to_string(), None), ("2020-01-10".to_string(), None), ("2020-01-17".to_string(), Some(0))]);
    assert_eq!(w.picked.len(), 1);
    assert_eq!(base()[w.picked[0]].ret, 0.05);
}

#[test]
fn the_minimum_count_keeps_a_rule_with_few_trades_out() {
    let w = walk_forward(&base(), &[FREE, FREE], 2, &no_mark());
    assert!(w.chosen.iter().all(|c| c.is_none()) && w.picked.is_empty());
}

#[test]
fn a_trade_still_open_counts_with_its_mark_and_the_closed_only_choice_is_not_the_choice() {
    // Rule 0 closed one winner (+5%, exit 01-10). Rule 1 closed one trade at +1% (exit 01-10) and holds an open loser: entry 100,
    // signal 01-03, exit 02-28, the close before 01-17 is 80 (-20%). With the closed trades only, rule 1 wins at 01-17.
    // With the mark, rule 1 has the mean of +1% and -20% = -9.5%, and rule 0 is chosen.
    let tr = vec![
        t(0, "2020-01-03", "2020-01-10", 0.05),
        t(1, "2020-01-03", "2020-01-10", 0.09),
        WfTrade { ticker: 1, ..t(1, "2020-01-03", "2020-02-28", -0.5) },
        t(0, "2020-01-17", "2020-01-30", 0.0),
        t(1, "2020-01-17", "2020-01-30", 0.0),
    ];
    let closed_only = walk_forward(&tr, &[FREE, FREE], 1, &no_mark());
    assert_eq!(at(&closed_only, "2020-01-17"), Some(1), "closed trades only: rule 1 (+9%)");
    let bars: Vec<Vec<Bar>> = vec![vec![], vec![bar("2020-01-03", 100.0), bar("2020-01-16", 80.0), bar("2020-01-17", 1.0)]];
    let mark = |tk: u32, day: i64| last_close_before(&bars[tk as usize], day);
    let w = walk_forward(&tr, &[FREE, FREE], 1, &mark);
    // rule 1: (+9% and -20%) / 2 = -5.5%; rule 0: +5%. The close of 01-17 (1.0) is not read.
    assert_eq!(at(&w, "2020-01-17"), Some(0), "with the mark of the open trade, rule 0");
    // the count: with a minimum of 3, rule 1 has 2 trades (one closed, one open) and rule 0 has 1: nobody qualifies
    let w3 = walk_forward(&tr, &[FREE, FREE], 3, &mark);
    assert_eq!(at(&w3, "2020-01-17"), None);
    let w2 = walk_forward(&tr, &[FREE, FREE], 2, &mark);
    assert_eq!(at(&w2, "2020-01-17"), Some(1), "only rule 1 has 2 trades: it is chosen at -5.5%");
}

#[test]
fn the_mark_of_an_open_trade_has_the_entry_cost_and_the_borrow_fee() {
    // a short: entry 100, the last close before 2020-01-17 is 90 on 2020-01-16; entry day 2020-01-06 (10 days before)
    // cost 10 bp, borrow 365 bp a year: (100 * 0.999 - 90) / 100 - 0.0365 * 10 / 365 = 0.099 - 0.001 = 0.098
    let cost = [RuleCost { cost_bp: 10.0, borrow_bp: 365.0 }, FREE];
    let tr = vec![
        WfTrade { long: false, entry: d("2020-01-06"), ..t(0, "2020-01-03", "2020-03-01", 0.0) },
        t(1, "2020-01-03", "2020-01-10", 0.05),
        t(0, "2020-01-17", "2020-01-30", 0.0),
    ];
    let bars = vec![bar("2020-01-06", 100.0), bar("2020-01-16", 90.0)];
    let mark = |_: u32, day: i64| last_close_before(&bars, day);
    // rule 0: one open short at +9.8%; rule 1: one closed trade at +5%: rule 0 is chosen
    let w = walk_forward(&tr, &cost, 1, &mark);
    assert_eq!(at(&w, "2020-01-17"), Some(0));
    // with a 5.2% closed trade for rule 1 the order flips: the mark is 9.8%, not 10%: check both sides of 9.8%
    let mut hi = tr.clone();
    hi[1].ret = 0.099;
    assert_eq!(at(&walk_forward(&hi, &cost, 1, &mark), "2020-01-17"), Some(1));
    let mut lo = tr;
    lo[1].ret = 0.097;
    assert_eq!(at(&walk_forward(&lo, &cost, 1, &mark), "2020-01-17"), Some(0));
}

#[test]
fn a_trade_that_has_not_entered_before_t_is_not_counted() {
    // the signal is before t, the entry day is t itself: no mark, no count
    let mut tr = base();
    tr.push(WfTrade { entry: d("2020-01-17"), ..t(1, "2020-01-14", "2020-02-20", -0.9) });
    let bars = vec![bar("2020-01-14", 1000.0)];
    let mark = |_: u32, day: i64| last_close_before(&bars, day);
    let w = walk_forward(&tr, &[FREE, FREE], 1, &mark);
    assert_eq!(at(&w, "2020-01-17"), Some(0));
}

#[test]
fn a_planted_future_trade_or_price_does_not_change_the_choice_at_t() {
    let clean = walk_forward(&base(), &[FREE, FREE], 1, &no_mark());
    // plant a huge win for rule 1 that closes ON the date 2020-01-17 and one that closes after it
    let mut planted = base();
    planted.push(t(1, "2020-01-13", "2020-01-17", 5.0));
    planted.push(t(1, "2020-01-14", "2020-01-24", 9.0));
    let w = walk_forward(&planted, &[FREE, FREE], 1, &no_mark());
    assert_eq!(at(&clean, "2020-01-17"), Some(0));
    assert_eq!(at(&w, "2020-01-17"), Some(0), "a trade that exits on t is not closed before t");
    // a trade that enters after t: even with a signal after t it is not read at t
    let mut later = base();
    later.push(t(1, "2020-03-02", "2020-03-09", 3.0));
    let w = walk_forward(&later, &[FREE, FREE], 1, &no_mark());
    assert_eq!(&w.chosen[..clean.chosen.len()], &clean.chosen[..]);
    // control: the planted trade counts once t is after its exit
    let mut after = planted.clone();
    after.push(t(0, "2020-01-24", "2020-02-07", 0.0));
    let w = walk_forward(&after, &[FREE, FREE], 1, &no_mark());
    assert_eq!(at(&w, "2020-01-24"), Some(1));
}

#[test]
fn a_planted_price_on_or_after_t_does_not_change_the_choice() {
    // an open trade of rule 1 (exit after t) with a mark; the bars of the clean and the planted run differ only on t and later
    let tr = vec![
        t(0, "2020-01-03", "2020-01-10", 0.05),
        t(1, "2020-01-03", "2020-02-28", 0.0),
        t(0, "2020-01-17", "2020-01-30", 0.0),
        t(1, "2020-01-17", "2020-01-30", 0.0),
    ];
    let clean = vec![bar("2020-01-03", 100.0), bar("2020-01-16", 99.0)];
    let mut planted = clean.clone();
    planted.push(bar("2020-01-17", 100_000.0));
    planted.push(bar("2020-01-20", 100_000.0));
    let run = |bars: &[Bar]| walk_forward(&tr, &[FREE, FREE], 1, &|_, day| last_close_before(bars, day));
    let (a, b) = (run(&clean), run(&planted));
    assert_eq!(a, b);
    assert_eq!(at(&a, "2020-01-17"), Some(0));
    // control: the same price planted BEFORE t (on 01-16) does change the choice: the open trade of rule 1 is now +100,000%
    let mut early = clean;
    early[1] = bar("2020-01-16", 100_000.0);
    assert_eq!(at(&run(&early), "2020-01-17"), Some(1));
    assert_eq!(last_close_before(&planted, d("2020-01-17")), Some((d("2020-01-16"), 99.0)));
}

#[test]
fn the_newey_west_t_has_fixed_answers() {
    // x = 1, 3, 2, 4; lag 1. m = 2.5; g = -1.5, 0.5, -0.5, 1.5; gamma0 = 5 / 4 = 1.25; gamma1 = (-0.75 - 0.25 - 0.75) / 4 = -0.4375
    // omega = 1.25 + 2 (1 - 1/2) (-0.4375) = 0.8125; var = omega * T / n^2 = 0.8125 / 4
    let (m, tt, n) = nw_t(&[1.0, 3.0, 2.0, 4.0], 1);
    assert_eq!(n, 4);
    assert!((m - 2.5).abs() < 1e-15);
    assert!((tt - 2.5 / (0.8125f64 / 4.0).sqrt()).abs() < 1e-12, "{tt}");
    // x = 1, 2, 4 with 12 lags: the lags are cut at T - 1 = 2; m = 7/3; g = -4/3, -1/3, 5/3;
    // gamma0 = 14/9; gamma1 = (4/9 - 5/9) / 3 = -1/27; gamma2 = (-20/9) / 3 = -20/27
    // omega = 14/9 + 2 (1 - 1/13) (-1/27) + 2 (1 - 2/13) (-20/27); var = omega / 3
    let omega: f64 = 14.0 / 9.0 + 2.0 * (12.0 / 13.0) * (-1.0 / 27.0) + 2.0 * (11.0 / 13.0) * (-20.0 / 27.0);
    let (m, tt, _) = nw_t(&[1.0, 2.0, 4.0], NW_LAGS);
    assert!((m - 7.0 / 3.0).abs() < 1e-15);
    assert!((tt - (7.0 / 3.0) / (omega / 3.0).sqrt()).abs() < 1e-12, "{tt}");
    // fewer than 2 values: no t
    assert!(nw_t(&[1.0], 12).1.is_nan());
}

#[test]
fn p1_is_the_mean_of_the_calendar_month_means_with_the_newey_west_t() {
    // January: 0.0 and 0.2 (mean 0.1); February: 0.3; March: 0.1. A NaN excess is left out. Months: 0.1, 0.3, 0.1.
    let p = [(d("2020-01-10"), 0.0), (d("2020-01-17"), 0.2), (d("2020-02-07"), 0.3), (d("2020-03-06"), 0.1), (d("2020-03-13"), f64::NAN)];
    let means = monthly_means(&p);
    assert_eq!(means.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["2020-01", "2020-02", "2020-03"]);
    let r = monthly_t(&p);
    assert_eq!(r.months, 3);
    let (m, tt, _) = nw_t(&[0.1, 0.3, 0.1], NW_LAGS);
    assert!((r.mean - m).abs() < 1e-15 && (r.mean - 0.5 / 3.0).abs() < 1e-12 && (r.t - tt).abs() < 1e-12);
}

#[test]
fn the_total_line_has_the_survivor_bias_and_the_fail_of_the_placebo() {
    let pass = Verdict { p1: true, p2: Some(true), p3: true, p4: true, survivor_bias: true };
    assert_eq!(total_line(&pass), "TOTAL: NOT A PASS: SURVIVOR BIAS");
    // P2 fails: FAIL whatever P1 says
    assert!(total_line(&Verdict { p2: Some(false), ..pass }).starts_with("TOTAL: FAIL (P2"));
    assert!(total_line(&Verdict { p1: false, p2: Some(false), ..pass }).starts_with("TOTAL: FAIL (P2"));
    // P1, P3 or P4 not passed: FAIL, named
    assert_eq!(total_line(&Verdict { p1: false, p4: false, ..pass }), "TOTAL: FAIL (P1, P4 not passed)");
    // no placebo: not a pass, and it says so
    assert!(total_line(&Verdict { p2: None, ..pass }).starts_with("TOTAL: NOT A PASS: SURVIVOR BIAS (P2 not run"));
    // only without the survivor bias, and with the placebo, is it a PASS (the constant is true: the page never prints it today)
    assert_eq!(total_line(&Verdict { survivor_bias: false, ..pass }), "TOTAL: PASS");
    assert!(total_line(&Verdict { survivor_bias: false, p2: None, ..pass }).starts_with("TOTAL: NOT A PASS (P2"));
}

#[test]
fn the_trial_count_is_the_grid_and_the_prior_variants() {
    assert_eq!(trial_count(144, 22), 166);
}

/// A trades file in memory: `n` rules, all trades on a ticker "X".
fn file(meta: &[(&str, &str)], n: usize, trades: Vec<WfTrade>) -> TradesFile {
    let mut m = Meta::default();
    for (k, v) in meta {
        m.0.insert((*k).into(), (*v).into());
    }
    TradesFile { meta: m, rule_ids: (0..n).map(|k| format!("R{k}")).collect(), costs: vec![FREE; n], tickers: vec!["X".into()], trades }
}

/// Weekly trades of 2018 to 2024: signal each Friday, one winner of +`ret` per week, from rule 0.
fn weekly_trades(ret: f64) -> Vec<WfTrade> {
    let mut v = Vec::new();
    let mut day = d("2018-01-05");
    while day < d("2024-12-31") {
        v.push(WfTrade { rule: 0, ticker: 0, long: true, signal: day, entry: day + 3, entry_px: 100.0, exit: day + 10, reason: Reason::Target, ret, excess: ret, line: 0 });
        day += 7;
    }
    v
}

#[test]
fn the_page_prints_p1_to_p5_with_values_and_the_survivor_bias_total() {
    let mut tr = weekly_trades(0.02);
    // vary the excess a little so that the t is finite: +-1% by week
    for (k, x) in tr.iter_mut().enumerate() {
        x.excess = 0.02 + if k % 2 == 0 { 0.01 } else { -0.01 };
    }
    let tf = file(&[], 2, tr);
    let w = walk_file(&tf, &BTreeMap::new(), 1);
    let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 22, seconds: 0.5 });
    for part in ["P1 mean excess", "P2 placebo: NOT RUN", "P3 mean excess in each half: PASS", "P4 walk-forward trades: PASS", "P5 SURVIVOR BIAS: SURVIVOR BIAS"] {
        assert!(page.contains(part), "{part}\n{page}");
    }
    assert!(page.contains("TOTAL: NOT A PASS: SURVIVOR BIAS (P2 not run"), "{page}");
    assert!(page.contains("trial count: 2 rules + 22 prior variants = 24"));
    assert!(page.contains(&format!("({IN_SAMPLE_LABEL})")));
    assert!(page.contains(harness::UNIVERSE_LABEL) && page.contains("LIMITS"));
    assert!(v.p1 && v.p3 && v.p4 && v.p2.is_none());
    // the shorts at 300 bp and the other reported lines
    for part in ["long and short apart", "exits by reason", "by year of the signal", "the rule chosen at the first signal date of each quarter", "run time", "return for a year of capital", "worst 5%", "borrow fee of 300 bp", "deflated Sharpe ratio"] {
        assert!(page.contains(part), "{part}");
    }
    // with a placebo of the same trades: its t equals the real one and is above 2: the total is a FAIL
    let ptf = file(&[("shuffle", "7")], 2, tf.trades.clone());
    let pw = walk_file(&ptf, &BTreeMap::new(), 1);
    let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: Some((&ptf, &pw)), min_trades: 1, prior_variants: 22, seconds: 0.5 });
    assert_eq!(v.p2, Some(false), "{page}");
    assert!(page.contains("TOTAL: FAIL (P2"), "{page}");
}

#[test]
fn a_rule_that_loses_in_one_half_fails_p3() {
    let mut tr = weekly_trades(0.02);
    for (k, x) in tr.iter_mut().enumerate() {
        x.excess = if x.signal >= d("2022-01-01") { -0.02 } else { 0.02 } + if k % 2 == 0 { 0.003 } else { -0.003 };
    }
    let tf = file(&[], 1, tr);
    let w = walk_file(&tf, &BTreeMap::new(), 1);
    let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 22, seconds: 0.0 });
    assert!(!v.p3 && page.contains("P3 mean excess in each half: FAIL"), "{page}");
    assert!(page.contains("TOTAL: FAIL"));
}

#[test]
fn the_shorts_again_with_300_bp_take_the_extra_fee_for_the_days_held() {
    // one short, 50 bp a year in the rule, held 73 days (a fifth of a year): the extra fee is 250 bp * 0.2 = 0.5%
    let mut tr = vec![WfTrade { long: false, entry: d("2020-01-06"), exit: d("2020-01-06") + 73, ret: 0.10, excess: 0.12, ..t(0, "2020-01-03", "2020-03-20", 0.0) }];
    tr.push(WfTrade { signal: d("2020-01-10"), ..tr[0] });
    let mut tf = file(&[], 1, tr);
    tf.costs = vec![RuleCost { cost_bp: 10.0, borrow_bp: 50.0 }];
    let w = Walk { dates: vec![d("2020-01-03"), d("2020-01-10")], chosen: vec![Some(0), Some(0)], picked: vec![0, 1] };
    let (page, _) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 0, seconds: 0.0 });
    let line = page.lines().find(|l| l.starts_with("  short, 300 bp")).unwrap();
    assert!(line.contains("2 trades, mean return +9.50%") && line.contains("mean excess +11.50%"), "{line}");
    let plain = page.lines().find(|l| l.starts_with("  short:")).unwrap();
    assert!(plain.contains("mean return +10.00%"), "{plain}");
}

#[test]
fn the_trades_file_reads_back_and_a_cut_file_is_refused() {
    let head = "# fa-trades v1 code_key=abc shuffle=none\n# rule_ids A,B\n# rule_cost_borrow_bp 10:50,10:70\nrule,ticker,side,signal_date,entry_date,entry_price,exit_date,exit_price,reason,days,ret,ew_ret,excess\n";
    let body = "A,X,long,2020-01-03,2020-01-06,100,2020-01-10,110,target,4,0.09,0.01,0.08\nB,Y,short,2020-01-03,2020-01-06,100,2020-01-08,90,time,2,0.1,,\n";
    let text = format!("{head}{body}# end n_trades=2\n");
    let tf = read_trades(&text).unwrap();
    assert_eq!((tf.rule_ids.clone(), tf.costs[1], tf.tickers.clone()), (vec!["A".to_string(), "B".to_string()], RuleCost { cost_bp: 10.0, borrow_bp: 70.0 }, vec!["X".to_string(), "Y".to_string()]));
    assert_eq!(tf.trades.len(), 2);
    let (a, b) = (tf.trades[0], tf.trades[1]);
    assert_eq!((a.rule, a.ticker, a.long, a.entry, a.exit, a.reason, a.ret, a.excess, a.line), (0, 0, true, d("2020-01-06"), d("2020-01-10"), Reason::Target, 0.09, 0.08, 4));
    assert_eq!((b.rule, b.ticker, b.long, b.entry_px, b.line), (1, 1, false, 100.0, 5));
    assert!(b.excess.is_nan());
    assert_eq!(tf.meta.get("shuffle"), "none");
    // a cut file: no footer, or a wrong count
    assert!(read_trades(&format!("{head}{body}")).unwrap_err().contains("footer"));
    assert!(read_trades(&format!("{head}{body}# end n_trades=3\n")).unwrap_err().contains("footer says 3"));
    assert!(read_trades(&format!("{head}A,X,long,2020-01-03\n# end n_trades=1\n")).is_err());
}

#[test]
fn the_placebo_file_must_be_a_shuffle_of_the_same_panel_and_grid() {
    let m = [("shuffle", "none"), ("rules_sha256", "r"), ("panel_sha256", "p"), ("code_key", "c"), ("store", "s")];
    let real = file(&m, 2, vec![]);
    let mut pm = m.to_vec();
    pm[0] = ("shuffle", "7");
    let placebo = file(&pm, 2, vec![]);
    assert_eq!(check_pair(&real, &placebo), Ok(()));
    // the real file given twice, a placebo given as the real one, another panel, another grid
    assert!(check_pair(&real, &real).unwrap_err().contains("not a placebo"));
    assert!(check_pair(&placebo, &real).unwrap_err().contains("placebo file"));
    let mut other = pm.clone();
    other[2] = ("panel_sha256", "q");
    assert!(check_pair(&real, &file(&other, 2, vec![])).unwrap_err().contains("panel_sha256"));
    assert!(check_pair(&real, &file(&pm, 3, vec![])).unwrap_err().contains("other rules"));
}

#[test]
fn the_hypothesis_file_parses_with_the_strategy_of_the_walk_forward() {
    let text = include_str!("../../../trading/hypotheses/trade-walkforward-v1.toml");
    let h = Hypothesis::parse(text).unwrap();
    assert_eq!((h.id.as_str(), h.strategy.as_str(), h.prior_variants, h.params.len()), ("trade-walkforward-v1", harness::WALKFORWARD, Some(22), 0));
    assert_eq!(h.family.as_deref(), Some("trade-walkforward"));
}

#[test]
fn the_sharpe_of_the_rules_uses_the_weekly_mean_of_each_rule() {
    // rule 0: weeks 0.1, 0.2, 0.3 (two trades in the second week: 0.1 and 0.3 -> 0.2): Sharpe = 0.2 / 0.1; rule 1 has two weeks: no value
    let tr = vec![t(0, "2020-01-03", "2020-01-10", 0.1), t(0, "2020-01-10", "2020-01-17", 0.1), t(0, "2020-01-10", "2020-01-17", 0.3), t(0, "2020-01-17", "2020-01-24", 0.3), t(1, "2020-01-03", "2020-01-10", 0.1), t(1, "2020-01-10", "2020-01-17", 0.2)];
    let tf = file(&[], 2, tr);
    let s = rule_sharpes(&tf);
    assert_eq!(s.len(), 1);
    assert!((s[0] - 2.0).abs() < 1e-12, "{s:?}");
    assert!(sharpe(&[0.1, 0.1]).is_none());
}

#[test]
fn the_rules_of_the_trades_must_be_the_registered_grid() {
    assert!(rules_path(Path::new("/r"), "trade-walkforward-v1").ends_with("trading/hypotheses/data/trade-walkforward-v1-rules.toml"));
    // a matching hash passes, for the trades and for the placebo
    assert_eq!(check_registered_rules("aa", "f.toml", &[("--trades", "aa"), ("--placebo-trades", "aa")]), Ok(()));
    // a different rules file is refused, with both hashes in the message
    let e = check_registered_rules("aa", "f.toml", &[("--trades", "aa"), ("--placebo-trades", "bb")]).unwrap_err();
    assert!(e.contains("--placebo-trades") && e.contains("bb") && e.contains("aa") && e.contains("f.toml"), "{e}");
    let e = check_registered_rules("aa", "f.toml", &[("--trades", "cc")]).unwrap_err();
    assert!(e.contains("--trades") && e.contains("cc"), "{e}");
}

#[test]
fn the_default_minimum_is_30_trades() {
    assert_eq!(min_trades_of(&[]), Ok(30));
    assert_eq!(min_trades_of(&["--min-trades".to_string(), "5".to_string()]), Ok(5));
    assert!(min_trades_of(&["--min-trades".to_string(), "x".to_string()]).is_err());
    // rule 0 has n closed trades of +1% before the date 2021-01-01; rule 1 has none
    let run = |n: usize| {
        let mut tr: Vec<WfTrade> = (0..n).map(|k| t(0, "2020-01-03", "2020-01-10", 0.01 + k as f64 * 1e-9)).collect();
        tr.push(t(1, "2021-01-01", "2021-01-08", 0.0));
        walk_forward(&tr, &[FREE, FREE], min_trades_of(&[]).unwrap(), &no_mark())
    };
    assert_eq!(at(&run(29), "2021-01-01"), None, "29 trades: not chosen");
    assert_eq!(at(&run(30), "2021-01-01"), Some(0), "30 trades: chosen");
}

/// A git repository in a scratch folder with the rules file of the id `hyp-x` committed (or not).
fn repo_with_rules(name: &str, commit: bool) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("fa-wf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/hypotheses/data")).unwrap();
    let text = "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n";
    std::fs::write(dir.join("trading/hypotheses/data/hyp-x-rules.toml"), text).unwrap();
    let git = |a: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    if commit {
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "x"]);
    }
    (dir, harness::sha256_hex(text.as_bytes()))
}

#[test]
fn the_command_path_reads_the_rules_file_of_the_hypothesis_id_and_refuses_another_hash() {
    let (dir, sha) = repo_with_rules("ok", true);
    // the file of the convention, from HEAD: the same hash passes for the trades and the placebo
    assert_eq!(registered_rules_check(&dir, "hyp-x", &[("--trades", sha.as_str()), ("--placebo-trades", sha.as_str())]), Ok(()));
    // another hash is refused, the message names both hashes
    let e = registered_rules_check(&dir, "hyp-x", &[("--trades", sha.as_str()), ("--placebo-trades", "deadbeef")]).unwrap_err();
    assert!(e.contains("deadbeef") && e.contains(&sha) && e.contains("trading/hypotheses/data/hyp-x-rules.toml"), "{e}");
    // an id with no rules file under the convention is refused and the message names the path
    let e = registered_rules_check(&dir, "hyp-y", &[("--trades", sha.as_str())]).unwrap_err();
    assert!(e.contains("hyp-y-rules.toml"), "{e}");
    // a rules file that is not committed is refused
    let (dir2, sha2) = repo_with_rules("nocommit", false);
    let e = registered_rules_check(&dir2, "hyp-x", &[("--trades", sha2.as_str())]).unwrap_err();
    assert!(e.contains("not committed"), "{e}");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}
