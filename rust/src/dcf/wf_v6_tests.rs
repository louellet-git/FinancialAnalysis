//! Tests of the version 6 harness past the counts (`wf_v6`, `wf_float`): fixtures with fixed answers, no real data.
//! The ticket is `T-20261202-v6-harness` (plan rows 5 to 22 and H3).

use super::auto::Rules;
use super::float_persist::{self, LastFallback};
use super::float_proxy::{FloatRow, Proxy};
use super::walkforward::{self as wf, BandCell};
use super::wf_float::tests::{a, gz, synthetic_facts, temp};
use super::wf_float::{self, CutCounts, Left, Meta, ModelEnv, Point, Signal, BLIND_CUTS, POWER_N, UNDER_FLOOR_FACT};
use super::wf_v6::*;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn approx(x: f64, y: f64) -> bool {
    (x - y).abs() < 1e-12
}

/// A float row with a proxy (the cover count and the weighted count the same); `raw` is twice the price, so a code that reads `raw` fails.
fn frow(end: &str, filed: &str, shares: f64, price: f64) -> FloatRow {
    let p = Proxy { shares, date: end.into(), filed: end.into(), raw: 2.0 * price, price, flags: vec![] };
    FloatRow { ticker: "T".into(), end: end.into(), filed: filed.into(), form: "10-K".into(), float: shares * price, float_flags: vec![], proxy: [Some(p.clone()), None, Some(p)] }
}

// ---------------------------------------------------------------------------------------------
// Row 5 and row 16: the proxy return, split-safe
// ---------------------------------------------------------------------------------------------

#[test]
fn the_proxy_return_is_t1_to_t2_and_the_guard_is_at_the_command_level() {
    // t1 = 2013-06-28 (a blind start year): proxy 10, then 12 one year later, then 15 three years later
    let rows = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2014-06-30", "2015-02-20", 1e7, 12.0), frow("2016-06-29", "2017-02-20", 1e7, 15.0)];
    match return_of(&rows, "2013-06-28", 1) {
        Ret::Value(r) => assert!(approx(r, 0.2), "{r}"),
        x => panic!("{x:?}"),
    }
    match return_of(&rows, "2013-06-28", 3) {
        Ret::Value(r) => assert!(approx(r, 0.5), "{r}"),
        x => panic!("{x:?}"),
    }
    // the same function in the seen-years guard: a blind start year is refused there, and here it is not (the guard is the command)
    assert!(float_persist::point_at_t1("x", &rows, "2013-06-28").is_err());
    assert!(matches!(float_persist::proxy_return("x", &rows, "2013-06-28", 1), float_persist::One::Point(_)));
    // a row at 730 days: no float date in the window, but the company went on filing: a gap (missing), not an exit
    assert_eq!(return_of(&rows, "2014-06-30", 1), Ret::Missing);
    // no row after the window: an exit, the last price is the price at t1 (return to the last price 0)
    assert_eq!(return_of(&rows[..1], "2013-06-28", 1), Ret::Exit { to_last: 0.0, fallback: LastFallback::None });
    // an off-cycle row before the window (a change of the fiscal year): the return to the last price is kept
    let off = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2013-12-31", "2014-03-20", 1e7, 8.0)];
    match return_of(&off, "2013-06-28", 1) {
        Ret::Exit { to_last, .. } => assert!(approx(to_last, -0.2), "{to_last}"),
        x => panic!("{x:?}"),
    }
    // no row at t1
    assert_eq!(return_of(&rows, "2013-07-01", 1), Ret::Missing);
}

#[test]
fn a_two_for_one_split_with_no_split_row_is_flagged_and_counted_not_a_minus_50_percent_return() {
    // shares x2 and a float that stays the same: price 10 -> 5 is a split (the proxy of the same basis would give 0)
    let split = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2014-06-30", "2015-02-20", 2e7, 5.0)];
    assert_eq!(return_of(&split, "2013-06-28", 1), Ret::Split);
    assert_eq!(ret_value(&Ret::Split, ExitClass::Other, Bound::Low), None);
    // exactly 1.5x counts; below 1.5x does not
    assert_eq!(return_of(&[frow("2013-06-28", "", 1e7, 10.0), frow("2014-06-30", "", 1.5e7, 20.0 / 3.0)], "2013-06-28", 1), Ret::Split);
    // a real issue (the float also doubles): the return is kept
    let issue = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2014-06-30", "2015-02-20", 2e7, 10.0)];
    assert_eq!(return_of(&issue, "2013-06-28", 1), Ret::Value(0.0));
    // the page counts the flagged point
    let mk = |r: Ret| HPoint { cik: 1, start_year: 2013, month: 6, f_day: 0, float: 1.0, signal: 1.0, rivals: [None; 3], r1: r, r3: Ret::Missing, exit: ExitClass::Other, close_r1: None, selected: true };
    let pts = [mk(Ret::Split), mk(Ret::Value(0.1)), mk(Ret::Missing), mk(Ret::Exit { to_last: 0.0, fallback: LastFallback::None })];
    let refs: Vec<&HPoint> = pts.iter().collect();
    let c = return_counts(&refs, 1);
    assert_eq!((c.points, c.value, c.exits, c.split, c.missing), (4, 1, 1, 1, 1));
    assert_eq!(c.exit_other, 1);
}

#[test]
fn the_close_return_is_the_control_and_uses_the_closes_on_the_dates_of_the_proxy() {
    let rows = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2014-06-30", "2015-02-20", 1e7, 12.0)];
    let d = |s: &str| mapcheck::dates::parse(s).unwrap();
    let prices = vec![(d("2013-06-28"), 20.0), (d("2014-06-27"), 30.0)];
    // the proxy return is +20%; the close return is +50%: two different numbers
    assert!(approx(close_return(&rows, &prices, "2013-06-28", 1).unwrap(), 0.5));
    assert!(matches!(return_of(&rows, "2013-06-28", 1), Ret::Value(r) if approx(r, 0.2)));
    assert_eq!(close_return(&rows, &[], "2013-06-28", 1), None);
}

// ---------------------------------------------------------------------------------------------
// Rows 9 and 10: the exit bounds and the rule
// ---------------------------------------------------------------------------------------------

#[test]
fn the_two_exit_bounds_have_the_fixed_values() {
    // amendment 3 a: each class at each bound (class, low, high)
    for (class, low, high) in [(ExitClass::Merger, -0.30, 0.02), (ExitClass::Form25Only, -1.0, 0.0), (ExitClass::Failure, -1.0, -0.30), (ExitClass::Other, -1.0, 0.0)] {
        assert!(approx(exit_return(class, Bound::Low), low), "{class:?} low");
        assert!(approx(exit_return(class, Bound::High), high), "{class:?} high");
        // the chained form (1 + to_last)(1 + bound) - 1, with to_last = +10%
        let chained = Ret::Exit { to_last: 0.10, fallback: LastFallback::None };
        assert!(approx(ret_value(&chained, class, Bound::Low).unwrap(), 1.10 * (1.0 + low) - 1.0), "{class:?} chained low");
        assert!(approx(ret_value(&chained, class, Bound::High).unwrap(), 1.10 * (1.0 + high) - 1.0), "{class:?} chained high");
        // the return to the last price 0: the bound itself
        assert!(approx(ret_value(&Ret::Exit { to_last: 0.0, fallback: LastFallback::None }, class, Bound::Low).unwrap(), low));
        // a company that stays: the same value for both bounds
        assert_eq!((ret_value(&Ret::Value(0.3), class, Bound::Low), ret_value(&Ret::Value(0.3), class, Bound::High)), (Some(0.3), Some(0.3)));
        assert_eq!(ret_value(&Ret::Missing, class, Bound::High), None);
    }
    // the classes of PR 427 (amendment 3 a)
    use crate::market::universe_cli::Exit;
    assert_eq!((exit_class(Exit::Acquired), exit_class(Exit::Failed), exit_class(Exit::Delisted), exit_class(Exit::Deregistered), exit_class(Exit::NoExitForm)), (ExitClass::Merger, ExitClass::Failure, ExitClass::Form25Only, ExitClass::Other, ExitClass::Other));
    assert_eq!(DEAL_PRICE_LINE, "the deal price is not read; every merger takes the bounds of the table");
}

#[test]
fn v1_decides_only_if_both_exit_bounds_give_the_same_verdict() {
    assert_eq!(decide_exits(true, true), Verdict::Pass);
    assert_eq!(decide_exits(false, false), Verdict::Fail);
    assert_eq!(decide_exits(true, false), Verdict::NotDecided);
    assert_eq!(decide_exits(false, true), Verdict::NotDecided);
    assert_eq!(Verdict::NotDecided.word(), "not decided: the exits decide");
}

// ---------------------------------------------------------------------------------------------
// Rows 6, 7 and 8 on the points of the version 6 path
// ---------------------------------------------------------------------------------------------

fn hp(cik: u64, year: i32, month: u32, float: f64, signal: f64, r: f64) -> HPoint {
    HPoint { cik, start_year: year, month, f_day: 100 * i64::from(year), float, signal, rivals: [None; 3], r1: Ret::Value(r), r3: Ret::Value(r), exit: ExitClass::Other, close_r1: None, selected: false }
}

#[test]
fn the_selection_keeps_the_two_upper_float_thirds_of_each_cut() {
    let mut v: Vec<HPoint> = (1..=9).map(|i| hp(i, 2013, 6, i as f64, 0.0, 0.0)).collect();
    v.extend((1..=10).map(|i| hp(100 + i, 2014, 6, 11.0 - i as f64, 0.0, 0.0)));
    mark_selected(&mut v);
    let kept = |y: i32| v.iter().filter(|p| p.start_year == y && p.selected).map(|p| p.float).collect::<Vec<_>>();
    let mut k13 = kept(2013);
    k13.sort_by(|a, b| a.total_cmp(b));
    assert_eq!(k13, [4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    assert_eq!(kept(2014).len(), 7, "10 points: the first 10 / 3 = 3 are dropped");
    assert_eq!(population(&v, Pop::Selected).len(), 13);
    assert_eq!(population(&v, Pop::Lower).len(), 6);
    assert_eq!(population(&v, Pop::All).len(), 19);
}

#[test]
fn the_excess_is_the_return_less_the_mean_of_the_month_group_of_the_start_year() {
    // 3 points in June 2013: below 30 they use their calendar quarter (the same three points): the excess is -0.1, 0, +0.1
    let v = [hp(1, 2013, 6, 1.0, 0.0, 0.1), hp(2, 2013, 6, 1.0, 0.0, 0.2), hp(3, 2013, 6, 1.0, 0.0, 0.3)];
    let refs: Vec<&HPoint> = v.iter().collect();
    let ex = excess_of(&refs, &|p| ret_value(&p.r1, p.exit, Bound::High));
    assert!(approx(ex[0].unwrap(), -0.1) && approx(ex[1].unwrap(), 0.0) && approx(ex[2].unwrap(), 0.1), "{ex:?}");
    // the same June of another start year is another group: a lone point has excess 0
    let w = [hp(1, 2013, 6, 1.0, 0.0, 0.1), hp(2, 2013, 6, 1.0, 0.0, 0.3), hp(3, 2014, 6, 1.0, 0.0, 0.9)];
    let refs: Vec<&HPoint> = w.iter().collect();
    let ex = excess_of(&refs, &|p| ret_value(&p.r1, p.exit, Bound::High));
    assert!(approx(ex[0].unwrap(), -0.1) && approx(ex[1].unwrap(), 0.1) && approx(ex[2].unwrap(), 0.0), "{ex:?}");
    // a month with fewer than 30 points joins its calendar quarter: 3 points in June (0.1, 0.2, 0.3) and 2 in May (0.7, 0.9) share the
    // second quarter, whose mean is 2.2 / 5 = 0.44 (a June group of its own would have the mean 0.2)
    let q = [hp(1, 2013, 6, 1.0, 0.0, 0.1), hp(2, 2013, 6, 1.0, 0.0, 0.2), hp(3, 2013, 6, 1.0, 0.0, 0.3), hp(4, 2013, 5, 1.0, 0.0, 0.7), hp(5, 2013, 5, 1.0, 0.0, 0.9)];
    let refs: Vec<&HPoint> = q.iter().collect();
    let ex = excess_of(&refs, &|p| ret_value(&p.r1, p.exit, Bound::High));
    for (k, want) in [0.1 - 0.44, 0.2 - 0.44, 0.3 - 0.44, 0.7 - 0.44, 0.9 - 0.44].into_iter().enumerate() {
        assert!(approx(ex[k].unwrap(), want), "{k}: {ex:?}");
    }
    // a point with no return has no excess and does not enter the mean
    let mut x = [hp(1, 2013, 6, 1.0, 0.0, 0.1), hp(2, 2013, 6, 1.0, 0.0, 0.3), hp(3, 2013, 6, 1.0, 0.0, 0.0)];
    x[2].r1 = Ret::Missing;
    let refs: Vec<&HPoint> = x.iter().collect();
    let ex = excess_of(&refs, &|p| ret_value(&p.r1, p.exit, Bound::High));
    assert!(approx(ex[0].unwrap(), -0.1) && ex[2].is_none());
}

// ---------------------------------------------------------------------------------------------
// Row 11: V1 on the selected points
// ---------------------------------------------------------------------------------------------

#[test]
fn v1_reads_the_selected_points_only_and_the_lower_third_never_gives_its_score() {
    let mut v: Vec<HPoint> = Vec::new();
    for y in [2013, 2014] {
        // floats 1..9: the lower third is the floats 1, 2, 3 and carries an absurd score
        v.extend((1..=9).map(|i| hp(i + 10 * (y as u64 - 2012), y, 6, i as f64, if i <= 3 { 1.0e9 } else { i as f64 }, 0.01 * i as f64)));
    }
    mark_selected(&mut v);
    let sel = v1_inputs(&v, Pop::Selected, Bound::High);
    assert_eq!(sel.len(), 12);
    assert!(sel.iter().all(|p| p.ratio < 1.0e6), "a lower-third score entered the selected points");
    let all = v1_inputs(&v, Pop::All, Bound::High);
    assert_eq!(all.len(), 18);
    assert_eq!(v1_inputs(&v, Pop::Lower, Bound::High).len(), 6);
    // the slot of V1 holds the 1-year excess in both places (3 lags in the frozen V1)
    assert!(sel.iter().all(|p| p.r1 == p.r3));
    let three = v1_inputs_3y(&v, Pop::Selected, Bound::High);
    assert_eq!(three.len(), 12);
}

/// A random number in (-0.5, 0.5) from a state (the generator of the frozen fixtures).
fn lcg(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
}

/// `cuts` cuts of `n` companies: the model of the frozen fixtures (`synth_pts`): a random score, a company effect that persists, `planted`
/// times the score, and noise; the float for the selection is random.
fn synth_hpoints(cuts: usize, n: usize, seed: u64, planted: f64) -> Vec<HPoint> {
    let mut st = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let effect: Vec<f64> = (0..n).map(|_| lcg(&mut st)).collect();
    let mut out = Vec::new();
    for c in 0..cuts {
        for (i, eff) in effect.iter().enumerate() {
            let score = lcg(&mut st);
            let float = lcg(&mut st);
            let r = 0.3 * eff + planted * score + 0.5 * lcg(&mut st);
            let rivals = [Some(lcg(&mut st)), Some(lcg(&mut st)), Some(lcg(&mut st))];
            let mut p = hp(i as u64, 2012 + c as i32, 6, float, score, r);
            p.rivals = rivals;
            out.push(p);
        }
    }
    mark_selected(&mut out);
    out
}

fn cut_list(n: usize) -> Vec<i32> {
    (0..n as i32).map(|c| 2012 + c).collect()
}

#[test]
fn a_planted_strength_is_found_by_v1_on_the_selected_points_for_both_exit_bounds() {
    let v = synth_hpoints(6, 90, 11, 1.0);
    let (low, high) = (eval_v1(&v, Bound::Low, &cut_list(6), 100), eval_v1(&v, Bound::High, &cut_list(6), 100));
    for e in [&low, &high] {
        assert!(e.v1.mean > 0.3, "{}", e.v1.mean);
        assert!(e.v1_pass(), "{:?}", e.stats.iter().map(|x| (x.name.clone(), x.real, x.crit)).collect::<Vec<_>>());
        assert_eq!(e.runs, 100);
    }
    assert_eq!(decide_exits(low.v1_pass(), high.v1_pass()), Verdict::Pass);
    // a planted reverse strength fails, with the same chain
    let w = synth_hpoints(6, 90, 11, -1.0);
    let e = eval_v1(&w, Bound::High, &cut_list(6), 100);
    assert!(e.v1.mean < -0.3 && !e.v1_pass());
}

/// The seed bases of condition 8: each base gives 1,000 fixture seeds (`base + 0` to `base + 999`), pooled (QA ruling 2026-12-03: the pooled
/// count of the bases measured before, with the frozen window rule, not a hard edge on one base). These are the five bases that were measured
/// before the ruling (H2b work, 2026-12-03; recorded in the gate request of PR 444): they gave 12, 10, 9, 14 and 7 of 1,000 for the joint V1
/// rate, 52 of 5,000 pooled. No base was chosen after that result.
const CONDITION_8_BASES: [u64; 5] = [1000, 5000, 7000, 9000, 20000];

/// For each fixture seed of each base: whether V1 passes (the four conditions), and whether each V1 condition ALONE is met (Newey-West t,
/// two-way cluster t, the mean above the 95th percentile of the placebo means), pooled over the bases. The chain is the version 6 one: 90
/// names a cut, the 60 of the two upper float thirds, the month groups, the 1-year excess in the slot of V1, 3 lags, 200 placebo runs, as the
/// frozen condition 8 tests (6 cuts, 60 names). Made once for the four tests. Time: about 30 s on 4 cores for each base (the frozen test of
/// 1,000 seeds: 28 s). Returns the counts [Newey-West, cluster, placebo mean, joint] and the number of seeds.
fn condition_counts() -> &'static ([usize; 4], usize) {
    static COUNTS: std::sync::OnceLock<([usize; 4], usize)> = std::sync::OnceLock::new();
    COUNTS.get_or_init(|| {
        let seeds: Vec<u64> = CONDITION_8_BASES.iter().flat_map(|b| (0..1000u64).map(move |s| b + s)).collect();
        let counts = wf::tests::in_own_pool(|| {
            seeds
                .par_iter()
                .map(|seed| {
                    let e = eval_v1(&synth_hpoints(6, 90, *seed, 0.0), Bound::High, &cut_list(6), 200);
                    [e.stats[1].above(), e.stats[2].above(), e.stats[0].above(), e.v1_pass()].map(usize::from)
                })
                .reduce(|| [0; 4], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]])
        });
        (counts, seeds.len())
    })
}

/// The frozen window rule: a count fails only if the Wilson 95% interval of its share is wholly outside `[lo, hi]`.
fn window_fails(k: usize, n: usize, lo: f64, hi: f64) -> bool {
    let (l, u) = super::wf_power::wilson(k, n);
    u < lo || l > hi
}

#[test]
fn the_window_rule_fails_only_when_the_wilson_interval_is_wholly_outside() {
    // fixed answers: 12 of 1000 (Wilson [0.69%, 2.09%]) overlaps 1% to 9%; 3 of 1000 ([0.10%, 0.88%]) is wholly under 1%; 120 of 1000
    // ([10.1%, 14.2%]) is wholly above 9%; 5 of 1000 ([0.21%, 1.17%]) touches 1% and does not fail; the pooled 5,000 is the same rule
    assert!(!window_fails(12, 1000, 0.01, 0.09));
    assert!(window_fails(3, 1000, 0.01, 0.09));
    assert!(window_fails(120, 1000, 0.01, 0.09));
    assert!(!window_fails(5, 1000, 0.01, 0.09));
    assert!(!window_fails(52, 5000, 0.01, 0.09) && window_fails(15, 5000, 0.01, 0.09) && window_fails(500, 5000, 0.01, 0.09));
}

#[test]
fn condition_8_for_v1_alone_the_joint_rate_is_in_1_to_9_percent_of_the_pooled_seeds() {
    // the design window (version 5, kept by version 6): 1% to 9% of 1,000 seeds; the pooled count is read with the Wilson rule
    let (c, n) = condition_counts();
    assert!(!window_fails(c[3], *n, 0.01, 0.09), "joint V1: {} of {n} (Wilson interval wholly outside 1% to 9%)", c[3]);
}

#[test]
fn condition_8_for_v1_alone_the_newey_west_t_alone_is_in_2_to_8_percent_of_the_pooled_seeds() {
    let (c, n) = condition_counts();
    assert!(!window_fails(c[0], *n, 0.02, 0.08), "Newey-West t alone: {} of {n} (Wilson interval wholly outside 2% to 8%)", c[0]);
}

#[test]
fn condition_8_for_v1_alone_the_cluster_t_alone_is_in_2_to_8_percent_of_the_pooled_seeds() {
    let (c, n) = condition_counts();
    assert!(!window_fails(c[1], *n, 0.02, 0.08), "cluster t alone: {} of {n} (Wilson interval wholly outside 2% to 8%)", c[1]);
}

#[test]
fn condition_8_for_v1_alone_the_placebo_mean_alone_is_in_2_to_8_percent_of_the_pooled_seeds() {
    let (c, n) = condition_counts();
    assert!(!window_fails(c[2], *n, 0.02, 0.08), "placebo mean alone: {} of {n} (Wilson interval wholly outside 2% to 8%)", c[2]);
}

// ---------------------------------------------------------------------------------------------
// Row 13: the TOTAL and the labels; row 12 on the page; row 14 the key; row 21 the first lines
// ---------------------------------------------------------------------------------------------

#[test]
fn the_total_reads_s_p_h_b_and_v1_and_not_v2_or_v3() {
    let ok = Parts { s: true, p: true, h: Verdict::Pass, b: true, v1: Verdict::Pass, };
    let (text, verdict) = total_v6(&ok);
    assert_eq!(text, "S PASS, P PASS, H PASS, B PASS, V1 PASS");
    assert_eq!(verdict, "PASS");
    assert!(!text.contains("V2") && !text.contains("V3"));
    // each part alone makes the TOTAL fail
    for (k, p) in [Parts { s: false, ..ok.clone() }, Parts { p: false, ..ok.clone() }, Parts { h: Verdict::Fail, ..ok.clone() }, Parts { b: false, ..ok.clone() }, Parts { v1: Verdict::Fail, ..ok.clone() }].into_iter().enumerate() {
        assert_eq!(total_v6(&p).1, "FAIL", "part {k}");
    }
    // the exits disagree: not decided (the size floor is not a part of the TOTAL)
    assert_eq!(total_v6(&Parts { v1: Verdict::NotDecided, ..ok.clone() }).1, "not decided: the exits decide");
    assert_eq!(total_v6(&Parts { h: Verdict::NotDecided, v1: Verdict::NotDecided, ..ok.clone() }), ("S PASS, P PASS, H not decided: the exits decide, B PASS, V1 not decided: the exits decide".to_string(), "not decided: the exits decide".to_string()));
}

fn counts_of(uppers: &[(i32, usize)]) -> Vec<CutCounts> {
    uppers.iter().map(|(y, n)| CutCounts { year: *y, candidates: *n, left: BTreeMap::new(), with_model: *n, with_proxy: *n, upper: *n, refusals: BTreeMap::new(), ew_by_third: [0; 3], ew_cured: 0, tab_run: false, tab: [0; 3], listing: Default::default() }).collect()
}

fn cell(cut: i32, ok: bool) -> BandCell {
    BandCell { cut, series: "revenue", horizon: 1, n: 100, shares: if ok { [10.0, 80.0, 10.0] } else { [30.0, 40.0, 30.0] }, ok }
}

/// The universe rows of a fixture: each of the 4 blind cuts with 10 candidates, `no_ticker` of them with no ticker today.
fn universe_of(no_ticker: [usize; 4]) -> Vec<UniverseRow> {
    BLIND_CUTS.iter().zip(no_ticker).map(|(y, n)| UniverseRow { year: *y, candidates: 10, no_ticker: n, no_price_file: 6 }).collect()
}

/// The page of a fixture read: 6 cuts of synthetic points (the cut years 2012 to 2017 stand for the 4 blind cuts and others), the counts of
/// the floor given. `h`: the pass of H in the low and the high run; `universe`; `list_committed`.
fn page_with(uppers: &[(i32, usize)], other_blobs: Vec<String>, h: (bool, bool), universe: Vec<UniverseRow>, list_committed: bool, points: Option<Vec<HPoint>>) -> String {
    page_full(uppers, other_blobs, h, universe, list_committed, points, Some(S90::At(0.082)), &|_, _| {})
}

/// A page with V1 forced: `v1_pass` true gives a V1 PASS in both runs, false a V1 FAIL in both runs (the means and the statistics are set).
fn page_v1(uppers: &[(i32, usize)], v1_pass: bool, s90: Option<S90>) -> String {
    page_full(uppers, vec![], (true, true), universe_of([4; 4]), true, None, s90, &|l, h| {
        for e in [l, h] {
            e.v1.mean = if v1_pass { 0.5 } else { -0.5 };
            for st in e.stats.iter_mut() {
                st.real = Some(if v1_pass { 1e9 } else { -1e9 });
                st.crit = 1.0;
            }
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn page_full(uppers: &[(i32, usize)], other_blobs: Vec<String>, h: (bool, bool), universe: Vec<UniverseRow>, list_committed: bool, points: Option<Vec<HPoint>>, s90: Option<S90>, tweak: &dyn Fn(&mut wf::Evaluation, &mut wf::Evaluation)) -> String {
    let v = points.unwrap_or_else(|| synth_hpoints(4, 90, 3, 1.0));
    let cuts = [2012, 2013, 2014, 2015];
    let (mut low, mut high) = (eval_v1(&v, Bound::Low, &cuts, 30), eval_v1(&v, Bound::High, &cuts, 30));
    low.h.pass = h.0;
    high.h.pass = h.1;
    tweak(&mut low, &mut high);
    let desc = vec![DescRow { name: "the two upper float thirds".into(), low: describe_v1(&v1_inputs(&v, Pop::Selected, Bound::Low), &cuts), high: describe_v1(&v1_inputs(&v, Pop::Selected, Bound::High), &cuts) }];
    let counts = counts_of(uppers);
    let key = wf::BlindKey { blob: "abc123".into(), other_blobs };
    let bands = vec![cell(2011, false), cell(2012, true), cell(2013, true)];
    let poison = p_result(40, 4, vec![]);
    render_v6(&PageIn { runs: 30, key: &key, design_file: wf_float::DESIGN_V6, head: "Run time: 1 s.\n", args: "fa dcf walkforward --version6", counts: &counts, s90, universe: &universe, list_committed, no_month: 0, poison: &poison, trunc: &[], bands: &bands, points: &v, low: &low, high: &high, desc: &desc, desc_3y: &desc, control: None })
}

fn page_for(uppers: &[(i32, usize)], other_blobs: Vec<String>) -> String {
    page_with(uppers, other_blobs, (true, true), universe_of([4; 4]), true, None)
}

#[test]
fn the_page_under_the_floor_prints_the_v1_verdict_and_the_floor_as_a_fact_of_size_and_marks_the_b_row_of_cut_2011() {
    let under = [(2011, 463), (2012, 1411), (2013, 1433), (2014, 1281), (2015, 1500)];
    let at = [(2011, 463), (2012, 1411), (2013, 1433), (2014, 1282), (2015, 1500)];
    // V1 PASS under the floor: the verdict is printed and the TOTAL is decided by S, P, H, B and V1
    let page = page_v1(&under, true, Some(S90::At(0.082)));
    // the counts block at the end of the page keeps its own floor line (it reads no verdict); the read part has no "does not decide"
    let read_part = |p: &str| p.split("\n---\n").next().unwrap().to_string();
    assert!(page.contains(UNDER_FLOOR_FACT) && !read_part(&page).contains("it does not decide"), "{page}");
    assert!(page.contains("Floor line: under the size floor (a fact of size;"), "{page}");
    assert!(page.contains("| V1 rank (the two upper thirds, 1-year excess return, 3 Newey-West lags) |"), "{page}");
    assert!(page.contains("| S PASS, P PASS, H PASS, B PASS, V1 PASS | PASS |") || page.contains("S PASS, P PASS, H PASS, B PASS, V1 PASS | PASS |"), "{page}");
    // the TOTAL line is the same as for a table at the floor
    let line = |p: &str, k: &str| p.lines().find(|l| l.starts_with(k)).unwrap().to_string();
    assert_eq!(line(&page, "| TOTAL"), line(&page_v1(&at, true, Some(S90::At(0.082))), "| TOTAL"));
    assert_eq!(line(&page, "| V1 rank"), line(&page_v1(&at, true, Some(S90::At(0.082))), "| V1 rank"));
    // V1 FAIL under the floor: FAIL, not "under the size floor"
    let fail = page_v1(&under, false, Some(S90::At(0.082)));
    assert!(fail.contains("V1 FAIL | FAIL |"), "{fail}");
    let page = page_for(&under, vec![]);
    // the B row of cut 2011: the label, and it is not counted (2 ok cells of 2)
    assert!(page.contains("seen 2026-12-02; not a cut of the table; not counted"), "{page}");
    assert!(page.contains("| B bands | the T1 band rule in at least 80% of the cells of the cuts of the table (cut 2011 is printed, marked \"seen 2026-12-02\", and not counted: 1 cells) | 2 of 2 cells | PASS |"), "{page}");
    // V2 and V3 on their own lines, outside the TOTAL
    assert!(page.contains("- V2 (low bound;") && page.contains("- V3 (high bound; against free cash flow yield;"), "{page}");
    // N and its source
    assert!(page.contains("Placebo runs N = 30") && page.contains("N from the N run of amendment 2"), "{page}");
    assert!(!page.contains("NEW LOG KEY"), "{page}");
}

#[test]
fn the_page_at_the_floor_prints_the_v1_row_as_a_verdict_and_a_new_key_is_loud() {
    let page = page_for(&[(2012, 1411), (2013, 1433), (2014, 1337), (2015, 1282)], vec!["old-blob".into()]);
    assert!(page.contains("Floor line: each of the 4 blind cuts (start years 2012 to 2015) has 1282 names or more"), "{page}");
    assert!(page.contains("| V1 rank (the two upper thirds, 1-year excess return, 3 Newey-West lags) |"), "{page}");
    assert!(page.contains("both exit bounds give the same verdict"), "{page}");
    assert!(page.contains("!!! NEW LOG KEY: the design file was EDITED since an earlier read of these cuts (earlier blob old-blob). This read has the new key abc123."), "{page}");
    assert!(page.contains("LOG KEY of this read: design file blob abc123."), "{page}");
    assert!(page.contains("The model uses the default beta in all years (`run_model` gives no market index), so the beta is the same in the seen and the blind years."), "{page}");
}

#[test]
fn the_first_lines_hold_the_design_items() {
    let mut counts = counts_of(&[(2012, 1000), (2013, 2000)]);
    counts[0].left.insert(Left::ModelRefused, 150);
    counts[0].ew_by_third = [30, 30, 30];
    counts[1].left.insert(Left::ModelRefused, 340);
    counts[1].ew_by_third = [100, 20, 0];
    let t = first_lines_v6(&counts);
    for needle in [
        "DESIGN VERSION 6: the fourth change after a seen result",
        "The count of variants of the family is 4",
        "The B row of cut 2011 was seen on 2026-12-02",
        "Disclosure 1",
        "Disclosure 2",
        "the two upper float thirds of each cut",
        "A V1 pass shows information, not size",
        "2012: 15.0 % refused by rule (c) (equity-weight refusals alone: 9.0 %); 2013: 17.0 % refused by rule (c) (equity-weight refusals alone: 6.0 %). The share depends on the table of the cut",
        "The single-panel power cells at 1,283 and 1,282 names are noise and are not read; the power of record is the mean over 10 panels (amendment 2)",
        "The rule text of amendment 1 says 1,288",
    ] {
        assert!(t.contains(needle), "the first lines miss '{needle}':\n{t}");
    }
    // the same lines head the page
    let uppers = [(2012, 1411), (2013, 1433), (2014, 1337), (2015, 1282)];
    assert!(page_for(&uppers, vec![]).contains(&first_lines_v6(&counts_of(&uppers))));
    // the F7 sentence is in the limits of the read page
    assert!(page_for(&uppers, vec![]).contains("The F7 fallback can take a count kind with a price spike as the neighbour; this is a conservative choice (it flags more, not less)."));
}

// ---------------------------------------------------------------------------------------------
// Row 19: S, the universe from the CIK list
// ---------------------------------------------------------------------------------------------

#[test]
fn the_universe_is_the_cik_list_and_holds_the_company_with_no_ticker_and_no_price_file() {
    let p = |y: i32, cik: u64| Point { start_year: y, cik, f: format!("{y}-02-20"), t0: String::new(), t1: String::new(), t1_rule: String::new(), float_t0: 1.0 };
    // CIK 1 is a ticker of the store now and has a price file; CIKs 2 and 3 left (no ticker, no price file)
    let pts: Vec<Point> = BLIND_CUTS.iter().flat_map(|y| [p(*y, 1), p(*y, 2), p(*y, 3)]).collect();
    let rows = universe_rows(&pts, &|c| c == 1, &|c| c == 1);
    assert_eq!(rows.len(), 4);
    for r in &rows {
        assert_eq!((r.candidates, r.no_ticker, r.no_price_file), (3, 2, 2), "{r:?}");
    }
    assert!(s_pass(&rows, true));
    // a universe of tickers of today only: no company that left, S fails
    let today: Vec<Point> = pts.iter().filter(|x| x.cik == 1).cloned().collect();
    let rows = universe_rows(&today, &|c| c == 1, &|c| c == 1);
    assert_eq!(rows[0].candidates, 1);
    assert!(!s_pass(&rows, true));
    // a cut of the table is missing: S does not pass
    assert!(!s_pass(&universe_rows(&pts[..9], &|c| c == 1, &|c| c == 1), true));
}

// ---------------------------------------------------------------------------------------------
// The whole chain on one fixture company: rows 15 and 18
// ---------------------------------------------------------------------------------------------

struct Chain {
    inputs: Vec<super::walkforward::CompanyInput>,
    tables: BTreeMap<i32, super::walkforward::CutTable>,
    dir: PathBuf,
}

/// 44 companies of the synthetic facts and the subject (the last): the table of the cut 2016 and the subject's observation at
/// f = 2017-02-20. `later`: facts filed after f with other values (the poison).
fn chain(later: Option<(f64, f64)>) -> Chain {
    chain_with(later, None, false)
}

/// `truncate_at`: every company's facts filed after this date are dropped BEFORE the inputs and the tables are made (the truncation of part
/// P). `redate`: the subject's amendment filed on 2017-06-01 (after f) is dated 2017-01-15 (before f): a run that reads a fact filed after f.
fn chain_with(later: Option<(f64, f64)>, truncate_at: Option<&str>, redate: bool) -> Chain {
    let dir = temp("chain");
    let reg = Registry::embedded().unwrap();
    let cuts = [2016];
    let cut = |f: mapcheck::facts::CompanyFacts| match truncate_at {
        Some(d) => f.filed_up_to(d),
        None => f,
    };
    let mut inputs: Vec<super::walkforward::CompanyInput> = (1..45)
        .map(|k| {
            let f: mapcheck::facts::CompanyFacts = serde_json::from_str(&synthetic_facts(k, 0.3, None)).unwrap();
            wf::company_of_facts(&reg, &dir, &format!("T{k}"), &cut(f), &cuts, &[], None)
        })
        .collect();
    let text = synthetic_facts(0, 0.3, later);
    let text = if redate { text.replace("2017-06-01", "2017-01-15") } else { text };
    let subject: mapcheck::facts::CompanyFacts = serde_json::from_str(&text).unwrap();
    inputs.push(wf::company_of_facts(&reg, &dir, "T0", &cut(subject), &cuts, &[], None));
    let tables = wf::tables_of(&inputs, &cuts);
    Chain { inputs, tables, dir }
}

fn fixture_point() -> Point {
    Point { start_year: 2017, cik: 1, f: "2017-02-20".into(), t0: "2016-06-30".into(), t1: "2017-06-30".into(), t1_rule: "next_float".into(), float_t0: 3.0e9 }
}

/// The signal of the subject for the proxy rows given; `cut_f`: the date up to which the proxy rows are read.
fn signal_with(ch: &Chain, rows: &[FloatRow], cut_f: &str) -> (Option<Left>, Option<Signal>) {
    let rules = Rules::default();
    let rules_no_price = Rules { equity_weight_one: true, ..Rules::default() };
    let env = ModelEnv { tables: &ch.tables, rules: &rules, rules_no_price: &rules_no_price, curves: None };
    let meta = Meta { filings: Some(wf_float::tests::listed_filings()), old_listed: true, listed_now: false, rows: rows.to_vec(), company: Some(ch.inputs.len() - 1), prices: Vec::new() };
    let (left, _, sig) = wf_float::outcome_full(&fixture_point(), Some(&meta), &ch.inputs, &env, cut_f);
    (left, sig)
}

/// Three float dates of the subject. The 10-K of f (2017-02-20) shows the float of t0 = 2016-06-30 (price 30), the first row of the company
/// (so a later row can reach it only by the one-neighbour rule `price_jump`, 30 times). The next float date t1 = 2017-06-30 (filed
/// 2018-02-20) is 33, t2 = 2018-06-30 is 36.3.
fn chain_rows() -> Vec<FloatRow> {
    vec![frow("2016-06-30", "2017-02-20", 1e8, 30.0), frow("2017-06-30", "2018-02-20", 1e8, 33.0), frow("2018-06-30", "2019-02-20", 1e8, 36.3)]
}

#[test]
fn the_whole_chain_is_point_in_time_the_signal_uses_what_is_public_at_f_and_the_return_what_starts_at_t1() {
    let ch = chain(None);
    let rows = chain_rows();
    let (left, sig) = signal_with(&ch, &rows, "2017-02-20");
    assert_eq!(left, None);
    let sig = sig.expect("a signal");
    assert!(sig.ratio.is_finite() && sig.ratio > 0.0);
    // the return: t1 = 2017-06-30 (33) to t2 = 2018-06-30 (36.3): +10%
    assert!(matches!(return_of(&rows, "2017-06-30", 1), Ret::Value(r) if approx(r, 0.1)));

    // (1) poison on the decision side: every row filed after f and every fact filed after f changes; the signal and the decision stay.
    let poison_rows = poison_rows_after(&rows, "2017-02-20", POISON_ROWS);
    assert!(approx(poison_rows[1].proxy[0].as_ref().unwrap().price, 33.0 * POISON_ROWS) && poison_rows[0].proxy[0].as_ref().unwrap().price == 30.0);
    let ch_poison = chain(Some((1000.0, 1000.0)));
    let (left_p, sig_p) = signal_with(&ch_poison, &poison_rows, "2017-02-20");
    assert_eq!((left, sig.ratio.to_bits()), (left_p, sig_p.expect("a signal").ratio.to_bits()), "a fact or a proxy filed after f moved the signal");
    // the truncation: the rows filed after f dropped give the same
    let (left_t, sig_t) = signal_with(&ch, &truncate_rows_at(&rows, "2017-02-20"), "2017-02-20");
    assert_eq!((left_t, sig_t.map(|s| s.ratio.to_bits())), (left, Some(sig.ratio.to_bits())));
    // the cut taken away (the rows read up to a later date) lets the poison in: the signal moves
    let (_, leaky) = signal_with(&ch_poison, &poison_rows, "9999-12-31");
    assert_ne!(leaky.map(|s| s.ratio.to_bits()), Some(sig.ratio.to_bits()), "the poison did not move a leaky run: the check cannot fail");

    // (2) the return reads no row before t1: every row with a float date before t1 (t0) is changed; the return stays.
    let mut early = rows.clone();
    for r in early.iter_mut().filter(|r| r.end.as_str() < "2017-06-30") {
        for p in r.proxy.iter_mut().flatten() {
            p.price *= 77.0;
            p.raw *= 77.0;
        }
    }
    assert_eq!(return_of(&early, "2017-06-30", 1), return_of(&rows, "2017-06-30", 1));
    // and a row from t1 on does move it
    let mut late = rows.clone();
    late[2].proxy[0].as_mut().unwrap().price *= 2.0;
    late[2].proxy[2].as_mut().unwrap().price *= 2.0;
    assert_ne!(return_of(&late, "2017-06-30", 1), return_of(&rows, "2017-06-30", 1));
    let _ = std::fs::remove_dir_all(&ch.dir);
    let _ = std::fs::remove_dir_all(&ch_poison.dir);
}

/// G2: part P and the truncation run reach the share counts. A count filed after f, in a row that was filed on or before f, is poisoned by
/// the poison run and dropped by the truncation run, and neither changes the decision at f; a leak (f read as later) sees it.
#[test]
fn a_share_count_filed_after_f_in_an_earlier_row_is_poisoned_and_truncated_and_moves_nothing_at_f() {
    let mut r = frow("2016-06-30", "2017-02-20", 1e8, 30.0);
    r.proxy = [None, Some(Proxy { shares: 1e8, date: "2016-06-30".into(), filed: "2017-08-01".into(), raw: 33.0, price: 33.0, flags: vec![] }), None];
    let rows = [r];
    let (f, t0) = ("2017-02-20", "2016-06-30");
    let poisoned = poison_rows_after(&rows, f, POISON_ROWS);
    assert!(approx(poisoned[0].proxy[1].as_ref().unwrap().price, 33.0 * POISON_ROWS));
    let truncated = truncate_rows_at(&rows, f);
    assert!(truncated[0].proxy[1].is_none() && truncated.len() == 1);
    for (name, rs) in [("clean", &rows[..]), ("poisoned", &poisoned[..]), ("truncated", &truncated[..])] {
        assert_eq!(wf_float::proxy_at(rs, t0, f), wf_float::ProxyState::NoCount, "{name}");
    }
    // the check can fail: a run that reads up to the filing day of the count sees the count, and its poison moves the price
    assert_eq!(wf_float::proxy_at(&rows, t0, "2017-08-01"), wf_float::ProxyState::Clean(33.0));
    assert_eq!(wf_float::proxy_at(&poisoned, t0, "2017-08-01"), wf_float::ProxyState::Clean(33.0 * POISON_ROWS));
}

#[test]
fn part_p_passes_with_the_cut_and_fails_without_it_and_with_a_leaking_run() {
    let ch = chain(None);
    let rows = chain_rows();
    let p = fixture_point();
    let sig_of = |left: Option<Left>, s: Option<Signal>| Sig { cik: p.cik, start_year: p.start_year, left, why: None, signal: s };
    let (l0, s0) = signal_with(&ch, &rows, &p.f);
    let ch_poison = chain(Some((1000.0, 1000.0)));
    let poisoned = poison_rows_after(&rows, &p.f, POISON_ROWS);
    let (l1, s1) = signal_with(&ch_poison, &poisoned, &p.f);
    let clean = [sig_of(l0, s0)];
    // the harness with the cut: the same points
    assert!(compare_sigs(&clean, &[sig_of(l1, s1)]).is_empty());
    assert!(p_result(1, 1, vec![]).pass());
    // the harness with the cut removed: the signal moves, and P fails
    let (l2, s2) = signal_with(&ch_poison, &poisoned, "9999-12-31");
    let diffs = compare_sigs(&clean, &[sig_of(l2, s2)]);
    assert_eq!(diffs, ["point CIK 1 start year 2017"]);
    assert!(!p_result(1, 1, diffs).pass());
    // a different number of points fails
    assert_eq!(compare_sigs(&clean, &[]).len(), 1);
    let _ = std::fs::remove_dir_all(&ch.dir);
    let _ = std::fs::remove_dir_all(&ch_poison.dir);
}

/// The truncation check of part P (item H): the whole chain on the INPUT cut at f (facts and float rows filed after f dropped before the
/// inputs and the tables are made, the flags set again) against the whole chain on the full input. The full input holds absurd facts and rows
/// filed after f.
#[test]
fn the_truncation_check_cuts_the_input_passes_on_the_clean_chain_and_fails_when_a_leak_is_planted() {
    let p = fixture_point();
    let sig = |ch: &Chain, rows: &[FloatRow], cut_f: &str| {
        let (left, s) = signal_with(ch, rows, cut_f);
        Sig { cik: p.cik, start_year: p.start_year, left, why: None, signal: s }
    };
    // the full input: facts filed after f times 1,000 (the FY2017 10-K and the amendment of FY2016), rows filed after f times 40
    let full_rows = poison_rows_after(&chain_rows(), &p.f, POISON_ROWS);
    let ch_full = chain(Some((1000.0, 1000.0)));
    // the truncated input: the same, cut at f before the chain; the scale flags are set again (as `load` does)
    let mut cut_rows = truncate_rows_at(&full_rows, &p.f);
    super::float_proxy::apply_flags(&mut cut_rows);
    assert_eq!(cut_rows.len(), 1);
    let ch_cut = chain_with(Some((1000.0, 1000.0)), Some(&p.f), false);
    let truncated = |_: usize| sig(&ch_cut, &cut_rows, &p.f);
    // the clean chain: the same signal, bit for bit
    let clean = |_: usize| sig(&ch_full, &full_rows, &p.f);
    assert!(clean(0).signal.is_some(), "the fixture point has a signal");
    assert_eq!(truncation_differences(std::slice::from_ref(&p), &clean, &truncated), Vec::<String>::new());
    // a leak of a row filed after f (the rows are read up to a later date): the signal moves, P fails
    let row_leak = |_: usize| sig(&ch_full, &full_rows, "9999-12-31");
    assert_eq!(truncation_differences(std::slice::from_ref(&p), &row_leak, &truncated), ["point CIK 1 start year 2017"]);
    // a leak of a fact filed after f (the amendment of 2017-06-01 read as if it was public before f): the signal moves, P fails
    let ch_fact_leak = chain_with(Some((1000.0, 1000.0)), None, true);
    let fact_leak = |_: usize| sig(&ch_fact_leak, &full_rows, &p.f);
    assert_eq!(truncation_differences(std::slice::from_ref(&p), &fact_leak, &truncated), ["point CIK 1 start year 2017"]);
    for c in [&ch_full, &ch_cut, &ch_fact_leak] {
        let _ = std::fs::remove_dir_all(&c.dir);
    }
}

// ---------------------------------------------------------------------------------------------
// Rows 14, 20 and 22: the guard, `--counts-only`, the command on a fixture store, determinism
// ---------------------------------------------------------------------------------------------

/// A repo folder with the version 6 design file (and the version 5 one).
fn repo_with_design(name: &str, v6_text: &str) -> PathBuf {
    let repo = temp(name);
    std::fs::create_dir_all(repo.join("analysis/priors")).unwrap();
    std::fs::write(repo.join(wf_float::DESIGN_V6), v6_text).unwrap();
    std::fs::write(repo.join(wf::DESIGN_FILE), "design version 5 text\n").unwrap();
    repo
}

/// The logged read with the fixture policy (a tiny store: the cuts file, N and RECORD_N rules of the real read do not apply).
fn fx(repo: &Path, args: &[String]) -> Result<(), super::DcfError> {
    wf_float::run_v6_with(repo, args, wf_float::ReadPolicy { strict: false, record_n: None, record_s90: None })
}

fn blob_of(repo: &Path, file: &str) -> String {
    wf::git(repo, &["hash-object", &repo.join(file).to_string_lossy()]).unwrap()
}

fn tiny_list(dir: &Path) -> PathBuf {
    let list = dir.join("cuts.csv");
    std::fs::write(&list, "start_year,cik,f,t0,t1,t1_rule,float_t0\n2013,1,2013-02-20,2012-06-30,2013-06-30,next_float,100\n2014,1,2014-02-20,2013-06-30,2014-06-30,next_float,100\n").unwrap();
    list
}

#[test]
fn the_blind_read_is_logged_with_the_v6_design_blob_refused_a_second_time_and_an_edit_is_a_new_key() {
    let repo = repo_with_design("guard", "design v6 text\n");
    let list = tiny_list(&repo);
    let args = a(&["--version6", "--blind-read-of-record", "--placebo-runs", "5", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()]);
    // the first read passes the guard and is logged (it then fails on the missing store)
    let e = fx(&repo, &args).unwrap_err().to_string();
    assert!(!e.contains("second read"), "{e}");
    let log = std::fs::read_to_string(repo.join(wf::BLIND_READ_LOG)).unwrap();
    assert_eq!(log.lines().count(), 2, "{log}");
    let line: Vec<&str> = log.lines().nth(1).unwrap().split('\t').collect();
    assert_eq!(line[1], "2013,2014");
    assert_eq!(line[2], blob_of(&repo, wf_float::DESIGN_V6), "the key is the blob of the version 6 design file");
    assert_ne!(line[2], blob_of(&repo, wf::DESIGN_FILE));
    // the second read is refused, also after the version 5 file was edited (it is not the key)
    assert!(fx(&repo, &args).unwrap_err().to_string().contains("a second read is refused"));
    std::fs::write(repo.join(wf::DESIGN_FILE), "design version 5 text, edited\n").unwrap();
    assert!(fx(&repo, &args).unwrap_err().to_string().contains("a second read is refused"));
    // an edit of the version 6 design file is a new key: a new read, and the guard says which earlier blobs the log holds
    let old = blob_of(&repo, wf_float::DESIGN_V6);
    std::fs::write(repo.join(wf_float::DESIGN_V6), "design v6 text, edited\n").unwrap();
    assert!(!fx(&repo, &args).unwrap_err().to_string().contains("second read"));
    let key = wf::record_blind_read_for(&repo, wf_float::DESIGN_V6, &[2020]).unwrap();
    assert!(key.other_blobs.is_empty());
    let key2 = wf::record_blind_read_for(&repo, wf_float::DESIGN_V6, &[2013, 2014]);
    assert!(key2.unwrap_err().to_string().contains("second read"));
    std::fs::write(repo.join(wf_float::DESIGN_V6), "design v6 text, edited again\n").unwrap();
    let key3 = wf::record_blind_read_for(&repo, wf_float::DESIGN_V6, &[2013, 2014]).unwrap();
    assert_eq!(key3.other_blobs.len(), 2);
    assert!(key3.other_blobs.contains(&old));
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn the_read_needs_n_and_the_blind_list_and_is_refused_before_the_store_and_before_the_log() {
    let repo = repo_with_design("needs-n", "design v6 text\n");
    let list = tiny_list(&repo);
    let base = ["--version6", "--blind-read-of-record", "--cache", "/nonexistent", "--cuts-file"];
    let with = |extra: &[&str]| {
        let mut v = a(&base);
        v.push(list.to_string_lossy().to_string());
        v.extend(a(extra));
        v
    };
    // no N: refused, with no default, and no log line
    let e = wf_float::run_v6(&repo, &with(&[])).unwrap_err().to_string();
    assert!(e.contains("--placebo-runs N") && e.contains("no default") && e.contains("N from the N run of amendment 2"), "{e}");
    assert!(!repo.join(wf::BLIND_READ_LOG).exists());
    for bad in [["--placebo-runs", "x"], ["--placebo-runs", "1"]] {
        assert!(wf_float::run_v6(&repo, &with(&bad)).is_err());
    }
    assert!(!repo.join(wf::BLIND_READ_LOG).exists());
    // --counts-only computes no placebo
    let e = wf_float::run_v6(&repo, &a(&["--version6", "--counts-only", "--placebo-runs", "5", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()])).unwrap_err().to_string();
    assert!(e.contains("--counts-only computes no placebo"), "{e}");
    // a seen start year in the list: the blind read is refused (version 6 never judges the seen years), before the log
    let seen = repo.join("seen.csv");
    std::fs::write(&seen, "start_year,cik,f,t0,t1,t1_rule,float_t0\n2018,1,2018-02-20,2017-06-30,2018-06-30,next_float,100\n").unwrap();
    let e = fx(&repo, &a(&["--version6", "--blind-read-of-record", "--placebo-runs", "5", "--cache", "/nonexistent", "--cuts-file", &seen.to_string_lossy()])).unwrap_err().to_string();
    assert!(e.contains("blind start years only"), "{e}");
    assert!(!repo.join(wf::BLIND_READ_LOG).exists());
    // neither flag: refused
    let e = wf_float::run_v6(&repo, &a(&["--version6", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()])).unwrap_err().to_string();
    assert!(e.contains(wf_float::REFUSAL), "{e}");
    let _ = std::fs::remove_dir_all(&repo);
}

/// QA part 2, item 3: the logged read takes exactly the start years 2011 to 2015.
#[test]
fn the_logged_read_takes_exactly_the_years_2011_to_2015() {
    assert!(wf_float::check_read_years(&[2011, 2012, 2013, 2014, 2015]).is_ok());
    assert!(wf_float::check_read_years(&[2015, 2011, 2012, 2012, 2013, 2014]).is_ok(), "order and repeats do not matter");
    assert!(wf_float::check_read_years(&[2012, 2013, 2014, 2015]).is_err(), "a subset");
    assert!(wf_float::check_read_years(&[2011, 2012, 2013, 2014]).is_err(), "a subset");
    assert!(wf_float::check_read_years(&[2010, 2011, 2012, 2013, 2014, 2015]).is_err(), "a superset");
    assert!(wf_float::check_read_years(&[2011, 2012, 2013, 2014, 2015, 2016]).is_err(), "a set with 2016");
    assert!(wf_float::check_read_years(&[2012, 2013, 2014, 2015, 2016]).is_err(), "a set with 2016");
    assert!(wf_float::check_read_years(&[]).is_err());
}

/// QA part 2, item 4: `--placebo-runs` is on the grid and is the N of the N run.
#[test]
fn the_logged_read_needs_n_on_the_grid_and_equal_to_record_n() {
    for n in [500, 1_000, 2_000, 3_000, 5_000] {
        assert!(wf_float::check_n_on_grid(n).is_ok(), "{n}");
    }
    for n in [0, 2, 499, 501, 1_500, 5_001, 10_000] {
        assert!(wf_float::check_n_on_grid(n).is_err(), "{n}");
    }
    assert!(wf_float::check_record_n(1_000, Some(1_000)).is_ok());
    assert!(wf_float::check_record_n(1_000, Some(2_000)).unwrap_err().to_string().contains("differs from RECORD_N 2000"));
    assert!(wf_float::check_record_n(1_000, None).unwrap_err().to_string().contains("RECORD_N is not set"));
    // the record values of G-C: N = 5,000 of the N run, s90 = 0.083 (3 decimals) of the K-panel run at 790 x 4
    assert_eq!(RECORD_N, Some(5_000));
    assert_eq!(RECORD_S90, Some(S90::At(0.083)));
    assert!(wf_float::check_record_s90(Some(S90::At(0.082))).is_ok());
    assert!(wf_float::check_record_s90(None).unwrap_err().to_string().contains("RECORD_S90 is not set"));
    let repo = repo_with_design("record-n", "design v6 text\n");
    let list = repo.join("years.csv");
    let rows: String = [2011, 2012, 2013, 2014, 2015].iter().map(|y| format!("{y},1,{y}-02-20,{}-06-30,{y}-06-30,next_float,100\n", y - 1)).collect();
    std::fs::write(&list, format!("start_year,cik,f,t0,t1,t1_rule,float_t0\n{rows}")).unwrap();
    let run = |n: &str| wf_float::run_v6(&repo, &a(&["--version6", "--blind-read-of-record", "--placebo-runs", n, "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()])).unwrap_err().to_string();
    assert!(run("501").contains("not on the grid"));
    assert!(run("1000").contains("--placebo-runs 1000 differs from RECORD_N 5000"));
    assert!(!repo.join(wf::BLIND_READ_LOG).exists(), "a refused read wrote the log");
    // a cuts file with the wrong years is refused before the log, with N on the grid and RECORD_N set in the policy
    let policy = wf_float::ReadPolicy { strict: true, record_n: Some(1_000), record_s90: Some(S90::At(0.082)) };
    let e = wf_float::run_v6_with(&repo, &a(&["--version6", "--blind-read-of-record", "--placebo-runs", "1000", "--cache", "/nonexistent", "--cuts-file", &tiny_list(&repo).to_string_lossy()]), policy).unwrap_err().to_string();
    assert!(e.contains("exactly the start years"), "{e}");
    assert!(!repo.join(wf::BLIND_READ_LOG).exists());
    // RECORD_S90 not set: refused before the log, with the other guards met
    let no_s90 = wf_float::ReadPolicy { strict: true, record_n: Some(1_000), record_s90: None };
    let e = wf_float::run_v6_with(&repo, &a(&["--version6", "--blind-read-of-record", "--placebo-runs", "1000", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()]), no_s90).unwrap_err().to_string();
    assert!(e.contains("RECORD_S90 is not set"), "{e}");
    assert!(!repo.join(wf::BLIND_READ_LOG).exists(), "a refused read wrote the log");
    // the right years and N pass the guards: the read is logged and then fails on the missing store
    let e = wf_float::run_v6_with(&repo, &a(&["--version6", "--blind-read-of-record", "--placebo-runs", "1000", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()]), policy).unwrap_err().to_string();
    assert!(!e.contains("exactly the start years") && !e.contains("RECORD_N") && !e.contains("grid"), "{e}");
    assert!(repo.join(wf::BLIND_READ_LOG).exists());
    let _ = std::fs::remove_dir_all(&repo);
}

/// Guard (item G): a read under the same design blob that shares ANY start year with an earlier read is refused; a new blob is a new key.
#[test]
fn the_guard_refuses_any_shared_start_year_under_the_same_blob_and_a_new_blob_is_a_new_key() {
    let repo = repo_with_design("guard-overlap", "design v6 text\n");
    let d = wf_float::DESIGN_V6;
    let log_lines = || std::fs::read_to_string(repo.join(wf::BLIND_READ_LOG)).unwrap().lines().count();
    wf::record_blind_read_for(&repo, d, &[2012, 2013, 2014, 2015]).unwrap();
    assert_eq!(log_lines(), 2);
    for shared in [&[2012, 2013, 2014][..], &[2015][..], &[2011, 2012][..], &[2012, 2013, 2014, 2015][..]] {
        let e = wf::record_blind_read_for(&repo, d, shared).unwrap_err().to_string();
        assert!(e.contains("second read is refused"), "{shared:?}: {e}");
        assert_eq!(log_lines(), 2, "a refused read wrote a log line");
    }
    // a year that is not in the log is a new read under the same blob
    assert!(wf::record_blind_read_for(&repo, d, &[2016]).is_ok());
    assert_eq!(log_lines(), 3);
    // a different blob (the design file edited) is a new key, also for the same years
    std::fs::write(repo.join(d), "design v6 text, edited\n").unwrap();
    let key = wf::record_blind_read_for(&repo, d, &[2012, 2013, 2014]).unwrap();
    assert_eq!(key.other_blobs.len(), 0, "the earlier blob has the list 2012 to 2015, not the same list");
    assert!(wf::record_blind_read_for(&repo, d, &[2015]).is_ok(), "the new blob has 2012 to 2014; 2015 is free under it");
    assert!(wf::record_blind_read_for(&repo, d, &[2015]).is_err());
    let _ = std::fs::remove_dir_all(&repo);
}

const SUBS: &str = r#"{"exchanges":[],"filings":{"recent":{"form":["8-A12B","10-K"],"filingDate":["2005-01-01","2015-02-20"],"items":["",""]},"files":[]}}"#;

/// The price of company `k` at the float date of the year `y` (June 30): a fixed random walk.
fn fx_price(k: usize, y: i32) -> f64 {
    let mut st = (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut price = 25.0 + 30.0 * (lcg(&mut st) + 0.5);
    for _ in 2008..y {
        price *= 1.0 + 0.1 + 0.3 * lcg(&mut st);
    }
    price
}

/// A store of `n` companies that have left (facts by CIK, a listing sign, no ticker folder), with the float facts of the 10-K of each
/// fiscal year 2008 to 2016, and the candidate list for the start years 2013 to 2015. Returns the list path.
fn fixture_store(dir: &Path, n: usize) -> PathBuf {
    std::fs::create_dir_all(dir.join("_corporate")).unwrap();
    std::fs::write(dir.join("_corporate").join("splits.csv"), "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check,source,status,ex_date_estimated\n").unwrap();
    let mut list = String::from("start_year,cik,f,t0,t1,t1_rule,float_t0\n");
    for k in 1..=n {
        let cik = 1000 + k as u64;
        let mut v: serde_json::Value = serde_json::from_str(&synthetic_facts(k, 0.3, None)).unwrap();
        v["cik"] = serde_json::json!(cik);
        let mut float = Vec::new();
        let mut cover = Vec::new();
        for y in 2008..=2016 {
            let accn = format!("a-{k}-{y}");
            float.push(serde_json::json!({"end": format!("{y}-06-30"), "val": 1e8 * fx_price(k, y), "form": "10-K", "filed": format!("{}-02-20", y + 1), "accn": accn}));
            cover.push(serde_json::json!({"end": format!("{}-02-10", y + 1), "val": 1e8, "form": "10-K", "filed": format!("{}-02-20", y + 1), "accn": accn}));
        }
        v["facts"]["dei"] = serde_json::json!({"EntityPublicFloat": {"units": {"USD": float}}, "EntityCommonStockSharesOutstanding": {"units": {"shares": cover}}});
        gz(&crate::market::universe_facts::facts_path(dir, cik), &v.to_string());
        gz(&crate::market::universe_facts::subs_path(dir, cik), SUBS);
        for y in 2013..=2015 {
            list.push_str(&format!("{y},{cik},{y}-02-20,{}-06-30,{y}-06-30,next_float,{}\n", y - 1, 1e8 * fx_price(k, y - 1)));
        }
    }
    let path = dir.join("cuts.csv");
    std::fs::write(&path, list).unwrap();
    path
}

const FORBIDDEN: [&str; 9] = ["V1", "V2", "V3", "placebo", "Spearman", "poison", "TOTAL", "| B ", "rank correlation"];

#[test]
fn counts_only_on_the_fixture_store_computes_nothing_of_b_h_p_or_v() {
    let dir = temp("counts-only");
    let list = fixture_store(&dir, 45);
    let repo = repo_with_design("counts-only-repo", "design v6 text\n");
    let out = dir.join("page.md");
    let (e0, h0) = (wf::EVAL_CALLS.with(|c| c.get()), HARNESS_CALLS.with(|c| c.get()));
    let args = a(&["--version6", "--counts-only", "--cache", &dir.to_string_lossy(), "--cuts-file", &list.to_string_lossy(), "--out", &out.to_string_lossy()]);
    fx(&repo, &args).unwrap();
    assert_eq!(wf::EVAL_CALLS.with(|c| c.get()), e0, "the counts path called evaluate");
    assert_eq!(HARNESS_CALLS.with(|c| c.get()), h0, "the counts path called a statistic of the harness");
    assert!(!repo.join(wf::BLIND_READ_LOG).exists(), "the counts path wrote the log");
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(page.contains("| candidates (one point for each CIK) | 45 | 45 | 45 |"), "{page}");
    // the points have a model: a start year with 30 selected points of 45
    assert!(page.contains("| with a proxy (all four rules) |"), "{page}");
    for w in FORBIDDEN {
        assert!(!page.contains(w), "the page has '{w}':\n{page}");
    }
    // the counters work: one call of each moves them
    let _ = wf::evaluate(&[], &[2013], 2);
    assert_eq!(wf::EVAL_CALLS.with(|c| c.get()), e0 + 1);
    let _ = describe_v1(&[], &[2013]);
    assert_eq!(HARNESS_CALLS.with(|c| c.get()), h0 + 1);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&repo);
}

/// The whole read on a fixture store: the logged read, the page, and determinism (two repos, the same store: the same bytes except the
/// run time lines).
#[test]
fn the_blind_read_on_a_fixture_store_gives_a_page_and_the_same_bytes_twice() {
    let dir = temp("full");
    let list = fixture_store(&dir, 45);
    let run = |name: &str| {
        let repo = repo_with_design(name, "design v6 text\n");
        let out = repo.join("page.md");
        let args = a(&["--version6", "--blind-read-of-record", "--placebo-runs", "20", "--cache", &dir.to_string_lossy(), "--cuts-file", &list.to_string_lossy(), "--out", &out.to_string_lossy()]);
        fx(&repo, &args).unwrap();
        let log = std::fs::read_to_string(repo.join(wf::BLIND_READ_LOG)).unwrap();
        assert_eq!(log.lines().count(), 2, "{log}");
        assert_eq!(log.lines().nth(1).unwrap().split('\t').nth(2).unwrap(), blob_of(&repo, wf_float::DESIGN_V6));
        // a second read in the same repo is refused, before the store: no page file is written and the log line count is unchanged
        let out2 = repo.join("page2.md");
        let args2 = a(&["--version6", "--blind-read-of-record", "--placebo-runs", "20", "--cache", &dir.to_string_lossy(), "--cuts-file", &list.to_string_lossy(), "--out", &out2.to_string_lossy()]);
        assert!(fx(&repo, &args2).unwrap_err().to_string().contains("a second read is refused"));
        assert!(!out2.exists(), "a refused second read wrote a page file");
        assert_eq!(std::fs::read_to_string(repo.join(wf::BLIND_READ_LOG)).unwrap().lines().count(), 2, "a refused second read changed the log");
        let page = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_dir_all(&repo);
        page
    };
    let page = run("full-a");
    assert!(page.starts_with("# Version 6 float table: the blind read of record"), "{page}");
    assert!(page.contains("Placebo runs N = 20") && page.contains("N from the N run of amendment 2"), "{page}");
    assert!(page.contains("| S survivorship |") && page.contains("| P point in time |") && page.contains("| H placebo |") && page.contains("| B bands |") && page.contains("| TOTAL |"), "{page}");
    // 45 names a cut: far under the floor of 1,282: a fact of size, the read still has its verdicts
    assert!(page.contains("Floor line: under the size floor (a fact of size;"), "{page}");
    assert!(!page.split("\n---\n").next().unwrap().contains("it does not decide"), "{page}");
    // the universe is the CIK list: 45 candidates in each of the 3 cuts, none a ticker now
    assert!(page.contains("2013: 45 candidates, 45 not a ticker now (100.0%), 45 with no price file"), "{page}");
    // the poison and truncation run found no difference on the fixture
    assert!(page.contains("0 differences; truncation: 0 differences | PASS |"), "{page}");
    assert!(page.contains("Control row"), "{page}");
    assert!(page.contains("## Returns and exits of the selected points (1 year)"), "{page}");
    // determinism: the same bytes except the run time line
    let strip = |t: &str| t.lines().filter(|l| !l.starts_with("Run time")).collect::<Vec<_>>().join("\n");
    assert_eq!(strip(&page), strip(&run("full-b")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_placebo_is_seeded_two_evaluations_of_the_same_points_are_the_same() {
    let v = synth_hpoints(5, 90, 9, 0.5);
    let a1 = eval_v1(&v, Bound::Low, &cut_list(5), 40);
    let a2 = eval_v1(&v, Bound::Low, &cut_list(5), 40);
    assert_eq!(a1.cut_rows, a2.cut_rows);
    assert_eq!(a1.pers_rows, a2.pers_rows);
    assert_eq!(format!("{:?}", a1.stats), format!("{:?}", a2.stats));
}

// ---------------------------------------------------------------------------------------------
// Row 17: the A-205 filter at its thresholds (`float_proxy::apply_flags`, called, not copied)
// ---------------------------------------------------------------------------------------------

/// A row with one cover count. `float` and `shares` are set directly; the raw price is float / shares.
fn arow(end: &str, float: f64, shares: f64) -> FloatRow {
    let raw = float / shares;
    let p = Proxy { shares, date: end.into(), filed: end.into(), raw, price: raw, flags: vec![] };
    FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float, float_flags: vec![], proxy: [Some(p), None, None] }
}

fn flags_of(rows: &mut [FloatRow], i: usize) -> Vec<&'static str> {
    super::float_proxy::apply_flags(rows);
    let mut f = rows[i].float_flags.clone();
    f.extend(rows[i].proxy[0].as_ref().unwrap().flags.iter().copied());
    f
}

#[test]
fn the_scale_filter_flags_each_rule_one_step_past_its_threshold_and_not_at_it() {
    // price_range: the raw price is below 0.05 or above 25,000 (shares 1e8 keep the other rules quiet)
    assert!(flags_of(&mut [arow("2013-06-30", 0.05 * 1e8, 1e8)], 0).is_empty());
    assert_eq!(flags_of(&mut [arow("2013-06-30", 0.0499 * 1e8, 1e8)], 0), ["price_range"]);
    assert!(flags_of(&mut [arow("2013-06-30", 25_000.0 * 1e8, 1e8)], 0).is_empty());
    assert_eq!(flags_of(&mut [arow("2013-06-30", 25_000.01 * 1e8, 1e8)], 0), ["price_range"]);
    // float_huge: a float above 1e14 (a flag of the row)
    assert!(flags_of(&mut [arow("2013-06-30", 1e14, 1e13)], 0).is_empty());
    assert_eq!(flags_of(&mut [arow("2013-06-30", 1.0001e14, 1e13)], 0), ["float_huge"]);
    // float_units: a float below 1e6 with more than 1e7 shares
    assert!(flags_of(&mut [arow("2013-06-30", 1e6, 2e7)], 0).is_empty() || flags_of(&mut [arow("2013-06-30", 1e6, 2e7)], 0) == ["price_range"]);
    assert!(!flags_of(&mut [arow("2013-06-30", 999_999.0, 1e7 + 1.0)], 0).is_empty());
    assert!(!flags_of(&mut [arow("2013-06-30", 999_999.0, 1e7)], 0).contains(&"float_units"));
    assert!(!flags_of(&mut [arow("2013-06-30", 1e6, 1e8)], 0).contains(&"float_units"));
    assert!(flags_of(&mut [arow("2013-06-30", 999_999.0, 1e8)], 0).contains(&"float_units"));
    // price_jump, one neighbour: the price is more than 30 times the neighbour (30 exactly is not a jump), in both directions
    let one = |x: f64| flags_of(&mut [arow("2012-06-30", 1e8, 1e7), arow("2013-06-30", x * 1e8, 1e7)], 1);
    assert!(one(30.0).is_empty(), "exactly 30 times");
    assert_eq!(one(30.1), ["price_jump"]);
    let down = |x: f64| flags_of(&mut [arow("2012-06-30", 3000.0 * 1e7, 1e7), arow("2013-06-30", x * 1e7, 1e7)], 1);
    assert!(down(100.0).is_empty(), "exactly 1/30");
    assert_eq!(down(99.9), ["price_jump"]);
    // price_jump, two neighbours: both must be more than 10 times (exactly 10 is not a jump)
    let two = |x: f64| flags_of(&mut [arow("2012-06-30", 1e8, 1e7), arow("2013-06-30", x * 1e7, 1e7), arow("2014-06-30", 1e8, 1e7)], 1);
    assert!(two(100.0).is_empty(), "exactly 10 times");
    assert_eq!(two(100.1), ["price_jump"]);
}

// ---------------------------------------------------------------------------------------------
// Items B, C, I and J of the code gate of 2026-12-03
// ---------------------------------------------------------------------------------------------

/// A git repository in a temp folder with the file `cuts.csv` (`commit`: committed).
fn git_repo_with_list(name: &str, commit: bool) -> (PathBuf, PathBuf) {
    let dir = temp(name);
    let git = |args: &[&str]| {
        let o = std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    };
    git(&["init", "-q"]);
    let file = dir.join("cuts.csv");
    std::fs::write(&file, "start_year,cik,f,t0,t1,t1_rule,float_t0\n").unwrap();
    // a first commit of another file, so that HEAD exists
    std::fs::write(dir.join("other.txt"), "x").unwrap();
    git(&["add", "other.txt"]);
    git(&["commit", "-q", "-m", "first"]);
    if commit {
        git(&["add", "cuts.csv"]);
        git(&["commit", "-q", "-m", "list"]);
    }
    (dir, file)
}

#[test]
fn s_needs_the_committed_list_and_10_percent_with_no_ticker_in_each_blind_cut() {
    let rows = |no_ticker: [usize; 4], cands: usize| BLIND_CUTS.iter().zip(no_ticker).map(|(y, n)| UniverseRow { year: *y, candidates: cands, no_ticker: n, no_price_file: 0 }).collect::<Vec<_>>();
    // exactly 10% (1 of 10) in every cut passes
    assert!(s_pass(&rows([1, 1, 1, 1], 10), true));
    // just under 10% (1 of 11) fails
    assert!(!s_pass(&rows([1, 1, 1, 1], 11), true));
    // one cut under (0 of 10) fails S although the others are far above
    assert!(!s_pass(&rows([9, 9, 0, 9], 10), true));
    assert!(!s_pass(&rows([9, 9, 9, 0], 10), true));
    // the list not committed fails S whatever the shares are
    assert!(!s_pass(&rows([9, 9, 9, 9], 10), false));
    assert!((no_ticker_share(&UniverseRow { year: 2012, candidates: 8, no_ticker: 2, no_price_file: 0 }) - 0.25).abs() < 1e-12);
}

#[test]
fn the_list_is_committed_only_if_tracked_and_unchanged_against_head() {
    let (dir, file) = git_repo_with_list("list-committed", true);
    assert!(list_is_committed(&file), "tracked and unchanged");
    // changed after the commit: fails
    std::fs::write(&file, "start_year,cik,f,t0,t1,t1_rule,float_t0\n2012,1,2012-02-20,2011-06-30,2012-06-30,next_float,1\n").unwrap();
    assert!(!list_is_committed(&file), "changed against HEAD");
    let _ = std::fs::remove_dir_all(&dir);
    // never added: fails
    let (dir, file) = git_repo_with_list("list-untracked", false);
    assert!(!list_is_committed(&file), "untracked");
    // added to the index but not committed: fails
    let o = std::process::Command::new("git").arg("-C").arg(&dir).args(["add", "cuts.csv"]).output().unwrap();
    assert!(o.status.success());
    assert!(!list_is_committed(&file), "staged, not committed");
    let _ = std::fs::remove_dir_all(&dir);
    // not a repository: fails
    let plain = temp("list-plain");
    std::fs::write(plain.join("cuts.csv"), "x").unwrap();
    assert!(!list_is_committed(&plain.join("cuts.csv")));
    let _ = std::fs::remove_dir_all(&plain);
}

const FLOOR_OK: [(i32, usize); 4] = [(2012, 1411), (2013, 1433), (2014, 1337), (2015, 1282)];

#[test]
fn the_page_prints_the_share_of_each_cut_the_fixed_sentence_and_the_committed_state() {
    let page = page_with(&FLOOR_OK, vec![], (true, true), universe_of([4, 1, 9, 10]), true, None);
    assert!(page.contains("list committed: yes; 2012: 10 candidates, 4 not a ticker now (40.0%), 6 with no price file; 2013: 10 candidates, 1 not a ticker now (10.0%)"), "{page}");
    assert!(page.contains("The 10% line is a check against a list of survivors, not a close test; the candidates come mostly from the _cik folders, so the share of companies with no ticker today is far above 10%."), "{page}");
    assert!(page.contains("| PASS |\n| P point"), "S passes at 10%:\n{page}");
    let under = page_with(&FLOOR_OK, vec![], (true, true), universe_of([4, 0, 9, 10]), true, None);
    assert!(under.contains("| S survivorship |") && under.contains("2013: 10 candidates, 0 not a ticker now (0.0%)") && under.contains("| FAIL |\n| P point"), "{under}");
    let unc = page_with(&FLOOR_OK, vec![], (true, true), universe_of([9; 4]), false, None);
    assert!(unc.contains("list committed: NO") && unc.contains("| FAIL |\n| P point"), "{unc}");
}

/// Item C: H is decided by the two exit runs like V1.
#[test]
fn h_is_decided_by_the_two_runs_both_fail_fails_one_fails_is_not_decided() {
    let nd = "not decided: the exits decide";
    let page = |h: (bool, bool)| page_with(&FLOOR_OK, vec![], h, universe_of([4; 4]), true, None);
    // both pass: H PASS, V1 is read
    let both = page((true, true));
    assert!(both.contains("| H placebo |") && both.contains("| PASS |\n| B bands"), "{both}");
    assert!(both.contains("| V1 rank (the two upper thirds"), "{both}");
    assert!(!both.contains("STOPPED AFTER H"), "{both}");
    // both fail: H FAIL, V1 FAIL (not read), TOTAL FAIL
    let fail = page((false, false));
    assert!(fail.contains("| FAIL |\n| B bands"), "{fail}");
    assert!(fail.contains("| V1 rank | as above | not read: H failed first | FAIL (not read) |"), "{fail}");
    assert!(fail.contains("S PASS, P PASS, H FAIL, B PASS, V1 FAIL | FAIL |"), "{fail}");
    assert!(fail.contains("STOPPED AFTER H (FAIL)"), "{fail}");
    // one passes and one fails (both orders): H not decided, V1 not decided, TOTAL not decided
    for h in [(true, false), (false, true)] {
        let one = page(h);
        assert!(one.contains(&format!("| {nd} |\n| B bands")), "{h:?}\n{one}");
        assert!(one.contains(&format!("| V1 rank | as above | not read: H is not decided | {nd} |")), "{h:?}\n{one}");
        assert!(one.contains(&format!("S PASS, P PASS, H {nd}, B PASS, V1 {nd} | {nd} |")), "{h:?}\n{one}");
        assert!(one.contains(&format!("STOPPED AFTER H ({nd})")), "{h:?}\n{one}");
    }
}

/// The selected points of the cut `year`, `n` of them, each with a 1-year return.
fn selected_points(year: i32, n: usize, first_cik: u64) -> Vec<HPoint> {
    (0..n).map(|i| HPoint { selected: true, ..hp(first_cik + i as u64, year, 6, 1.0, 1.0, 0.1) }).collect()
}

/// Item I(5) and the power n: the n of V1 of each blind cut is printed next to the floor row; under `POWER_N` the fixed sentence follows.
#[test]
fn the_page_prints_the_n_of_v1_of_each_blind_cut_and_the_sentence_only_under_the_power_n() {
    let sentence = "The power was computed for n = 790; the read has n = ";
    let make = |n2012: usize| {
        let mut v = selected_points(2012, n2012, 1);
        for (k, y) in [2013, 2014, 2015].iter().enumerate() {
            v.extend(selected_points(*y, POWER_N, 100_000 * (k as u64 + 1)));
        }
        // a point of cut 2012 with no return is not counted
        let mut gone = hp(999_999, 2012, 6, 1.0, 1.0, 0.0);
        gone.selected = true;
        gone.r1 = Ret::Missing;
        v.push(gone);
        v
    };
    let at = page_with(&FLOOR_OK, vec![], (true, true), universe_of([4; 4]), true, Some(make(POWER_N)));
    assert!(at.contains("n of V1 (selected points with a return)"), "{at}");
    assert!(at.contains(&format!("| 2012 | 1411 | at or above the floor | {POWER_N} |")), "{at}");
    assert!(!at.contains(sentence) && !at.contains("The power was computed"), "n = 790 prints nothing:\n{at}");
    let under = page_with(&FLOOR_OK, vec![], (true, true), universe_of([4; 4]), true, Some(make(POWER_N - 1)));
    assert!(under.contains(&format!("| 2012 | 1411 | at or above the floor | {} |", POWER_N - 1)), "{under}");
    assert_eq!(under.matches(sentence).count(), 1, "{under}");
    assert!(under.contains("Cut 2012: n of V1 789. The power was computed for n = 790; the read has n = 789.\n"), "{under}");
    assert!(!under.contains("The n of V1 of this cut is under the power n"), "{under}");
    assert_eq!(POWER_N, 790);
    assert_eq!(under_power_sentence(1), "The power was computed for n = 790; the read has n = 1.");
}

#[test]
fn the_returns_table_has_the_form_25_column_and_the_page_says_the_deal_price_is_not_read() {
    let page = page_for(&FLOOR_OK, vec![]);
    assert!(page.contains("exits (merger / Form 25 only / failure / other)"), "{page}");
    assert!(page.contains("the deal price is not read; every merger takes the bounds of the table"), "{page}");
    assert!(page.contains("a merger -30% (low) and +2% (high); a Form 25 only exit -100% and +0%; a failure -100% and -30%; another exit -100% and +0%"), "{page}");
    assert!(!page.contains("(merger / failure / other)"), "{page}");
    // the cells: one exit of each class, counted in its own column
    let mut pts = Vec::new();
    for (k, class) in [ExitClass::Merger, ExitClass::Form25Only, ExitClass::Form25Only, ExitClass::Failure, ExitClass::Other].into_iter().enumerate() {
        let mut p = hp(k as u64 + 1, 2013, 6, 1.0, 1.0, 0.0);
        p.selected = true;
        p.exit = class;
        p.r1 = Ret::Exit { to_last: 0.0, fallback: LastFallback::None };
        pts.push(p);
    }
    let refs: Vec<&HPoint> = pts.iter().collect();
    let c = return_counts(&refs, 1);
    assert_eq!((c.exits, c.exit_merger, c.exit_form25, c.exit_failure, c.exit_other), (5, 1, 2, 1, 1));
}

/// Item I(1), (2) and (3).
#[test]
fn a_date_with_no_month_is_not_a_month_zero_and_a_zero_return_for_lack_of_a_number_is_counted() {
    assert_eq!((month_of("2013-06-28"), month_of("2013-12-01"), month_of("2013-00-01"), month_of("2013-13-01"), month_of("x"), month_of("")), (Some(6), Some(12), None, None, None, None));
    // an exit whose last row has no clean count: 0 for lack of a number
    let mut no_count = frow("2013-12-31", "2014-03-20", 1e7, 8.0);
    no_count.proxy = [None, None, None];
    let rows = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), no_count];
    assert_eq!(return_of(&rows, "2013-06-28", 1), Ret::Exit { to_last: 0.0, fallback: LastFallback::NoCleanCount });
    // an exit whose last row is a split (the share count doubles, the float stays): 0 for lack of a number
    let split = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2013-12-31", "2014-03-20", 2e7, 5.0)];
    assert_eq!(return_of(&split, "2013-06-28", 1), Ret::Exit { to_last: 0.0, fallback: LastFallback::Split });
    // an exit with no later row: 0 is the return (the last price is the price at t1), not a fallback
    assert_eq!(return_of(&rows[..1], "2013-06-28", 1), Ret::Exit { to_last: 0.0, fallback: LastFallback::None });
    // an exit with a clean last row: the return, no fallback
    let ok = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2013-12-31", "2014-03-20", 1e7, 8.0)];
    match return_of(&ok, "2013-06-28", 1) {
        Ret::Exit { to_last, fallback } => assert!(approx(to_last, -0.2) && fallback == LastFallback::None),
        x => panic!("{x:?}"),
    }
    // the counts
    let mk = |r: Ret| HPoint { r1: r, selected: true, ..hp(1, 2013, 6, 1.0, 1.0, 0.0) };
    let pts = [mk(return_of(&rows, "2013-06-28", 1)), mk(return_of(&split, "2013-06-28", 1)), mk(return_of(&split, "2013-06-28", 1)), mk(return_of(&ok, "2013-06-28", 1))];
    let refs: Vec<&HPoint> = pts.iter().collect();
    let c = return_counts(&refs, 1);
    assert_eq!((c.exits, c.exit_no_count, c.exit_split), (4, 1, 2));
    // the page prints the counts
    let page = page_with(&FLOOR_OK, vec![], (true, true), universe_of([4; 4]), true, Some(pts.to_vec()));
    assert!(page.contains("(no clean count at an end: 1; a split flag at the last row: 2)"), "{page}");
    assert!(page.contains("Cut 2011 is left out of the V1 description rows, the 3-year rows and the control row"), "{page}");
}

/// Item J5: a float row filed after t2 does not change the return t1 to t2.
#[test]
fn a_float_row_filed_after_t2_does_not_change_the_return() {
    let base = vec![frow("2013-06-28", "2014-02-20", 1e7, 10.0), frow("2014-06-30", "2015-02-20", 1e7, 12.0)];
    let mut more = base.clone();
    more.push(frow("2015-06-30", "2016-02-20", 1e7, 12.0 * 77.0));
    more.push(frow("2016-06-30", "2017-02-20", 1e7, 0.5));
    for years in [1, 3] {
        let before = return_of(&base, "2013-06-28", years);
        let after = return_of(&more, "2013-06-28", years);
        if years == 1 {
            assert_eq!(before, after);
            assert!(matches!(after, Ret::Value(r) if approx(r, 0.2)));
        }
    }
}

/// Decision item 3 and "The count of the power cell", item 5: the fixed fail sentence; only the numbers come from s90.
#[test]
fn the_fail_sentence_is_fixed_and_its_numbers_come_from_s90() {
    // FR's check: s90 = 0.082 gives E = 2.2 and a sleeve advantage of 1.7 to 1.9 points
    assert_eq!(
        v1_fail_sentence(Some(S90::At(0.082))),
        "V1 failed. If the top fifth had an edge of 26.9 x s90 percent a year or more (at s90 = 0.082: about 2.2% a year, a sleeve advantage of about 1.7 to 1.9 points a year after cost and drag), the test would have passed in 9 of 10 cases; so an edge of that size is unlikely."
    );
    // another value: s90 = 0.1 gives E = 2.7 (26.9 x 0.1 = 2.69), 1.54 x 2.7 - 1.67 = 2.488, 1.59 x 2.7 - 1.57 = 2.723
    let t = v1_fail_sentence(Some(S90::At(0.1)));
    assert!(t.contains("(at s90 = 0.100: about 2.7% a year, a sleeve advantage of about 2.5 to 2.7 points a year"), "{t}");
    // s90 with 3 decimals
    assert!(v1_fail_sentence(Some(S90::At(0.0824))).contains("at s90 = 0.082:"));
    // not recorded: no numbers
    assert!(!v1_fail_sentence(None).contains("26.9"));
    // the record value (G-C): 26.9 x 0.083 = 2.2327: E 2.2; 1.54 x 2.2327 - 1.67 = 1.768; 1.59 x 2.2327 - 1.57 = 1.980
    assert_eq!(
        v1_fail_sentence(RECORD_S90),
        "V1 failed. If the top fifth had an edge of 26.9 x s90 percent a year or more (at s90 = 0.083: about 2.2% a year, a sleeve advantage of about 1.8 to 2.0 points a year after cost and drag), the test would have passed in 9 of 10 cases; so an edge of that size is unlikely."
    );
}

/// Design, "The count of the power cell", item 5: the sleeve range uses E before rounding.
#[test]
fn the_fail_sentence_uses_e_before_rounding_for_the_sleeve_range() {
    // 26.9 x 0.070 = 1.883: E 1.9; 1.54 x 1.883 - 1.67 = 1.230; 1.59 x 1.883 - 1.57 = 1.424. From the rounded E (1.9) the range would be 1.3 to 1.4.
    let t = v1_fail_sentence(Some(S90::At(0.070)));
    assert!(t.contains("(at s90 = 0.070: about 1.9% a year, a sleeve advantage of about 1.2 to 1.4 points a year"), "{t}");
    // 26.9 x 0.082 = 2.2058: E 2.2; 1.727 and 1.937: 1.7 to 1.9 (the example of the design)
    let t = v1_fail_sentence(Some(S90::At(0.082)));
    assert!(t.contains("about 2.2% a year, a sleeve advantage of about 1.7 to 1.9 points"), "{t}");
}

/// Design, "The count of the power cell", item 4: above the cap the sentence uses 0.20 with "at least".
#[test]
fn the_fail_sentence_above_the_cap_says_the_test_is_too_small() {
    // E = 26.9 x 0.20 = 5.38 (5.4); 1.54 x 5.38 - 1.67 = 6.6152 (6.6); 1.59 x 5.38 - 1.57 = 6.9842 (7.0)
    assert_eq!(
        v1_fail_sentence(Some(S90::AboveCap)),
        "V1 failed. s90 is above 0.20: even with a top-fifth edge of 26.9 x 0.20 = 5.4% a year (a sleeve advantage of about 6.6 to 7.0 points a year after cost and drag), the test would have passed in fewer than 9 of 10 cases. So this fail does not show that an edge of that size is unlikely; it shows only that the test is too small to find one."
    );
    // a found s90 keeps the sentence of the design: no "above", no "too small"
    let t = v1_fail_sentence(Some(S90::At(0.2)));
    assert!(!t.contains("above") && !t.contains("too small") && t.contains("so an edge of that size is unlikely"), "{t}");
    // the page carries it
    let page = page_v1(&FLOOR_OK, false, Some(S90::AboveCap));
    assert!(page.contains("s90 is above 0.20"), "{page}");
}

#[test]
fn the_page_prints_the_fail_sentence_only_when_v1_was_read_and_failed() {
    let fixed = v1_fail_sentence(Some(S90::At(0.082)));
    let fail = page_v1(&FLOOR_OK, false, Some(S90::At(0.082)));
    assert_eq!(fail.matches(&fixed).count(), 1, "{fail}");
    // the sentence follows the TOTAL line
    assert!(fail.contains(&format!("V1 FAIL | FAIL |\n\n{fixed}\n")), "{fail}");
    // under the floor too (the same rule)
    assert_eq!(page_v1(&[(2012, 1000), (2013, 1000), (2014, 1000), (2015, 1000)], false, Some(S90::At(0.082))).matches(&fixed).count(), 1);
    // V1 pass: no sentence; H failed first (V1 not read): no sentence
    assert!(!page_v1(&FLOOR_OK, true, Some(S90::At(0.082))).contains("V1 failed."));
    assert!(!page_with(&FLOOR_OK, vec![], (false, false), universe_of([4; 4]), true, None).contains("V1 failed."));
}
