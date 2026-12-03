//! The version 6 harness past the counts (ticket `T-20261202-v6-harness`, parts H2b and H3; design
//! `analysis/priors/walk_forward_design_v6_2026-12-02.md`, sections 3 and 3b, amendments 1 and 2).
//!
//! The counts and the universe rule are in `wf_float`. This module holds what comes after them, for the points that stay:
//! * the point: the signal P50 / proxy price at t0 (public at f) and the proxy return t1 to t2 (`float_persist::proxy_return`, the one
//!   return function), 1 year (decides) and 3 years (printed);
//! * the two exit bounds and the rule "not decided: the exits decide" (3b item 5);
//! * the month groups and the excess (the frozen `float_persist::excess`), the selection of the two upper float thirds (3b item 6, step 2);
//! * V1 on the selected points with the frozen `walkforward::evaluate` (the 1-year excess in the slot of V1, 3 Newey-West lags; the
//!   placebo shuffles inside the selected points only); V2 and V3 on their own lines; the number of placebo runs N is an argument with no
//!   default (amendment 2);
//! * S, P (poison and truncation), H, B, the TOTAL (S, P, H, B and V1), the floor line, the control row, the page.
//!
//! Nothing here runs without the logged blind read of record (`--blind-read-of-record`, PR 426 guard with the version 6 design file as the
//! key). `--counts-only` reaches none of it: a counter in the tests proves this.

use super::float_persist::{self, LastFallback, One, Pt as RPt, MIN_MONTH_POINTS};
use super::float_proxy::FloatRow;
use super::walkforward::{self as wf, BandCell, Evaluation, PoisonResult};
use super::auto::Rules;
use super::walkforward::{CompanyInput, CutTable};
use super::wf_float::{self, floor_line, CutCounts, FloorLine, Loaded, Meta, ModelEnv, Point, PointResult, Signal, BLIND_CUTS, FLOOR_NAMES, POWER_N, UNDER_FLOOR_FACT};
use super::DcfError;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

type R<T> = Result<T, DcfError>;
use crate::market::universe_cli::Exit;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[cfg(test)]
thread_local! {
    /// The number of calls of any B, H, P, V or control computation of this module in this test thread (a test shows that `--counts-only`
    /// never calls one).
    pub static HARNESS_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Count a call of a statistic of the harness (test builds only).
fn bump() {
    #[cfg(test)]
    HARNESS_CALLS.with(|c| c.set(c.get() + 1));
}

/// The high bound of a merger exit: +2% (M5, `analysis/macro/2026-11-30-delisting-returns.md`: Shumway 1997, +1.94% and +2.31%). Its low bound
/// is `M5_FAILURE` (amendment 3 a: a buyer pays a premium, so a merger seldom closes far below the last price).
pub const M5_MERGER: f64 = 0.02;
/// The last return of a performance exit (a failure): -30% (M5: Shumway 1997; Boualam, Gomes and Ward 2012).
pub const M5_FAILURE: f64 = -0.30;
/// The last return of another exit: 0% (M5: no strong number; "use 0% with the bounds").
pub const M5_OTHER: f64 = 0.0;
/// The worst bound of a failure exit.
pub const WORST: f64 = -1.0;
/// The label of the B row of cut 2011.
pub const SEEN_B_LABEL: &str = "seen 2026-12-02";
/// The cut whose B row was seen (design, disclosure of 2026-12-02).
pub const SEEN_B_CUT: i32 = 2011;
/// The line of the page on the deal price of a merger (amendment 3 a).
pub const DEAL_PRICE_LINE: &str = "the deal price is not read; every merger takes the bounds of the table";
pub const NOT_DECIDED: &str = "not decided: the exits decide";
/// The factor of the poison of the proxy rows filed after f. It is 40, not the 3 of the frozen price poison: the one way that a row after f
/// can reach the decision side is the neighbour rule `price_jump` (finding F7), and it needs a jump of more than 30 times; a factor 3 could
/// not move it, so P with 3 could not fail on that leak. In numbers: `price_jump` flags a price that is more than 30 times its one
/// neighbour, or more than 10 times BOTH neighbours (`float_proxy::apply_flags`); a factor 3 reaches neither limit, a factor 40 reaches both.
/// (A row with a raw price above 25,000 is flagged `price_range` and is no neighbour.)
pub const POISON_ROWS: f64 = 40.0;
pub const N_NOTE: &str = "N from the N run of amendment 2";
/// The N of the N run (amendment 2): set after the N run, by the orchestrator. The logged read is refused while it is `None`, and when
/// `--placebo-runs` differs from it.
pub const RECORD_N: Option<usize> = Some(5_000);
/// The s90 of the K-panel run (amendment 2 and "The count of the power cell", item 5): the strength with 90% power in the mean curve, set
/// after the K-panel run, by the orchestrator. The logged read is refused while it is `None`.
pub const RECORD_S90: Option<S90> = Some(S90::At(0.083));

/// The cap of the s90 grid (design, "The count of the power cell", item 4): no strength up to this one reaches 90% mean power.
pub const S90_CAP: f64 = 0.20;

/// The record of the s90: found on the grid, or above the cap (then the fail sentence uses the cap with "at least").
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum S90 {
    /// The strength where the mean curve crosses 90%.
    At(f64),
    /// No strength up to `S90_CAP` reaches 90%.
    AboveCap,
}

// ---------------------------------------------------------------------------------------------
// The exits (3b item 5)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitClass {
    Merger,
    /// A Form 25 (delisting) and no other exit form (amendment 3 a).
    Form25Only,
    Failure,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Low,
    High,
}

/// The class of an exit by the validated classes of PR 427 (`universe_cli::exit_of`), amendment 3 a: Acquired (8-K item 2.01) is a merger,
/// Failed (item 1.03) is a failure, Delisted (Form 25) is Form 25 only, Deregistered (Form 15) and NoExitForm are other.
pub fn exit_class(e: Exit) -> ExitClass {
    match e {
        Exit::Acquired => ExitClass::Merger,
        Exit::Failed => ExitClass::Failure,
        Exit::Delisted => ExitClass::Form25Only,
        Exit::Deregistered | Exit::NoExitForm => ExitClass::Other,
    }
}

/// The last return of an exit (amendment 3 a). Merger: low -30%, high +2%. Form 25 only: low -100%, high 0%. Failure: low -100%, high -30%.
/// Other: low -100%, high 0%. No deal price is read.
pub fn exit_return(class: ExitClass, bound: Bound) -> f64 {
    match (class, bound) {
        (ExitClass::Merger, Bound::Low) => M5_FAILURE,
        (ExitClass::Merger, Bound::High) => M5_MERGER,
        (ExitClass::Form25Only | ExitClass::Other, Bound::Low) => WORST,
        (ExitClass::Form25Only | ExitClass::Other, Bound::High) => M5_OTHER,
        (ExitClass::Failure, Bound::Low) => WORST,
        (ExitClass::Failure, Bound::High) => M5_FAILURE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    NotDecided,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::NotDecided => NOT_DECIDED,
        }
    }
}

/// V1 decides only if the low run and the high run give the same verdict.
pub fn decide_exits(low: bool, high: bool) -> Verdict {
    match (low, high) {
        (true, true) => Verdict::Pass,
        (false, false) => Verdict::Fail,
        _ => Verdict::NotDecided,
    }
}

// ---------------------------------------------------------------------------------------------
// The return of a point (3b item 1)
// ---------------------------------------------------------------------------------------------

/// What the proxy rows give for the window that starts at t1.
#[derive(Debug, Clone, PartialEq)]
pub enum Ret {
    /// The proxy return t1 to t2.
    Value(f64),
    /// The company stopped filing before the window: no float date at or after the window. `to_last`: the return to its last float row;
    /// `fallback`: why `to_last` is 0 for lack of a number (no clean count, or a split flag), if it is.
    Exit { to_last: f64, fallback: LastFallback },
    /// The share count jumps while the float does not (a split with no split row): left out, counted.
    Split,
    /// No row at t1, no clean count at one end, or a gap (a later float date exists but none in the window): left out, counted.
    Missing,
}

/// The return of the window of `years` years that starts at the float date `t1`, from the proxy rows only.
pub fn return_of(rows: &[FloatRow], t1: &str, years: i64) -> Ret {
    match float_persist::proxy_return("", rows, t1, years) {
        One::Point(p) => Ret::Value(p.r),
        One::Split => Ret::Split,
        One::None => Ret::Missing,
        One::NoLater => {
            let t1_day = mapcheck::dates::parse(t1).unwrap_or(0);
            let end_of_window = t1_day + 365 * years + super::float_proxy_check::RETURN_WINDOW_DAYS;
            // a later float date after the window: the company went on filing, so this is a gap, not an exit
            if rows.iter().any(|r| r.day() > end_of_window) {
                Ret::Missing
            } else {
                let (to_last, fallback) = float_persist::last_proxy_return(rows, t1);
                Ret::Exit { to_last, fallback }
            }
        }
    }
}

/// The return of a window for one bound (`None`: the point has no return and is left out). An exit: the return to the last price, then the
/// last return of the exit class.
pub fn ret_value(r: &Ret, class: ExitClass, bound: Bound) -> Option<f64> {
    match r {
        Ret::Value(x) => Some(*x),
        Ret::Exit { to_last, .. } => Some((1.0 + to_last) * (1.0 + exit_return(class, bound)) - 1.0),
        Ret::Split | Ret::Missing => None,
    }
}

/// The close return of the control row: the closes on or before t1 and the float date `years` later (the same dates as the proxy).
pub fn close_return(rows: &[FloatRow], prices: &[(i64, f64)], t1: &str, years: i64) -> Option<f64> {
    let days: Vec<i64> = rows.iter().map(|r| r.day()).collect();
    let i = rows.iter().position(|r| r.end == t1)?;
    let j = super::float_proxy_check::later_index(&days, i, years)?;
    let gap = super::float_proxy_check::CLOSE_GAP_DAYS;
    Some(super::float_proxy::close_on_or_before(prices, days[j], gap)? / super::float_proxy::close_on_or_before(prices, days[i], gap)? - 1.0)
}

// ---------------------------------------------------------------------------------------------
// The points
// ---------------------------------------------------------------------------------------------

/// A point that stays after the universe rule: its signal at f, its returns from t1, and its place in the cut.
#[derive(Debug, Clone, PartialEq)]
pub struct HPoint {
    pub cik: u64,
    pub start_year: i32,
    /// The calendar month of t1 (the month group).
    pub month: u32,
    /// The decision date f as a day number.
    pub f_day: i64,
    /// The float printed in the 10-K of f (the selection).
    pub float: f64,
    /// P50 / proxy price at t0.
    pub signal: f64,
    /// Free cash flow yield, earnings yield, book to price on the same price.
    pub rivals: [Option<f64>; 3],
    pub r1: Ret,
    pub r3: Ret,
    pub exit: ExitClass,
    /// The close return t1 to t2 (a survivor with closes; the control row only).
    pub close_r1: Option<f64>,
    /// In the two upper float thirds of its cut.
    pub selected: bool,
}

/// Mark the points of the two upper float thirds of each cut (by the float printed by f: the first n / 3 of the cut are dropped).
pub fn mark_selected(points: &mut [HPoint]) {
    let mut by_year: BTreeMap<i32, Vec<(f64, usize)>> = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        by_year.entry(p.start_year).or_default().push((p.float, i));
    }
    for p in points.iter_mut() {
        p.selected = false;
    }
    for v in by_year.values() {
        for (_, i) in wf_float::upper_two_thirds(v) {
            points[i].selected = true;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pop {
    /// The two upper float thirds: the decision.
    Selected,
    /// All points that stay (a description).
    All,
    /// The lower float third (a description).
    Lower,
}

pub fn population(points: &[HPoint], pop: Pop) -> Vec<&HPoint> {
    points.iter().filter(|p| match pop {
        Pop::Selected => p.selected,
        Pop::All => true,
        Pop::Lower => !p.selected,
    }).collect()
}

/// The excess of each point (aligned with `points`): the return less the equal weight of the points with a start date in the same
/// calendar month of the same start year (a month with fewer than 30 points takes its calendar quarter): the frozen `float_persist::excess`.
pub fn excess_of(points: &[&HPoint], ret: &dyn Fn(&HPoint) -> Option<f64>) -> Vec<Option<f64>> {
    let mut idx = Vec::new();
    let mut pts = Vec::new();
    for (i, p) in points.iter().enumerate() {
        if let Some(r) = ret(p) {
            idx.push(i);
            pts.push(RPt { company: p.cik.to_string(), year: p.start_year, month: p.month, r });
        }
    }
    let (ex, _) = float_persist::excess(&pts, MIN_MONTH_POINTS);
    let mut out = vec![None; points.len()];
    for (k, i) in idx.into_iter().enumerate() {
        out[i] = Some(ex[k]);
    }
    out
}

/// The points of the frozen statistics. `r1`: the 1-year raw return, `slot`: the raw return that goes in the slot of V1 (the frozen
/// `evaluate` reads V1, H and V3 from `r3` with 3 lags, V2 from `r1`). The company number is the CIK (a cluster for all cuts).
pub fn build_pts(points: &[&HPoint], r1: &dyn Fn(&HPoint) -> Option<f64>, slot: &dyn Fn(&HPoint) -> Option<f64>) -> Vec<wf::Pt> {
    let ids: BTreeMap<u64, usize> = points.iter().map(|p| p.cik).collect::<BTreeSet<_>>().into_iter().enumerate().map(|(i, c)| (c, i)).collect();
    let (x1, x3) = (excess_of(points, r1), excess_of(points, slot));
    points
        .iter()
        .enumerate()
        .map(|(i, p)| wf::Pt { cut: p.start_year, company: ids[&p.cik], day: p.f_day, ratio: p.signal, fcf_yield: p.rivals[0], earnings_yield: p.rivals[1], book_to_price: p.rivals[2], r1: x1[i], r3: x3[i] })
        .collect()
}

/// The inputs of the frozen `evaluate` for V1 of a population and a bound: the 1-year excess in the slot of V1. For `Pop::Selected`
/// the points are the selected points ONLY, so the placebo shuffles inside them and a lower-third point never gives its score.
pub fn v1_inputs(points: &[HPoint], pop: Pop, bound: Bound) -> Vec<wf::Pt> {
    let class = |p: &HPoint| p.exit;
    let one = move |p: &HPoint| ret_value(&p.r1, class(p), bound);
    build_pts(&population(points, pop), &one, &one)
}

/// The same with the 3-year excess in the slot (a description: 3 years print, they do not decide).
pub fn v1_inputs_3y(points: &[HPoint], pop: Pop, bound: Bound) -> Vec<wf::Pt> {
    let one = move |p: &HPoint| ret_value(&p.r1, p.exit, bound);
    let three = move |p: &HPoint| ret_value(&p.r3, p.exit, bound);
    build_pts(&population(points, pop), &one, &three)
}

/// V1 of the version 6 path on the selected points (frozen `evaluate`: the real statistics and `runs` placebo runs of each placebo).
pub fn eval_v1(points: &[HPoint], bound: Bound, cuts: &[i32], runs: usize) -> Evaluation {
    bump();
    wf::evaluate(&v1_inputs(points, Pop::Selected, bound), cuts, runs)
}

/// The statistics of V1 of a population, with no placebo and no verdict (a description): mean rank correlation, Newey-West t with 3 lags,
/// per cut (cut, n, rho).
pub fn describe_v1(pts: &[wf::Pt], cuts: &[i32]) -> wf::V1 {
    bump();
    wf::v1(&wf::cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3), 3)
}

// ---------------------------------------------------------------------------------------------
// S: the universe from the CIK list
// ---------------------------------------------------------------------------------------------

/// The universe of one cut: the points of the CIK list, not a list of tickers of today.
#[derive(Debug, Clone, PartialEq)]
pub struct UniverseRow {
    pub year: i32,
    pub candidates: usize,
    /// Candidates that are not a ticker of the store now (they left, or have no ticker).
    pub no_ticker: usize,
    /// Candidates with no close of today (no price file).
    pub no_price_file: usize,
}

/// One row for each start year of the candidate list. `is_survivor(cik)`: a ticker folder in the store now; `has_prices(cik)`: a price file.
pub fn universe_rows(points: &[Point], is_survivor: &dyn Fn(u64) -> bool, has_prices: &dyn Fn(u64) -> bool) -> Vec<UniverseRow> {
    let years: BTreeSet<i32> = points.iter().map(|p| p.start_year).collect();
    years
        .into_iter()
        .map(|y| {
            let cut: Vec<&Point> = points.iter().filter(|p| p.start_year == y).collect();
            UniverseRow { year: y, candidates: cut.len(), no_ticker: cut.iter().filter(|p| !is_survivor(p.cik)).count(), no_price_file: cut.iter().filter(|p| !has_prices(p.cik)).count() }
        })
        .collect()
}

/// The share of the candidates of the cut that have no ticker folder in the store today (S line 2, amendment 3 b).
pub fn no_ticker_share(r: &UniverseRow) -> f64 {
    if r.candidates == 0 { 0.0 } else { r.no_ticker as f64 / r.candidates as f64 }
}

/// The 10% line of S (amendment 3 b): fixed before the share was computed. 10% passes; under 10% fails.
pub const S_MIN_SHARE: f64 = 0.10;

/// The sentence printed beside the share of each cut (amendment 3 b, QA ruling).
pub const S_SHARE_NOTE: &str = "The 10% line is a check against a list of survivors, not a close test; the candidates come mostly from the _cik folders, so the share of companies with no ticker today is far above 10%.";

/// S passes only if (1) the candidate list is the committed file (tracked by git and unchanged against HEAD; `list_committed`) and (2) in
/// EACH blind cut at least 10% of the candidates have no ticker folder in the store today (amendment 3 b). The compare is on counts, so
/// exactly 10% passes: `no_ticker * 10 >= candidates`.
pub fn s_pass(rows: &[UniverseRow], list_committed: bool) -> bool {
    list_committed && BLIND_CUTS.iter().all(|y| rows.iter().any(|r| r.year == *y && r.candidates > 0 && r.no_ticker * 10 >= r.candidates))
}

/// Whether the candidate file is tracked by git and unchanged against HEAD (S line 1): `git ls-files --error-unmatch` and
/// `git diff --quiet HEAD -- file`, run in the folder of the file. Any failure (no git, not a repository) is "not committed".
pub fn list_is_committed(file: &Path) -> bool {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else { return false };
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    let run = |args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).arg("--").arg(name).output().is_ok_and(|o| o.status.success());
    run(&["ls-files", "--error-unmatch"]) && run(&["diff", "--quiet", "HEAD"])
}

// ---------------------------------------------------------------------------------------------
// P: the poison and truncation run
// ---------------------------------------------------------------------------------------------

/// What a point gives on the decision side: the universe decision, the reason, the signal.
#[derive(Debug, Clone, PartialEq)]
pub struct Sig {
    pub cik: u64,
    pub start_year: i32,
    pub left: Option<wf_float::Left>,
    pub why: Option<String>,
    pub signal: Option<Signal>,
}

/// The rows of a company with the price of every row filed after `f` multiplied (the poison of the proxy side).
pub fn poison_rows_after(rows: &[FloatRow], f: &str, factor: f64) -> Vec<FloatRow> {
    rows.iter()
        .map(|r| {
            let mut x = r.clone();
            let later_row = x.filed.as_str() > f;
            if later_row {
                x.float *= factor;
            }
            // a count filed after f is poisoned too, also in a row that was filed on or before f (G2)
            for p in x.proxy.iter_mut().flatten() {
                if later_row || p.filed.as_str() > f {
                    p.price *= factor;
                    p.raw *= factor;
                }
            }
            x
        })
        .collect()
}

/// The rows of a company filed on or before `f` (the truncation).
pub fn truncate_rows_at(rows: &[FloatRow], f: &str) -> Vec<FloatRow> {
    super::float_proxy::known_at(rows, f)
}

/// Part P: the two runs give the same decisions, reasons and signals (bit for bit). `a`: the clean run, `b`: the run with the poison or
/// the truncation. The tables are compared by the frozen `compare_poison`.
pub fn compare_sigs(a: &[Sig], b: &[Sig]) -> Vec<String> {
    bump();
    let mut diff = Vec::new();
    if a.len() != b.len() {
        diff.push(format!("{} points against {} points", a.len(), b.len()));
    }
    for (x, y) in a.iter().zip(b) {
        if format!("{x:?}") != format!("{y:?}") {
            diff.push(format!("point CIK {} start year {}", x.cik, x.start_year));
        }
    }
    diff
}

/// The truncation check (part P): the whole chain on the INPUT cut at f (the company facts and the float rows filed after f dropped before
/// the inputs are made, the scale flags set again) against the whole chain on the full input. `clean(i)` and `truncated(i)` give the
/// decision, the reason and the signal (P50 / price and the rival ratios) of point `i`; they must be equal bit for bit. Returns the points that
/// differ. The tables of the cuts are the same in both runs: a table reads the facts filed by 31 December of the year before f only, and the
/// poison run (`compare_poison`) tests that side.
pub fn truncation_differences(points: &[Point], clean: &dyn Fn(usize) -> Sig, truncated: &dyn Fn(usize) -> Sig) -> Vec<String> {
    bump();
    let a: Vec<Sig> = (0..points.len()).map(clean).collect();
    let b: Vec<Sig> = (0..points.len()).map(truncated).collect();
    compare_sigs(&a, &b)
}

pub fn p_result(rows: usize, tables: usize, diffs: Vec<String>) -> PoisonResult {
    PoisonResult { rows, tables, differences: diffs }
}

// ---------------------------------------------------------------------------------------------
// B: the bands
// ---------------------------------------------------------------------------------------------

/// Part B on the cells of the cuts: the share of cells that keep the T1 rule. Cut 2011 is not in the table (amendment 1) and its row was
/// seen: its cells are printed with the label and are not counted.
pub fn b_share(cells: &[BandCell]) -> (usize, usize) {
    bump();
    let counted: Vec<&BandCell> = cells.iter().filter(|c| c.cut != SEEN_B_CUT).collect();
    (counted.iter().filter(|c| c.ok).count(), counted.len())
}

pub fn b_pass(cells: &[BandCell]) -> bool {
    let (ok, n) = b_share(cells);
    n > 0 && ok as f64 / n as f64 >= wf::BAND_CELLS_MIN
}

// ---------------------------------------------------------------------------------------------
// The TOTAL
// ---------------------------------------------------------------------------------------------

/// The parts of the TOTAL of version 6: S, P, H, B and V1 (design section 3, item 1). V2 and V3 are not in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Parts {
    pub s: bool,
    pub p: bool,
    /// H is decided by the two exit runs like V1 (`decide_exits`): both pass, both fail, or "not decided: the exits decide".
    pub h: Verdict,
    pub b: bool,
    pub v1: Verdict,
}

/// The TOTAL line: the words of the parts, and the verdict. S, P, H, B and V1 decide, with the table at the floor or under it (the size is
/// a fact of the floor row, not a part of the TOTAL); an exit disagreement is "not decided".
pub fn total_v6(p: &Parts) -> (String, String) {
    let w = |b: bool| if b { "PASS" } else { "FAIL" };
    let parts = format!("S {}, P {}, H {}, B {}, V1 {}", w(p.s), w(p.p), p.h.word(), w(p.b), p.v1.word());
    let verdict = if p.v1 == Verdict::NotDecided || p.h == Verdict::NotDecided {
        NOT_DECIDED.to_string()
    } else if p.s && p.p && p.h == Verdict::Pass && p.b && p.v1 == Verdict::Pass {
        "PASS".to_string()
    } else {
        "FAIL".to_string()
    };
    (parts, verdict)
}

// ---------------------------------------------------------------------------------------------
// The first lines of the page (design: section 3 item 5, disclosures, amendments 1 and 2)
// ---------------------------------------------------------------------------------------------

pub fn first_lines_v6(counts: &[CutCounts]) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "DESIGN VERSION 6: the fourth change after a seen result (versions 3, 4 and 5 came before it). The trigger was the power study, which followed the seen FAIL. The count of variants of the family is 4 (design version 3 run 1, version 4, version 5, and this version 6; the count goes up by one). Version 6 governs only the blind table; the seen table (2017 to 2023) keeps its version 5 verdicts of record and is never judged again under version 6.");
    let _ = writeln!(o, "The table: the float table of the free price route (design 3b). The price is a proxy: the public float of the 10-K cover divided by the cover share count; it is public only in the 10-K filed after its float date, so the signal at the decision date f uses the last proxy that is public at f (the float date t0 printed in that 10-K), and the return starts at the next float date t1, after f. Every return is a proxy return. The close is the control row only.");
    let _ = writeln!(o, "The selection (3b item 6, step 2): V1 decides on the points of the two upper float thirds of each cut (the float printed in the 10-K filed by f), with plain ranks, and the placebo shuffles inside the same points. V1 of all points and V1 of the lower third are printed as descriptions only. The blind table and its claim cover only the two upper float thirds of each cut.");
    let _ = writeln!(o, "The blind table (amendment 1): the start years 2012 to 2015, 4 cuts. Cut 2011 has too few names (463 in the two upper thirds) and is printed as a description with the words \"{UNDER_FLOOR_FACT}\". The B row of cut 2011 was seen on 2026-12-02 (disclosure of the design): it is marked \"{SEEN_B_LABEL}\", and B of a table that holds it is not blind.");
    let _ = writeln!(o, "What a V1 PASS means: the signal has information about later returns (an equal-weight-excess rank correlation); it does not show that the model adds over a simple ratio (V3; power about 52% against the free cash flow yield at the target) and it is not a proof of a money edge (the cost and the tracking risk). A V1 pass shows information, not size.");
    let _ = writeln!(o, "Disclosure 1 (design 3b item 6). The step rule (commit 993f079, 21:42 UTC) was written after the plain level number and after the float-size pattern of `fa dcf float-proxy check` (code 2bb24a7, run at 21:30 UTC) were seen. The threshold 0.95 was earlier (commit afafcc4). So the choice of the two upper float thirds is a data-quality choice made after a look at data-quality numbers. No return and no blind cut was seen, so it cannot bias the blind V1; but it is not a pre-registered choice.");
    let _ = writeln!(o, "Disclosure 2 (design 3b item 6). Step 2 passes by 0.007, with a sampling error of 0.005 to 0.007 (bootstrap: P(mean >= 0.95) 85% to 93%; the years 2018 and 2022 are below 0.95), on survivors, on seen cuts, with the proxy validated for 2017 to 2023 only. The plain mean 0.94926 is 0.0007 below 0.95 (about 0.2 standard errors); the data cannot tell it from 0.95, but the rule is a hard line.");
    let share = |n: usize, c: &CutCounts| format!("{:.1} %", 100.0 * n as f64 / c.candidates.max(1) as f64);
    let by_cut: Vec<String> = counts
        .iter()
        .map(|c| format!("{}: {} refused by rule (c) (equity-weight refusals alone: {})", c.year, share(c.left.get(&wf_float::Left::ModelRefused).copied().unwrap_or(0), c), share(c.ew_by_third.iter().sum(), c)))
        .collect();
    let _ = writeln!(o, "Rule (c) refuses companies, as a share of the candidates of the cut (counted, by start year): {}. The share depends on the table of the cut; the claim covers only the companies the model values.", by_cut.join("; "));
    let _ = writeln!(o, "The floor is {FLOOR_NAMES} names in the two upper float thirds of EACH of the 4 blind cuts (start years 2012 to 2015). The rule text of amendment 1 says 1,288; the counted minimum after the fixes of Quality and Risk was 1,283, and 1,282 after the F7 fix (amendment 2). A cut under the floor is a fact of size: the page prints it, and the verdict lines are read as for a table at the floor (decision of the Head of Staff on amendment 6, item 3).");
    let _ = writeln!(o, "The single-panel power cells at 1,283 and 1,282 names are noise and are not read; the power of record is the mean over 10 panels (amendment 2).");
    o
}

// ---------------------------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------------------------

/// One line of a description: the statistics of V1 of a population for the two bounds, no placebo, no verdict.
#[derive(Debug, Clone)]
pub struct DescRow {
    pub name: String,
    pub low: wf::V1,
    pub high: wf::V1,
}

/// The fixed sentence for a blind cut whose n of V1 is under `POWER_N`.
/// Amendment 4 item 3 and "The count of the power cell": the words are fixed; X is `POWER_N`, Y is the real count.
pub fn under_power_sentence(n: usize) -> String {
    format!("The power was computed for n = {POWER_N}; the read has n = {n}.")
}

/// The fixed sentence for a V1 fail (decision item 3, with item 5 of "The count of the power cell"). The words are those of the design text
/// ("26.9 x s90 percent" stays as the formula in the words); the numbers are computed from s90 UNROUNDED: E = 26.9 x s90 (printed to 1 decimal),
/// the sleeve advantage from 1.54 x E - 0.3 - 1.37 to 1.59 x E - 0.2 - 1.37 (1 decimal each, from E before rounding), s90 with 3 decimals.
/// Above the cap: the sentence says that the test is too small to find an edge of 26.9 x 0.20 (item 4, as QA corrected it).
pub fn v1_fail_sentence(s90: Option<S90>) -> String {
    let Some(rec) = s90 else {
        return "V1 failed. s90 is not recorded, so the fixed fail sentence has no numbers.".to_string();
    };
    let (s, above) = match rec {
        S90::At(s) => (s, false),
        S90::AboveCap => (S90_CAP, true),
    };
    let e = 26.9 * s;
    let lo = 1.54 * e - 0.3 - 1.37;
    let hi = 1.59 * e - 0.2 - 1.37;
    if above {
        // the power at the cap is under 90%: the fail does not show that an edge of that size is unlikely (QA correction of item 4)
        return format!("V1 failed. s90 is above {S90_CAP:.2}: even with a top-fifth edge of 26.9 x {S90_CAP:.2} = {e:.1}% a year (a sleeve advantage of about {lo:.1} to {hi:.1} points a year after cost and drag), the test would have passed in fewer than 9 of 10 cases. So this fail does not show that an edge of that size is unlikely; it shows only that the test is too small to find one.");
    }
    format!("V1 failed. If the top fifth had an edge of 26.9 x s90 percent a year or more (at s90 = {s:.3}: about {e:.1}% a year, a sleeve advantage of about {lo:.1} to {hi:.1} points a year after cost and drag), the test would have passed in 9 of 10 cases; so an edge of that size is unlikely.")
}

/// The n of V1 of a cut: the selected points of the start year with a 1-year return (a value, or an exit with a bound; the same for both
/// bounds). Counted in the logged read only (the page of the blind read).
pub fn n_of_v1(selected: &[&HPoint], year: i32) -> usize {
    selected.iter().filter(|p| p.start_year == year && ret_value(&p.r1, p.exit, Bound::Low).is_some()).count()
}

/// The counts of the returns of the selected points, for the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReturnCounts {
    pub points: usize,
    pub value: usize,
    pub exits: usize,
    pub exit_merger: usize,
    pub exit_form25: usize,
    pub exit_failure: usize,
    pub exit_other: usize,
    /// Exits whose return to the last price is set to 0 for lack of a number: no clean count at an end, or a split flag at the last row.
    pub exit_no_count: usize,
    pub exit_split: usize,
    pub split: usize,
    pub missing: usize,
}

pub fn return_counts(points: &[&HPoint], years: i64) -> ReturnCounts {
    let mut c = ReturnCounts { points: points.len(), ..Default::default() };
    for p in points {
        match if years == 1 { &p.r1 } else { &p.r3 } {
            Ret::Value(_) => c.value += 1,
            Ret::Exit { fallback, .. } => {
                c.exits += 1;
                match fallback {
                    LastFallback::NoCleanCount => c.exit_no_count += 1,
                    LastFallback::Split => c.exit_split += 1,
                    LastFallback::None => {}
                }
                match p.exit {
                    ExitClass::Merger => c.exit_merger += 1,
                    ExitClass::Form25Only => c.exit_form25 += 1,
                    ExitClass::Failure => c.exit_failure += 1,
                    ExitClass::Other => c.exit_other += 1,
                }
            }
            Ret::Split => c.split += 1,
            Ret::Missing => c.missing += 1,
        }
    }
    c
}

/// The control row: the same V1 on the survivors with closes (a report, not a decision).
#[derive(Debug, Clone)]
pub struct ControlRow {
    pub points: usize,
    pub v1: wf::V1,
}

/// Everything the page needs.
pub struct PageIn<'a> {
    pub runs: usize,
    pub key: &'a wf::BlindKey,
    pub design_file: &'a str,
    pub head: &'a str,
    pub args: &'a str,
    pub counts: &'a [wf_float::CutCounts],
    /// `RECORD_S90`: the s90 of the K-panel run, for the fixed fail sentence.
    pub s90: Option<S90>,
    pub universe: &'a [UniverseRow],
    /// The candidate file is tracked by git and unchanged against HEAD (S line 1).
    pub list_committed: bool,
    /// Points left out because their t1 has no month (a count; it is 0 on a clean list).
    pub no_month: usize,
    pub poison: &'a PoisonResult,
    pub trunc: &'a [String],
    pub bands: &'a [BandCell],
    pub points: &'a [HPoint],
    pub low: &'a Evaluation,
    pub high: &'a Evaluation,
    pub desc: &'a [DescRow],
    pub desc_3y: &'a [DescRow],
    pub control: Option<&'a ControlRow>,
}

fn f3(x: f64) -> String {
    if x.is_finite() { format!("{x:+.3}") } else { "n/a".into() }
}

fn t1s(x: Option<f64>) -> String {
    x.map_or("n/a".into(), |t| format!("{t:.2}"))
}

fn pct(x: f64) -> String {
    if x.is_finite() { format!("{:+.1}%", 100.0 * x) } else { "n/a".into() }
}

fn word(b: bool) -> &'static str {
    if b { "PASS" } else { "FAIL" }
}

fn cond(e: &Evaluation, k: usize) -> String {
    let x = &e.stats[k];
    format!("{} {} against {:.3} (cut {:.3}, persistent {:.3})", x.name, x.real.map_or("n/a".to_string(), |v| format!("{v:.3}")), x.crit, x.cut_q[2], x.pers_q[2])
}

/// The page of the blind read of record.
pub fn render_v6(i: &PageIn) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# Version 6 float table: the blind read of record");
    o.push_str(&first_lines_v6(i.counts));
    o.push_str(i.head);
    // the key of the read: the blob of the design file of version 6
    let _ = writeln!(o, "Design file: `{}`. LOG KEY of this read: design file blob {}.", i.design_file, i.key.blob);
    if !i.key.other_blobs.is_empty() {
        let _ = writeln!(o, "!!! NEW LOG KEY: the design file was EDITED since an earlier read of these cuts (earlier blob {}). This read has the new key {}. The earlier read stays in the log. !!!", i.key.other_blobs.join(", "), i.key.blob);
    }
    let _ = writeln!(o, "Command: `{}`", i.args);
    let _ = writeln!(o, "Placebo runs N = {} for each placebo (the placebo of the cut and the persistent placebo), seeds 1 to {}; for the critical values of V1 (in-cut and persistent, each V1 form), as in the power cell. {N_NOTE}. N is a required option of the command: it has no default.", i.runs, i.runs);
    let counts_up: Vec<(i32, usize)> = i.counts.iter().map(|c| (c.year, c.upper)).collect();
    let floor: FloorLine = floor_line(&counts_up);
    let decides = floor.decides;
    // the exits and the verdicts
    // H is decided by the two exit runs like V1 (item C): both fail -> FAIL, V1 FAIL; one fails -> not decided, V1 and TOTAL not decided
    let h_verdict = decide_exits(i.low.h.pass, i.high.h.pass);
    let stopped = h_verdict != Verdict::Pass;
    let v1_verdict = match h_verdict {
        Verdict::Pass => decide_exits(i.low.v1_pass(), i.high.v1_pass()),
        Verdict::NotDecided => Verdict::NotDecided,
        _ => Verdict::Fail,
    };
    let (ok, n) = b_share(i.bands);
    let parts = Parts { s: s_pass(i.universe, i.list_committed), p: i.poison.pass() && i.trunc.is_empty(), h: h_verdict, b: b_pass(i.bands), v1: v1_verdict };
    let (parts_text, total_word) = total_v6(&parts);
    let _ = writeln!(o, "\n## Size floor");
    if decides {
        let _ = writeln!(o, "Floor line: each of the 4 blind cuts (start years 2012 to 2015) has {FLOOR_NAMES} names or more in the two upper float thirds. The margin in names of the smallest cut is small.");
    } else {
        let _ = writeln!(o, "Floor line: {UNDER_FLOOR_FACT} (a fact of size; the verdict lines below are read as for a table at the floor).");
    }
    let _ = writeln!(o, "| start year | names in the two upper float thirds | against the floor of {FLOOR_NAMES} | n of V1 (selected points with a return) |");
    let _ = writeln!(o, "|---|---|---|---|");
    let sel_all = population(i.points, Pop::Selected);
    let mut under_power: Vec<(i32, usize)> = Vec::new();
    for (c, ok) in counts_up.iter().zip(&floor.at_or_above) {
        let blind = BLIND_CUTS.contains(&c.0);
        let n_v1 = if blind { Some(n_of_v1(&sel_all, c.0)) } else { None };
        if let Some(n) = n_v1.filter(|n| *n < POWER_N) {
            under_power.push((c.0, n));
        }
        let _ = writeln!(o, "| {} | {} | {}{} | {} |", c.0, c.1, if *ok { "at or above the floor" } else { "under the floor" }, if blind { "" } else { "; not a cut of the table (amendment 1): a description" }, n_v1.map_or("-".to_string(), |n| n.to_string()));
    }
    for (y, n) in &under_power {
        let _ = writeln!(o, "Cut {y}: n of V1 {n}. {}", under_power_sentence(*n));
    }
    if i.no_month > 0 {
        let _ = writeln!(o, "{} points were left out because the float date t1 has no month.", i.no_month);
    }
    let _ = writeln!(o, "\n## Pass table");
    let _ = writeln!(o, "| part | rule | result | verdict |");
    let _ = writeln!(o, "|---|---|---|---|");
    let un = i.universe.iter().map(|u| format!("{}: {} candidates, {} not a ticker now ({:.1}%), {} with no price file", u.year, u.candidates, u.no_ticker, 100.0 * no_ticker_share(u), u.no_price_file)).collect::<Vec<_>>().join("; ");
    let _ = writeln!(o, "| S survivorship | the candidate list is the committed file of `--cuts-file` (tracked by git, unchanged against HEAD), and in each blind cut at least 10% of the candidates have no ticker folder in the store today (amendment 3 b) | list committed: {}; {un} | {} |", if i.list_committed { "yes" } else { "NO" }, word(parts.s));
    let _ = writeln!(o, "| P point in time | the poison run (facts filed after f times {}, proxy rows and share counts filed after f times {}) and the truncation run (proxy rows and share counts filed after f dropped) give the same points, reasons and signals | {} points and {} tables compared in the poison run, {} differences{}; truncation: {} differences | {} |", wf::POISON_FACTS, POISON_ROWS, i.poison.rows, i.poison.tables, i.poison.differences.len(), i.poison.differences.first().map_or(String::new(), |d| format!(" (first: {d})")), i.trunc.len(), word(parts.p));
    let h = |e: &Evaluation| format!("mean {:+.4}, standard error {:.4}", e.h.mean, e.h.se);
    let _ = writeln!(o, "| H placebo | the mean of the placebo means is inside 2 standard errors of 0, in the low run and in the high run | low: {}; high: {} | {} |", h(i.low), h(i.high), parts.h.word());
    let bcells: Vec<String> = i.bands.iter().filter(|c| c.cut == SEEN_B_CUT).map(|c| format!("{} T+{}", c.series, c.horizon)).collect();
    let _ = writeln!(o, "| B bands | the T1 band rule in at least 80% of the cells of the cuts of the table (cut {SEEN_B_CUT} is printed, marked \"{SEEN_B_LABEL}\", and not counted: {} cells) | {ok} of {n} cells | {} |", bcells.len(), word(parts.b));
    let v1_text = |e: &Evaluation| format!("mean {}; {}; {}; {}", f3(e.v1.mean), cond(e, 0), cond(e, 1), cond(e, 2));
    if !stopped {
        let _ = writeln!(o, "| V1 rank (the two upper thirds, 1-year excess return, 3 Newey-West lags) | mean above 0 and above the 95th percentile of the placebo means; the Newey-West t and the two-way cluster t each above the 95th percentile of the same t over the {} placebo runs (the larger of the two placebos); both exit bounds give the same verdict | low bound: {} ({}). High bound: {} ({}) | {} |", i.runs, v1_text(i.low), word(i.low.v1_pass()), v1_text(i.high), word(i.high.v1_pass()), v1_verdict.word());
    } else {
        let why = if h_verdict == Verdict::NotDecided { "not read: H is not decided".to_string() } else { "not read: H failed first".to_string() };
        let _ = writeln!(o, "| V1 rank | as above | {why} | {} |", if h_verdict == Verdict::NotDecided { NOT_DECIDED.to_string() } else { "FAIL (not read)".to_string() });
    }
    let _ = writeln!(o, "| TOTAL | S, P, H, B and V1 all pass (V2 and V3 are outside the TOTAL) | {parts_text} | {total_word} |");
    if !stopped && v1_verdict == Verdict::Fail {
        let _ = writeln!(o, "\n{}", v1_fail_sentence(i.s90));
    }
    let _ = writeln!(o, "\nS: {S_SHARE_NOTE}");
    if stopped {
        let _ = writeln!(o, "\nSTOPPED AFTER H ({}): the mean of the placebo means is outside 2 standard errors of 0 in {}. No V row is read as a result.", h_verdict.word(), if h_verdict == Verdict::Fail { "both runs" } else { "one run" });
    }
    let _ = writeln!(o, "\n## V2 and V3 (their own lines; outside the TOTAL)");
    for (name, e) in [("low bound", i.low), ("high bound", i.high)] {
        let beaten = e.v3_beaten();
        let _ = writeln!(o, "- V2 ({name}; the top fifth of the selected points less the equal weight, 1 year): positive in {:.0}% of {} cuts, mean excess {}; {}: {}.", 100.0 * e.v2.share_positive, e.v2.per_cut.len(), pct(e.v2.mean_excess), cond(e, 3), word(e.v2_pass()));
        for (k, v) in e.v3.iter().enumerate() {
            let _ = writeln!(o, "- V3 ({name}; against {}; the 1-year excess return in the slot, 3 lags): mean difference {}; {}: {}.", v.rival, f3(v.mean_diff), cond(e, 4 + k), if beaten[k] { "beaten" } else { "not beaten" });
        }
    }
    let _ = writeln!(o, "\n## V1 descriptions (no placebo, no verdict)");
    let _ = writeln!(o, "| population | low bound: mean rank correlation, Newey-West t (3 lags), cuts | high bound: mean rank correlation, Newey-West t (3 lags), cuts |");
    let _ = writeln!(o, "|---|---|---|");
    for d in i.desc {
        let _ = writeln!(o, "| {} | {}, {}, {} | {}, {}, {} |", d.name, f3(d.low.mean), t1s(d.low.nw.map(|x| x.t)), d.low.per_cut.len(), f3(d.high.mean), t1s(d.high.nw.map(|x| x.t)), d.high.per_cut.len());
    }
    let _ = writeln!(o, "\n3-year return in the slot (printed, not deciding; the 3-year windows overlap):");
    let _ = writeln!(o, "| population | low bound | high bound |");
    let _ = writeln!(o, "|---|---|---|");
    for d in i.desc_3y {
        let _ = writeln!(o, "| {} | {}, {}, {} | {}, {}, {} |", d.name, f3(d.low.mean), t1s(d.low.nw.map(|x| x.t)), d.low.per_cut.len(), f3(d.high.mean), t1s(d.high.nw.map(|x| x.t)), d.high.per_cut.len());
    }
    let _ = writeln!(o, "\nRank correlation of each cut (selected points, 1-year excess return):");
    for (name, e) in [("low", i.low), ("high", i.high)] {
        let _ = writeln!(o, "- {name} bound: {}", e.v1.per_cut.iter().map(|(c, n, r)| format!("cut {c}: n {n}, {}", f3(*r))).collect::<Vec<_>>().join("; "));
    }
    let sel = population(i.points, Pop::Selected);
    let _ = writeln!(o, "\n## Returns and exits of the selected points (1 year)");
    let _ = writeln!(o, "| start year | selected points | with a return t1 to t2 | exits (merger / Form 25 only / failure / other) | split flagged, left out | missing, left out |");
    let _ = writeln!(o, "|---|---|---|---|---|---|");
    let years: BTreeSet<i32> = i.points.iter().map(|p| p.start_year).collect();
    for y in &years {
        let ys: Vec<&HPoint> = sel.iter().copied().filter(|p| p.start_year == *y).collect();
        let c = return_counts(&ys, 1);
        let _ = writeln!(o, "| {y} | {} | {} | {} ({} / {} / {} / {}) | {} | {} |", c.points, c.value, c.exits, c.exit_merger, c.exit_form25, c.exit_failure, c.exit_other, c.split, c.missing);
    }
    let tot = return_counts(&sel, 1);
    let _ = writeln!(o, "Exits with a return to the last price set to 0 for lack of a number (no clean count at an end: {}; a split flag at the last row: {}). Cut 2011 is left out of the V1 description rows, the 3-year rows and the control row (it is not a cut of the table, amendment 1; its B row was seen on 2026-12-02).", tot.exit_no_count, tot.exit_split);
    let _ = writeln!(o, "The two bounds (amendment 3 a; M5, `analysis/macro/2026-11-30-delisting-returns.md`), the last return of a point whose company left before the end of its window, chained after the return to its last price: a merger {:+.0}% (low) and {:+.0}% (high); a Form 25 only exit {:+.0}% and {:+.0}%; a failure {:+.0}% and {:+.0}%; another exit {:+.0}% and {:+.0}%. The exit classes are those of PR 427: 8-K item 2.01 merger, item 1.03 failure, Form 25 only, and the rest (Form 15, no exit form) other. {DEAL_PRICE_LINE}.", 100.0 * M5_FAILURE, 100.0 * M5_MERGER, 100.0 * WORST, 100.0 * M5_OTHER, 100.0 * WORST, 100.0 * M5_FAILURE, 100.0 * WORST, 100.0 * M5_OTHER);
    let _ = writeln!(o, "\n## Month groups (selected points, by start year and start month)");
    for y in &years {
        let mut m: BTreeMap<u32, usize> = BTreeMap::new();
        for p in sel.iter().filter(|p| p.start_year == *y) {
            *m.entry(p.month).or_default() += 1;
        }
        let _ = writeln!(o, "- {y}: {} ({} groups under {MIN_MONTH_POINTS} points take their calendar quarter)", m.iter().map(|(k, n)| format!("month {k:02}: {n}")).collect::<Vec<_>>().join(", "), m.values().filter(|n| **n < MIN_MONTH_POINTS).count());
    }
    let _ = writeln!(o, "\n## Cells of part B (revenue and free cash flow, row of record, T+1 to T+3)");
    let _ = writeln!(o, "| cut | series | horizon | n | below P10 | inside | above P90 | rule | note |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|");
    for c in i.bands {
        let note = if c.cut == SEEN_B_CUT { format!("{SEEN_B_LABEL}; not a cut of the table; not counted") } else { String::new() };
        let _ = writeln!(o, "| {} | {} | T+{} | {} | {:.1}% | {:.1}% | {:.1}% | {} | {note} |", c.cut, c.series, c.horizon, c.n, c.shares[0], c.shares[1], c.shares[2], if c.ok { "ok" } else { "FAILS" });
    }
    if let Some(c) = i.control {
        let _ = writeln!(o, "\n## Control row (the closes of the survivors; a report, not a decision; computed inside this logged read only)");
        let _ = writeln!(o, "The same V1 (selected points, 1-year excess return, 3 lags, no placebo) on the {} selected survivors with closes at both ends: mean rank correlation {}, Newey-West t {}, over {} cuts.", c.points, f3(c.v1.mean), t1s(c.v1.nw.map(|x| x.t)), c.v1.per_cut.len());
    }
    let _ = writeln!(o, "\n## Limits");
    let _ = writeln!(o, "- Every return is a proxy return (the float over the cover share count). The level of the proxy is below the close for small floats (affiliate shares); the two upper float thirds are the remedy of design 3b item 6.");
    let _ = writeln!(o, "- The exits are two bounds, not a measure: V1 decides only when both bounds agree. The exit classes have known limits (the acquirer also files item 2.01; an item filed before the last 10-K is not counted).");
    let _ = writeln!(o, "- The cuts are start years; the 1-year windows of successive float dates do not overlap. The Newey-West lags are 3, as in the power cell.");
    let _ = writeln!(o, "- The model uses the default beta in all years (`run_model` gives no market index), so the beta is the same in the seen and the blind years. The refusal for \"no fixed point of the equity weight\" (the share for each cut is in the counts below) reads no price after f and no fact filed after f (test `the_fixed_point_reads_no_price_or_fact_filed_after_f`).");
    let _ = writeln!(o, "- The F7 fallback can take a count kind with a price spike as the neighbour; this is a conservative choice (it flags more, not less).");
    let _ = writeln!(o, "\n---\n");
    o.push_str(&wf_float::render_counts(i.counts, ""));
    o
}

// ---------------------------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------------------------

/// What the blind read has from the counts step.
pub struct Ctx<'a> {
    pub repo: &'a Path,
    pub cache: &'a Path,
    pub args_text: String,
    pub runs: usize,
    pub key: wf::BlindKey,
    pub registry: &'a Registry,
    pub splits: &'a [crate::market::splits::Split],
    pub survivors: &'a BTreeMap<u64, PathBuf>,
    pub cuts: &'a [i32],
    pub points: &'a [Point],
    pub results: &'a [(i32, PointResult)],
    pub sigs: &'a [Option<Signal>],
    pub meta: &'a BTreeMap<u64, Meta>,
    pub inputs: &'a [CompanyInput],
    pub tables: &'a BTreeMap<i32, CutTable>,
    pub env: &'a ModelEnv<'a>,
    pub counts: &'a [CutCounts],
    /// `RECORD_S90` (or the fixture policy value).
    pub s90: Option<S90>,
    pub head: &'a str,
    /// The candidate file is tracked by git and unchanged against HEAD.
    pub list_committed: bool,
}

/// The points that stay, with their returns: one `HPoint` for each point that no rule left and that has a signal. A point whose t1 has no
/// month is left out and counted (the second number); it is never a month 0.
pub fn harness_points(c: &Ctx) -> (Vec<HPoint>, usize) {
    let mut no_month = 0;
    let mut exit_of_cik: BTreeMap<u64, ExitClass> = BTreeMap::new();
    let mut out = Vec::new();
    for ((p, (_, r)), sig) in c.points.iter().zip(c.results).zip(c.sigs) {
        let (None, Some(sig), Some(m)) = (r.left, sig, c.meta.get(&p.cik)) else { continue };
        let exit = *exit_of_cik.entry(p.cik).or_insert_with(|| wf_float::read_filings(c.cache, p.cik).map_or(ExitClass::Other, |f| exit_class(crate::market::universe_cli::exit_of(&f))));
        let Some(month) = month_of(&p.t1) else {
            no_month += 1;
            continue;
        };
        out.push(HPoint {
            cik: p.cik,
            start_year: p.start_year,
            month,
            f_day: mapcheck::dates::parse(&p.f).unwrap_or(0),
            float: p.float_t0,
            signal: sig.ratio,
            rivals: sig.rivals,
            r1: return_of(&m.rows, &p.t1, 1),
            r3: return_of(&m.rows, &p.t1, 3),
            exit,
            close_r1: close_return(&m.rows, &m.prices, &p.t1, 1),
            selected: false,
        });
    }
    mark_selected(&mut out);
    (out, no_month)
}

/// The calendar month (1 to 12) of an ISO date `YYYY-MM-DD`; `None` for anything else.
pub fn month_of(date: &str) -> Option<u32> {
    date.get(5..7).and_then(|m| m.parse().ok()).filter(|m| (1..=12).contains(m))
}

fn sig_of(p: &Point, r: &PointResult, s: &Option<Signal>) -> Sig {
    Sig { cik: p.cik, start_year: p.start_year, left: r.left, why: r.why.clone(), signal: s.clone() }
}

/// Part P on the real run: the facts filed after f times 1,000 (the loader with the poison), the proxy rows and the share counts filed after f times 40 (`POISON_ROWS`).
fn poison_run(c: &Ctx) -> PoisonResult {
    bump();
    let ciks: Vec<u64> = c.points.iter().map(|p| p.cik).collect::<BTreeSet<_>>().into_iter().collect();
    let loaded: Vec<(u64, Loaded)> = ciks.par_iter().map(|k| (*k, wf_float::load(c.registry, c.cache, *k, c.survivors, c.cuts, c.splits, wf_float::LoadHow { poison: Some(wf::POISON_FACTS), keep_prices: false, truncate_at: None, dates: None }))).collect();
    let mut inputs_p: Vec<CompanyInput> = Vec::new();
    let mut idx: BTreeMap<u64, Option<usize>> = BTreeMap::new();
    for (cik, l) in loaded {
        idx.insert(cik, l.company.map(|co| {
            inputs_p.push(co);
            inputs_p.len() - 1
        }));
    }
    let tables_p = wf::tables_of(&inputs_p, c.cuts);
    let rules = Rules::default();
    let rules_no_price = Rules { equity_weight_one: true, ..Rules::default() };
    let env_p = ModelEnv { tables: &tables_p, rules: &rules, rules_no_price: &rules_no_price, curves: c.env.curves };
    let clean: Vec<Sig> = c.points.iter().zip(c.results).zip(c.sigs).map(|((p, (_, r)), s)| sig_of(p, r, s)).collect();
    let poisoned: Vec<Sig> = c
        .points
        .par_iter()
        .map(|p| {
            let m = c.meta.get(&p.cik).map(|m| Meta { filings: m.filings.clone(), old_listed: m.old_listed, listed_now: m.listed_now, rows: poison_rows_after(&m.rows, &p.f, POISON_ROWS), company: idx.get(&p.cik).copied().flatten(), prices: Vec::new() });
            let (left, why, sig) = wf_float::outcome_full(p, m.as_ref(), &inputs_p, &env_p, &p.f);
            Sig { cik: p.cik, start_year: p.start_year, left, why, signal: sig }
        })
        .collect();
    let mut diffs = wf::compare_poison(c.tables, &[], &tables_p, &[]).differences;
    diffs.extend(compare_sigs(&clean, &poisoned));
    p_result(clean.len(), c.tables.len(), diffs)
}

/// Part P, truncation, on the real run: each point is run again from the INPUT cut at its f (the facts and the float rows of the company
/// filed after f are dropped when the company is loaded), through the same chain, and its decision, reason and signal are compared with the
/// clean run.
fn truncation_run(c: &Ctx) -> Vec<String> {
    let truncated: Vec<Sig> = c
        .points
        .par_iter()
        .map(|p| {
            let l = wf_float::load(c.registry, c.cache, p.cik, c.survivors, c.cuts, c.splits, wf_float::LoadHow { poison: None, keep_prices: false, truncate_at: Some(&p.f), dates: None });
            let inputs: Vec<CompanyInput> = l.company.into_iter().collect();
            let m = Meta { filings: l.filings, old_listed: l.old_listed, listed_now: l.listed_now, rows: l.rows, company: if inputs.is_empty() { None } else { Some(0) }, prices: Vec::new() };
            let (left, why, signal) = wf_float::outcome_full(p, Some(&m), &inputs, c.env, &p.f);
            Sig { cik: p.cik, start_year: p.start_year, left, why, signal }
        })
        .collect();
    truncation_differences(c.points, &|i| sig_of(&c.points[i], &c.results[i].1, &c.sigs[i]), &|i| truncated[i].clone())
}

/// Part B on the real run: the band row of each point that has the standard template and an observation at f.
fn band_cells_of(c: &Ctx, cuts: &[i32]) -> Vec<BandCell> {
    bump();
    let run = wf::Run { tables: c.tables, rules: c.env.rules, curves: c.env.curves, index: None, poison_prices: None };
    let rows: Vec<wf::ObsRow> = c
        .points
        .par_iter()
        .zip(c.results.par_iter())
        .filter_map(|(p, (_, r))| {
            if r.left.is_some_and(|l| !matches!(l.stage(), 'c' | 'd')) {
                return None;
            }
            let co = &c.inputs[c.meta.get(&p.cik)?.company?];
            let cut = p.f.get(..4)?.parse::<i32>().ok()? - 1;
            let o = co.obs.iter().find(|o| o.cut == cut && o.filed == p.f)?;
            let band = wf::band_row(co, o, c.tables.get(&cut)?, &run);
            Some(wf::ObsRow { ticker: co.ticker.clone(), cut: p.start_year, filed: p.f.clone(), class: "standard", price: None, refusal: None, value: None, band })
        })
        .collect();
    wf::band_cells(&rows, cuts)
}

/// The blind read of record: everything after the counts. It runs only inside the logged read (`--blind-read-of-record`).
pub fn finish(c: &Ctx) -> R<String> {
    let (hp, no_month) = harness_points(c);
    let all_cuts: Vec<i32> = hp.iter().map(|p| p.start_year).collect::<BTreeSet<_>>().into_iter().collect();
    let eval_cuts: Vec<i32> = BLIND_CUTS.iter().copied().filter(|y| all_cuts.contains(y)).collect();
    let low = eval_v1(&hp, Bound::Low, &eval_cuts, c.runs);
    let high = eval_v1(&hp, Bound::High, &eval_cuts, c.runs);
    let desc_of = |inputs: &dyn Fn(Pop, Bound) -> Vec<wf::Pt>| -> Vec<DescRow> {
        [("the two upper float thirds (the decision population)", Pop::Selected), ("all points that stay (a description)", Pop::All), ("the lower float third (a description)", Pop::Lower)]
            .iter()
            .map(|(name, pop)| DescRow { name: name.to_string(), low: describe_v1(&inputs(*pop, Bound::Low), &eval_cuts), high: describe_v1(&inputs(*pop, Bound::High), &eval_cuts) })
            .collect()
    };
    let desc = desc_of(&|pop, b| v1_inputs(&hp, pop, b));
    let desc_3y = desc_of(&|pop, b| v1_inputs_3y(&hp, pop, b));
    let control = {
        let sel: Vec<&HPoint> = population(&hp, Pop::Selected).into_iter().filter(|p| p.close_r1.is_some()).collect();
        let pts = build_pts(&sel, &|p| p.close_r1, &|p| p.close_r1);
        ControlRow { points: sel.len(), v1: describe_v1(&pts, &eval_cuts) }
    };
    let universe = universe_rows(c.points, &|k| c.survivors.contains_key(&k), &|k| c.meta.get(&k).is_some_and(|m| !m.prices.is_empty()));
    let poison = poison_run(c);
    let trunc = truncation_run(c);
    let bands = band_cells_of(c, &all_cuts);
    Ok(render_v6(&PageIn {
        runs: c.runs,
        key: &c.key,
        design_file: wf_float::DESIGN_V6,
        head: c.head,
        args: &c.args_text,
        counts: c.counts,
        s90: c.s90,
        universe: &universe,
        list_committed: c.list_committed,
        no_month,
        poison: &poison,
        trunc: &trunc,
        bands: &bands,
        points: &hp,
        low: &low,
        high: &high,
        desc: &desc,
        desc_3y: &desc_3y,
        control: Some(&control),
    }))
}
