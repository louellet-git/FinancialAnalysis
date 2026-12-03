//! `fa dcf walkforward-power`: the power of the walk-forward test (ticket `T-20261201-m2-power`; plan
//! `analysis/priors/walk_forward_power_plan_2026-12-01.md`; design `analysis/priors/walk_forward_design_2026-11-30.md`, version 5).
//!
//! A description of the power of the test, not a trial: no pass rule, not a variant, it does not change the record. The command
//! REUSES the frozen code of `walkforward.rs`: `evaluate` (the placebo runs and the critical values), `v1`, `v2`, `v3` and the
//! pass conditions of `Evaluation` (`v1_pass`, `v2_pass`, `v3_beaten`). It copies none of them.
//!
//! The method: the score of each point (`ratio`, P50 / price) is REPLACED by a synthetic signal with a known Spearman rank
//! correlation with the 3-year excess return inside each cut (a Gaussian copula on the ranks of the return). The real
//! P50 / price is never read by the power code; it enters only through the measured persistence (`measure_rho_p`), which the
//! caller passes as an input (`Cfg::rho_p`).
//!
//! Tie rule. The synthetic signal is continuous (a sum of Gaussian numbers), so the score has NO ties. The returns and the rivals
//! are ranked by `auto_returns::ranks` (average rank for equal values), as in the frozen test. The reuse of the in-cut critical values
//! from one set to another is exact only when the score has no ties: that holds here.

use super::auto_returns::{ranks, spearman};
use super::walkforward::{blind_cut, cut_vecs, evaluate, git, load_company, placebo_rows, placebo_rows_from, points, price_file, rho, rivals, stat_row, tables_of, v1, v2, v3, compute, CompanyInput, Evaluation, HResult, PlaceboRow, Pt, Run, StatRow, TodayList, UniverseSource, V3};
use super::wf_stats::percentile_of;
use super::DcfError;
use crate::ratemodels::rng::Rng;
use crate::trading::stats::norm_inv;
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The fixed grid of the plan (no change after a result).
pub const STRENGTHS: [f64; 7] = [0.0, 0.02, 0.03, 0.05, 0.08, 0.10, 0.15];
/// The first line of the page.
pub const FIRST_LINE: &str = "A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.";
pub const PLAN_FILE: &str = "analysis/priors/walk_forward_power_plan_2026-12-01.md";
pub const RECORD_FILE: &str = "analysis/priors/walkforward_record_2026-12-01.md";
/// The size check of the design (condition 8): the V1 pass share at strength 0.
pub const SIZE_LOW: f64 = 0.01;
pub const SIZE_HIGH: f64 = 0.09;
/// The power level.
pub const LEVEL: f64 = 0.80;
/// The seeds (disjoint streams): the simulations, the calibration, the critical values, the rivals of a panel.
const SIM_SEED: u64 = 100_000;
const CAL_SEED: u64 = 900_000;
const CRIT_SEED: u64 = 300_000;
const RIVAL_SEED: u64 = 700_000;
/// The number of conditions that the passes read: V1 mean, V1 NW t, V1 cluster t, V2 NW t, V3 t for each rival.
const CONDITIONS: usize = 7;
const CONDITION_NAMES: [&str; CONDITIONS] = ["V1 mean", "V1 Newey-West t", "V1 cluster t", "V2 Newey-West t", "V3 t (free cash flow yield)", "V3 t (earnings yield)", "V3 t (book to price)"];

pub const USAGE: &str = "\
fa dcf walkforward-power [--real-cuts Y1..Y2 --cache DIR [--tickers-file F]] [--panel-synth] [OPTIONS]
  The power of the walk-forward test: for a synthetic signal of a known Spearman strength with the 3-year excess return, the share of
  simulations that pass V1 and V1+V2+V3 under the frozen rules (design version 5). A description of the power, not a trial; no pass
  rule changes. Plan: analysis/priors/walk_forward_power_plan_2026-12-01.md.
  --real-cuts Y1..Y2   the real points: read the store with the functions of `fa dcf walkforward` (the same points as the record run;
                       the page prints the store commit and the code commit). The real P50 / price is read only for its persistence
  --cache DIR          the data store (default <repo>/data/raw); --tickers-file F the universe; --limit N the first N tickers only
  --panel-synth        a synthetic panel for each cell of --names x --cuts (the cell 340 x 7 is read first; it is also run with --real-cuts)
  --names L            names with a model in each cut, a list (default 400; the plan: 340,1500,2500)
  --cuts L             number of cuts, a list (default 7; the plan: 3,7,11)
  --cuts-with-3y L     cuts that have 3-year returns, a list as long as --cuts (default: cuts - 1)
  --source-note TEXT   the source of the counts and of the calibration inputs, printed on the page
  --factor-share X     share of the return variance of a cut that a common factor of the date gives (default 0.2)
  --rank-persist X     persistence (Spearman) of the return ranks of a company between adjacent cuts (default 0.3)
                       (--factor-share, --rank-persist, --presence, --rival-rho and --rival-rho-fcf/-earn/-book are for synthetic-only runs;
                       with --real-cuts they are set by matching the real statistics (plan, amendment 6) and an explicit option is refused)
  --rho-p X            persistence (Spearman) of the signal between adjacent cuts, variant b (default: measured on the real points, else 0.7)
  --window-years X     length of the return window in years (default 3); --cut-gap-years X the gap between cuts (default 1)
  --presence X         share of the companies of a cut that are in the next cut (default 0.85)
  --rival-rho X        the Spearman correlation of each rival with the 3-year excess return (default 0.02); --rival-rho-fcf, --rival-rho-earn, --rival-rho-book: one rival
  --sims N             simulations for each strength and cell (default 200)
  --placebo-runs N     placebo runs of each critical value: N in-cut runs (once) and N persistent runs (pooled for each strength over 10 signal
                       draws; the count is rounded down to a multiple of 10); both follow N (default 500, the number of the design)
  --cal-sims N         simulations for the calibration of the strength (default 200)
  --seed N             a number added to the simulation seeds (default 0)
  --match-rank-persist X  the match of the rank-persistence input to a real value X of the version 6 statistic (synthetic only; print and stop)
  --strengths L        a strength grid for a synthetic-only run, a list (strength 0 is added first; refused with --real-cuts)
  --panel-seeds A..B   (synthetic only, one cell; amendment 2 of the version 6 design) run the cell once for each panel seed A to B (for example
                       1..10, at most 20): each seed gives its own synthetic panel, its own critical values and its own simulations (the --seed of
                       panel k is --seed + (k - 1) x 10000). The page is the MEAN page: the power of each panel for each strength and variant, the
                       mean, min, max, sd (n - 1), se (sd / sqrt K), the s90 of the MEAN curve, and the V1 critical values of each panel.
                       Variant b is labelled 'the read (amendment 2)', variant a 'a bound, not read'. Without this option the output is unchanged
  --placebo-n-search   (needs --panel-seeds; synthetic only, refused with --real-cuts and with --strengths; strength 0, no signal) the search of the
                       placebo count N: for each panel, 5,000 in-cut and 5,000 persistent V1 placebo runs; for each N of 500, 1,000, 2,000, 3,000,
                       5,000 the first N runs, the 95th percentile of V1 mean, Newey-West t and cluster t, and its bootstrap se (1,000 resamples,
                       seed 7); N of a panel = the smallest N at which every se is under 2% of its percentile (over 5,000 if none); the result is
                       the largest N over the panels. No power run
  --out FILE           write the page to this file
  --return-sd          with --real-cuts: print only the cross-section standard deviation of the 1-year and 3-year excess return of each cut, then stop";

// ---------------------------------------------------------------------------------------------
// Small functions with fixed answers
// ---------------------------------------------------------------------------------------------

/// The Wilson interval (95%) of a share `k / n`.
pub fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (f64::NAN, f64::NAN);
    }
    let (z, nf, p) = (1.96_f64, n as f64, k as f64 / n as f64);
    let denom = 1.0 + z * z / nf;
    let centre = (p + z * z / (2.0 * nf)) / denom;
    let half = z * (p * (1.0 - p) / nf + z * z / (4.0 * nf * nf)).sqrt() / denom;
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

/// The AR(1) coefficient of a Gaussian chain whose Spearman correlation between adjacent steps is `rho_s`: `2 sin(pi rho_s / 6)`.
pub fn ar_coef(rho_s: f64) -> f64 {
    2.0 * (std::f64::consts::PI * rho_s / 6.0).sin()
}

/// The strength at which a power curve crosses `level`, by linear interpolation between the grid points (sorted by strength).
/// `None`: the curve does not reach `level`.
pub fn strength_at(rows: &[(f64, f64)], level: f64) -> Option<f64> {
    if rows.first()?.1 >= level {
        return Some(rows[0].0);
    }
    rows.windows(2).find(|w| w[0].1 < level && w[1].1 >= level).map(|w| w[0].0 + (level - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0))
}

/// The two consecutive grid strengths that bracket `level` (the power is below it at the first and at or above it at the second).
/// `None`: no pair brackets it.
pub fn bracket(rows: &[(f64, f64)], level: f64) -> Option<(f64, f64)> {
    rows.windows(2).find(|w| w[0].1 < level && w[1].1 >= level).map(|w| (w[0].0, w[1].0))
}

/// Exactly 4 strengths, evenly spaced, strictly between `lo` and `hi` (design power plan, section 2).
pub fn four_between(lo: f64, hi: f64) -> [f64; 4] {
    [1.0, 2.0, 3.0, 4.0].map(|j| lo + (hi - lo) * j / 5.0)
}

/// The normal scores of a list: `Phi^-1((rank - 0.5) / n)`, the Gaussian copula of the ranks.
pub fn normal_scores(x: &[f64]) -> Vec<f64> {
    let n = x.len() as f64;
    ranks(x).iter().map(|r| norm_inv((r - 0.5) / n)).collect()
}

/// The mean Spearman correlation of `ratio` for the same companies between adjacent cuts (adjacent in the list `cuts`), over the pairs
/// of cuts with at least 5 common companies. `None`: no pair.
pub fn measure_rho_p(pts: &[Pt], cuts: &[i32]) -> Option<f64> {
    let by_cut: Vec<HashMap<usize, f64>> = cuts.iter().map(|c| pts.iter().filter(|p| p.cut == *c).map(|p| (p.company, p.ratio)).collect()).collect();
    let r: Vec<f64> = by_cut
        .windows(2)
        .filter_map(|w| {
            let mut common: Vec<usize> = w[0].keys().filter(|k| w[1].contains_key(k)).copied().collect();
            common.sort_unstable();
            spearman(&common.iter().map(|k| w[0][k]).collect::<Vec<_>>(), &common.iter().map(|k| w[1][k]).collect::<Vec<_>>())
        })
        .collect();
    (!r.is_empty()).then(|| r.iter().sum::<f64>() / r.len() as f64)
}

/// The mean over the cuts of the Spearman correlation of a signal with a return (`cut_vecs` and `rho` of the frozen code).
fn mean_rho_of(pts: &[Pt], cuts: &[i32], sig: &dyn Fn(&Pt) -> Option<f64>, ret: &dyn Fn(&Pt) -> Option<f64>) -> f64 {
    let r: Vec<f64> = cut_vecs(pts, cuts, sig, ret).iter().filter_map(rho).collect();
    if r.is_empty() {
        f64::NAN
    } else {
        r.iter().sum::<f64>() / r.len() as f64
    }
}

// ---------------------------------------------------------------------------------------------
// The signal injection (item 1) and the persistence of its noise (item 2)
// ---------------------------------------------------------------------------------------------

/// The points with the normal scores of the return (the part of the signal that depends on the return, it does not depend on the
/// strength) and the chains of each company across its cuts (for the persistence of the noise).
pub struct Prep {
    pub pts: Vec<Pt>,
    pub cuts: Vec<i32>,
    /// The normal score of the 3-year return in the V1 sample of the cut; for a point with no 3-year return, the normal score of its
    /// 1-year return among the points of the cut that have no 3-year return; `None` for a point with neither (its signal is noise).
    z: Vec<Option<f64>>,
    /// For each company: (point index, position of its cut in `cuts`), in the order of the cuts.
    chains: Vec<Vec<(usize, usize)>>,
}

impl Prep {
    pub fn new(pts: &[Pt], cuts: &[i32]) -> Prep {
        let mut z = vec![None; pts.len()];
        for cut in cuts {
            let a: Vec<usize> = (0..pts.len()).filter(|i| pts[*i].cut == *cut && pts[*i].r3.is_some()).collect();
            for (k, s) in normal_scores(&a.iter().filter_map(|i| pts[*i].r3).collect::<Vec<_>>()).into_iter().enumerate() {
                z[a[k]] = Some(s);
            }
            let b: Vec<usize> = (0..pts.len()).filter(|i| pts[*i].cut == *cut && pts[*i].r3.is_none() && pts[*i].r1.is_some()).collect();
            for (k, s) in normal_scores(&b.iter().filter_map(|i| pts[*i].r1).collect::<Vec<_>>()).into_iter().enumerate() {
                z[b[k]] = Some(s);
            }
        }
        let mut by_company: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (i, p) in pts.iter().enumerate() {
            if let Some(pos) = cuts.iter().position(|c| *c == p.cut) {
                by_company.entry(p.company).or_default().push((i, pos));
            }
        }
        let chains = by_company.into_values().map(|mut c| {
            c.sort_by_key(|x| x.1);
            c
        }).collect();
        Prep { pts: pts.to_vec(), cuts: cuts.to_vec(), z, chains }
    }
}

/// The noise of each point: variant a (`ar` = 0) a new Gaussian number for each point; variant b the AR(1) chain of each company across its
/// cuts (`e = phi^g e_prev + sqrt(1 - phi^2g) eps`, `g` cuts apart), so the noise of a company has the cut-to-cut correlation `ar`.
pub fn noise(prep: &Prep, ar: f64, seed: u64) -> Vec<f64> {
    let mut e = vec![0.0; prep.pts.len()];
    for chain in &prep.chains {
        let mut prev: Option<(usize, f64)> = None;
        for &(i, pos) in chain {
            let eps = Rng::for_path(seed, i as u64).normal();
            e[i] = match prev {
                Some((pp, pe)) => {
                    let phi = ar.powi(pos.saturating_sub(pp).max(1) as i32);
                    phi * pe + (1.0 - phi * phi).max(0.0).sqrt() * eps
                }
                None => eps,
            };
            prev = Some((pos, e[i]));
        }
    }
    e
}

/// The points with `ratio` replaced by the signal `a z + sqrt(1 - a^2) e` (the Gaussian copula). `a` is the weight of the return.
pub fn signal_points(prep: &Prep, e: &[f64], a: f64) -> Vec<Pt> {
    let b = (1.0 - a * a).max(0.0).sqrt();
    prep.pts.iter().enumerate().map(|(i, p)| Pt { ratio: prep.z[i].map_or(e[i], |z| a * z + b * e[i]), ..p.clone() }).collect()
}

/// The weight `a` for a target mean Spearman correlation of the signal with the 3-year excess return over the cuts of the V1 sample.
/// The start is the closed form of the Gaussian copula, `a = 2 sin(pi rho / 6)`; then `a <- a target / realised` on `cal_sims`
/// calibration simulations (seeds apart from the simulations of the power) until the realised mean is within 0.0002.
pub fn calibrate_a(prep: &Prep, ar: f64, target: f64, cal_sims: usize) -> f64 {
    calibrate_a_report(prep, ar, target, cal_sims).0
}

/// `calibrate_a` with the flag of convergence: `false` if the 12 steps ended with the realised mean farther than 0.0002 from the target
/// (the page prints a warning).
pub fn calibrate_a_report(prep: &Prep, ar: f64, target: f64, cal_sims: usize) -> (f64, bool) {
    if target == 0.0 {
        return (0.0, true);
    }
    if target < 0.0 {
        // a negative strength: the same weight with the opposite sign (the signal `a z + b e` with `a < 0`)
        let (a, ok) = calibrate_a_report(prep, ar, -target, cal_sims);
        return (-a, ok);
    }
    let es: Vec<Vec<f64>> = (1..=cal_sims as u64).map(|k| noise(prep, ar, CAL_SEED + k)).collect();
    let realised = |a: f64| -> f64 {
        let m: Vec<f64> = es.par_iter().map(|e| mean_rho_of(&signal_points(prep, e, a), &prep.cuts, &|p| Some(p.ratio), &|p| p.r3)).filter(|x| x.is_finite()).collect();
        m.iter().sum::<f64>() / m.len().max(1) as f64
    };
    let mut a = (2.0 * (std::f64::consts::PI * target / 6.0).sin()).clamp(0.0, 0.999);
    for _ in 0..12 {
        let m = realised(a);
        if m.is_nan() || m <= 0.0 {
            return (a, false);
        }
        if (m - target).abs() < 2e-4 {
            return (a, true);
        }
        a = (a * target / m).min(0.999);
    }
    (a, false)
}

// ---------------------------------------------------------------------------------------------
// The passes with the frozen code (item 3)
// ---------------------------------------------------------------------------------------------

/// The critical values of a set: the first seven statistic rows of `evaluate` (V1 mean, V1 Newey-West t, V1 cluster t, V2 t, V3 t for each rival).
pub fn crit_of(e: &Evaluation) -> Vec<StatRow> {
    e.stats[..CONDITIONS].to_vec()
}

/// The critical values of the points `pts`: the frozen placebo runs (`evaluate`: `runs` in-cut and `runs` persistent).
pub fn crit_for(pts: &[Pt], cuts: &[i32], runs: usize) -> Vec<StatRow> {
    crit_of(&evaluate(pts, cuts, runs))
}

/// The seven statistic rows of the passes from placebo rows: the same `stat_row` as `evaluate` (95th percentiles of the in-cut and of the
/// persistent placebo, the larger is the critical value). The order is that of `Evaluation::stats`. `cut_v12` gives the in-cut rows of V1
/// and V2 (a shuffle of the score inside each cut: its null does not depend on the values of the score, so these rows are reused);
/// `cut_v3` gives the in-cut rows of the V3 swap (it reads the score against the returns: its null depends on the strength, so these rows
/// are own for each strength).
pub fn stat_rows(cut_v12: &[PlaceboRow], cut_v3: &[PlaceboRow], pers: &[PlaceboRow]) -> Vec<StatRow> {
    let get: [fn(&PlaceboRow) -> Option<f64>; CONDITIONS] = [|r| Some(r.mean), |r| r.nw3, |r| r.cluster, |r| r.v2_t, |r| r.v3[0].1, |r| r.v3[1].1, |r| r.v3[2].1];
    (0..CONDITIONS).map(|i| stat_row(CONDITION_NAMES[i], None, if i < 4 { cut_v12 } else { cut_v3 }, pers, get[i], true)).collect()
}

/// The number of independent signal draws over which the placebo of a strength is pooled (plan, section 7, amendment 1).
pub const DRAWS: usize = 10;

/// The placebo rows of a strength pooled over `DRAWS` independent signal draws of that strength: `runs / DRAWS` runs for each draw. The
/// draw `d` uses the seeds `d * per + 1` to `(d + 1) * per`, so no two runs of the pool share a permutation or a swap coin.
fn pooled(prep: &Prep, ar: f64, a: f64, runs: usize, seed: u64, persistent: bool) -> Vec<PlaceboRow> {
    let per = (runs / DRAWS).max(1);
    (0..DRAWS as u64).flat_map(|d| placebo_rows_from(&signal_points(prep, &noise(prep, ar, CRIT_SEED + seed + d), a), &prep.cuts, d * per as u64 + 1, per, persistent)).collect()
}

/// The persistent placebo rows of a strength (persistent V1 values and V3 swap values; never reused from another strength).
pub fn pooled_persistent(prep: &Prep, ar: f64, a: f64, runs: usize, seed: u64) -> Vec<PlaceboRow> {
    pooled(prep, ar, a, runs, seed, true)
}

/// The in-cut placebo rows of a strength, pooled the same way (used for the in-cut V3 swap, which depends on the strength).
pub fn pooled_incut(prep: &Prep, ar: f64, a: f64, runs: usize, seed: u64) -> Vec<PlaceboRow> {
    pooled(prep, ar, a, runs, seed, false)
}

/// The in-cut placebo rows of V1 and V2, once for a variant: from the set at strength 0 (reused for all strengths).
pub fn incut_rows(prep: &Prep, ar: f64, runs: usize, seed: u64) -> Vec<PlaceboRow> {
    placebo_rows(&signal_points(prep, &noise(prep, ar, CRIT_SEED + seed), 0.0), &prep.cuts, runs, false)
}

/// The frozen parts on `pts` with GIVEN critical values: the same statistics as `evaluate` (`v1`, `v2`, `v3`), the same statistic rows,
/// no placebo run. The pass conditions are those of `Evaluation` (`v1_pass`, `v2_pass`, `v3_beaten`).
pub fn verdict(pts: &[Pt], cuts: &[i32], crit: &[StatRow]) -> Evaluation {
    let cv3 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3);
    let (r1, r2) = (v1(&cv3, 3), v2(pts, cuts, 1));
    let r3: Vec<V3> = rivals().iter().map(|(n, f)| v3(pts, cuts, n, f, 3)).collect();
    let mut stats = crit[..CONDITIONS].to_vec();
    let real = [Some(r1.mean), r1.nw.map(|n| n.t), r1.cluster.map(|x| x.t), r2.nw.map(|n| n.t), r3[0].nw.map(|n| n.t), r3[1].nw.map(|n| n.t), r3[2].nw.map(|n| n.t)];
    for (s, r) in stats.iter_mut().zip(real) {
        s.real = r.filter(|x| x.is_finite());
    }
    let h = HResult { runs: 0, mean: f64::NAN, sd: f64::NAN, se: f64::NAN, pass: false, seed7: None };
    Evaluation { cuts: cuts.to_vec(), runs: 0, h, v1: r1, v2: r2, v3: r3, stats, cut_rows: vec![], pers_rows: vec![] }
}

/// The result of one simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub v1: bool,
    pub v2: bool,
    pub v3: [bool; 3],
    /// A condition that cannot be computed (no real value, or a critical value that is not finite).
    pub missing: [bool; CONDITIONS],
    pub rho_v1: f64,
    pub rho_v2: f64,
    pub persist: Option<f64>,
}

pub fn outcome(pts: &[Pt], cuts: &[i32], crit: &[StatRow]) -> Outcome {
    let e = verdict(pts, cuts, crit);
    let b = e.v3_beaten();
    let mut missing = [false; CONDITIONS];
    for (m, s) in missing.iter_mut().zip(&e.stats) {
        *m = s.real.is_none() || !s.crit.is_finite();
    }
    Outcome {
        v1: e.v1_pass(),
        v2: e.v2_pass(),
        v3: [b[0], b[1], b[2]],
        missing,
        rho_v1: e.v1.mean,
        rho_v2: mean_rho_of(pts, cuts, &|p| Some(p.ratio), &|p| p.r1),
        persist: measure_rho_p(pts, cuts),
    }
}

/// The mean realised Spearman correlation of each rival with the 3-year excess return.
pub fn rival_rhos(pts: &[Pt], cuts: &[i32]) -> [f64; 3] {
    let mut out = [f64::NAN; 3];
    for (k, (_, f)) in rivals().iter().enumerate() {
        out[k] = mean_rho_of(pts, cuts, f, &|p| p.r3);
    }
    out
}

/// The power at one strength.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerRow {
    pub strength: f64,
    pub a: f64,
    pub sims: usize,
    pub v1: usize,
    pub v2: usize,
    pub v3: [usize; 3],
    pub v3_all: usize,
    pub all: usize,
    /// Conditions that cannot be computed in any simulation (structural: the cell reads "not computable"), and in how many simulations each
    /// condition could not be computed (`missing_sims`; such a simulation counts as no pass).
    pub missing: [bool; CONDITIONS],
    pub missing_sims: [usize; CONDITIONS],
    /// For each condition: the in-cut 95th percentile, the persistent 95th percentile and the critical value used.
    pub crit_q: Vec<(f64, f64, f64)>,
    /// Realised mean Spearman with the 3-year excess (V1 sample), its standard deviation over the simulations, and with the 1-year excess (V2 sample).
    pub real_v1: f64,
    pub real_v1_sd: f64,
    pub real_v2: f64,
    pub rivals: [f64; 3],
    pub persist: f64,
}

impl PowerRow {
    pub fn v1_computable(&self) -> bool {
        !self.missing[..3].iter().any(|m| *m)
    }
    pub fn v2_computable(&self) -> bool {
        !self.missing[3]
    }
    pub fn v3_computable(&self, k: usize) -> bool {
        !self.missing[4 + k]
    }
    pub fn all_computable(&self) -> bool {
        self.missing.iter().all(|m| !*m)
    }
    /// V1 power, `None` if not computable.
    pub fn p_v1(&self) -> Option<f64> {
        self.v1_computable().then(|| self.v1 as f64 / self.sims as f64)
    }
    pub fn p_all(&self) -> Option<f64> {
        self.all_computable().then(|| self.all as f64 / self.sims as f64)
    }
}

/// The power at the strength `strength` (weight `a`): `cfg.sims` simulations with the critical values `crit`.
pub fn power_at(prep: &Prep, ar: f64, strength: f64, a: f64, cfg: &Cfg, crit: &[StatRow]) -> PowerRow {
    let outs: Vec<Outcome> = (1..=cfg.sims as u64)
        .into_par_iter()
        .map(|k| outcome(&signal_points(prep, &noise(prep, ar, SIM_SEED + cfg.seed + k), a), &prep.cuts, crit))
        .collect();
    let count = |f: &dyn Fn(&Outcome) -> bool| outs.iter().filter(|o| f(o)).count();
    let rhos: Vec<f64> = outs.iter().map(|o| o.rho_v1).filter(|x| x.is_finite()).collect();
    let m = rhos.iter().sum::<f64>() / rhos.len().max(1) as f64;
    let sd = (rhos.iter().map(|x| (x - m).powi(2)).sum::<f64>() / rhos.len().saturating_sub(1).max(1) as f64).sqrt();
    let mean_of = |f: &dyn Fn(&Outcome) -> f64| {
        let v: Vec<f64> = outs.iter().map(f).filter(|x| x.is_finite()).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let first = signal_points(prep, &noise(prep, ar, SIM_SEED + cfg.seed + 1), a);
    PowerRow {
        strength,
        a,
        sims: outs.len(),
        v1: count(&|o| o.v1),
        v2: count(&|o| o.v2),
        v3: [count(&|o| o.v3[0]), count(&|o| o.v3[1]), count(&|o| o.v3[2])],
        v3_all: count(&|o| o.v3.iter().all(|b| *b)),
        all: count(&|o| o.v1 && o.v2 && o.v3.iter().all(|b| *b)),
        missing: std::array::from_fn(|i| outs.is_empty() || outs.iter().all(|o| o.missing[i])),
        missing_sims: std::array::from_fn(|i| outs.iter().filter(|o| o.missing[i]).count()),
        crit_q: crit.iter().map(|r| (r.cut_q[2], r.pers_q[2], r.crit)).collect(),
        real_v1: m,
        real_v1_sd: sd,
        real_v2: mean_of(&|o| o.rho_v2),
        rivals: rival_rhos(&first, &prep.cuts),
        persist: mean_of(&|o| o.persist.unwrap_or(f64::NAN)),
    }
}

// ---------------------------------------------------------------------------------------------
// One set of points, two variants
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Cfg {
    pub strengths: Vec<f64>,
    pub sims: usize,
    pub runs: usize,
    pub cal_sims: usize,
    /// The persistence (Spearman) of the signal for variant b. An input: the real P50 / price is not read here.
    pub rho_p: f64,
    pub seed: u64,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { strengths: STRENGTHS.to_vec(), sims: 200, runs: 500, cal_sims: 200, rho_p: 0.7, seed: 0 }
    }
}

/// The result of one variant of the persistence on one set of points.
#[derive(Debug, Clone)]
pub struct VariantResult {
    pub name: String,
    /// The persistence of the noise (Spearman) of the variant.
    pub rho_p: f64,
    pub size_rate: Option<f64>,
    pub size_ok: bool,
    /// The size check failed: the Wilson interval of the share lies wholly outside 1% to 9%: STOP, no curve.
    pub stop: bool,
    /// The strength 0 row cannot be computed.
    pub not_computable: bool,
    pub rows: Vec<PowerRow>,
    pub fine: Vec<PowerRow>,
    pub s80_v1: Option<f64>,
    pub s80_all: Option<f64>,
    /// The 80% strength of V1 interpolated on the bracket points and the 4 added strengths (only when `fine` was asked).
    pub fine80_v1: Option<f64>,
    /// The bracket of 80% power of V1 on the grid, if any.
    pub bracket: Option<(f64, f64)>,
    /// Wilson 95% interval of the V1 pass share at strength 0.
    pub size_interval: Option<(f64, f64)>,
    /// Warnings of the calibration of the weights.
    pub warnings: Vec<String>,
}

struct Ctx<'a> {
    prep: &'a Prep,
    ar: f64,
    cfg: &'a Cfg,
    a_cache: RefCell<HashMap<u64, f64>>,
    /// The in-cut placebo rows of V1 and V2 (strength 0), reused.
    incut: Vec<PlaceboRow>,
    /// Warnings of the calibration of the weights (a calibration that did not converge).
    warnings: RefCell<Vec<String>>,
}

impl Ctx<'_> {
    fn a(&self, s: f64) -> f64 {
        if let Some(a) = self.a_cache.borrow().get(&s.to_bits()) {
            return *a;
        }
        let (a, ok) = calibrate_a_report(self.prep, self.ar, s, self.cfg.cal_sims);
        if !ok {
            self.warnings.borrow_mut().push(format!("WARNING: the calibration of the weight for strength {s:.3} did not converge in 12 steps (weight {a:.4}); the realised Spearman may differ from the strength."));
        }
        self.a_cache.borrow_mut().insert(s.to_bits(), a);
        a
    }
    /// The critical values of a strength: the in-cut rows of V1 and V2 are reused (their null does not depend on the score values); the
    /// in-cut rows of the V3 swap, the persistent placebo and its V3 swap are own for the strength (pooled over `DRAWS` signal draws).
    fn crit(&self, s: f64) -> Vec<StatRow> {
        let a = self.a(s);
        stat_rows(&self.incut, &pooled_incut(self.prep, self.ar, a, self.cfg.runs, self.cfg.seed), &pooled_persistent(self.prep, self.ar, a, self.cfg.runs, self.cfg.seed))
    }
    fn row(&self, s: f64) -> PowerRow {
        power_at(self.prep, self.ar, s, self.a(s), self.cfg, &self.crit(s))
    }
}

/// The size check of the plan: STOP only if the Wilson 95% interval of the V1 pass share `k / n` at strength 0 lies wholly outside
/// `SIZE_LOW` to `SIZE_HIGH`.
pub fn size_stop(k: usize, n: usize) -> bool {
    let (lo, hi) = wilson(k, n);
    hi < SIZE_LOW || lo > SIZE_HIGH
}

fn curve(ctx: &Ctx, strengths: &[f64]) -> Vec<PowerRow> {
    strengths.iter().map(|s| ctx.row(*s)).collect()
}

fn thresholds(rows: &[PowerRow]) -> (Option<f64>, Option<f64>) {
    let c1: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_v1()?))).collect();
    let c2: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_all()?))).collect();
    (strength_at(&c1, LEVEL), strength_at(&c2, LEVEL))
}

/// One variant: the size check first (strength 0; STOP only if the Wilson interval of the V1 pass share is wholly outside 1% to 9%), then
/// the curve, the 80% strengths and the 4 extra strengths. `fine`: add the 4 strengths between the two grid strengths that bracket 80%
/// power of V1 (the plan asks for it in variant b of the cell 340 x 7 only). `rho_p` (Spearman): 0 for variant a.
pub fn run_variant(prep: &Prep, cfg: &Cfg, name: &str, rho_p: f64, fine: bool) -> VariantResult {
    let ar = ar_coef(rho_p);
    let ctx = Ctx { prep, ar, cfg, a_cache: RefCell::new(HashMap::new()), incut: incut_rows(prep, ar, cfg.runs, cfg.seed), warnings: RefCell::new(vec![]) };
    let mut res = VariantResult { name: name.to_string(), rho_p, size_rate: None, size_ok: false, stop: false, not_computable: false, rows: vec![], fine: vec![], s80_v1: None, s80_all: None, fine80_v1: None, bracket: None, size_interval: None, warnings: vec![] };
    let zero = ctx.row(0.0);
    if !zero.v1_computable() {
        res.not_computable = true;
        res.rows = vec![zero];
        res.warnings = ctx.warnings.take();
        return res;
    }
    res.size_rate = Some(zero.v1 as f64 / zero.sims as f64);
    res.size_interval = Some(wilson(zero.v1, zero.sims));
    res.size_ok = (SIZE_LOW..=SIZE_HIGH).contains(&res.size_rate.unwrap_or(f64::NAN));
    if size_stop(zero.v1, zero.sims) {
        res.stop = true;
        res.rows = vec![zero];
        res.warnings = ctx.warnings.take();
        return res;
    }
    let grid: Vec<f64> = cfg.strengths.clone();
    let rows: Vec<PowerRow> = grid.iter().map(|s| if *s == 0.0 { zero.clone() } else { ctx.row(*s) }).collect();
    let (s1, s2) = thresholds(&rows);
    let c1: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_v1()?))).collect();
    res.bracket = bracket(&c1, LEVEL);
    if fine {
        if let Some((lo, hi)) = res.bracket {
            res.fine = curve(&ctx, &four_between(lo, hi));
            let mut pts: Vec<(f64, f64)> = c1.iter().filter(|x| x.0 == lo || x.0 == hi).cloned().collect();
            pts.extend(res.fine.iter().filter_map(|r| Some((r.strength, r.p_v1()?))));
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            res.fine80_v1 = strength_at(&pts, LEVEL);
        }
    }
    res.s80_v1 = s1;
    res.s80_all = s2;
    res.rows = rows;
    res.warnings = ctx.warnings.take();
    res
}

/// A set of points with its two variants.
#[derive(Debug, Clone)]
pub struct CellResult {
    pub label: String,
    pub points: usize,
    pub cuts: usize,
    pub with_3y: usize,
    pub variants: Vec<VariantResult>,
    /// Run time of the cell in seconds.
    pub seconds: f64,
}

/// Both variants on a set of points (`fine`: the 4 extra strengths, variant b only): (a) new noise in each cut, (b) the noise of a company keeps the persistence `cfg.rho_p`.
pub fn run_cell(label: &str, pts: &[Pt], cuts: &[i32], cfg: &Cfg, fine: bool) -> CellResult {
    let t0 = std::time::Instant::now();
    let prep = Prep::new(pts, cuts);
    let with_3y = cuts.iter().filter(|c| pts.iter().any(|p| p.cut == **c && p.r3.is_some())).count();
    let variants = vec![run_variant(&prep, cfg, "a: new noise in each cut", 0.0, false), run_variant(&prep, cfg, "b: the noise of a company persists", cfg.rho_p, fine)];
    CellResult { label: label.to_string(), points: pts.len(), cuts: cuts.len(), with_3y, variants, seconds: t0.elapsed().as_secs_f64() }
}

// ---------------------------------------------------------------------------------------------
// The synthetic panel (item 7)
// ---------------------------------------------------------------------------------------------

/// The calibration inputs of a synthetic panel. Each one has a source on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthSpec {
    pub names: usize,
    pub cuts: usize,
    pub with_3y: usize,
    /// Share of the variance of a return that a common factor of the date gives (the factor is a sum of monthly numbers over the window).
    pub factor_share: f64,
    /// Persistence (Spearman) of the return ranks of a company between adjacent cuts.
    pub rank_persist: f64,
    pub window_years: f64,
    pub gap_years: f64,
    /// Share of the companies of a cut that are in the next cut.
    pub presence: f64,
    /// The Spearman correlation of each rival (free cash flow yield, earnings yield, book to price) with the 3-year excess return.
    pub rival_rho: [f64; 3],
    pub rho_p: f64,
}

impl SynthSpec {
    pub fn test_default(names: usize, cuts: usize) -> SynthSpec {
        SynthSpec { names, cuts, with_3y: cuts.saturating_sub(1), factor_share: 0.2, rank_persist: 0.3, window_years: 3.0, gap_years: 1.0, presence: 0.85, rival_rho: [0.02; 3], rho_p: 0.7 }
    }
}

/// A synthetic panel: `names` slots in each of `cuts` cuts (years 2017 and after). The excess return of a point is `sqrt(s) F + sqrt(1 - s) e`:
/// `F` the sum of the monthly factor numbers over the window of the point (the windows of the cuts overlap by `1 - gap / window`; the
/// filing month in the cut is uniform), `e` the AR(1) chain of the company across cuts. A slot keeps its company to the next cut with the
/// probability `presence`, else it holds a new company. The first `with_3y` cuts have the 3-year return, all have the 1-year return (its
/// part of `e` has the correlation sqrt(1/3) with that of the 3-year return). `synth_core` has no rivals (`synth_panel` adds them with
/// `add_rivals`). `ratio` is 0: the power code replaces it.
pub fn synth_core(s: &SynthSpec, seed: u64) -> (Vec<Pt>, Vec<i32>) {
    let mut rng = Rng::for_path(seed, 77);
    let step = (12.0 * s.gap_years).round().max(1.0) as usize;
    let win = (12.0 * s.window_years).round().max(1.0) as usize;
    let total = s.cuts.saturating_sub(1) * step + 12 + win + 12;
    let mut cum = vec![0.0];
    for _ in 0..total {
        let last = *cum.last().unwrap_or(&0.0);
        cum.push(last + rng.normal());
    }
    let phi = ar_coef(s.rank_persist);
    let (fs, ids) = (s.factor_share.clamp(0.0, 1.0), s.names);
    let mut slot: Vec<(usize, f64)> = Vec::with_capacity(ids);
    let mut next = 0usize;
    let mut pts = Vec::new();
    for t in 0..s.cuts {
        for j in 0..s.names {
            if t == 0 {
                slot.push((next, rng.normal()));
                next += 1;
            } else if rng.uniform() >= s.presence {
                slot[j] = (next, rng.normal());
                next += 1;
            } else {
                slot[j].1 = phi * slot[j].1 + (1.0 - phi * phi).max(0.0).sqrt() * rng.normal();
            }
            let u = ((rng.uniform() * 12.0) as usize).min(11);
            let m0 = t * step + u;
            let f3 = (cum[m0 + win] - cum[m0]) / (win as f64).sqrt();
            let f1 = (cum[m0 + 12] - cum[m0]) / 12f64.sqrt();
            let e3 = slot[j].1;
            let e1 = (1.0f64 / 3.0).sqrt() * e3 + (2.0f64 / 3.0).sqrt() * rng.normal();
            let r3 = fs.sqrt() * f3 + (1.0 - fs).sqrt() * e3;
            let r1 = fs.sqrt() * f1 + (1.0 - fs).sqrt() * e1;
            pts.push(Pt { cut: 2017 + t as i32, company: slot[j].0, day: synth_day(2017 + t as i32, u, j), ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: Some(r1), r3: (t < s.with_3y).then_some(r3) });
        }
    }
    let cuts: Vec<i32> = (0..s.cuts as i32).map(|t| 2017 + t).collect();
    (pts, cuts)
}

/// The filing day of a synthetic point: a real day number (as `mapcheck::dates::parse` gives for a filing date), in the calendar month
/// `u + 1` of the cut year, so the filing month of `month_key` is the month `u` of the factor. Real points have the same kind of day.
fn synth_day(year: i32, u: usize, j: usize) -> i64 {
    let month = u as i64 + 1;
    let dim = mapcheck::dates::days_in_month(year as i64, month) as usize;
    mapcheck::dates::parse(&format!("{year}-{month:02}-{:02}", 1 + j % dim)).unwrap_or(0)
}

/// The rivals `which` (0 fcf yield, 1 earnings yield, 2 book to price) of a panel: signals with the Spearman `s.rival_rho[k]` with the
/// 3-year excess and the persistence `rho_p` (the same code as the signal of the test).
fn add_rivals(pts: &mut [Pt], cuts: &[i32], s: &SynthSpec, seed: u64, which: &[usize]) {
    let prep = Prep::new(pts, cuts);
    let ar = ar_coef(s.rho_p);
    for &k in which {
        let a = calibrate_a(&prep, ar, s.rival_rho[k], 50);
        let sig = signal_points(&prep, &noise(&prep, ar, RIVAL_SEED + seed + k as u64), a);
        for (p, q) in pts.iter_mut().zip(&sig) {
            match k {
                0 => p.fcf_yield = Some(q.ratio),
                1 => p.earnings_yield = Some(q.ratio),
                _ => p.book_to_price = Some(q.ratio),
            }
        }
    }
}

/// The synthetic panel with its three rivals (`synth_core` and `add_rivals`).
pub fn synth_panel(s: &SynthSpec, seed: u64) -> (Vec<Pt>, Vec<i32>) {
    let (mut pts, cuts) = synth_core(s, seed);
    add_rivals(&mut pts, &cuts, s, seed, &[0, 1, 2]);
    (pts, cuts)
}

// ---------------------------------------------------------------------------------------------
// The calibration of the synthetic panel by matching (plan, section 7, amendment 6)
// ---------------------------------------------------------------------------------------------
//
// Four statistics are computed by the SAME code on the record points (the V1 sample: points with a 3-year excess return) and on the
// synthetic panel of the cell 340 x 7. Each input of the panel is set by a one-dimensional search so that the synthetic statistic equals the
// real one. No statistic reads `ratio` (the real P50 / price): they read the companies, the cuts, the filing days, the returns and the rivals.

/// The inputs that the matching sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Presence,
    FactorShare,
    RankPersist,
    /// A rival: 0 free cash flow yield, 1 earnings yield, 2 book to price.
    Rival(usize),
}

/// The fixed order of the search (plan, amendment 6): presence, date factor, rank persistence, then each rival.
pub const SEARCH_ORDER: [Input; 6] = [Input::Presence, Input::FactorShare, Input::RankPersist, Input::Rival(0), Input::Rival(1), Input::Rival(2)];
/// A match is accepted when the absolute residual (synthetic less real) is at most this.
pub const MATCH_TOL: f64 = 0.005;
/// The number of synthetic panels (seeds 1 to this number) of each synthetic statistic.
pub const MATCH_PANELS: usize = 20;
/// The maximum number of halvings of a bisection (the range is cut by 2^16 at most).
const MATCH_STEPS: usize = 16;

impl Input {
    pub fn name(self) -> String {
        match self {
            Input::Presence => "presence".into(),
            Input::FactorShare => "factor_share".into(),
            Input::RankPersist => "rank_persist".into(),
            Input::Rival(k) => format!("rival_rho ({})", RIVAL_NAMES[k]),
        }
    }
    /// The range of the bisection.
    pub fn range(self) -> (f64, f64) {
        match self {
            Input::Presence => (0.5, 1.0),
            Input::FactorShare => (0.0, 0.9),
            Input::RankPersist => (0.0, 0.95),
            Input::Rival(_) => (-0.2, 0.2),
        }
    }
    pub fn definition(self) -> &'static str {
        match self {
            Input::Presence => "mean over adjacent cut pairs of (companies with a point in cut c and in cut c + 1) / (companies with a point in cut c)",
            Input::FactorShare => "inside each cut, the share of the variance of the 3-year excess return that the means of the filing-month groups explain (between-group variance / total variance), mean over the cuts",
            Input::RankPersist => "mean Spearman correlation of the 3-year excess return of the same companies between adjacent cuts",
            Input::Rival(_) => "mean over the cuts of the Spearman correlation of the rival with the 3-year excess return",
        }
    }
    pub fn get(self, s: &SynthSpec) -> f64 {
        match self {
            Input::Presence => s.presence,
            Input::FactorShare => s.factor_share,
            Input::RankPersist => s.rank_persist,
            Input::Rival(k) => s.rival_rho[k],
        }
    }
    pub fn set(self, s: &mut SynthSpec, v: f64) {
        match self {
            Input::Presence => s.presence = v,
            Input::FactorShare => s.factor_share = v,
            Input::RankPersist => s.rank_persist = v,
            Input::Rival(k) => s.rival_rho[k] = v,
        }
    }
}

const RIVAL_NAMES: [&str; 3] = ["free cash flow yield", "earnings yield", "book to price"];

/// The filing month of a point from `Pt::day`: `YYYY-MM` of the day number. Real points have the day number of the filing date
/// (`mapcheck::dates::parse`); synthetic points have a day number of the calendar month of their filing month (`synth_day`). One function for both.
pub fn month_key(day: i64) -> String {
    mapcheck::dates::format(day).get(..7).unwrap_or("").to_string()
}

/// A statistic and the number of parts (cut pairs or cuts) that it used. `value` is NaN when it cannot be computed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stat {
    pub value: f64,
    pub n: usize,
}

fn mean_stat(v: &[f64]) -> Stat {
    Stat { value: if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 }, n: v.len() }
}

/// Statistic 1, presence: the mean over adjacent cut pairs of |companies in c and in c + 1| / |companies in c|.
pub fn stat_presence(pts: &[Pt], cuts: &[i32]) -> Stat {
    let sets: Vec<std::collections::HashSet<usize>> = cuts.iter().map(|c| pts.iter().filter(|p| p.cut == *c).map(|p| p.company).collect()).collect();
    let v: Vec<f64> = sets.windows(2).filter(|w| !w[0].is_empty()).map(|w| w[0].intersection(&w[1]).count() as f64 / w[0].len() as f64).collect();
    mean_stat(&v)
}

/// Statistic 2, rank persistence: the mean Spearman of the 3-year excess return of the same companies between adjacent cuts (at least 5 common).
pub fn stat_rank(pts: &[Pt], cuts: &[i32]) -> Stat {
    let by_cut: Vec<HashMap<usize, f64>> = cuts.iter().map(|c| pts.iter().filter(|p| p.cut == *c).filter_map(|p| Some((p.company, p.r3?))).collect()).collect();
    let v: Vec<f64> = by_cut
        .windows(2)
        .filter_map(|w| {
            let mut common: Vec<usize> = w[0].keys().filter(|k| w[1].contains_key(k)).copied().collect();
            common.sort_unstable();
            spearman(&common.iter().map(|k| w[0][k]).collect::<Vec<_>>(), &common.iter().map(|k| w[1][k]).collect::<Vec<_>>())
        })
        .collect();
    mean_stat(&v)
}

/// The rank persistence of the version 6 float table (amendment 1 of the v6 design; `fa dcf float-proxy persistence`): the return less
/// the equal-weight mean of its start-month group (a month with fewer than `GROUP_MIN` points joins its calendar quarter), then the
/// mean Spearman of the same companies between adjacent cuts. The same steps as the real measure, on the return slot of V1.
pub const GROUP_MIN: usize = 30;

pub fn stat_rank_grouped(pts: &[Pt], cuts: &[i32]) -> Stat {
    let mut excess = pts.to_vec();
    for c in cuts {
        let idx: Vec<usize> = (0..pts.len()).filter(|i| pts[*i].cut == *c && pts[*i].r3.is_some()).collect();
        let month = |i: usize| month_key(pts[i].day);
        let mut size: HashMap<String, usize> = HashMap::new();
        for &i in &idx {
            *size.entry(month(i)).or_insert(0) += 1;
        }
        // the group of a point: its month, or its calendar quarter when the month is small
        let group = |i: usize| -> String {
            let m = month(i);
            if size.get(&m).copied().unwrap_or(0) >= GROUP_MIN {
                return m;
            }
            let q = m.get(5..7).and_then(|x| x.parse::<u32>().ok()).map_or(0, |mo| (mo - 1) / 3 + 1);
            format!("{}-Q{q}", m.get(..4).unwrap_or(""))
        };
        let mut sum: HashMap<String, (f64, usize)> = HashMap::new();
        for &i in &idx {
            let e = sum.entry(group(i)).or_insert((0.0, 0));
            e.0 += pts[i].r3.unwrap_or(0.0);
            e.1 += 1;
        }
        for &i in &idx {
            let (t, n) = sum[&group(i)];
            excess[i].r3 = pts[i].r3.map(|r| r - t / n as f64);
        }
    }
    stat_rank(&excess, cuts)
}

/// The match of the rank-persistence input to a real value of `stat_rank_grouped` (the fixed search of amendment 6 of the power plan:
/// bisection on [0, 0.95], the mean over `MATCH_PANELS` panels with the seeds 1 to 20). Returns (input, matched synthetic value).
pub fn match_rank_persist(real: f64, spec: &SynthSpec, mc: &MatchCfg) -> (f64, f64) {
    let sp = SynthSpec { names: mc.names, cuts: mc.cuts, with_3y: mc.with_3y.min(mc.cuts), ..spec.clone() };
    let f = |x: f64| {
        let s = SynthSpec { rank_persist: x, ..sp.clone() };
        let v: Vec<f64> = (1..=mc.panels as u64).into_par_iter().map(|seed| {
            let (pts, cuts) = synth_core(&s, seed);
            stat_rank_grouped(&pts, &cuts).value
        }).collect();
        let v: Vec<f64> = v.into_iter().filter(|x| x.is_finite()).collect();
        if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 }
    };
    let x = bisect(&f, 0.0, 0.95, real, MATCH_TOL);
    (x, f(x))
}

/// Statistic 3, date factor: inside each cut (points with a 3-year return, at least 10), between-month variance / total variance of the
/// 3-year excess return, with the groups of `month_key`; the mean over the cuts.
pub fn stat_factor(pts: &[Pt], cuts: &[i32]) -> Stat {
    let v: Vec<f64> = cuts
        .iter()
        .filter_map(|c| {
            let x: Vec<(String, f64)> = pts.iter().filter(|p| p.cut == *c).filter_map(|p| Some((month_key(p.day), p.r3?))).collect();
            if x.len() < 10 {
                return None;
            }
            let m = x.iter().map(|a| a.1).sum::<f64>() / x.len() as f64;
            let total: f64 = x.iter().map(|a| (a.1 - m).powi(2)).sum();
            let mut g: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
            for (k, r) in &x {
                let e = g.entry(k.as_str()).or_insert((0.0, 0));
                e.0 += r;
                e.1 += 1;
            }
            let between: f64 = g.values().map(|(sum, n)| *n as f64 * (sum / *n as f64 - m).powi(2)).sum();
            (total > 0.0).then(|| between / total)
        })
        .collect();
    mean_stat(&v)
}

/// Statistic 4, rival correlation: the mean over the cuts of the Spearman of rival `k` with the 3-year excess return (`cut_vecs` of the frozen code).
pub fn stat_rival(pts: &[Pt], cuts: &[i32], k: usize) -> Stat {
    let f = rivals()[k].1;
    let v: Vec<f64> = cut_vecs(pts, cuts, &f, &|p| p.r3).iter().filter_map(rho).collect();
    mean_stat(&v)
}

/// The statistic of an input on a set of points.
pub fn stat_of(input: Input, pts: &[Pt], cuts: &[i32]) -> Stat {
    match input {
        Input::Presence => stat_presence(pts, cuts),
        Input::FactorShare => stat_factor(pts, cuts),
        Input::RankPersist => stat_rank(pts, cuts),
        Input::Rival(k) => stat_rival(pts, cuts, k),
    }
}

/// The four real statistics (six values) and where they come from.
#[derive(Debug, Clone, PartialEq)]
pub struct RealStats {
    /// In the order of `SEARCH_ORDER`.
    pub stats: [Stat; 6],
    pub cuts: Vec<i32>,
}

/// The real statistics of the record points. `ratio` is not read (a test shows it).
pub fn real_stats(pts: &[Pt], cuts: &[i32]) -> RealStats {
    RealStats { stats: SEARCH_ORDER.map(|i| stat_of(i, pts, cuts)), cuts: cuts.to_vec() }
}

/// The size of the synthetic panel of the matching and the number of panels.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchCfg {
    pub names: usize,
    pub cuts: usize,
    pub with_3y: usize,
    pub panels: usize,
}

impl MatchCfg {
    /// The cell 340 x 7 (6 cuts with 3-year returns) and 20 panels.
    pub fn plan() -> MatchCfg {
        MatchCfg { names: 340, cuts: 7, with_3y: 6, panels: MATCH_PANELS }
    }
}

/// The synthetic statistic: the mean over the panels with the seeds 1 to `panels`. The rivals are built only for the input that needs one.
pub fn synth_stat(input: Input, spec: &SynthSpec, mc: &MatchCfg) -> f64 {
    let sp = SynthSpec { names: mc.names, cuts: mc.cuts, with_3y: mc.with_3y.min(mc.cuts), ..spec.clone() };
    let v: Vec<f64> = (1..=mc.panels as u64)
        .into_par_iter()
        .map(|seed| {
            let (mut pts, cuts) = synth_core(&sp, seed);
            if let Input::Rival(k) = input {
                add_rivals(&mut pts, &cuts, &sp, seed, &[k]);
            }
            stat_of(input, &pts, &cuts).value
        })
        .collect();
    let f: Vec<f64> = v.into_iter().filter(|x| x.is_finite()).collect();
    if f.is_empty() { f64::NAN } else { f.iter().sum::<f64>() / f.len() as f64 }
}

/// Bisection of `f` on `[lo, hi]` for `f(x) = target`, any direction. With no bracket (the target is outside the two end values) the end that is
/// closest to the target is returned. Stops when the residual is at most `tol / 10` or after `MATCH_STEPS` halvings; returns the closest point seen.
pub fn bisect(f: &dyn Fn(f64) -> f64, lo: f64, hi: f64, target: f64, tol: f64) -> f64 {
    let (flo, fhi) = (f(lo), f(hi));
    if !flo.is_finite() || !fhi.is_finite() {
        return if fhi.is_finite() { hi } else { lo };
    }
    let d = |fx: f64| (fx - target).abs();
    let mut best = if d(flo) <= d(fhi) { (lo, flo) } else { (hi, fhi) };
    if (target - flo) * (target - fhi) > 0.0 {
        return best.0;
    }
    let (mut a, mut b, mut fa) = (lo, hi, flo);
    for _ in 0..MATCH_STEPS {
        if d(best.1) <= tol / 10.0 {
            break;
        }
        let m = 0.5 * (a + b);
        let fm = f(m);
        if !fm.is_finite() {
            break;
        }
        if d(fm) < d(best.1) {
            best = (m, fm);
        }
        if (fm - target) * (fa - target) <= 0.0 {
            b = m;
        } else {
            a = m;
            fa = fm;
        }
    }
    best.0
}

/// The result of the matching of one input.
#[derive(Debug, Clone, PartialEq)]
pub struct Matched {
    pub input: Input,
    pub real: Stat,
    /// The synthetic statistic at the final inputs (mean over the panels).
    pub synth: f64,
    /// The input that was set (inside its range).
    pub value: f64,
    /// `synth - real.value`.
    pub residual: f64,
    pub matched: bool,
    /// The default that the input replaces.
    pub default: f64,
}

/// The matched inputs, the order of the searches and the page data.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    pub spec: SynthSpec,
    pub items: Vec<Matched>,
    /// The inputs in the order in which they were searched (two passes).
    pub order: Vec<Input>,
    pub cfg: MatchCfg,
}

/// The matching (plan, amendment 6). `base` holds the other inputs (window, gap, `rho_p`) and the starting values. Fixed order (`SEARCH_ORDER`),
/// each input with the others held at their current values, then ONE second pass in the same order. A statistic that the real points cannot
/// give (NaN) leaves its input at the default, "not matched". The residual of each item is computed at the final inputs.
pub fn match_inputs(real: &RealStats, base: &SynthSpec, mc: &MatchCfg) -> Calibration {
    let mut spec = base.clone();
    let defaults: Vec<f64> = SEARCH_ORDER.iter().map(|i| i.get(base)).collect();
    let mut order = Vec::new();
    for _pass in 0..2 {
        for (idx, input) in SEARCH_ORDER.iter().enumerate() {
            order.push(*input);
            let target = real.stats[idx].value;
            if !target.is_finite() {
                continue;
            }
            let (lo, hi) = input.range();
            let cur = spec.clone();
            let f = |x: f64| {
                let mut s = cur.clone();
                input.set(&mut s, x);
                synth_stat(*input, &s, mc)
            };
            let v = bisect(&f, lo, hi, target, MATCH_TOL);
            input.set(&mut spec, v);
        }
    }
    let items = SEARCH_ORDER
        .iter()
        .enumerate()
        .map(|(idx, input)| {
            let real_stat = real.stats[idx];
            let synth = synth_stat(*input, &spec, mc);
            let residual = synth - real_stat.value;
            Matched { input: *input, real: real_stat, synth, value: input.get(&spec), residual, matched: residual.abs() <= MATCH_TOL, default: defaults[idx] }
        })
        .collect();
    Calibration { spec, items, order, cfg: mc.clone() }
}

/// The calibration section of the page: for each input the definition, the real value, the matched synthetic value, the input set, the final
/// residual, the source cuts and the default that it replaces. A statistic that is not matched says "not matched" with the closest synthetic value.
pub fn render_calibration(c: &Calibration, real_cuts: &[i32]) -> String {
    let mut o = String::new();
    let cuts = match (real_cuts.first(), real_cuts.last()) {
        (Some(a), Some(b)) => format!("{a} to {b}"),
        _ => "none".into(),
    };
    let _ = writeln!(o, "## Calibration of the synthetic panel by matching (plan section 7, amendment 6)\n");
    let _ = writeln!(o, "Done once, before any power number. Each statistic is computed by the same code on the real points (the V1 sample: points with a 3-year excess return; cuts {cuts}) and on the synthetic panel of {} names x {} cuts ({} with 3-year returns): the mean over {} panels with the seeds 1 to {}. Each input is searched by bisection in its range, in the order presence, date factor, rank persistence, rivals, then one second pass in the same order. A match is accepted at an absolute residual (synthetic less real) of at most {MATCH_TOL}. No statistic reads the real P50 / price. The matched inputs are used for all synthetic cells; only the counts (names, cuts, cuts with 3-year returns) of a cell change. Filing month: `YYYY-MM` of `Pt::day`, the same function for real and synthetic points (a synthetic point has the day number of a date in its filing month).\n", c.cfg.names, c.cfg.cuts, c.cfg.with_3y, c.cfg.panels, c.cfg.panels);
    let _ = writeln!(o, "| Input | Definition of the statistic | Real value | Synthetic value | Input set | Residual | Result | Source cuts (parts used) | Default replaced |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|");
    for m in &c.items {
        let (lo, hi) = m.input.range();
        let unit = match m.input {
            Input::Presence | Input::FactorShare | Input::RankPersist => "cut pairs / cuts",
            Input::Rival(_) => "cuts",
        };
        let result = if !m.real.value.is_finite() {
            "not matched (the real statistic cannot be computed; the input stays at the default)".to_string()
        } else if m.matched {
            "matched".to_string()
        } else {
            format!("not matched: closest synthetic value {:.4} (range {lo} to {hi}; the input stays at the closest point inside the range)", m.synth)
        };
        let _ = writeln!(o, "| {} | {} | {:.4} | {:.4} | {:.4} | {:+.4} | {} | cuts {cuts}: {} {unit} | {:.3} |", m.input.name(), m.input.definition(), m.real.value, m.synth, m.value, m.residual, result, m.real.n, m.default);
    }
    // the known weakness of the date factor (condition of the short check of Quality and Risk, 2026-12-02)
    if let Some(m) = c.items.iter().find(|m| matches!(m.input, Input::FactorShare)) {
        let _ = writeln!(o, "\nDate factor: the filing months of one cut share most of their 3-year window, so this statistic is small even for a large factor; t11 recovers 0.232 for a true 0.3.");
        if !m.matched {
            let _ = writeln!(o, "The date factor is NOT identified: its statistic is not matched. The power below is a description at the closest input inside the range, not at a measured value.");
        }
    }
    o
}

// ---------------------------------------------------------------------------------------------
// The real points: the store, through the public functions of `fa dcf walkforward` (same rows, same points)
// ---------------------------------------------------------------------------------------------

/// The points of the record run and where they come from.
pub struct RealSet {
    pub pts: Vec<Pt>,
    /// The cuts of the main table (the seen cuts; the blind cuts only if there is no seen cut), as the record run.
    pub cuts: Vec<i32>,
    pub store_commit: String,
    pub code_commit: String,
    /// For each cut: points with a model, with a 1-year return, with a 3-year return.
    pub counts: Vec<(i32, usize, usize, usize)>,
}

/// The counts of each cut: (cut, with a model, with a 1-year return, with a 3-year return).
pub fn cut_counts(pts: &[Pt], cuts: &[i32]) -> Vec<(i32, usize, usize, usize)> {
    cuts.iter().map(|c| (*c, pts.iter().filter(|p| p.cut == *c).count(), pts.iter().filter(|p| p.cut == *c && p.r1.is_some()).count(), pts.iter().filter(|p| p.cut == *c && p.r3.is_some()).count())).collect()
}

/// The cross-section standard deviation (sample, n - 1) of the 1-year and the 3-year excess return of the points of each cut, and
/// the mean over the cuts that have a value. The excess return is the return of the company less the equal-weight mean return of
/// the points of the same cut over the same window (`x1`, `x3` of `fa dcf walkforward`). It reads no signal and no P50 / price.
pub fn return_sd_table(pts: &[Pt], cuts: &[i32]) -> String {
    let sd = |v: &[f64]| -> Option<f64> {
        (v.len() >= 2).then(|| {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
        })
    };
    let fmt = |x: Option<f64>| x.map_or("-".to_string(), |v| format!("{v:.4}"));
    let mut o = String::from("Cross-section standard deviation of the excess return (sample, n - 1; excess over the equal-weight mean of the same cut and window)\n\n| Cut | n 1-year | SD 1-year | largest abs. 1-year | n 3-year | SD 3-year | largest abs. 3-year |\n|---|---|---|---|---|---|---|\n");
    let (mut s1, mut s3) = (vec![], vec![]);
    for c in cuts {
        let r1: Vec<f64> = pts.iter().filter(|p| p.cut == *c).filter_map(|p| p.r1).collect();
        let r3: Vec<f64> = pts.iter().filter(|p| p.cut == *c).filter_map(|p| p.r3).collect();
        let (a, b) = (sd(&r1), sd(&r3));
        s1.extend(a);
        s3.extend(b);
        let big = |v: &[f64]| v.iter().map(|x| x.abs()).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        o.push_str(&format!("| {c} | {} | {} | {} | {} | {} | {} |\n", r1.len(), fmt(a), fmt(big(&r1)), r3.len(), fmt(b), fmt(big(&r3))));
    }
    let mean = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
    o.push_str(&format!("| mean over the cuts with a value | | {} ({} cuts) | | | {} ({} cuts) | |\n", fmt(mean(&s1)), s1.len(), fmt(mean(&s3)), s3.len()));
    o
}

/// The chain of `fa dcf walkforward` up to its points, with its public functions: `load_company`, `tables_of`, `compute`, `points` (the excess
/// returns). The facts and the prices are read from the store; nothing is changed. `tickers_file`: the universe (`TodayList`), as the record run.
pub fn real_points(repo: &Path, cache: &Path, tickers_file: Option<&str>, cuts: &[i32], limit: usize) -> R<RealSet> {
    use super::auto::{index_from_cache, Rules};
    use super::auto_returns::beta_reset;
    use mapcheck::registry::Registry;
    let (name, mut tickers) = match tickers_file {
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| DcfError(format!("{f}: {e}")))?;
            (Path::new(f).file_name().map_or(f.to_string(), |n| n.to_string_lossy().to_string()), crate::portfolio::cli::read_tickers(&text))
        }
        None => ("all tickers of the store".to_string(), super::panel::cache_tickers(cache).map_err(DcfError)?),
    };
    tickers.retain(|t| t != "SPY");
    if limit > 0 {
        tickers.truncate(limit);
    }
    let universe = TodayList { name, tickers };
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = crate::market::splits::load_splits(cache).map_err(DcfError)?;
    let curves = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let index = index_from_cache(cache);
    let all: Vec<String> = cuts.iter().flat_map(|c| universe.tickers_at(*c)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let prices = |t: &str| price_file(cache, t);
    let rules = Rules::default();
    beta_reset();
    let inputs: Vec<CompanyInput> = all.par_iter().filter_map(|t| load_company(&registry, cache, t, cuts, &splits, None)).collect();
    let tables = tables_of(&inputs, cuts);
    let run = Run { tables: &tables, rules: &rules, curves: curves.as_ref(), index: index.as_deref(), poison_prices: None };
    let rows = compute(&inputs, &prices, &run);
    let pts = points(&rows, true);
    let seen: Vec<i32> = cuts.iter().copied().filter(|c| !blind_cut(*c)).collect();
    let blind: Vec<i32> = cuts.iter().copied().filter(|c| blind_cut(*c)).collect();
    let main_cuts = if seen.is_empty() { blind } else { seen };
    let dirty = |d: &Path| if git(d, &["status", "--porcelain"]).is_some() { "uncommitted changes" } else { "clean" };
    Ok(RealSet {
        counts: cut_counts(&pts, &main_cuts),
        pts,
        cuts: main_cuts,
        store_commit: git(cache, &["rev-parse", "HEAD"]).map_or("not a git repository".into(), |c| format!("{c} (store, {})", dirty(cache))),
        code_commit: git(repo, &["rev-parse", "HEAD"]).map_or("unknown".into(), |c| format!("{c} (code, {})", dirty(repo))),
    })
}

/// The power on the real points. The real P50 / price is read ONLY here, by `measure_rho_p`; then `ratio` is set to NaN for every point, so
/// nothing after this line can read it (the signal injection replaces `ratio` before any statistic). `rho_p`: given, else the measured value,
/// else `cfg.rho_p`. Returns the measured persistence, the persistence used and the cell.
pub fn run_real(mut pts: Vec<Pt>, cuts: &[i32], cfg: &Cfg, rho_p: Option<f64>) -> (Option<f64>, f64, CellResult) {
    let measured = measure_rho_p(&pts, cuts);
    for p in &mut pts {
        p.ratio = f64::NAN;
    }
    let used = rho_p.or(measured).unwrap_or(cfg.rho_p);
    let cell = run_cell("real points", &pts, cuts, &Cfg { rho_p: used, ..cfg.clone() }, false);
    (measured, used, cell)
}

// ---------------------------------------------------------------------------------------------
// A points file for the tests only (a fixture of rows; the command reads the store, not a hand-made file)
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
pub const POINTS_HEADER: &str = "cut,company,day,ratio,fcf_yield,earnings_yield,book_to_price,r1,r3";

#[cfg(test)]
pub fn points_csv(pts: &[Pt]) -> String {
    let o = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v:?}"));
    let mut s = format!("{POINTS_HEADER}\n");
    for p in pts {
        let _ = writeln!(s, "{},{},{},{:?},{},{},{},{},{}", p.cut, p.company, p.day, p.ratio, o(p.fcf_yield), o(p.earnings_yield), o(p.book_to_price), o(p.r1), o(p.r3));
    }
    s
}

#[cfg(test)]
pub fn read_points_csv(text: &str) -> R<Vec<Pt>> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(POINTS_HEADER) {
        return Err(DcfError(format!("the points file must start with the header '{POINTS_HEADER}'")));
    }
    let bad = |n: usize, what: &str| DcfError(format!("points file line {}: bad {what}", n + 2));
    let mut out = Vec::new();
    for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let c: Vec<&str> = line.split(',').collect();
        if c.len() != 9 {
            return Err(bad(n, "number of columns"));
        }
        let opt = |s: &str| -> R<Option<f64>> { if s.trim().is_empty() { Ok(None) } else { s.trim().parse::<f64>().map(Some).map_err(|_| bad(n, "number")) } };
        out.push(Pt {
            cut: c[0].trim().parse().map_err(|_| bad(n, "cut"))?,
            company: c[1].trim().parse().map_err(|_| bad(n, "company"))?,
            day: c[2].trim().parse().map_err(|_| bad(n, "day"))?,
            ratio: c[3].trim().parse().map_err(|_| bad(n, "ratio"))?,
            fcf_yield: opt(c[4])?,
            earnings_yield: opt(c[5])?,
            book_to_price: opt(c[6])?,
            r1: opt(c[7])?,
            r3: opt(c[8])?,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// The page (item 8)
// ---------------------------------------------------------------------------------------------

fn pw(k: usize, n: usize) -> String {
    let (lo, hi) = wilson(k, n);
    format!("{:.1}% [{:.1}, {:.1}] ({k}/{n})", 100.0 * k as f64 / n as f64, 100.0 * lo, 100.0 * hi)
}

fn pw_opt(ok: bool, k: usize, n: usize) -> String {
    if ok {
        pw(k, n)
    } else {
        "not computable".to_string()
    }
}

fn fmt_s(x: Option<f64>) -> String {
    x.map_or("not reached".to_string(), |v| format!("{v:.3}"))
}

fn size_label(cuts: usize) -> &'static str {
    match cuts {
        3 | 11 => " (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind)",
        7 => " (the size of the seen table)",
        _ => "",
    }
}

fn render_variant(o: &mut String, v: &VariantResult, sims: usize) {
    let _ = writeln!(o, "\n#### Variant {} (persistence of the noise, Spearman: {:.3})\n", v.name, v.rho_p);
    if v.not_computable {
        let _ = writeln!(o, "Size check: not computable (a V1 condition cannot be computed on this set: {}). No power curve.", missing_names(&v.rows[0]));
        return;
    }
    let rate = v.size_rate.unwrap_or(f64::NAN);
    let n = v.rows.first().map_or(sims, |r| r.sims);
    if v.stop {
        let _ = writeln!(o, "Size check at strength 0: V1 pass share {} lies wholly outside 1% to 9%.\n\nSTOP: V1 pass share {:.1}% at strength 0. No power curve for this variant.", pw(v.rows[0].v1, n), 100.0 * rate);
        return;
    }
    let _ = writeln!(o, "Size check at strength 0: V1 pass share {}; its Wilson 95% interval overlaps 1% to 9%{}: continue.", pw(v.rows[0].v1, n), if v.size_ok { " (the share is inside 1% to 9%)" } else { " (the share itself is outside 1% to 9%)" });
    let _ = writeln!(o, "Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over {DRAWS} independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from {DRAWS} draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.\n");
    for w in &v.warnings {
        let _ = writeln!(o, "{w}\n");
    }
    let _ = writeln!(o, "| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut all = v.rows.clone();
    all.extend(v.fine.iter().cloned());
    all.sort_by(|a, b| a.strength.total_cmp(&b.strength));
    for r in &all {
        let fine = if v.fine.iter().any(|f| f.strength == r.strength) { " (fine grid)" } else { "" };
        let _ = writeln!(
            o,
            "| {:.3}{fine} | {:.3} | {} | {} | {} | {} | {} | {} | {} | {:.4} | {:.4} | {:.3}, {:.3}, {:.3} | {:.3} |",
            r.strength,
            r.a,
            pw_opt(r.v1_computable(), r.v1, r.sims),
            pw_opt(r.v2_computable(), r.v2, r.sims),
            pw_opt(r.v3_computable(0), r.v3[0], r.sims),
            pw_opt(r.v3_computable(1), r.v3[1], r.sims),
            pw_opt(r.v3_computable(2), r.v3[2], r.sims),
            pw_opt(r.v3_computable(0) && r.v3_computable(1) && r.v3_computable(2), r.v3_all, r.sims),
            pw_opt(r.all_computable(), r.all, r.sims),
            r.real_v1,
            r.real_v2,
            r.rivals[0],
            r.rivals[1],
            r.rivals[2],
            r.persist
        );
    }
    let _ = writeln!(o, "\nSimulations for each row: {}. Intervals: Wilson 95%.", sims);
    let _ = writeln!(o, "\n80% strength by linear interpolation between the grid points: V1 {}; V1+V2+V3 {}.", fmt_s(v.s80_v1), fmt_s(v.s80_all));
    let c90 = |f: &dyn Fn(&PowerRow) -> Option<f64>| strength_at(&v.rows.iter().filter_map(|r| Some((r.strength, f(r)?))).collect::<Vec<_>>(), 0.9);
    let _ = writeln!(o, "90% strength by linear interpolation between the grid points: V1 {}; V1+V2+V3 {}.", fmt_s(c90(&|r| r.p_v1())), fmt_s(c90(&|r| r.p_all())));
    if v.name.starts_with('b') && !v.fine.is_empty() {
        let (lo, hi) = v.bracket.unwrap_or((f64::NAN, f64::NAN));
        let _ = writeln!(o, "80% strength of V1 interpolated on the grid strengths {lo:.3} and {hi:.3} and the 4 strengths between them ({sims} simulations each; used only for this number): {}.", fmt_s(v.fine80_v1));
    } else if v.name.starts_with('b') && v.bracket.is_none() && v.s80_v1.is_none() {
        let _ = writeln!(o, "80% is not reached at {:.3}.", all.last().map_or(f64::NAN, |r| r.strength));
    }
    for r in all.iter().filter(|r| !r.all_computable()) {
        let _ = writeln!(o, "Strength {:.3}: not computable for: {} (in {} of {} simulations at most).", r.strength, missing_names(r), r.missing_sims.iter().max().unwrap_or(&0), r.sims);
    }
    for r in &all {
        for (i, n) in r.missing_sims.iter().enumerate().filter(|(i, n)| **n > 0 && !r.missing[*i]) {
            let _ = writeln!(o, "Strength {:.3}: {} could not be computed in {n} of {} simulations (counted as no pass).", r.strength, CONDITION_NAMES[i], r.sims);
        }
    }
    let _ = writeln!(o, "\nCritical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):\n");
    let _ = writeln!(o, "| Strength | {} |\n|---|{}", CONDITION_NAMES.join(" | "), "---|".repeat(CONDITIONS));
    for r in &all {
        let cells: Vec<String> = r.crit_q.iter().map(|(c, p, k)| format!("{c:.3} / {p:.3} / {k:.3}")).collect();
        let _ = writeln!(o, "| {:.3} | {} |", r.strength, cells.join(" | "));
    }
}

fn missing_names(r: &PowerRow) -> String {
    let v: Vec<&str> = CONDITION_NAMES.iter().zip(&r.missing).filter(|(_, m)| **m).map(|(n, _)| *n).collect();
    if v.is_empty() { "nothing".into() } else { v.join(", ") }
}

/// The calibration check of the plan: the V1 power of the cell 340 x 7 against the V1 power on the real points (variant b decides).
pub fn calibration_sentence(real: &CellResult, cell: &CellResult) -> String {
    let (Some(a), Some(b)) = (real.variants.get(1), cell.variants.get(1)) else { return "Calibration check: not run.".into() };
    let mut out_of = Vec::new();
    let mut n = 0;
    for r in &a.rows {
        if let Some(c) = b.rows.iter().find(|c| c.strength == r.strength) {
            if let (Some(_), Some(_)) = (r.p_v1(), c.p_v1()) {
                n += 1;
                let ((l1, h1), (l2, h2)) = (wilson(r.v1, r.sims), wilson(c.v1, c.sims));
                if h1 < l2 || h2 < l1 {
                    out_of.push(format!("{:.2}", r.strength));
                }
            }
        }
    }
    if n == 0 {
        "Calibration check: not computable (no common strength with a V1 power).".into()
    } else if out_of.is_empty() {
        format!("Calibration check: the V1 power of the cell {} is inside the binomial interval of the V1 power on the real points at all {n} common strengths (variant b).", cell.label)
    } else {
        format!("Calibration check: the V1 power of the cell {} is OUTSIDE the binomial interval of the V1 power on the real points at the strengths {} (variant b). The synthetic panel does not match the real points; read the other cells with that in mind.", cell.label, out_of.join(", "))
    }
}

/// The input lines of the page.
pub struct Inputs {
    pub args: String,
    pub spec: SynthSpec,
    pub rho_p_source: String,
    pub source_note: Option<String>,
    pub sims: usize,
    pub runs: usize,
    pub real: Option<(usize, usize)>,
    /// Lines about the real points: store commit, code commit, counts of each cut, the persistence.
    pub real_note: Option<String>,
    /// The matching of the synthetic panel (a real run), with the real cuts that it read.
    pub calibration: Option<(Calibration, Vec<i32>)>,
    /// Total run time in seconds.
    pub seconds: f64,
    /// The strength grid of this run (the plan grid `STRENGTHS`, or `--strengths` in a synthetic-only run).
    pub strengths: Vec<f64>,
}

fn src(note: &Option<String>) -> String {
    note.as_ref().map_or("source: none given".into(), |n| format!("source: {n}"))
}

pub fn render(inp: &Inputs, real: Option<&CellResult>, cells: &[CellResult]) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "{FIRST_LINE}\n");
    let _ = writeln!(o, "Links: the plan `{PLAN_FILE}`; the record page `{RECORD_FILE}`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.\n");
    let _ = writeln!(o, "# Power of the walk-forward test\n\nCommand: `{}`.\n", inp.args);
    let _ = writeln!(o, "## Inputs\n");
    let _ = writeln!(o, "- Simulations for each strength and cell: {}; placebo runs for each critical value: {} in-cut (reused, once for each variant) and {} persistent (own for each strength, pooled over {} signal draws).", inp.sims, inp.runs, inp.runs, DRAWS);
    let _ = writeln!(o, "- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.");
    let _ = writeln!(o, "- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.");
    let _ = writeln!(o, "- Strengths (Spearman with the 3-year excess return inside each cut): {:?}; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).", inp.strengths);
    let _ = writeln!(o, "- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence {:.3} (Spearman between adjacent cuts; {}). Variant b decides.", inp.spec.rho_p, inp.rho_p_source);
    let sp = &inp.spec;
    let how = |k: &str| if inp.calibration.is_some() { "matched to the real points, see the calibration section".to_string() } else { format!("{k}; {}", src(&inp.source_note)) };
    let _ = writeln!(o, "- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut {:.3} ({}); persistence of the return ranks of a company {:.3} ({}); window {:.1} years, cuts {:.1} years apart, so the windows overlap by {:.0}% ({}); share of companies present in adjacent cuts {:.3} ({}); rival Spearman with the 3-year excess {:.3}, {:.3}, {:.3} for the free cash flow yield, earnings yield and book to price ({}).", sp.factor_share, how("option or default"), sp.rank_persist, how("option or default"), sp.window_years, sp.gap_years, 100.0 * (1.0 - sp.gap_years / sp.window_years).max(0.0), src(&inp.source_note), sp.presence, how("option or default"), sp.rival_rho[0], sp.rival_rho[1], sp.rival_rho[2], how("option or default"));
    if let Some((n, c)) = inp.real {
        let _ = writeln!(o, "- Real points: {n} points in {c} cuts, read from the store with the public functions of `fa dcf walkforward`. The real P50 / price is read only for its persistence statistic.");
        if let Some(note) = &inp.real_note {
            let _ = writeln!(o, "{note}");
        }
    }
    let _ = writeln!(o, "- Counts of the cells: see each cell ({}).", src(&inp.source_note));
    let _ = writeln!(o, "- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).");
    let _ = writeln!(o, "- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads \"not computable\"; no rule is changed to make it compute.");
    if let Some((c, cuts)) = &inp.calibration {
        let _ = writeln!(o, "\n{}", render_calibration(c, cuts));
    }
    if let (Some(r), Some(c)) = (real, cells.first()) {
        let _ = writeln!(o, "\n## Calibration check (read first)\n\n{}", calibration_sentence(r, c));
    } else {
        let _ = writeln!(o, "\n## Calibration check (read first)\n\nNot run: no real points given. The cell 340 x 7 is printed first.");
    }
    if let Some(r) = real {
        let _ = writeln!(o, "\n## Real points ({} points, {} cuts, {} with 3-year returns; run time {:.0} s)", r.points, r.cuts, r.with_3y, r.seconds);
        for v in &r.variants {
            render_variant(&mut o, v, inp.sims);
        }
    }
    for c in cells {
        let _ = writeln!(o, "\n## Cell {}: {} points, {} cuts{}, {} with 3-year returns (run time {:.0} s)", c.label, c.points, c.cuts, size_label(c.cuts), c.with_3y, c.seconds);
        for v in &c.variants {
            render_variant(&mut o, v, inp.sims);
        }
    }
    let _ = writeln!(o, "\n## Limits\n\nThe power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.\n\nTotal run time: {:.0} s.", inp.seconds);
    o
}

// ---------------------------------------------------------------------------------------------
// K synthetic panels and the MEAN page (amendment 2 of the version 6 design, item 1 and 4)
// ---------------------------------------------------------------------------------------------

/// The seed stride between two panels: panel `k` runs with `cfg.seed + (k - 1) * PANEL_SEED_STRIDE`, the derivation of `--seed` (it is added
/// to the simulation, calibration and critical-value seeds). The stride is larger than the number of simulations, of calibration simulations
/// and of signal draws, so no two panels share a noise stream. Panel 1 with `--seed 0` is the single-panel run of before.
pub const PANEL_SEED_STRIDE: u64 = 10_000;
/// The largest number of panels (the seed ranges of the streams stay apart up to this number).
pub const MAX_PANELS: usize = 20;
/// The label of the variant that decides the read (amendment 2, item 5).
pub const READ_LABEL: &str = "the read (amendment 2)";
/// The label of the variant that is a bound only.
pub const BOUND_LABEL: &str = "a bound, not read";
/// The label of V1+V2+V3: printed, not read (the read of amendment 2 is V1).
pub const PRINTED_LABEL: &str = "printed, not read";
/// The strengths that the read uses (amendment 2, item 5): the floor and the decision.
pub const FLOOR_STRENGTH: f64 = 0.072;
pub const DECISION_STRENGTH: f64 = 0.075;
/// The level of the read.
pub const READ_LEVEL: f64 = 0.90;

/// `A..B` (for example `1..10`): the panel seeds A to B, A at least 1, at most `MAX_PANELS` of them.
pub fn parse_panel_seeds(s: &str) -> R<Vec<u64>> {
    let bad = || DcfError(format!("bad --panel-seeds '{s}' (use A..B, for example 1..10, with 1 <= A <= B and at most {MAX_PANELS} panels)"));
    let (a, b) = s.split_once("..").ok_or_else(bad)?;
    let (a, b): (u64, u64) = (a.trim().parse().map_err(|_| bad())?, b.trim().parse().map_err(|_| bad())?);
    if a < 1 || b < a || (b - a + 1) as usize > MAX_PANELS {
        return Err(bad());
    }
    Ok((a..=b).collect())
}

/// The `--seed` of the panel `panel` (a panel seed, 1 or more).
pub fn panel_cfg_seed(base: u64, panel: u64) -> u64 {
    base + panel.saturating_sub(1) * PANEL_SEED_STRIDE
}

/// The mean of a list of panel powers, the least and the largest, the standard deviation (n - 1) and the standard error (sd / sqrt K).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub k: usize,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
    pub sd: f64,
    pub se: f64,
}

/// `None` for an empty list. With one value the sd and the se are NaN.
pub fn spread(v: &[f64]) -> Option<Spread> {
    if v.is_empty() {
        return None;
    }
    let k = v.len();
    let mean = v.iter().sum::<f64>() / k as f64;
    let sd = if k < 2 { f64::NAN } else { (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (k - 1) as f64).sqrt() };
    Some(Spread { k, mean, min: v.iter().cloned().fold(f64::INFINITY, f64::min), max: v.iter().cloned().fold(f64::NEG_INFINITY, f64::max), sd, se: sd / (k as f64).sqrt() })
}

/// The spread of a strength over the panels; `None` if one panel cannot give the power (the mean is then not computable).
pub fn spread_all(v: &[Option<f64>]) -> Option<Spread> {
    let x: Option<Vec<f64>> = v.iter().cloned().collect();
    spread(&x?)
}

/// The panels: for each panel seed, the synthetic panel of the seed (`synth_panel`) and the cell with the critical values and the simulations of
/// that panel (`run_cell`; its own `--seed` from `panel_cfg_seed`).
pub fn run_panels(sp: &SynthSpec, cfg: &Cfg, seeds: &[u64]) -> Vec<(u64, CellResult)> {
    seeds
        .iter()
        .map(|k| {
            let (pts, cuts) = synth_panel(sp, *k);
            let c = Cfg { seed: panel_cfg_seed(cfg.seed, *k), ..cfg.clone() };
            (*k, run_cell(&format!("{} names x {} cuts, panel seed {k}", sp.names, sp.cuts), &pts, &cuts, &c, false))
        })
        .collect()
}

/// The inputs that the MEAN page prints.
pub struct PanelInputs {
    pub args: String,
    pub spec: SynthSpec,
    pub seeds: Vec<u64>,
    pub sims: usize,
    pub runs: usize,
    pub base_seed: u64,
    pub strengths: Vec<f64>,
    pub seconds: f64,
}

fn power_of(cell: &CellResult, vi: usize, s: f64, f: fn(&PowerRow) -> Option<f64>) -> Option<f64> {
    cell.variants.get(vi)?.rows.iter().find(|r| r.strength == s).and_then(f)
}

fn pct(x: f64) -> String {
    if x.is_finite() { format!("{:.1}%", 100.0 * x) } else { "-".into() }
}

/// The table of one metric: the power of each panel, the mean, the spread and the standard error for each strength; returns the mean curve.
fn panel_table(o: &mut String, panels: &[(u64, CellResult)], vi: usize, strengths: &[f64], f: fn(&PowerRow) -> Option<f64>) -> Vec<(f64, f64)> {
    let heads: Vec<String> = panels.iter().map(|p| format!("panel {}", p.0)).collect();
    let _ = writeln!(o, "| Strength | {} | mean | min | max | sd (n - 1) | se (sd / sqrt K) |\n|---|{}---|---|---|---|---|", heads.join(" | "), "---|".repeat(panels.len()));
    let mut curve = Vec::new();
    for s in strengths {
        let v: Vec<Option<f64>> = panels.iter().map(|p| power_of(&p.1, vi, *s, f)).collect();
        let cells: Vec<String> = v.iter().map(|x| x.map_or("n/c".to_string(), pct)).collect();
        match spread_all(&v) {
            Some(sp) => {
                curve.push((*s, sp.mean));
                let _ = writeln!(o, "| {s:.3} | {} | {} | {} | {} | {} | {} |", cells.join(" | "), pct(sp.mean), pct(sp.min), pct(sp.max), pct(sp.sd), pct(sp.se));
            }
            None => {
                let _ = writeln!(o, "| {s:.3} | {} | not computable | | | | |", cells.join(" | "));
            }
        }
    }
    curve
}

/// The MEAN page (amendment 2, item 4): for each variant, the power of each panel, the mean, the spread, the standard error, the s90 of the mean
/// curve, and the critical values of V1 of each panel.
pub fn render_panels(inp: &PanelInputs, panels: &[(u64, CellResult)]) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "{FIRST_LINE}\n");
    let _ = writeln!(o, "# Power of the walk-forward test: the mean over {} synthetic panels (amendment 2)\n\nCommand: `{}`.\n", panels.len(), inp.args);
    let per = (inp.runs / DRAWS).max(1) * DRAWS;
    let _ = writeln!(o, "## Inputs\n");
    let _ = writeln!(o, "- Panel seeds: {:?} ({} panels). Each panel seed gives its own synthetic panel (`synth_panel` with that seed), its own critical values and its own simulations; the `--seed` of panel k is {} + (k - 1) x {PANEL_SEED_STRIDE}.", inp.seeds, inp.seeds.len(), inp.base_seed);
    let _ = writeln!(o, "- Placebo runs N for each critical value of V1: {} in-cut and {} persistent (pooled over {DRAWS} signal draws; `--placebo-runs` sets both counts).", inp.runs, per);
    let _ = writeln!(o, "- Simulations for each strength and panel: {}.", inp.sims);
    let sp = &inp.spec;
    let _ = writeln!(o, "- Cell: {} names x {} cuts ({} with 3-year returns); rank persistence {:.3}; factor share {:.3}; presence {:.3}; rival Spearman {:.3}, {:.3}, {:.3}; persistence of the score, variant b: {:.3}.", sp.names, sp.cuts, sp.with_3y, sp.rank_persist, sp.factor_share, sp.presence, sp.rival_rho[0], sp.rival_rho[1], sp.rival_rho[2], sp.rho_p);
    let _ = writeln!(o, "- Strengths: {:?}. Power of a panel: the share of its simulations that pass; the mean is the mean of the panel powers; sd with n - 1; se = sd / sqrt(K). The s90 is the strength where the MEAN curve crosses {:.0}%, by linear interpolation between the grid points. A strength where a panel cannot compute a power (n/c) has no mean.", inp.strengths, 100.0 * READ_LEVEL);
    let _ = writeln!(o, "- The read is V1 of variant b (the noise of a company persists): {READ_LABEL}. V1+V2+V3 of variant b is {PRINTED_LABEL}. Variant a (new noise in each cut) is {BOUND_LABEL}.");
    for vi in [1usize, 0usize] {
        let name = panels.first().and_then(|p| p.1.variants.get(vi)).map_or("", |v| v.name.as_str());
        let _ = writeln!(o, "\n## Variant {name}\n");
        for (title, f) in [("V1", PowerRow::p_v1 as fn(&PowerRow) -> Option<f64>), ("V1+V2+V3", PowerRow::p_all as fn(&PowerRow) -> Option<f64>)] {
            let label = if vi == 1 && title == "V1" { READ_LABEL } else if vi == 1 { PRINTED_LABEL } else { BOUND_LABEL };
            let _ = writeln!(o, "### {title} power of each panel and the mean ({label})\n");
            let curve = panel_table(&mut o, panels, vi, &inp.strengths, f);
            let _ = writeln!(o, "\ns90 of the MEAN curve, {title} ({label}): {}.", fmt_s(strength_at(&curve, READ_LEVEL)));
            if vi == 1 && title == "V1" {
                for (what, s) in [("the floor", FLOOR_STRENGTH), ("the decision", DECISION_STRENGTH)] {
                    let v: Vec<Option<f64>> = panels.iter().map(|p| power_of(&p.1, vi, s, f)).collect();
                    match (inp.strengths.iter().any(|x| (x - s).abs() < 1e-9), spread_all(&v)) {
                        (true, Some(sp)) => {
                            let _ = writeln!(o, "{title} at {s:.3} ({what}; {READ_LABEL}): mean {}, min {}, max {}, sd {}, se {}; against {:.0}%: {}.", pct(sp.mean), pct(sp.min), pct(sp.max), pct(sp.sd), pct(sp.se), 100.0 * READ_LEVEL, if sp.mean >= READ_LEVEL { "at or above" } else { "below" });
                        }
                        (true, None) => {
                            let _ = writeln!(o, "{title} at {s:.3} ({what}; {READ_LABEL}): not computable.");
                        }
                        (false, _) => {
                            let _ = writeln!(o, "{title} at {s:.3} ({what}; {READ_LABEL}): not on the strength grid of this run.");
                        }
                    }
                }
            }
            let _ = writeln!(o);
        }
        let _ = writeln!(o, "### Critical values of V1 at strength 0 for each panel (variant {})\n\nEach cell: in-cut 95th percentile / persistent 95th percentile / the larger (the critical value). The persistent value is own for each strength; strength 0 is shown.\n", name.split(':').next().unwrap_or(""));
        let forms = ["V1 mean", "V1 Newey-West t", "V1 cluster t"];
        let _ = writeln!(o, "| Panel | {} |\n|---|---|---|---|", forms.join(" | "));
        let mut larger: Vec<Vec<f64>> = vec![vec![]; 3];
        for (k, cell) in panels {
            let Some(r) = cell.variants.get(vi).and_then(|v| v.rows.iter().find(|r| r.strength == 0.0)) else { continue };
            let c: Vec<String> = r.crit_q.iter().take(3).enumerate().map(|(i, (a, b, l))| {
                larger[i].push(*l);
                format!("{a:.3} / {b:.3} / {l:.3}")
            }).collect();
            let _ = writeln!(o, "| {k} | {} |", c.join(" | "));
        }
        for (i, f) in forms.iter().enumerate() {
            if let Some(s) = spread(&larger[i]) {
                let _ = writeln!(o, "\n{f}: the larger value over the panels: mean {:.3}, min {:.3}, max {:.3}, sd {:.3}.", s.mean, s.min, s.max, s.sd);
            }
        }
    }
    let _ = writeln!(o, "\n## Limits\n\nThe power is for the signal model stated in `fa dcf walkforward-power` (a Gaussian copula with the return of the cut), on synthetic panels. The mean over panels does not remove the dependence on the inputs of the panel. Total run time: {:.0} s.", inp.seconds);
    o
}

// ---------------------------------------------------------------------------------------------
// The search of the placebo count N (amendment 2, item 2): synthetic panels, strength 0, no signal
// ---------------------------------------------------------------------------------------------

/// The grid of N (placebo runs for each of the in-cut and the persistent critical value).
pub const N_GRID: [usize; 5] = [500, 1_000, 2_000, 3_000, 5_000];
/// The bootstrap of the standard error of a percentile: resamples and seed.
pub const BOOT_RESAMPLES: usize = 1_000;
pub const BOOT_SEED: u64 = 7;
/// The standard error must be under this share of the percentile.
pub const SE_LIMIT: f64 = 0.02;
/// The percentile of the critical value.
pub const CRIT_PERCENTILE: f64 = 95.0;

type RowGet = fn(&PlaceboRow) -> Option<f64>;
/// The V1 forms that have a critical value (the conditions 0 to 2 of the passes).
pub const V1_FORMS: [(&str, RowGet); 3] = [("V1 mean", |r| Some(r.mean)), ("V1 Newey-West t", |r| r.nw3), ("V1 cluster t", |r| r.cluster)];

/// The standard error of the percentile `q` of `x`: the standard deviation (n - 1) of the percentile over `resamples` bootstrap resamples
/// (n draws with replacement). The resample `b` has its own stream `Rng::for_path(seed, b)`, so the result does not depend on the thread count.
/// The percentile is that of `stat_row` (`percentile_of`).
pub fn bootstrap_se(x: &[f64], q: f64, resamples: usize, seed: u64) -> f64 {
    let n = x.len();
    if n < 2 || resamples < 2 {
        return f64::NAN;
    }
    let p: Vec<f64> = (0..resamples as u64)
        .into_par_iter()
        .map(|b| {
            let mut rng = Rng::for_path(seed, b);
            let s: Vec<f64> = (0..n).map(|_| x[((rng.uniform() * n as f64) as usize).min(n - 1)]).collect();
            percentile_of(&s, q)
        })
        .collect();
    let m = p.iter().sum::<f64>() / p.len() as f64;
    (p.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (p.len() - 1) as f64).sqrt()
}

/// One percentile of the table: the form, the kind (in-cut or persistent), the 95th percentile and its bootstrap standard error.
#[derive(Debug, Clone, PartialEq)]
pub struct NCell {
    pub form: String,
    pub kind: &'static str,
    pub q: f64,
    pub se: f64,
}

impl NCell {
    /// The standard error as a share of the percentile (NaN if the percentile is not finite).
    pub fn rel(&self) -> f64 {
        self.se / self.q.abs()
    }
    /// The standard error is under `limit` of the percentile.
    pub fn ok(&self, limit: f64) -> bool {
        self.rel() < limit
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NRow {
    pub n: usize,
    pub cells: Vec<NCell>,
}

/// The prefix rule: the FIRST `n` runs (in the order of the seeds), then the finite values of the form.
pub fn prefix_column(rows: &[PlaceboRow], n: usize, get: RowGet) -> Vec<f64> {
    rows.iter().take(n).filter_map(get).filter(|v| v.is_finite()).collect()
}

/// The row of the table for `n`: for each V1 form, the in-cut and the persistent 95th percentile of the first `n` runs and its bootstrap standard error.
pub fn n_row(n: usize, incut: &[PlaceboRow], pers: &[PlaceboRow], resamples: usize) -> NRow {
    let mut cells = Vec::new();
    for (form, get) in V1_FORMS {
        for (kind, rows) in [("in-cut", incut), ("persistent", pers)] {
            let x = prefix_column(rows, n, get);
            let q = if x.is_empty() { f64::NAN } else { percentile_of(&x, CRIT_PERCENTILE) };
            cells.push(NCell { form: form.to_string(), kind, q, se: bootstrap_se(&x, CRIT_PERCENTILE, resamples, BOOT_SEED) });
        }
    }
    NRow { n, cells }
}

/// The smallest `n` of the rows (in the order of the grid) at which the standard error of EVERY percentile is under `limit` of it; `None` if no row.
pub fn smallest_n(rows: &[NRow], limit: f64) -> Option<usize> {
    rows.iter().find(|r| !r.cells.is_empty() && r.cells.iter().all(|c| c.ok(limit))).map(|r| r.n)
}

/// The N of the panels: the largest of the panel values; a panel with `None` counts as the largest grid N (the cost limit). The flag is true
/// if some panel needs more than the largest grid N.
pub fn n_result(per_panel: &[Option<usize>], max_n: usize) -> (usize, bool) {
    let over = per_panel.iter().any(|x| x.is_none());
    (per_panel.iter().map(|x| x.unwrap_or(max_n)).max().unwrap_or(max_n), over)
}

/// The persistent placebo rows of `runs` runs in the order of the N search: run `r` (from 0) belongs to the signal draw `r mod DRAWS` and is the
/// run `r / DRAWS` of that draw. Every prefix of N runs then holds N / DRAWS runs of each draw, as a run with `--placebo-runs N` (`pooled`) does.
/// The draw `d` has the noise of `pooled` (`CRIT_SEED + seed + d`) and the placebo seeds `d * per + 1` to `(d + 1) * per`, `per = runs / DRAWS`.
pub fn pooled_persistent_interleaved(prep: &Prep, ar: f64, a: f64, runs: usize, seed: u64) -> Vec<PlaceboRow> {
    let per = (runs / DRAWS).max(1);
    let mut draws: Vec<std::vec::IntoIter<PlaceboRow>> = (0..DRAWS as u64).map(|d| placebo_rows_from(&signal_points(prep, &noise(prep, ar, CRIT_SEED + seed + d), a), &prep.cuts, d * per as u64 + 1, per, true).into_iter()).collect();
    let mut out = Vec::with_capacity(per * DRAWS);
    for _ in 0..per {
        for d in draws.iter_mut() {
            out.extend(d.next());
        }
    }
    out
}

/// The table of one panel: the V1 placebo with `grid.last()` runs in-cut and persistent (strength 0: no signal, variant b noise), and a row for each grid N.
pub fn n_search_panel(prep: &Prep, ar: f64, seed: u64, grid: &[usize], resamples: usize) -> Vec<NRow> {
    let max_n = grid.iter().copied().max().unwrap_or(0);
    let incut = incut_rows(prep, ar, max_n, seed);
    let pers = pooled_persistent_interleaved(prep, ar, 0.0, max_n, seed);
    grid.iter().map(|n| n_row(*n, &incut, &pers, resamples)).collect()
}

fn fmt_n(n: usize) -> String {
    let s = n.to_string();
    if n >= 1000 { format!("{},{}", &s[..s.len() - 3], &s[s.len() - 3..]) } else { s }
}

/// The page of the search of N.
pub fn render_n_search(args: &str, spec: &SynthSpec, seeds: &[u64], base_seed: u64, grid: &[usize], tables: &[(u64, Vec<NRow>)], seconds: f64) -> String {
    let max_n = grid.iter().copied().max().unwrap_or(0);
    let mut o = String::new();
    let _ = writeln!(o, "{FIRST_LINE}\n");
    let _ = writeln!(o, "# Search of the placebo count N (amendment 2, item 2)\n\nCommand: `{args}`.\n");
    let _ = writeln!(o, "## Inputs\n");
    let _ = writeln!(o, "- Synthetic panels only, strength 0 (no signal), variant b noise (persistence {:.3}); {} names x {} cuts, rank persistence {:.3}; panel seeds {:?}; the `--seed` of panel k is {base_seed} + (k - 1) x {PANEL_SEED_STRIDE}.", spec.rho_p, spec.names, spec.cuts, spec.rank_persist, seeds);
    let _ = writeln!(o, "- For each panel: {} in-cut and {} persistent placebo runs (the persistent runs pooled over {DRAWS} signal draws, as in the power run); for each N of the grid ({}) the FIRST N runs of each list (the prefix rule), the {CRIT_PERCENTILE:.0}th percentile of each V1 form with a critical value (mean, Newey-West t, cluster t) and its bootstrap standard error ({BOOT_RESAMPLES} resamples of the N values with replacement, seed {BOOT_SEED}, the percentile rule of `stat_row`).", fmt_n(max_n), fmt_n(max_n), grid.iter().map(|n| fmt_n(*n)).collect::<Vec<_>>().join(", "));
    let _ = writeln!(o, "- N of a panel: the smallest N of the grid at which the standard error of EVERY such percentile (in-cut and persistent, all V1 forms) is under {:.0}% of the percentile; if none, \"over {}\" and N = {} is used. N of the run: the largest N over the panels.", 100.0 * SE_LIMIT, fmt_n(max_n), fmt_n(max_n));
    let _ = writeln!(o, "- The persistent list is interleaved: run r belongs to signal draw r mod {DRAWS}, so the first N runs hold N / {DRAWS} runs of each of the {DRAWS} draws, as a run with `--placebo-runs N` does (the in-cut list has one draw at strength 0).");
    let mut per_panel = Vec::new();
    for (k, rows) in tables {
        let _ = writeln!(o, "\n## Panel seed {k}\n");
        let head: Vec<String> = rows.first().map_or(vec![], |r| r.cells.iter().map(|c| format!("{} {}: q95 (se, se/q)", c.form, c.kind)).collect());
        let _ = writeln!(o, "| N | {} | every se under {:.0}% |\n|---|{}---|", head.join(" | "), 100.0 * SE_LIMIT, "---|".repeat(head.len()));
        for r in rows {
            let c: Vec<String> = r.cells.iter().map(|c| format!("{:.4} ({:.4}, {})", c.q, c.se, pct(c.rel()))).collect();
            let _ = writeln!(o, "| {} | {} | {} |", fmt_n(r.n), c.join(" | "), if r.cells.iter().all(|c| c.ok(SE_LIMIT)) { "yes" } else { "no" });
        }
        let n = smallest_n(rows, SE_LIMIT);
        let _ = writeln!(o, "\nN of panel {k}: {}.", n.map_or(format!("over {}", fmt_n(max_n)), fmt_n));
        per_panel.push(n);
    }
    let (n, over) = n_result(&per_panel, max_n);
    let _ = writeln!(o, "\n## Result\n\nN = {} (the largest N over the {} panels){}.", fmt_n(n), per_panel.len(), if over { format!("; at least one panel needs over {}, N = {} is the cost limit", fmt_n(max_n), fmt_n(max_n)) } else { String::new() });
    let _ = writeln!(o, "\nTotal run time: {seconds:.0} s.");
    o
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn num<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> R<T> {
    opt(args, name).map_or(Ok(default), |v| v.parse().map_err(|_| DcfError(format!("bad {name} '{v}'"))))
}

fn list(args: &[String], name: &str, default: &[usize]) -> R<Vec<usize>> {
    match opt(args, name) {
        None => Ok(default.to_vec()),
        Some(v) => v.split(',').map(|x| x.trim().parse().map_err(|_| DcfError(format!("bad {name} '{v}'")))).collect(),
    }
}

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match command_inner(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

/// The options that set an input of the synthetic panel. With `--real-cuts` the inputs are matched to the real points; an explicit option for the
/// same input is refused (no silent override).
pub const MATCHED_OPTIONS: [&str; 7] = ["--factor-share", "--rank-persist", "--presence", "--rival-rho", "--rival-rho-fcf", "--rival-rho-earn", "--rival-rho-book"];

pub fn refuse_explicit_inputs(args: &[String]) -> R<()> {
    if opt(args, "--real-cuts").is_none() {
        return Ok(());
    }
    match MATCHED_OPTIONS.iter().find(|o| args.iter().any(|a| a == **o)) {
        Some(o) => Err(DcfError(format!("{o} is refused with --real-cuts: this input is set by matching the real points (plan, amendment 6). Use it only in a synthetic-only run (--panel-synth without --real-cuts)"))),
        None => Ok(()),
    }
}

fn command_inner(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let t0 = std::time::Instant::now();
    let flags = ["--panel-synth", "--return-sd", "--placebo-n-search"];
    let known = ["--real-cuts", "--cache", "--tickers-file", "--limit", "--names", "--cuts", "--cuts-with-3y", "--source-note", "--factor-share", "--rank-persist", "--rho-p", "--window-years", "--cut-gap-years", "--presence", "--rival-rho", "--rival-rho-fcf", "--rival-rho-earn", "--rival-rho-book", "--sims", "--placebo-runs", "--cal-sims", "--seed", "--out", "--strengths", "--match-rank-persist", "--panel-seeds"];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if flags.contains(&a) {
            i += 1;
        } else if known.contains(&a) {
            i += 2;
        } else {
            return Err(DcfError(format!("unknown option '{a}'")));
        }
    }
    let panel = args.iter().any(|a| a == "--panel-synth");
    let real_cuts_arg = opt(args, "--real-cuts");
    refuse_explicit_inputs(args)?;
    let n_search = args.iter().any(|a| a == "--placebo-n-search");
    let panel_seeds = opt(args, "--panel-seeds").map(parse_panel_seeds).transpose()?;
    if (n_search || panel_seeds.is_some()) && real_cuts_arg.is_some() {
        return Err(DcfError("--panel-seeds and --placebo-n-search are refused with --real-cuts: they are for synthetic panels only (amendment 2)".into()));
    }
    // the seed stride between two panels is 10,000: a count of simulations, calibration simulations or placebo runs at the stride or above
    // would let the noise streams of two panels meet
    if panel_seeds.is_some() {
        for key in ["--sims", "--cal-sims", "--placebo-runs"] {
            let n = num::<usize>(args, key, 0)?;
            if n as u64 >= PANEL_SEED_STRIDE {
                return Err(DcfError(format!("{key} {n} is refused with --panel-seeds: the seed stride between two panels is {PANEL_SEED_STRIDE}, so each of --sims, --cal-sims and --placebo-runs must be under {PANEL_SEED_STRIDE}")));
            }
        }
    }
    if n_search && panel_seeds.is_none() {
        return Err(DcfError("--placebo-n-search needs --panel-seeds A..B".into()));
    }
    if n_search && opt(args, "--strengths").is_some() {
        return Err(DcfError("--placebo-n-search is refused with --strengths: the search is at strength 0 only".into()));
    }
    if panel_seeds.is_some() && !panel {
        return Err(DcfError("--panel-seeds needs --panel-synth".into()));
    }
    if real_cuts_arg.is_some() && opt(args, "--strengths").is_some() {
        return Err(DcfError("--strengths is refused with --real-cuts: the real run keeps the grid of the plan".into()));
    }
    if !panel && real_cuts_arg.is_none() {
        return Err(DcfError("give --real-cuts Y1..Y2 or --panel-synth".into()));
    }
    let names = list(args, "--names", &[400])?;
    let cuts_l = list(args, "--cuts", &[7])?;
    let with3y_l = match opt(args, "--cuts-with-3y") {
        Some(_) => {
            let v = list(args, "--cuts-with-3y", &[])?;
            if v.len() != cuts_l.len() {
                return Err(DcfError("--cuts-with-3y needs one number for each --cuts".into()));
            }
            Some(v)
        }
        None => None,
    };
    let real_set = match real_cuts_arg {
        Some(c) => {
            // The guard of the blind table: the real points read the returns, so a blind cut is refused here (no option opens it).
            let blind: Vec<i32> = super::walkforward::parse_cuts(c)?.into_iter().filter(|y| blind_cut(*y)).collect();
            if !blind.is_empty() {
                return Err(DcfError(format!("the cuts {blind:?} belong to the blind table: `fa dcf walkforward-power` reads the returns of its real cuts and refuses them (use `fa dcf walkforward --counts-only` for their counts)")));
            }
            let cache = opt(args, "--cache").map(std::path::PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
            Some(real_points(repo, &cache, opt(args, "--tickers-file"), &super::walkforward::parse_cuts(c)?, num(args, "--limit", 0)?)?)
        }
        None => None,
    };
    if args.iter().any(|a| a == "--return-sd") {
        let r = real_set.as_ref().ok_or_else(|| DcfError("--return-sd needs --real-cuts".into()))?;
        print!("Store commit: {}. Code commit: {}.\n\n{}", r.store_commit, r.code_commit, return_sd_table(&r.pts, &r.cuts));
        return Ok(());
    }
    let given_rho: Option<f64> = opt(args, "--rho-p").map(|v| v.parse().map_err(|_| DcfError(format!("bad --rho-p '{v}'")))).transpose()?;
    let measured = real_set.as_ref().and_then(|r| measure_rho_p(&r.pts, &r.cuts));
    let (rho_p, rho_src) = match (given_rho, measured) {
        (Some(v), _) => (v, "given as an option".to_string()),
        (None, Some(m)) => (m, "measured on the real points: the mean Spearman of P50 / price for the same companies between adjacent cuts".to_string()),
        (None, None) => (0.7, "default for a test, not measured".to_string()),
    };
    // --strengths: a grid for a synthetic-only run (the plan grid stays for the real points). Strength 0 is always first (the size check).
    let strengths: Vec<f64> = match opt(args, "--strengths") {
        None => STRENGTHS.to_vec(),
        Some(v) => {
            let mut g: Vec<f64> = v.split(',').map(|x| x.trim().parse::<f64>().map_err(|_| DcfError(format!("bad --strengths '{v}'")))).collect::<R<_>>()?;
            if g.iter().any(|x| !(0.0..1.0).contains(x)) {
                return Err(DcfError(format!("--strengths must be in [0, 1): '{v}'")));
            }
            g.retain(|x| *x != 0.0);
            g.sort_by(|a, b| a.total_cmp(b));
            g.dedup();
            g.insert(0, 0.0);
            g
        }
    };
    let cfg = Cfg {
        strengths: strengths.clone(),
        sims: num(args, "--sims", 200)?,
        runs: num(args, "--placebo-runs", 500)?,
        cal_sims: num(args, "--cal-sims", 200)?,
        rho_p,
        seed: num(args, "--seed", 0)?,
    };
    let rival_all: f64 = num(args, "--rival-rho", 0.02)?;
    let mut spec = SynthSpec {
        factor_share: num(args, "--factor-share", 0.2)?,
        rank_persist: num(args, "--rank-persist", 0.3)?,
        window_years: num(args, "--window-years", 3.0)?,
        gap_years: num(args, "--cut-gap-years", 1.0)?,
        presence: num(args, "--presence", 0.85)?,
        rival_rho: [num(args, "--rival-rho-fcf", rival_all)?, num(args, "--rival-rho-earn", rival_all)?, num(args, "--rival-rho-book", rival_all)?],
        rho_p,
        ..SynthSpec::test_default(0, 0)
    };
    // the calibration by matching: once, here, before any power number (a real run only)
    let calibration = real_set.as_ref().map(|r| {
        let c = match_inputs(&real_stats(&r.pts, &r.cuts), &spec, &MatchCfg::plan());
        spec = c.spec.clone();
        (c, r.cuts.clone())
    });
    // --match-rank-persist X: the match of the rank-persistence input to a real value X of the version 6 statistic, on the first cell
    // of --names and --cuts (synthetic only); print and stop. No power run.
    if let Some(v) = opt(args, "--match-rank-persist") {
        if real_cuts_arg.is_some() {
            return Err(DcfError("--match-rank-persist is for a synthetic run (the real value comes from `fa dcf float-proxy persistence`)".into()));
        }
        let real: f64 = v.parse().map_err(|_| DcfError(format!("bad --match-rank-persist '{v}'")))?;
        let names = list(args, "--names", &[400])?[0];
        let cuts = list(args, "--cuts", &[7])?[0];
        let with3y = with3y_l.as_ref().map_or(cuts, |w| w[0]);
        let mc = MatchCfg { names, cuts, with_3y: with3y, panels: MATCH_PANELS };
        let (input, synth) = match_rank_persist(real, &spec, &mc);
        let page = format!(
            "# Match of the rank persistence (version 6, amendment 1)\n\nCommand: `fa dcf walkforward-power {}`.\n\nStatistic: the Spearman of the excess return (less the equal-weight mean of the start-month group; a month under {GROUP_MIN} points joins its quarter) of the same companies between adjacent cuts, the mean over the pairs; synthetic: the mean over {} panels (seeds 1 to {}) of {} names x {} cuts, window {:.1} years, cuts {:.1} years apart; search: bisection on [0, 0.95], tolerance {MATCH_TOL}.\n\n| | value |\n|---|---|\n| real value (given with --match-rank-persist) | {real:.4} |\n| matched synthetic value | {synth:.4} |\n| rank-persistence input | {input:.4} |\n| residual (synthetic less real) | {:+.4} |\n| matched (absolute residual at most {MATCH_TOL}) | {} |\n",
            args.join(" "), mc.panels, mc.panels, names, cuts, spec.window_years, spec.gap_years, synth - real, if (synth - real).abs() <= MATCH_TOL { "yes" } else { "NO" }
        );
        print!("{page}");
        if let Some(f) = opt(args, "--out") {
            std::fs::write(f, &page).map_err(|x| DcfError(format!("{f}: {x}")))?;
        }
        return Ok(());
    }
    if let Some(seeds) = &panel_seeds {
        if names.len() != 1 || cuts_l.len() != 1 {
            return Err(DcfError("--panel-seeds runs one cell: give one value of --names and one of --cuts".into()));
        }
        let sp = SynthSpec { names: names[0], cuts: cuts_l[0], with_3y: with3y_l.as_ref().map_or(cuts_l[0].saturating_sub(1), |v| v[0]).min(cuts_l[0]), ..spec.clone() };
        let args_line = format!("fa dcf walkforward-power {}", args.join(" "));
        let page = if n_search {
            let ar = ar_coef(rho_p);
            let tables: Vec<(u64, Vec<NRow>)> = seeds
                .iter()
                .map(|k| {
                    let (pts, cuts) = synth_panel(&sp, *k);
                    (*k, n_search_panel(&Prep::new(&pts, &cuts), ar, panel_cfg_seed(cfg.seed, *k), &N_GRID, BOOT_RESAMPLES))
                })
                .collect();
            render_n_search(&args_line, &sp, seeds, cfg.seed, &N_GRID, &tables, t0.elapsed().as_secs_f64())
        } else {
            let panels = run_panels(&sp, &cfg, seeds);
            let inp = PanelInputs { args: args_line, spec: sp, seeds: seeds.clone(), sims: cfg.sims, runs: cfg.runs, base_seed: cfg.seed, strengths: cfg.strengths.clone(), seconds: t0.elapsed().as_secs_f64() };
            render_panels(&inp, &panels)
        };
        print!("{page}");
        if let Some(path) = opt(args, "--out") {
            std::fs::write(path, &page).map_err(|x| DcfError(format!("{path}: {x}")))?;
        }
        return Ok(());
    }
    let mut cells_spec: Vec<(usize, usize, usize)> = Vec::new();
    if panel {
        for n in &names {
            for (k, c) in cuts_l.iter().enumerate() {
                cells_spec.push((*n, *c, with3y_l.as_ref().map_or(c.saturating_sub(1), |v| v[k])));
            }
        }
    }
    // the cell 340 x 7 is the calibration check: it is read first, and it is run when real points are given
    if real_set.is_some() && !cells_spec.iter().any(|c| c.0 == 340 && c.1 == 7) {
        cells_spec.push((340, 7, 6));
    }
    cells_spec.sort_by_key(|c| !(c.0 == 340 && c.1 == 7));
    let mut real_note = None;
    let real = real_set.as_ref().map(|r| {
        let (m, used, cell) = run_real(r.pts.clone(), &r.cuts, &cfg, given_rho);
        let counts: Vec<String> = r.counts.iter().map(|c| format!("{}: {} with a model, {} with a 1-year return, {} with a 3-year return", c.0, c.1, c.2, c.3)).collect();
        real_note = Some(format!("- Store commit: {}.\n- Code commit: {}.\n- Measured persistence of the real P50 / price between adjacent cuts: {}; persistence used for variant b: {used:.4}.\n- Counts for each cut (to compare with the record page): {}.", r.store_commit, r.code_commit, m.map_or("not computable".into(), |x| format!("{x:.4}")), counts.join("; ")));
        cell
    });
    let mut cells = Vec::new();
    for (n, c, w) in cells_spec {
        let sp = SynthSpec { names: n, cuts: c, with_3y: w.min(c), ..spec.clone() };
        let (pts, cuts) = synth_panel(&sp, 1);
        cells.push(run_cell(&format!("{n} names x {c} cuts"), &pts, &cuts, &cfg, n == 340 && c == 7));
    }
    let inp = Inputs {
        strengths: cfg.strengths.clone(),
        args: format!("fa dcf walkforward-power {}", args.join(" ")),
        spec,
        rho_p_source: rho_src,
        source_note: opt(args, "--source-note").map(str::to_string),
        sims: cfg.sims,
        runs: cfg.runs,
        real: real_set.as_ref().map(|r| (r.pts.len(), r.cuts.len())),
        real_note,
        calibration,
        seconds: t0.elapsed().as_secs_f64(),
    };
    let page = render(&inp, real.as_ref(), &cells);
    print!("{page}");
    if let Some(path) = opt(args, "--out") {
        std::fs::write(path, &page).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
// A test function without its #[test] line is dead code: deny it, so such a test fails the build (the lost attribute of t9, 2026-12-01).
#[deny(dead_code)]
mod tests {
    use super::*;

    fn small_cfg(sims: usize, runs: usize) -> Cfg {
        Cfg { strengths: vec![0.0, 0.1, 0.15], sims, runs, cal_sims: 40, rho_p: 0.7, seed: 0 }
    }

    fn panel(names: usize, cuts: usize) -> (Vec<Pt>, Vec<i32>) {
        synth_panel(&SynthSpec::test_default(names, cuts), 1)
    }

    /// The realised mean Spearman of the signal with the 3-year excess over the cuts and `sims` simulations.
    fn realised(prep: &Prep, ar: f64, a: f64, sims: u64) -> f64 {
        let v: Vec<f64> = (1..=sims).map(|k| mean_rho_of(&signal_points(prep, &noise(prep, ar, SIM_SEED + k), a), &prep.cuts, &|p| Some(p.ratio), &|p| p.r3)).collect();
        v.iter().sum::<f64>() / v.len() as f64
    }

    #[test]
    fn wilson_and_the_closed_forms_have_fixed_answers() {
        let (lo, hi) = wilson(50, 100);
        assert!((lo - 0.4038).abs() < 5e-4 && (hi - 0.5962).abs() < 5e-4, "{lo} {hi}");
        let (lo0, hi0) = wilson(0, 200);
        assert!(lo0.abs() < 1e-12 && (hi0 - 0.0188).abs() < 5e-4, "{hi0}");
        assert!((ar_coef(0.8) - 0.81347).abs() < 1e-4);
        // linear interpolation between the grid points
        let rows = [(0.0, 0.05), (0.05, 0.5), (0.08, 0.9), (0.10, 0.95)];
        assert!((strength_at(&rows, 0.8).unwrap() - 0.0725).abs() < 1e-12);
        assert_eq!(strength_at(&[(0.0, 0.05), (0.15, 0.7)], 0.8), None);
        assert_eq!(bracket(&rows, 0.8), Some((0.05, 0.08)));
        assert_eq!(bracket(&[(0.0, 0.05), (0.15, 0.7)], 0.8), None);
        let four = four_between(0.05, 0.08);
        for (x, y) in four.iter().zip([0.056, 0.062, 0.068, 0.074]) {
            assert!((x - y).abs() < 1e-12);
        }
    }

    #[test]
    fn t1_the_copula_calibration_gives_the_target_spearman_within_0_005() {
        let (pts, cuts) = panel(400, 6);
        let prep = Prep::new(&pts, &cuts);
        for target in [0.05, 0.10, 0.15] {
            let a = calibrate_a(&prep, 0.0, target, 100);
            let m = realised(&prep, 0.0, a, 100);
            assert!((m - target).abs() < 0.005, "target {target}: realised {m}, a {a}");
        }
        // with the persistent noise as well
        let ar = ar_coef(0.8);
        let a = calibrate_a(&prep, ar, 0.08, 100);
        assert!((realised(&prep, ar, a, 100) - 0.08).abs() < 0.005);
    }

    #[test]
    fn the_synthetic_signal_has_no_ties() {
        let (pts, cuts) = panel(200, 4);
        let prep = Prep::new(&pts, &cuts);
        let sig = signal_points(&prep, &noise(&prep, 0.0, 3), 0.2);
        for c in &cuts {
            let mut v: Vec<f64> = sig.iter().filter(|p| p.cut == *c).map(|p| p.ratio).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            assert!(v.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn t2_strength_0_gives_a_v1_pass_share_inside_1_to_9_percent_in_200_simulations() {
        // a plain null set: no common factor, no persistence of the returns, all names in all cuts
        let sp = SynthSpec { factor_share: 0.0, rank_persist: 0.0, presence: 1.0, ..SynthSpec::test_default(150, 6) };
        let (pts, cuts) = synth_panel(&sp, 1);
        let prep = Prep::new(&pts, &cuts);
        let cfg = small_cfg(200, 200);
        let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
        let row = power_at(&prep, 0.0, 0.0, 0.0, &cfg, &crit);
        let rate = row.v1 as f64 / row.sims as f64;
        assert_eq!(row.sims, 200);
        assert!((SIZE_LOW..=SIZE_HIGH).contains(&rate), "{} of 200", row.v1);
    }

    #[test]
    fn t3_variant_b_with_rho_p_0_8_has_a_measured_persistence_near_0_8_and_variant_a_near_0() {
        let spec = SynthSpec { presence: 1.0, ..SynthSpec::test_default(300, 5) };
        let (pts, cuts) = synth_panel(&spec, 2);
        let prep = Prep::new(&pts, &cuts);
        let b = measure_rho_p(&signal_points(&prep, &noise(&prep, ar_coef(0.8), 1), 0.0), &cuts).unwrap();
        assert!((b - 0.8).abs() < 0.05, "{b}");
        let a = measure_rho_p(&signal_points(&prep, &noise(&prep, 0.0, 1), 0.0), &cuts).unwrap();
        assert!(a.abs() < 0.05, "{a}");
    }

    #[test]
    fn t4_a_strength_of_0_3_gives_a_v1_power_above_90_percent() {
        let (pts, cuts) = panel(400, 6);
        let prep = Prep::new(&pts, &cuts);
        let cfg = small_cfg(40, 100);
        let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
        let a = calibrate_a(&prep, 0.0, 0.3, 40);
        let row = power_at(&prep, 0.0, 0.3, a, &cfg, &crit);
        assert!(row.v1 as f64 / row.sims as f64 > 0.9, "{} of {}", row.v1, row.sims);
    }

    #[test]
    fn t5_the_critical_values_of_a_strength_are_own_pooled_persistent_runs_and_the_assembly_equals_evaluate() {
        let (pts, cuts) = panel(100, 5);
        let prep = Prep::new(&pts, &cuts);
        // the assembly of the statistic rows from placebo rows equals the frozen `evaluate`
        let sig = signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.05);
        let e = evaluate(&sig, &cuts, 40);
        let mine = stat_rows(&e.cut_rows, &e.cut_rows, &e.pers_rows);
        for (i, m) in mine.iter().enumerate() {
            assert_eq!(m.crit.to_bits(), e.stats[i].crit.to_bits(), "{i}");
            assert_eq!(m.pers_q.map(f64::to_bits), e.stats[i].pers_q.map(f64::to_bits));
        }
        // the pooled persistent runs: 10 draws of runs / 10 each, and a strength with another weight gives other values
        let p0 = pooled_persistent(&prep, 0.0, 0.0, 50, 0);
        let p1 = pooled_persistent(&prep, 0.0, 0.3, 50, 0);
        assert_eq!((p0.len(), p1.len()), (50, 50));
        assert_ne!(format!("{:?}", p0[0]), format!("{:?}", p1[0]));
        let incut = incut_rows(&prep, 0.0, 50, 0);
        let (c0, c1) = (stat_rows(&incut, &incut, &p0), stat_rows(&incut, &incut, &p1));
        // the in-cut part is the same object for both strengths, the persistent part is own
        assert_eq!(c0[0].cut_q.map(f64::to_bits), c1[0].cut_q.map(f64::to_bits));
        assert_ne!(c0[1].pers_q[2].to_bits(), c1[1].pers_q[2].to_bits());
        assert!(c0.iter().all(|r| r.crit.is_finite()));
    }

    #[test]
    fn the_size_check_stops_only_when_the_interval_is_wholly_outside_1_to_9_percent() {
        // 0 of 200: point estimate 0% (below 1%), the Wilson interval [0, 1.9%] overlaps 1%: continue
        assert!(!size_stop(0, 200));
        assert!(!size_stop(2, 200));
        assert!(!size_stop(18, 200));
        // 0 of 1000: interval [0, 0.38%] is wholly below 1%: stop
        assert!(size_stop(0, 1000));
        // 40 of 200 (20%): interval [15%, 26%] is wholly above 9%: stop
        assert!(size_stop(40, 200));
    }

    #[test]
    fn a_variant_with_a_point_estimate_below_1_percent_and_an_overlapping_interval_continues() {
        let (pts, cuts) = panel(120, 6);
        let prep = Prep::new(&pts, &cuts);
        let cfg = Cfg { strengths: vec![0.0, 0.15], sims: 200, runs: 100, cal_sims: 40, rho_p: 0.7, seed: 0 };
        let v = run_variant(&prep, &cfg, "a", 0.0, false);
        let z = &v.rows[0];
        assert!(!v.stop && !v.not_computable, "stop {} nc {} v1 {} missing {:?}", v.stop, v.not_computable, z.v1, z.missing);
        assert!(z.v1 as f64 / 200.0 <= 0.09);
        assert_eq!(v.rows.len(), 2);
        let mut o = String::new();
        render_variant(&mut o, &v, 200);
        assert!(o.contains("Wilson 95% interval overlaps 1% to 9%"), "{o}");
        // a variant that stops prints STOP and no curve
        let mut stopped = v.clone();
        stopped.stop = true;
        stopped.rows.truncate(1);
        let mut o = String::new();
        render_variant(&mut o, &stopped, 200);
        assert!(o.contains("STOP") && !o.contains("| Strength |"));
    }

    #[test]
    fn the_real_ratio_is_read_only_for_the_persistence_statistic() {
        let (pts, cuts) = panel(120, 5);
        // a fixture with a real-like persistent score
        let pts: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (p.company as f64 * 1.3).sin() + 0.5 * (i as f64 * 0.77).sin(), ..p.clone() }).collect();
        let cfg = small_cfg(12, 30);
        // a fixture loaded from rows
        let loaded = read_points_csv(&points_csv(&pts)).unwrap();
        let (m, used, cell) = run_real(loaded.clone(), &cuts, &cfg, None);
        assert!(m.unwrap() > 0.3);
        assert_eq!(Some(used), m);
        // the same rows with the ratio replaced by NaN (after the persistence is known): the same table when the persistence is given
        let nan: Vec<Pt> = loaded.iter().map(|p| Pt { ratio: f64::NAN, ..p.clone() }).collect();
        let (_m2, used2, cell2) = run_real(nan, &cuts, &cfg, m);
        assert_eq!(used, used2);
        let table = |c: &CellResult| format!("{:?}", c.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>());
        assert_eq!(table(&cell), table(&cell2));
        // the persistence statistic does read it
        assert_ne!(format!("{:?}", measure_rho_p(&loaded, &cuts)), format!("{:?}", measure_rho_p(&loaded.iter().map(|p| Pt { ratio: (p.company as f64 * 0.7).sin(), ..p.clone() }).collect::<Vec<_>>(), &cuts)));
    }

    #[test]
    fn t8_the_critical_values_of_a_strength_are_own_and_equal_the_assembly_from_the_pooled_runs() {
        let (pts, cuts) = panel(100, 5);
        let prep = Prep::new(&pts, &cuts);
        let cfg = Cfg { strengths: vec![0.0], sims: 4, runs: 40, cal_sims: 20, rho_p: 0.7, seed: 0 };
        let ar = ar_coef(0.7);
        let ctx = Ctx { prep: &prep, ar, cfg: &cfg, a_cache: RefCell::new(HashMap::new()), incut: incut_rows(&prep, ar, cfg.runs, cfg.seed), warnings: RefCell::new(vec![]) };
        let (c0, c1) = (ctx.crit(0.0), ctx.crit(0.15));
        for (s, c) in [(0.0, &c0), (0.15, &c1)] {
            let a = ctx.a(s);
            let want = stat_rows(&ctx.incut, &pooled_incut(&prep, ar, a, cfg.runs, cfg.seed), &pooled_persistent(&prep, ar, a, cfg.runs, cfg.seed));
            for i in 0..CONDITIONS {
                assert_eq!((c[i].crit.to_bits(), c[i].cut_q.map(f64::to_bits), c[i].pers_q.map(f64::to_bits)), (want[i].crit.to_bits(), want[i].cut_q.map(f64::to_bits), want[i].pers_q.map(f64::to_bits)), "strength {s} condition {i}");
            }
        }
        // the persistent values and the in-cut V3 swap values are not those of strength 0; the in-cut V1 and V2 values are
        for i in 0..CONDITIONS {
            assert_ne!(c0[i].pers_q[2].to_bits(), c1[i].pers_q[2].to_bits(), "persistent value {i} reused");
        }
        for i in 4..CONDITIONS {
            assert_ne!(c0[i].cut_q[2].to_bits(), c1[i].cut_q[2].to_bits(), "in-cut V3 swap value {i} reused");
        }
        for i in 0..4 {
            assert_eq!(c0[i].cut_q.map(f64::to_bits), c1[i].cut_q.map(f64::to_bits), "in-cut V1/V2 value {i} recomputed");
        }
    }

    #[test]
    fn the_pooled_runs_use_distinct_seeds_for_each_draw() {
        let (pts, cuts) = panel(100, 5);
        let prep = Prep::new(&pts, &cuts);
        let rows = pooled_persistent(&prep, 0.0, 0.1, 50, 0);
        let seeds: Vec<u64> = rows.iter().map(|r| r.seed).collect();
        assert_eq!(seeds, (1..=50).collect::<Vec<u64>>());
        let rows = pooled_incut(&prep, 0.0, 0.1, 50, 0);
        assert_eq!(rows.iter().map(|r| r.seed).collect::<Vec<u64>>(), (1..=50).collect::<Vec<u64>>());
        // the frozen function is the case first_seed = 1
        let sig = signal_points(&prep, &noise(&prep, 0.0, 3), 0.1);
        assert_eq!(placebo_rows(&sig, &cuts, 6, true), placebo_rows_from(&sig, &cuts, 1, 6, true));
        assert_eq!(placebo_rows_from(&sig, &cuts, 4, 3, false).iter().map(|r| r.seed).collect::<Vec<u64>>(), vec![4, 5, 6]);
    }

    #[test]
    fn run_cell_gives_variant_a_no_persistence_and_variant_b_the_persistence_of_the_config() {
        // gate cycle 2 (survivor g): the wiring of rho_p in run_cell
        let (pts, cuts) = synth_panel(&SynthSpec::test_default(80, 4), 11);
        let cfg = Cfg { strengths: vec![0.0], sims: 4, runs: 20, cal_sims: 20, rho_p: 0.63, seed: 0 };
        let cell = run_cell("wiring", &pts, &cuts, &cfg, false);
        assert_eq!(cell.variants.len(), 2);
        assert_eq!(cell.variants[0].rho_p, 0.0, "variant a has no persistence");
        assert_eq!(cell.variants[1].rho_p, cfg.rho_p, "variant b takes the persistence of the config");
    }

    #[test]
    fn t9_the_extra_strengths_lie_strictly_between_the_bracket_and_a_row_is_recovered_at_its_strength() {
        let spec = SynthSpec { presence: 1.0, ..SynthSpec::test_default(400, 6) };
        let (pts, cuts) = synth_panel(&spec, 3);
        let prep = Prep::new(&pts, &cuts);
        let cfg = Cfg { strengths: vec![0.0, 0.05, 0.3], sims: 120, runs: 50, cal_sims: 120, rho_p: 0.7, seed: 0 };
        let b = run_variant(&prep, &cfg, "b", 0.7, true);
        assert!(!b.stop && !b.not_computable);
        let (lo, hi) = b.bracket.expect("V1 power crosses 80% between 0.05 and 0.3");
        assert_eq!((lo, hi), (0.05, 0.3));
        assert_eq!(b.fine.len(), 4);
        let mut last = lo;
        for r in &b.fine {
            assert!(r.strength > last && r.strength < hi, "{} not strictly between {lo} and {hi}", r.strength);
            last = r.strength;
        }
        assert!(b.fine80_v1.is_some_and(|x| x > lo && x < hi));
        // the realised Spearman of each row is within 0.005 of its strength
        for r in b.rows.iter().chain(&b.fine).filter(|r| r.strength > 0.0) {
            assert!((r.real_v1 - r.strength).abs() < 0.005, "strength {}: realised {}", r.strength, r.real_v1);
        }
        // variant b keeps the persistence of its noise and differs from variant a
        let a = run_variant(&prep, &cfg, "a", 0.0, false);
        assert!((b.rows[0].persist - 0.7).abs() < 0.05, "{}", b.rows[0].persist);
        assert!(a.rows[0].persist.abs() < 0.05, "{}", a.rows[0].persist);
        assert!(b.rows[0].persist - a.rows[0].persist > 0.5);
    }

    #[test]
    fn a_condition_that_cannot_be_computed_in_any_simulation_counts_and_a_calibration_that_fails_warns() {
        // 3 cuts, 2 of them with 3-year returns: the Newey-West t cannot be computed in any simulation
        let sp = SynthSpec { with_3y: 2, ..SynthSpec::test_default(100, 3) };
        let (pts, cuts) = synth_panel(&sp, 1);
        let prep = Prep::new(&pts, &cuts);
        let cfg = small_cfg(6, 20);
        let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, 1), 0.0), &cuts, 20);
        let row = power_at(&prep, 0.0, 0.0, 0.0, &cfg, &crit);
        assert!(row.missing[1] && row.missing_sims[1] == 6 && !row.v1_computable());
        // the flag of convergence: a target above what the model can reach does not converge
        let (pts, cuts) = panel(60, 4);
        let prep = Prep::new(&pts, &cuts);
        assert!(calibrate_a_report(&prep, 0.0, 0.05, 20).1);
        assert!(!calibrate_a_report(&prep, 0.0, 1.5, 20).1);
    }

    /// The counts of each cut on the real store against the record page. It needs the real store: run it with
    /// `FA_STORE=/path/to/data/raw cargo test --manifest-path rust/Cargo.toml --locked -j 2 --release -- --ignored the_counts_of_the_cuts_equal_the_record_page`
    /// (the tickers file is `rust/mapcheck/universe/sp500.txt`; `FA_TICKERS` replaces it).
    #[test]
    #[ignore]
    fn the_counts_of_the_cuts_equal_the_record_page() {
        let store = std::env::var("FA_STORE").expect("set FA_STORE to the data store (data/raw)");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let tickers = std::env::var("FA_TICKERS").unwrap_or_else(|_| repo.join("rust/mapcheck/universe/sp500.txt").to_string_lossy().to_string());
        let cuts: Vec<i32> = (2017..=2023).collect();
        let set = real_points(&repo, Path::new(&store), Some(&tickers), &cuts, 0).unwrap();
        assert_eq!(set.cuts, cuts);
        let model: Vec<usize> = set.counts.iter().map(|c| c.1).collect();
        let three: Vec<usize> = set.counts.iter().map(|c| c.3).collect();
        eprintln!("counts (cut, model, 1-year, 3-year): {:?}", set.counts);
        assert_eq!(model, vec![323, 334, 341, 338, 346, 349, 357]);
        assert_eq!(three, vec![323, 334, 341, 338, 346, 336, 0]);
        let one: Vec<usize> = set.counts.iter().map(|c| c.2).collect();
        assert_eq!(one, model, "the 1-year counts equal the model counts");
    }

    #[test]
    fn t6_a_planted_strength_is_recovered_inside_its_interval() {
        let (pts, cuts) = panel(300, 6);
        let prep = Prep::new(&pts, &cuts);
        let cfg = small_cfg(100, 60);
        let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
        for target in [0.05, 0.10] {
            let a = calibrate_a(&prep, 0.0, target, cfg.cal_sims.max(100));
            let row = power_at(&prep, 0.0, target, a, &cfg, &crit);
            let half = 2.0 * row.real_v1_sd * (1.0 / row.sims as f64 + 1.0 / 100.0).sqrt();
            assert!((row.real_v1 - target).abs() <= half, "target {target}: {} +- {half}", row.real_v1);
        }
    }

    #[test]
    fn t7_two_point_sets_that_differ_only_in_ratio_give_the_same_power_table() {
        let (pts, cuts) = panel(120, 5);
        let pts2: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (i as f64 * 0.37).sin() + p.cut as f64, ..p.clone() }).collect();
        assert!(pts.iter().zip(&pts2).any(|(a, b)| a.ratio != b.ratio));
        // the measured persistence differs (it reads the real ratio), the power table does not
        assert_ne!(format!("{:?}", measure_rho_p(&pts, &cuts)), format!("{:?}", measure_rho_p(&pts2, &cuts)));
        let cfg = small_cfg(12, 30);
        let (p1, p2) = (Prep::new(&pts, &cuts), Prep::new(&pts2, &cuts));
        let (c1, c2) = (crit_for(&signal_points(&p1, &noise(&p1, 0.5, CRIT_SEED), 0.1), &cuts, 30), crit_for(&signal_points(&p2, &noise(&p2, 0.5, CRIT_SEED), 0.1), &cuts, 30));
        assert_eq!(format!("{c1:?}"), format!("{c2:?}"));
        for s in [0.0, 0.2] {
            assert_eq!(format!("{:?}", power_at(&p1, 0.5, s, s, &cfg, &c1)), format!("{:?}", power_at(&p2, 0.5, s, s, &cfg, &c2)));
        }
        let (r1, r2) = (run_cell("x", &pts, &cuts, &cfg, true), run_cell("x", &pts2, &cuts, &cfg, true));
        assert_eq!(format!("{:?}", r1.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>()), format!("{:?}", r2.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>()));
    }

    #[test]
    fn the_passes_with_given_critical_values_equal_the_frozen_evaluate() {
        let (pts, cuts) = panel(150, 6);
        let prep = Prep::new(&pts, &cuts);
        let sig = signal_points(&prep, &noise(&prep, 0.0, 5), 0.25);
        let e = evaluate(&sig, &cuts, 60);
        let v = verdict(&sig, &cuts, &crit_of(&e));
        assert_eq!((v.v1_pass(), v.v2_pass(), v.v3_beaten(), v.v3_pass()), (e.v1_pass(), e.v2_pass(), e.v3_beaten(), e.v3_pass()));
        for i in 0..CONDITIONS {
            assert_eq!(v.stats[i].real, e.stats[i].real, "{i}");
            assert_eq!(v.stats[i].crit.to_bits(), e.stats[i].crit.to_bits());
        }
        // the first seven rows of evaluate are the seven conditions of the passes
        assert_eq!(e.stats.iter().take(CONDITIONS).filter(|s| s.condition).count(), CONDITIONS);
    }

    #[test]
    fn a_cell_with_too_few_cuts_reads_not_computable_and_the_rule_is_not_changed() {
        let sp = SynthSpec { with_3y: 2, ..SynthSpec::test_default(120, 3) };
        let (pts, cuts) = synth_panel(&sp, 1);
        let cell = run_cell("120 names x 3 cuts", &pts, &cuts, &small_cfg(10, 30), false);
        assert!(cell.variants.iter().all(|v| v.not_computable && !v.stop));
        let inp = Inputs { args: "x".into(), spec: sp, rho_p_source: "t".into(), source_note: None, sims: 10, runs: 30, real: None, real_note: None, calibration: None, seconds: 0.0, strengths: STRENGTHS.to_vec() };
        let page = render(&inp, None, &[cell]);
        assert!(page.contains("not computable"), "{page}");
        assert!(page.contains("a table of that size"));
    }

    #[test]
    fn the_page_starts_with_the_fixed_line_and_the_links_and_the_points_file_round_trips() {
        let (pts, cuts) = panel(60, 3);
        let inp = Inputs { args: "x".into(), spec: SynthSpec::test_default(60, 3), rho_p_source: "t".into(), source_note: Some("a note".into()), sims: 10, runs: 30, real: None, real_note: None, calibration: None, seconds: 0.0, strengths: STRENGTHS.to_vec() };
        let page = render(&inp, None, &[]);
        assert_eq!(page.lines().next().unwrap(), "A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.");
        assert!(page.contains(PLAN_FILE) && page.contains(RECORD_FILE) && page.contains("source: a note"));
        let back = read_points_csv(&points_csv(&pts)).unwrap();
        assert_eq!(back, pts);
        assert!(read_points_csv("bad\n").is_err());
        let _ = cuts;
    }

    #[test]
    fn the_calibration_sentence_names_the_strengths_where_the_intervals_do_not_overlap() {
        let row = |s: f64, v1: usize| PowerRow { strength: s, a: s, sims: 200, v1, v2: 0, v3: [0; 3], v3_all: 0, all: 0, missing: [false; CONDITIONS], missing_sims: [0; CONDITIONS], crit_q: vec![], real_v1: s, real_v1_sd: 0.0, real_v2: 0.0, rivals: [0.0; 3], persist: 0.0 };
        let var = |rows: Vec<PowerRow>| VariantResult { name: "b".into(), rho_p: 0.7, size_rate: Some(0.05), size_ok: true, stop: false, not_computable: false, rows, fine: vec![], s80_v1: None, s80_all: None, fine80_v1: None, bracket: None, size_interval: None, warnings: vec![] };
        let cell = |rows| CellResult { label: "340 names x 7 cuts".into(), points: 0, cuts: 7, with_3y: 6, variants: vec![var(vec![]), var(rows)], seconds: 0.0 };
        let same = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 104), row(0.10, 188)]));
        assert!(same.contains("inside"), "{same}");
        let diff = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 150), row(0.10, 188)]));
        assert!(diff.contains("OUTSIDE") && diff.contains("0.05") && !diff.contains("0.10"), "{diff}");
    }

    // ---- the calibration by matching (plan, amendment 6) ----

    fn mean_stat_over(input: Input, spec: &SynthSpec, seeds: std::ops::RangeInclusive<u64>) -> f64 {
        let v: Vec<f64> = seeds.map(|k| {
            let (pts, cuts) = synth_panel(spec, k);
            stat_of(input, &pts, &cuts).value
        }).collect();
        v.iter().sum::<f64>() / v.len() as f64
    }

    #[test]
    fn t10_each_statistic_moves_in_the_right_direction_with_its_input() {
        let base = SynthSpec { with_3y: 5, ..SynthSpec::test_default(200, 6) };
        let at = |f: &dyn Fn(&mut SynthSpec), i: Input| {
            let mut s = base.clone();
            f(&mut s);
            mean_stat_over(i, &s, 1..=4)
        };
        let (lo, hi) = (at(&|s| s.presence = 0.6, Input::Presence), at(&|s| s.presence = 0.95, Input::Presence));
        assert!((lo - 0.6).abs() < 0.03 && (hi - 0.95).abs() < 0.03 && hi > lo + 0.25, "presence {lo} {hi}");
        let (lo, hi) = (at(&|s| s.rank_persist = 0.1, Input::RankPersist), at(&|s| s.rank_persist = 0.7, Input::RankPersist));
        assert!(hi > lo + 0.2, "rank {lo} {hi}");
        let (lo, hi) = (at(&|s| s.factor_share = 0.0, Input::FactorShare), at(&|s| s.factor_share = 0.8, Input::FactorShare));
        assert!(hi > lo + 0.02, "factor {lo} {hi}");
        for k in 0..3 {
            let (lo, hi) = (at(&|s| s.rival_rho[k] = 0.0, Input::Rival(k)), at(&|s| s.rival_rho[k] = 0.1, Input::Rival(k)));
            assert!(lo.abs() < 0.02 && (hi - 0.1).abs() < 0.02, "rival {k}: {lo} {hi}");
        }
        // the other rivals do not move with this rival
        let mut s = base.clone();
        s.rival_rho[1] = 0.15;
        assert!(mean_stat_over(Input::Rival(0), &s, 1..=4).abs() < 0.04);
    }

    #[test]
    fn the_four_statistics_have_fixed_answers_on_a_small_table() {
        // 2 cuts; companies 0..8 in cut 0 and 0..5 in cut 1 (5 of 8 stay); the day of each point is in 2020-01 or 2020-02
        let d1 = mapcheck::dates::parse("2020-01-15").unwrap();
        let d2 = mapcheck::dates::parse("2020-02-15").unwrap();
        let mk = |cut: i32, company: usize, day: i64, r3: f64| Pt { cut, company, day, ratio: 1.0, fcf_yield: Some(company as f64), earnings_yield: Some(-(company as f64)), book_to_price: Some(1.0), r1: None, r3: Some(r3) };
        let mut pts = Vec::new();
        for c in 0..8 {
            pts.push(mk(2017, c, if c < 4 { d1 } else { d2 }, c as f64));
        }
        for c in 0..5 {
            pts.push(mk(2018, c, d1, c as f64 * 2.0));
        }
        let cuts = [2017, 2018];
        assert!((stat_presence(&pts, &cuts).value - 5.0 / 8.0).abs() < 1e-12);
        assert!((stat_rank(&pts, &cuts).value - 1.0).abs() < 1e-12);
        // cut 2017: values 0..7, groups {0,1,2,3} mean 1.5 and {4..7} mean 5.5, overall 3.5: between = 4*4+4*4 = 32, total = 42
        // cut 2018 has one group: share 0 (5 points: fewer than 10: left out)
        assert!(stat_factor(&pts[..8], &[2017]).n == 0, "fewer than 10 points are left out");
        let big: Vec<Pt> = (0..20).map(|i| mk(2017, i, if i < 10 { d1 } else { d2 }, if i < 10 { 0.0 } else { 1.0 })).collect();
        assert!((stat_factor(&big, &[2017]).value - 1.0).abs() < 1e-12);
        let mixed: Vec<Pt> = (0..20).map(|i| mk(2017, i, if i < 10 { d1 } else { d2 }, (i % 10) as f64)).collect();
        assert!(stat_factor(&mixed, &[2017]).value.abs() < 1e-12);
        // rivals (20 points are the least that `cut_vecs` takes): fcf_yield = company number: rho 1 with r3; earnings yield: -1; book to price is constant: none
        let rv: Vec<Pt> = (0..20).map(|c| mk(2017, c, d1, c as f64)).collect();
        assert!((stat_rival(&rv, &[2017], 0).value - 1.0).abs() < 1e-12);
        assert!((stat_rival(&rv, &[2017], 1).value + 1.0).abs() < 1e-12);
        assert!(stat_rival(&rv, &[2017], 2).value.is_nan() && stat_rival(&rv, &[2017], 2).n == 0);
    }

    #[test]
    fn the_filing_month_function_works_for_real_and_synthetic_points() {
        assert_eq!(month_key(mapcheck::dates::parse("2021-03-31").unwrap()), "2021-03");
        let (pts, _) = synth_core(&SynthSpec::test_default(60, 3), 1);
        let months: std::collections::BTreeSet<String> = pts.iter().filter(|p| p.cut == 2018).map(|p| month_key(p.day)).collect();
        assert_eq!(months.len(), 12);
        assert!(months.iter().all(|m| m.starts_with("2018-")));
    }

    #[test]
    fn bisect_finds_a_root_and_stops_at_the_closest_end_without_a_bracket() {
        let f = |x: f64| 2.0 * x;
        assert!((bisect(&f, 0.0, 1.0, 0.7, 0.005) - 0.35).abs() < 0.0005);
        let g = |x: f64| -x; // decreasing
        assert!((bisect(&g, 0.0, 1.0, -0.3, 0.005) - 0.3).abs() < 0.0005);
        assert_eq!(bisect(&f, 0.5, 1.0, 5.0, 0.005), 1.0);
        assert_eq!(bisect(&f, 0.5, 1.0, -5.0, 0.005), 0.5);
    }

    fn truth() -> SynthSpec {
        SynthSpec { factor_share: 0.3, rank_persist: 0.4, presence: 0.9, rival_rho: [0.02, 0.04, 0.06], rho_p: 0.7, with_3y: 5, ..SynthSpec::test_default(600, 6) }
    }

    fn small_match() -> MatchCfg {
        MatchCfg { names: 600, cuts: 6, with_3y: 5, panels: 5 }
    }

    /// The matching of a synthetic "real" panel with known inputs (the same size as the search panels, seed 500, not among the seeds 1 to 5 of the search; one panel, so its statistics carry the sampling noise of one panel).
    fn recovered() -> (Calibration, RealStats) {
        let (pts, cuts) = synth_panel(&truth(), 500);
        let real = real_stats(&pts, &cuts);
        let base = SynthSpec { rho_p: 0.7, ..SynthSpec::test_default(0, 0) };
        (match_inputs(&real, &base, &small_match()), real)
    }

    #[test]
    fn t11_the_matching_recovers_the_known_inputs_and_searches_in_the_fixed_order_with_one_second_pass() {
        let (c, _) = recovered();
        let t = truth();
        let get = |i: Input| c.items.iter().find(|m| m.input == i).unwrap().clone();
        eprintln!("recovered: presence {:.3} rank {:.3} factor {:.3} rivals {:?}", c.spec.presence, c.spec.rank_persist, c.spec.factor_share, c.spec.rival_rho);
        for m in &c.items {
            eprintln!("{}: real {:.4} synth {:.4} input {:.4} residual {:+.4} matched {}", m.input.name(), m.real.value, m.synth, m.value, m.residual, m.matched);
        }
        // the tolerances (see docs/models/walkforward-power.md): presence and rivals are tight, rank persistence within 0.10, the date factor within 0.15, rivals within 0.08 (sampling noise of one panel)
        assert!((c.spec.presence - t.presence).abs() <= 0.03, "presence {}", c.spec.presence);
        assert!((c.spec.rank_persist - t.rank_persist).abs() <= TOL_RANK, "rank {}", c.spec.rank_persist);
        assert!((c.spec.factor_share - t.factor_share).abs() <= TOL_FACTOR, "factor {}", c.spec.factor_share);
        for k in 0..3 {
            assert!((c.spec.rival_rho[k] - t.rival_rho[k]).abs() <= TOL_RIVAL, "rival {k}: {}", c.spec.rival_rho[k]);
        }
        // matched ones have a residual within MATCH_TOL; the residual is at the final inputs
        for m in &c.items {
            assert_eq!(m.matched, m.residual.abs() <= MATCH_TOL);
        }
        assert!(get(Input::Presence).matched);
        // the order: presence, factor, rank, rivals 0..2, then the same again
        let one = SEARCH_ORDER.to_vec();
        assert_eq!(c.order, [one.clone(), one].concat());
        assert_eq!(c.order.len(), 12);
        // the defaults that the inputs replace
        assert_eq!(get(Input::Presence).default, 0.85);
        assert_eq!(get(Input::FactorShare).default, 0.2);
    }

    const TOL_RIVAL: f64 = 0.08;
    const TOL_RANK: f64 = 0.10;
    const TOL_FACTOR: f64 = 0.15;

    #[test]
    fn a_statistic_outside_what_the_range_can_produce_reads_not_matched_with_the_closest_value_inside_the_range() {
        let base = SynthSpec { with_3y: 5, ..SynthSpec::test_default(0, 0) };
        let nan = Stat { value: f64::NAN, n: 0 };
        // presence 0.3 is below the range 0.5 to 1; the date factor 0.95 is above what share 0.9 can give; the rest cannot be computed
        let real = RealStats { stats: [Stat { value: 0.3, n: 5 }, Stat { value: 0.95, n: 5 }, nan, nan, nan, nan], cuts: vec![2017, 2018] };
        let c = match_inputs(&real, &base, &small_match());
        let (p, f) = (&c.items[0], &c.items[1]);
        assert!(!p.matched && !f.matched);
        assert_eq!(p.value, 0.5, "the input stays at the closest end of its range");
        assert!(p.synth > 0.45 && p.synth < 0.55, "closest synthetic value {}", p.synth);
        assert!(f.value >= 0.0 && f.value <= 0.9 && f.synth < 0.95);
        // a statistic that cannot be computed leaves the default
        assert_eq!(c.items[3].value, 0.02);
        assert!(!c.items[3].matched);
        let page = render_calibration(&c, &[2017, 2018]);
        assert!(page.contains("not matched: closest synthetic value"), "{page}");
        assert!(page.contains("the real statistic cannot be computed"));
    }

    #[test]
    fn the_page_prints_for_each_input_the_definition_the_values_the_final_residual_the_source_and_the_default() {
        let (c, _) = recovered();
        let page = render_calibration(&c, &[2017, 2022]);
        for m in &c.items {
            assert!(page.contains(&m.input.name()) && page.contains(m.input.definition()));
            assert!(page.contains(&format!("{:+.4}", m.residual)), "residual of {} not printed", m.input.name());
            assert!(page.contains(&format!("{:.4}", m.real.value)) && page.contains(&format!("{:.4}", m.synth)) && page.contains(&format!("{:.4}", m.value)));
            assert!(page.contains(&format!("{:.3}", m.default)));
        }
        assert!(page.contains("cuts 2017 to 2022") && page.contains("Default replaced") && page.contains("Source cuts"));
        // the weakness of the date factor is printed beside the calibration (short check of Quality and Risk, 2026-12-02)
        assert!(page.contains("so this statistic is small even for a large factor; t11 recovers 0.232 for a true 0.3"));
        let factor_matched = c.items.iter().find(|m| matches!(m.input, Input::FactorShare)).is_some_and(|m| m.matched);
        assert_eq!(page.contains("The date factor is NOT identified"), !factor_matched);
        assert!(page.contains("seeds 1 to 5") && page.contains("at most 0.005"));
        // and the page of a run carries it
        let inp = Inputs { args: "x".into(), spec: c.spec.clone(), rho_p_source: "t".into(), source_note: None, sims: 1, runs: 1, real: None, real_note: None, calibration: Some((c, vec![2017, 2022])), seconds: 0.0, strengths: STRENGTHS.to_vec() };
        assert!(render(&inp, None, &[]).contains("Calibration of the synthetic panel by matching"));
    }

    #[test]
    fn t12_the_four_real_statistics_and_the_matched_inputs_do_not_read_the_real_ratio() {
        let (pts, cuts) = synth_panel(&truth(), 500);
        let with_ratio: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (i as f64 * 0.31).sin() * 5.0 + p.cut as f64, ..p.clone() }).collect();
        let with_nan: Vec<Pt> = pts.iter().map(|p| Pt { ratio: f64::NAN, ..p.clone() }).collect();
        let (a, b) = (real_stats(&with_ratio, &cuts), real_stats(&with_nan, &cuts));
        for (x, y) in a.stats.iter().zip(&b.stats) {
            assert_eq!(x.value.to_bits(), y.value.to_bits());
            assert_eq!(x.n, y.n);
        }
        assert!(a.stats.iter().all(|s| s.value.is_finite()));
        let base = SynthSpec::test_default(0, 0);
        let mc = MatchCfg { names: 100, cuts: 6, with_3y: 5, panels: 2 };
        let (ca, cb) = (match_inputs(&a, &base, &mc), match_inputs(&b, &base, &mc));
        assert_eq!(format!("{:?}", ca), format!("{:?}", cb));
        // the persistence statistic does read the ratio (the only place)
        assert_ne!(format!("{:?}", measure_rho_p(&with_ratio, &cuts)), format!("{:?}", measure_rho_p(&with_nan, &cuts)));
    }

    #[test]
    fn t13_an_explicit_input_option_together_with_real_cuts_is_refused() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        for o in MATCHED_OPTIONS {
            let args = s(&["--real-cuts", "2017..2023", o, "0.1", "--cache", "/nonexistent"]);
            let e = command_inner(Path::new("/nonexistent"), &args).unwrap_err().to_string();
            assert!(e.contains(o) && e.contains("refused"), "{o}: {e}");
        }
        // without --real-cuts the options are accepted
        assert!(refuse_explicit_inputs(&s(&["--panel-synth", "--presence", "0.9", "--factor-share", "0.1"])).is_ok());
        // an option that is not matched is not refused (the refusal comes before the store is read, so a missing store is another error)
        let e = command_inner(Path::new("/nonexistent"), &s(&["--real-cuts", "2017..2023", "--sims", "5", "--cache", "/nonexistent"])).unwrap_err().to_string();
        assert!(!e.contains("refused"), "{e}");
    }

    /// t14: the standard deviation table, with fixed answers. Cut 2017: 1-year [0.1, 0.2, 0.3] gives 0.1; 3-year [0, 0.4] gives
    /// 0.2828. Cut 2018: one 1-year value (no SD) and no 3-year value. The mean uses the cuts with a value only.
    #[test]
    fn t14_return_sd_table_fixed_answers() {
        let p = |cut: i32, company: usize, r1: Option<f64>, r3: Option<f64>| Pt { cut, company, day: 0, ratio: f64::NAN, fcf_yield: None, earnings_yield: None, book_to_price: None, r1, r3 };
        let pts = vec![p(2017, 0, Some(0.1), Some(0.0)), p(2017, 1, Some(0.2), Some(0.4)), p(2017, 2, Some(0.3), None), p(2018, 0, Some(0.5), None)];
        let t = return_sd_table(&pts, &[2017, 2018]);
        assert!(t.contains("| 2017 | 3 | 0.1000 | 0.3000 | 2 | 0.2828 | 0.4000 |"), "{t}");
        assert!(t.contains("| 2018 | 1 | - | 0.5000 | 0 | - | - |"), "{t}");
        assert!(t.contains("| mean over the cuts with a value | | 0.1000 (1 cuts) | | | 0.2828 (1 cuts) | |"), "{t}");
    }

    /// The guard of the blind table: a blind real cut is refused before any store read.
    #[test]
    fn t15_blind_real_cuts_are_refused() {
        let e = command_inner(Path::new("/nonexistent"), &["--real-cuts", "2012..2018", "--cache", "/nonexistent", "--return-sd"].iter().map(|x| x.to_string()).collect::<Vec<_>>()).unwrap_err().to_string();
        assert!(e.contains("blind table") && e.contains("2012") && e.contains("2013") && e.contains("2014") && !e.contains("2015"), "{e}");
    }

    /// --strengths: refused with --real-cuts (before any store read); a bad value is refused.
    #[test]
    fn t16_strengths_option() {
        let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let e = command_inner(Path::new("/nonexistent"), &a(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--strengths", "0.05,0.06"])).unwrap_err().to_string();
        assert!(e.contains("--strengths is refused with --real-cuts"), "{e}");
        let e = command_inner(Path::new("/nonexistent"), &a(&["--panel-synth", "--strengths", "0.05,x"])).unwrap_err().to_string();
        assert!(e.contains("bad --strengths"), "{e}");
        let e = command_inner(Path::new("/nonexistent"), &a(&["--panel-synth", "--strengths", "1.5"])).unwrap_err().to_string();
        assert!(e.contains("must be in [0, 1)"), "{e}");
    }

    /// The 90% line: interpolation at 0.9 on the same rows as the 80% line.
    #[test]
    fn t17_ninety_percent_strength() {
        let rows = [(0.0, 0.05), (0.05, 0.6), (0.075, 0.85), (0.09, 0.95)];
        assert!((strength_at(&rows, 0.9).unwrap() - 0.0825).abs() < 1e-12);
        assert!((strength_at(&rows, 0.8).unwrap() - 0.07).abs() < 1e-12);
    }

    /// The grouped statistic removes a common month mean, and the match finds an input whose synthetic value is within the tolerance.
    #[test]
    fn t18_rank_persist_grouped_and_matched() {
        // two cuts, 40 companies in one month: returns of cut 2 = returns of cut 1 + a constant: Spearman 1 after the group mean
        let mut pts = Vec::new();
        for c in 0..40usize {
            pts.push(Pt { cut: 2017, company: c, day: 17_350, ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: None, r3: Some(c as f64) });
            pts.push(Pt { cut: 2018, company: c, day: 17_715, ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: None, r3: Some(c as f64 + 100.0) });
        }
        assert!((stat_rank_grouped(&pts, &[2017, 2018]).value - 1.0).abs() < 1e-12);
        // the match on a small synthetic cell lands within the tolerance of a reachable target
        let spec = SynthSpec { window_years: 1.0, gap_years: 1.0, ..SynthSpec::test_default(0, 0) };
        let mc = MatchCfg { names: 300, cuts: 4, with_3y: 4, panels: 4 };
        let (input, synth) = match_rank_persist(0.15, &spec, &mc);
        assert!((0.0..=0.95).contains(&input));
        assert!((synth - 0.15).abs() <= MATCH_TOL, "{input} {synth}");
    }

    // ----- K panels and the search of N (amendment 2) -----

    fn sargs(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn tiny_cfg(strengths: Vec<f64>, sims: usize, runs: usize) -> Cfg {
        Cfg { strengths, sims, runs, cal_sims: 20, rho_p: 0.7, seed: 0 }
    }

    /// The new options absent: the page of the command is byte-identical to the page of the code before `--panel-seeds` (a recorded output, 40 x 4
    /// fixture, 20 simulations, 50 placebo runs; the run time of the page is normalised, the output path is replaced by OUT).
    #[test]
    fn panel_options_absent_the_page_is_byte_identical_to_the_recorded_output() {
        let out = std::env::temp_dir().join(format!("wf_power_golden_{}.txt", std::process::id()));
        let o = out.to_string_lossy().to_string();
        let a = sargs(&["--panel-synth", "--names", "40", "--cuts", "4", "--sims", "20", "--placebo-runs", "50", "--cal-sims", "20", "--strengths", "0.05,0.10", "--out", &o]);
        command_inner(Path::new("/nonexistent"), &a).unwrap();
        let page = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        let norm = |s: &str| {
            let s = s.replace(&o, "OUT");
            let mut r = String::new();
            for line in s.lines() {
                let mut l = line.to_string();
                for pat in ["run time ", "run time: "] {
                    if let Some(i) = l.find(pat) {
                        let rest = &l[i + pat.len()..];
                        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
                        if digits > 0 {
                            l = format!("{}{pat}N{}", &l[..i], &rest[digits..]);
                        }
                    }
                }
                r.push_str(&l);
                r.push('\n');
            }
            r
        };
        let golden = include_str!("../../tests/fixtures/wf_power/tiny_single_panel_before_panel_seeds.txt");
        assert_eq!(norm(&page), golden);
    }

    #[test]
    fn spread_of_a_fixed_three_panel_vector_has_fixed_answers() {
        let s = spread(&[0.80, 0.90, 1.00]).unwrap();
        assert_eq!(s.k, 3);
        assert!((s.mean - 0.9).abs() < 1e-12);
        assert!((s.min - 0.8).abs() < 1e-12 && (s.max - 1.0).abs() < 1e-12);
        // sd (n - 1) = sqrt((0.01 + 0 + 0.01) / 2) = 0.1; se = 0.1 / sqrt 3
        assert!((s.sd - 0.1).abs() < 1e-12, "{}", s.sd);
        assert!((s.se - 0.1 / 3f64.sqrt()).abs() < 1e-12 && (s.se - 0.057735027).abs() < 1e-8);
        assert!(spread(&[]).is_none());
        assert!(spread(&[0.5]).unwrap().sd.is_nan());
        assert!(spread_all(&[Some(0.5), None]).is_none());
    }

    #[test]
    fn s90_of_the_mean_curve_has_a_fixed_answer() {
        let strengths = [0.05, 0.075, 0.10];
        let panels = [[0.60, 0.80, 0.95], [0.70, 0.90, 1.00], [0.50, 0.70, 0.90]];
        let curve: Vec<(f64, f64)> = strengths.iter().enumerate().map(|(i, s)| (*s, spread(&panels.iter().map(|p| p[i]).collect::<Vec<_>>()).unwrap().mean)).collect();
        // the mean curve is 0.60, 0.80, 0.95; the 90% crossing is 0.075 + (0.9 - 0.8) / (0.95 - 0.8) x 0.025
        let s = strength_at(&curve, 0.9).unwrap();
        assert!((s - (0.075 + 0.1 / 0.15 * 0.025)).abs() < 1e-9 && (s - 0.0916667).abs() < 1e-6, "{s}");
    }

    #[test]
    fn panel_seed_parsing_and_the_seed_derivation() {
        assert_eq!(parse_panel_seeds("1..10").unwrap(), (1..=10).collect::<Vec<u64>>());
        assert_eq!(parse_panel_seeds("3..3").unwrap(), vec![3]);
        for bad in ["0..3", "5..2", "1..21", "a..b", "7"] {
            assert!(parse_panel_seeds(bad).is_err(), "{bad}");
        }
        assert_eq!(panel_cfg_seed(0, 1), 0);
        assert_eq!(panel_cfg_seed(5, 3), 5 + 2 * PANEL_SEED_STRIDE);
    }

    #[test]
    fn two_panel_seeds_give_different_critical_values_and_the_same_seed_twice_is_identical() {
        let sp = SynthSpec::test_default(40, 4);
        let cfg = tiny_cfg(vec![0.0, 0.10], 10, 50);
        let p = run_panels(&sp, &cfg, &[1, 2]);
        let crit = |c: &CellResult| c.variants[1].rows[0].crit_q.clone();
        assert_ne!(format!("{:?}", crit(&p[0].1)), format!("{:?}", crit(&p[1].1)));
        // each of the three V1 forms has its own value in the two panels
        for i in 0..3 {
            assert!((crit(&p[0].1)[i].2 - crit(&p[1].1)[i].2).abs() > 0.0, "form {i}");
        }
        let again = run_panels(&sp, &cfg, &[1, 2]);
        for (x, y) in p.iter().zip(&again) {
            assert_eq!(x.0, y.0);
            for (vx, vy) in x.1.variants.iter().zip(&y.1.variants) {
                assert_eq!(format!("{:?}", vx.rows), format!("{:?}", vy.rows));
            }
        }
        // panel 1 with --seed 0 is the single-panel run of before
        let (pts, cuts) = synth_panel(&sp, 1);
        let single = run_cell("x", &pts, &cuts, &cfg, false);
        assert_eq!(format!("{:?}", single.variants[1].rows), format!("{:?}", p[0].1.variants[1].rows));
    }

    #[test]
    fn the_mean_page_has_the_labels_the_stated_inputs_and_the_critical_values() {
        let sp = SynthSpec::test_default(40, 4);
        let strengths = vec![0.0, 0.072, 0.075, 0.15];
        let cfg = tiny_cfg(strengths.clone(), 10, 50);
        let panels = run_panels(&sp, &cfg, &[1, 2]);
        let inp = PanelInputs { args: "fa dcf walkforward-power test".into(), spec: sp, seeds: vec![1, 2], sims: 10, runs: 50, base_seed: 0, strengths, seconds: 0.0 };
        let page = render_panels(&inp, &panels);
        assert!(page.contains("## Variant b: the noise of a company persists"), "{page}");
        assert!(page.contains("### V1 power of each panel and the mean (the read (amendment 2))"));
        assert!(page.contains("### V1+V2+V3 power of each panel and the mean (printed, not read)"));
        assert!(page.contains("### V1 power of each panel and the mean (a bound, not read)"));
        assert!(page.contains("### V1+V2+V3 power of each panel and the mean (a bound, not read)"));
        assert!(page.contains("s90 of the MEAN curve, V1+V2+V3 (printed, not read)"));
        assert!(!page.contains("V1+V2+V3 power of each panel and the mean (the read (amendment 2))"));
        assert!(!page.contains("s90 of the MEAN curve, V1+V2+V3 (the read (amendment 2))"));
        assert!(!page.contains("V1+V2+V3 at 0.072"));
        assert!(page.contains("V1 at 0.072 (the floor; the read (amendment 2))"));
        assert!(page.contains("V1 at 0.075 (the decision; the read (amendment 2))"));
        assert!(page.contains("s90 of the MEAN curve, V1 (the read (amendment 2))"));
        assert!(page.contains("s90 of the MEAN curve, V1 (a bound, not read)"));
        // the floor and decision lines exist for variant b only
        assert!(!page.contains("(the floor; a bound, not read)"));
        assert!(page.contains("Panel seeds: [1, 2]"));
        assert!(page.contains("50 in-cut and 50 persistent"));
        assert!(page.contains("Simulations for each strength and panel: 10."));
        assert!(page.contains("| 1 | ") && page.contains("| 2 | "));
        assert!(page.contains("V1 Newey-West t | V1 cluster t"));
    }

    #[test]
    fn placebo_runs_n_sets_both_the_in_cut_and_the_persistent_count() {
        let (pts, cuts) = panel(40, 4);
        let prep = Prep::new(&pts, &cuts);
        assert_eq!(incut_rows(&prep, 0.0, 50, 0).len(), 50);
        assert_eq!(pooled_persistent(&prep, 0.0, 0.0, 50, 0).len(), 50);
        assert_eq!(pooled_incut(&prep, 0.0, 0.0, 50, 0).len(), 50);
    }

    #[test]
    fn bootstrap_se_has_fixed_answers_with_seed_7() {
        // a constant sample has no spread
        assert_eq!(bootstrap_se(&[2.0; 30], 95.0, 100, BOOT_SEED), 0.0);
        assert!(bootstrap_se(&[1.0], 95.0, 100, BOOT_SEED).is_nan());
        // 1, 2, ..., 40: the recorded output of this code with seed 7 and 1,000 resamples (the same value on every run and thread count)
        let x: Vec<f64> = (1..=40).map(f64::from).collect();
        let se = bootstrap_se(&x, 95.0, BOOT_RESAMPLES, BOOT_SEED);
        assert!((se - SE_FIXED_ANSWER).abs() < 1e-9, "{se:.12}");
        // a loose range that does not depend on the pin: the 95th percentile of 1..40 (38.05) has a spread of the order of the gap of the
        // top order statistics (a few units), so its bootstrap standard error is between 1.0 and 2.5
        assert!((1.0..=2.5).contains(&se), "{se}");
        assert_eq!(se, bootstrap_se(&x, 95.0, BOOT_RESAMPLES, BOOT_SEED));
        assert_ne!(se, bootstrap_se(&x, 95.0, BOOT_RESAMPLES, 8));
    }
    const SE_FIXED_ANSWER: f64 = 1.698078286584;

    fn prow(seed: u64, mean: f64) -> PlaceboRow {
        PlaceboRow { seed, mean, nw3: Some(mean), nw0: None, plain: None, cluster: Some(mean), v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(f64::NAN, None); 3] }
    }

    #[test]
    fn the_prefix_rule_takes_the_first_n_runs() {
        let rows: Vec<PlaceboRow> = (1..=10u64).map(|s| prow(s, s as f64)).collect();
        assert_eq!(prefix_column(&rows, 4, |r| Some(r.mean)), vec![1.0, 2.0, 3.0, 4.0]);
        // the first N runs, then the finite values: a NaN in the prefix is dropped, a later value does not enter
        let mut with_nan = rows.clone();
        with_nan[1].mean = f64::NAN;
        assert_eq!(prefix_column(&with_nan, 3, |r| Some(r.mean)), vec![1.0, 3.0]);
        // the percentile of the table is that of the first N runs (linear interpolation: 1 + 0.95 x 3 = 3.85)
        let r = n_row(4, &rows, &rows, 50);
        assert_eq!(r.cells.len(), 6);
        assert!((r.cells[0].q - 3.85).abs() < 1e-12 && (r.cells[1].q - 3.85).abs() < 1e-12, "{:?}", r.cells[0]);
        let r10 = n_row(10, &rows, &rows, 50);
        assert!((r10.cells[0].q - 9.55).abs() < 1e-12);
    }

    /// The fixed values of the amendment 2 rule (item J2): the grid of N and the limit of the standard error.
    #[test]
    fn the_grid_and_the_se_limit_are_the_fixed_values_of_amendment_2() {
        assert_eq!(N_GRID, [500, 1_000, 2_000, 3_000, 5_000]);
        assert_eq!(SE_LIMIT, 0.02);
    }

    /// The N of the run does not depend on the order of the panels (item J3).
    #[test]
    fn the_n_search_gives_the_same_n_for_the_panels_in_either_order() {
        let ok = [0.01; 6];
        let one_over = |v: f64| [0.01, 0.01, v, 0.01, 0.01, 0.01];
        let t1: Vec<NRow> = N_GRID.iter().map(|n| fixture_row(*n, ok)).collect();
        // panel 2 needs 2,000
        let t2: Vec<NRow> = N_GRID.iter().map(|n| fixture_row(*n, if *n < 2_000 { one_over(0.03) } else { ok })).collect();
        let sp = SynthSpec::test_default(40, 4);
        let a = render_n_search("cmd", &sp, &[1, 2], 0, &N_GRID, &[(1, t1.clone()), (2, t2.clone())], 0.0);
        let b = render_n_search("cmd", &sp, &[2, 1], 0, &N_GRID, &[(2, t2), (1, t1)], 0.0);
        for page in [&a, &b] {
            assert!(page.contains("N = 2,000 (the largest N over the 2 panels)."), "{page}");
        }
        assert_eq!(n_result(&[Some(500), Some(2_000)], 5_000), n_result(&[Some(2_000), Some(500)], 5_000));
    }

    /// The seed stride is 10,000: a count at the stride or above is refused with --panel-seeds (item I4), below it is not.
    #[test]
    fn panel_seeds_refuse_sims_cal_sims_and_placebo_runs_at_the_seed_stride() {
        for key in ["--sims", "--cal-sims", "--placebo-runs"] {
            let base = ["--panel-synth", "--panel-seeds", "1..2", "--names", "40", "--cuts", "4", key];
            let refused = command_inner(Path::new("/nonexistent"), &sargs(&[&base[..], &["10000"]].concat())).unwrap_err().to_string();
            assert!(refused.contains("refused with --panel-seeds") && refused.contains(key), "{key}: {refused}");
            let above = command_inner(Path::new("/nonexistent"), &sargs(&[&base[..], &["25000"]].concat())).unwrap_err().to_string();
            assert!(above.contains("refused with --panel-seeds"), "{above}");
            // 9,999 passes this check (it may fail later, or run: a tiny cell would take too long, so only the message is checked through a bad option)
            let mut v = sargs(&[&base[..], &["9999"]].concat());
            v.extend(sargs(&["--rho-p", "x"]));
            let e = command_inner(Path::new("/nonexistent"), &v).unwrap_err().to_string();
            assert!(!e.contains("refused with --panel-seeds"), "{key}: {e}");
        }
    }

    fn fixture_row(n: usize, rel: [f64; 6]) -> NRow {
        NRow { n, cells: rel.iter().map(|r| NCell { form: "f".into(), kind: "in-cut", q: 2.0, se: 2.0 * r }).collect() }
    }

    #[test]
    fn the_grid_choice_is_the_smallest_n_with_every_se_under_2_percent() {
        let ok = [0.01; 6];
        let one_over = |v: f64| [0.01, 0.01, v, 0.01, 0.01, 0.01];
        // the se crosses 2% between 1,000 and 2,000
        let rows = vec![fixture_row(500, one_over(0.03)), fixture_row(1_000, one_over(0.025)), fixture_row(2_000, one_over(0.019)), fixture_row(3_000, ok), fixture_row(5_000, ok)];
        assert_eq!(smallest_n(&rows, SE_LIMIT), Some(2_000));
        // one percentile still at 2.1% at 2,000: the next grid N is chosen
        let rows = vec![fixture_row(500, one_over(0.03)), fixture_row(1_000, one_over(0.025)), fixture_row(2_000, one_over(0.021)), fixture_row(3_000, ok), fixture_row(5_000, ok)];
        assert_eq!(smallest_n(&rows, SE_LIMIT), Some(3_000));
        // exactly 2% is not under 2%
        let rows = vec![fixture_row(500, one_over(0.02)), fixture_row(1_000, ok)];
        assert_eq!(smallest_n(&rows, SE_LIMIT), Some(1_000));
        // a percentile that is not finite never passes
        let mut nan = fixture_row(500, ok);
        nan.cells[0].q = f64::NAN;
        assert_eq!(smallest_n(&[nan], SE_LIMIT), None);
        // the largest N over the panels
        assert_eq!(n_result(&[Some(500), Some(2_000), Some(1_000)], 5_000), (2_000, false));
    }

    #[test]
    fn the_over_5000_case_uses_5000_and_says_so() {
        let ok = [0.01; 6];
        let bad = [0.01, 0.05, 0.01, 0.01, 0.01, 0.01];
        let rows = vec![fixture_row(500, bad), fixture_row(1_000, bad), fixture_row(2_000, bad), fixture_row(3_000, bad), fixture_row(5_000, bad)];
        assert_eq!(smallest_n(&rows, SE_LIMIT), None);
        assert_eq!(n_result(&[Some(1_000), None], 5_000), (5_000, true));
        let good: Vec<NRow> = [500, 1_000, 2_000, 3_000, 5_000].iter().map(|n| fixture_row(*n, ok)).collect();
        let sp = SynthSpec::test_default(40, 4);
        let page = render_n_search("cmd", &sp, &[1, 2], 0, &N_GRID, &[(1, good), (2, rows)], 0.0);
        assert!(page.contains("N of panel 1: 500."), "{page}");
        assert!(page.contains("N of panel 2: over 5,000."));
        assert!(page.contains("N = 5,000 (the largest N over the 2 panels); at least one panel needs over 5,000"));
    }

    #[test]
    fn the_first_n_persistent_rows_hold_n_over_draws_rows_of_each_draw() {
        let (pts, cuts) = panel(40, 4);
        let prep = Prep::new(&pts, &cuts);
        let runs = 100;
        let per = (runs / DRAWS) as u64;
        let rows = pooled_persistent_interleaved(&prep, ar_coef(0.7), 0.0, runs, 0);
        assert_eq!(rows.len(), runs);
        let draw_of = |r: &PlaceboRow| ((r.seed - 1) / per) as usize;
        for n in [10usize, 20, 50, 100] {
            let mut count = [0usize; DRAWS];
            for r in &rows[..n] {
                count[draw_of(r)] += 1;
            }
            assert_eq!(count, [n / DRAWS; DRAWS], "n {n}");
        }
        // run r is run r / DRAWS of draw r mod DRAWS, and the rows are those of `pooled` (same seeds, same values)
        let pooled_rows = pooled_persistent(&prep, ar_coef(0.7), 0.0, runs, 0);
        for (r, row) in rows.iter().enumerate() {
            assert_eq!(draw_of(row), r % DRAWS);
            let same = &pooled_rows[(r % DRAWS) * per as usize + r / DRAWS];
            assert_eq!(format!("{row:?}"), format!("{same:?}"));
        }
    }

    #[test]
    fn the_n_search_of_a_panel_is_deterministic_and_uses_prefixes_of_one_list() {
        let (pts, cuts) = panel(40, 4);
        let prep = Prep::new(&pts, &cuts);
        let a = n_search_panel(&prep, ar_coef(0.7), 0, &[10, 20], 30);
        let b = n_search_panel(&prep, ar_coef(0.7), 0, &[10, 20], 30);
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].cells.len(), 6);
        // the row of N = 10 reads the first 10 runs of the list of 20
        let full = incut_rows(&prep, ar_coef(0.7), 20, 0);
        let q10 = percentile_of(&prefix_column(&full, 10, |r| Some(r.mean)), 95.0);
        assert_eq!(a[0].cells[0].q, q10);
        assert_eq!(a[0].cells[0].kind, "in-cut");
        assert_eq!(a[0].cells[1].kind, "persistent");
    }

    #[test]
    fn the_new_options_are_refused_where_they_do_not_apply() {
        let e = |v: &[&str]| command_inner(Path::new("/nonexistent"), &sargs(v)).unwrap_err().to_string();
        assert!(e(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--panel-seeds", "1..2"]).contains("refused with --real-cuts"));
        assert!(e(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--placebo-n-search", "--panel-seeds", "1..2"]).contains("refused with --real-cuts"));
        assert!(e(&["--panel-synth", "--placebo-n-search"]).contains("needs --panel-seeds"));
        assert!(e(&["--panel-synth", "--placebo-n-search", "--panel-seeds", "1..2", "--strengths", "0.1"]).contains("strength 0 only"));
        assert!(e(&["--panel-synth", "--panel-seeds", "1..2", "--names", "40,50"]).contains("one cell"));
        assert!(e(&["--panel-synth", "--panel-seeds", "0..2"]).contains("bad --panel-seeds"));
    }
}
