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
use super::walkforward::{cut_vecs, evaluate, rho, rivals, v1, v2, v3, Evaluation, HResult, Pt, StatRow, V3};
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
/// The seeds (disjoint streams): the simulations, the calibration, the critical values, the reuse check, the rivals of a panel.
const SIM_SEED: u64 = 100_000;
const CAL_SEED: u64 = 900_000;
const CRIT_SEED: u64 = 300_000;
const CHECK_SEED: u64 = 500_000;
const RIVAL_SEED: u64 = 700_000;
/// The number of conditions that the passes read: V1 mean, V1 NW t, V1 cluster t, V2 NW t, V3 t for each rival.
const CONDITIONS: usize = 7;
const CONDITION_NAMES: [&str; CONDITIONS] = ["V1 mean", "V1 Newey-West t", "V1 cluster t", "V2 Newey-West t", "V3 t (free cash flow yield)", "V3 t (earnings yield)", "V3 t (book to price)"];

pub const USAGE: &str = "\
fa dcf walkforward-power [--points-csv FILE] [--panel-synth] [OPTIONS]
  The power of the walk-forward test: for a synthetic signal of a known Spearman strength with the 3-year excess return, the share of
  simulations that pass V1 and V1+V2+V3 under the frozen rules (design version 5). A description of the power, not a trial; no pass
  rule changes. Plan: analysis/priors/walk_forward_power_plan_2026-12-01.md.
  --points-csv F       the points of a run (columns: cut,company,day,ratio,fcf_yield,earnings_yield,book_to_price,r1,r3; an empty cell is
                       missing). The real P50 / price is read only for its persistence (the mean Spearman between adjacent cuts)
  --panel-synth        a synthetic panel for each cell of --names x --cuts (the cell 340 x 7 is read first)
  --names L            names with a model in each cut, a list (default 400; the plan: 340,1500,2500)
  --cuts L             number of cuts, a list (default 7; the plan: 3,7,11)
  --cuts-with-3y L     cuts that have 3-year returns, a list as long as --cuts (default: cuts - 1)
  --source-note TEXT   the source of the counts and of the calibration inputs, printed on the page
  --factor-share X     share of the return variance of a cut that a common factor of the date gives (default 0.2)
  --rank-persist X     persistence (Spearman) of the return ranks of a company between adjacent cuts (default 0.3)
  --rho-p X            persistence (Spearman) of the signal between adjacent cuts, variant b (default: measured on --points-csv, else 0.7)
  --window-years X     length of the return window in years (default 3); --cut-gap-years X the gap between cuts (default 1)
  --presence X         share of the companies of a cut that are in the next cut (default 0.85)
  --rival-rho X        the Spearman correlation of each rival with the 3-year excess return (default 0.02)
  --sims N             simulations for each strength and cell (default 200)
  --placebo-runs N     runs of each placebo (default 500, the number of the design)
  --cal-sims N         simulations for the calibration of the strength (default 200)
  --check-reuse K      simulations of the reuse check of the critical values (default 10; 0 = not run)
  --check-strength S   strength of the second reuse check (default: the 80% strength of V1)
  --seed N             a number added to the simulation seeds (default 0)
  --out FILE           write the page to this file";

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
    if target == 0.0 {
        return 0.0;
    }
    let es: Vec<Vec<f64>> = (1..=cal_sims as u64).map(|k| noise(prep, ar, CAL_SEED + k)).collect();
    let realised = |a: f64| -> f64 {
        let m: Vec<f64> = es.par_iter().map(|e| mean_rho_of(&signal_points(prep, e, a), &prep.cuts, &|p| Some(p.ratio), &|p| p.r3)).filter(|x| x.is_finite()).collect();
        m.iter().sum::<f64>() / m.len().max(1) as f64
    };
    let mut a = (2.0 * (std::f64::consts::PI * target / 6.0).sin()).clamp(0.0, 0.999);
    for _ in 0..12 {
        let m = realised(a);
        if m.is_nan() || m <= 0.0 || (m - target).abs() < 2e-4 {
            break;
        }
        a = (a * target / m).min(0.999);
    }
    a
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
    /// Conditions that cannot be computed (read on the first simulation).
    pub missing: [bool; CONDITIONS],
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
        missing: outs.first().map_or([true; CONDITIONS], |o| o.missing),
        real_v1: m,
        real_v1_sd: sd,
        real_v2: mean_of(&|o| o.rho_v2),
        rivals: rival_rhos(&first, &prep.cuts),
        persist: mean_of(&|o| o.persist.unwrap_or(f64::NAN)),
    }
}

// ---------------------------------------------------------------------------------------------
// The reuse check (item 3, plan section 2)
// ---------------------------------------------------------------------------------------------

/// One value that the reuse check reads.
#[derive(Debug, Clone, PartialEq)]
pub struct ReuseItem {
    pub name: String,
    pub reused: f64,
    pub min: f64,
    pub max: f64,
    pub max_abs_diff: f64,
    pub inside: bool,
    /// `false`: printed for information only (the in-cut values).
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReuseReport {
    pub strength: f64,
    pub k: usize,
    pub items: Vec<ReuseItem>,
    /// Pass shares over the K simulations: V1 and all three with the reused values and with the own values.
    pub v1_reused: usize,
    pub v1_own: usize,
    pub all_reused: usize,
    pub all_own: usize,
    /// All checked items inside the spread of the new values.
    pub ok: bool,
}

/// The check: for `k` simulations at strength `strength` (weight `a`), the own critical values (the frozen `evaluate` with `runs` + `runs`
/// placebo runs) against the reused `reused`. The checked values: the persistent 95th percentile of each V1 condition and of each V3
/// condition (the V3 swap), and the V3 critical value (the larger of the two). The in-cut values are printed for information.
/// The check passes only if each reused value is inside the spread (min to max) of the new values.
#[allow(clippy::too_many_arguments)]
pub fn reuse_check(prep: &Prep, ar: f64, strength: f64, a: f64, k: usize, runs: usize, reused: &[StatRow], seed: u64) -> ReuseReport {
    let mut own: Vec<Vec<StatRow>> = Vec::new();
    let (mut v1_reused, mut v1_own, mut all_reused, mut all_own) = (0, 0, 0, 0);
    for s in 1..=k as u64 {
        let pts = signal_points(prep, &noise(prep, ar, CHECK_SEED + seed + s), a);
        let mine = crit_for(&pts, &prep.cuts, runs);
        for (crit, v1c, allc) in [(reused, &mut v1_reused, &mut all_reused), (&mine[..], &mut v1_own, &mut all_own)] {
            let o = outcome(&pts, &prep.cuts, crit);
            *v1c += usize::from(o.v1);
            *allc += usize::from(o.v1 && o.v2 && o.v3.iter().all(|b| *b));
        }
        own.push(mine);
    }
    let mut items = Vec::new();
    let mut add = |name: String, reused: f64, f: &dyn Fn(&StatRow) -> f64, checked: bool| {
        let v: Vec<f64> = own.iter().map(|r| f(&r[items_index(&name)])).filter(|x| x.is_finite()).collect();
        let (min, max) = (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let diff = v.iter().map(|x| (x - reused).abs()).fold(0.0, f64::max);
        items.push(ReuseItem { name, reused, min, max, max_abs_diff: diff, inside: reused >= min && reused <= max, checked });
    };
    for i in [0usize, 1, 2] {
        add(format!("{} (persistent 95th percentile)", CONDITION_NAMES[i]), reused[i].pers_q[2], &|r: &StatRow| r.pers_q[2], true);
        add(format!("{} (in-cut 95th percentile; information)", CONDITION_NAMES[i]), reused[i].cut_q[2], &|r: &StatRow| r.cut_q[2], false);
    }
    for i in [4usize, 5, 6] {
        add(format!("{} (swap, persistent 95th percentile)", CONDITION_NAMES[i]), reused[i].pers_q[2], &|r: &StatRow| r.pers_q[2], true);
        add(format!("{} (critical value, the larger)", CONDITION_NAMES[i]), reused[i].crit, &|r: &StatRow| r.crit, true);
    }
    let ok = items.iter().filter(|x| x.checked).all(|x| x.inside);
    ReuseReport { strength, k, items, v1_reused, v1_own, all_reused, all_own, ok }
}

/// The index of the condition that a name of an item starts with.
fn items_index(name: &str) -> usize {
    CONDITION_NAMES.iter().position(|c| name.starts_with(c)).unwrap_or(0)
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
    pub check_k: usize,
    pub check_strength: Option<f64>,
    /// The persistence (Spearman) of the signal for variant b. An input: the real P50 / price is not read here.
    pub rho_p: f64,
    pub seed: u64,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { strengths: STRENGTHS.to_vec(), sims: 200, runs: 500, cal_sims: 200, check_k: 10, check_strength: None, rho_p: 0.7, seed: 0 }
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
    /// The size check failed: STOP, no curve.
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
    pub reuse: Vec<ReuseReport>,
    /// Each strength has its own critical values (the reuse check failed, or `--check-reuse 0` was not given and it failed).
    pub own_values: bool,
}

struct Ctx<'a> {
    prep: &'a Prep,
    ar: f64,
    cfg: &'a Cfg,
    a_cache: RefCell<HashMap<u64, f64>>,
}

impl Ctx<'_> {
    fn a(&self, s: f64) -> f64 {
        *self.a_cache.borrow_mut().entry(s.to_bits()).or_insert_with(|| calibrate_a(self.prep, self.ar, s, self.cfg.cal_sims))
    }
    /// The critical values of the representative set of a strength (seed apart from the simulations).
    fn crit(&self, s: f64) -> Vec<StatRow> {
        let pts = signal_points(self.prep, &noise(self.prep, self.ar, CRIT_SEED + self.cfg.seed), self.a(s));
        crit_for(&pts, &self.prep.cuts, self.cfg.runs)
    }
    fn row(&self, s: f64, crit: &[StatRow]) -> PowerRow {
        power_at(self.prep, self.ar, s, self.a(s), self.cfg, crit)
    }
}

fn curve(ctx: &Ctx, strengths: &[f64], reused: Option<&[StatRow]>) -> Vec<PowerRow> {
    strengths.iter().map(|s| match reused {
        Some(c) => ctx.row(*s, c),
        None => ctx.row(*s, &ctx.crit(*s)),
    }).collect()
}

fn thresholds(rows: &[PowerRow]) -> (Option<f64>, Option<f64>) {
    let c1: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_v1()?))).collect();
    let c2: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_all()?))).collect();
    (strength_at(&c1, LEVEL), strength_at(&c2, LEVEL))
}

/// One variant: the size check first (strength 0, the V1 pass share in 1% to 9%), then the curve, the 80% strengths, the fine grid
/// and the reuse check. `fine`: add the 4 strengths between the two grid strengths that bracket 80% power of V1 (the plan asks for it
/// in variant b of the cell 340 x 7 only). `rho_p` (Spearman): 0 for variant a.
pub fn run_variant(prep: &Prep, cfg: &Cfg, name: &str, rho_p: f64, fine: bool) -> VariantResult {
    let ar = ar_coef(rho_p);
    let ctx = Ctx { prep, ar, cfg, a_cache: RefCell::new(HashMap::new()) };
    let mut res = VariantResult { name: name.to_string(), rho_p, size_rate: None, size_ok: false, stop: false, not_computable: false, rows: vec![], fine: vec![], s80_v1: None, s80_all: None, fine80_v1: None, bracket: None, reuse: vec![], own_values: false };
    let crit0 = ctx.crit(0.0);
    let zero = ctx.row(0.0, &crit0);
    if !zero.v1_computable() {
        res.not_computable = true;
        res.rows = vec![zero];
        return res;
    }
    let rate = zero.v1 as f64 / zero.sims as f64;
    res.size_rate = Some(rate);
    res.size_ok = (SIZE_LOW..=SIZE_HIGH).contains(&rate);
    if !res.size_ok {
        res.stop = true;
        res.rows = vec![zero];
        return res;
    }
    let grid: Vec<f64> = cfg.strengths.clone();
    let mut rows: Vec<PowerRow> = grid.iter().map(|s| if *s == 0.0 { zero.clone() } else { ctx.row(*s, &crit0) }).collect();
    let (mut s1, mut s2) = thresholds(&rows);
    if cfg.check_k > 0 {
        let top = grid.iter().cloned().fold(0.0, f64::max);
        let s_check = cfg.check_strength.or(s1).unwrap_or(top);
        for s in [0.0, s_check] {
            res.reuse.push(reuse_check(prep, ar, s, ctx.a(s), cfg.check_k, cfg.runs, &crit0, cfg.seed));
        }
        if res.reuse.iter().any(|r| !r.ok) {
            res.own_values = true;
            rows = curve(&ctx, &grid, None);
            (s1, s2) = thresholds(&rows);
        }
    }
    let c1: Vec<(f64, f64)> = rows.iter().filter_map(|r| Some((r.strength, r.p_v1()?))).collect();
    res.bracket = bracket(&c1, LEVEL);
    if fine {
        if let Some((lo, hi)) = res.bracket {
            res.fine = curve(&ctx, &four_between(lo, hi), if res.own_values { None } else { Some(&crit0) });
            let mut pts: Vec<(f64, f64)> = c1.iter().filter(|x| x.0 == lo || x.0 == hi).cloned().collect();
            pts.extend(res.fine.iter().filter_map(|r| Some((r.strength, r.p_v1()?))));
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            res.fine80_v1 = strength_at(&pts, LEVEL);
        }
    }
    res.s80_v1 = s1;
    res.s80_all = s2;
    res.rows = rows;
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
}

/// Both variants on a set of points (`fine`: the 4 extra strengths, variant b only): (a) new noise in each cut, (b) the noise of a company keeps the persistence `cfg.rho_p`.
pub fn run_cell(label: &str, pts: &[Pt], cuts: &[i32], cfg: &Cfg, fine: bool) -> CellResult {
    let prep = Prep::new(pts, cuts);
    let with_3y = cuts.iter().filter(|c| pts.iter().any(|p| p.cut == **c && p.r3.is_some())).count();
    let variants = vec![run_variant(&prep, cfg, "a: new noise in each cut", 0.0, false), run_variant(&prep, cfg, "b: the noise of a company persists", cfg.rho_p, fine)];
    CellResult { label: label.to_string(), points: pts.len(), cuts: cuts.len(), with_3y, variants }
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
    pub rival_rho: f64,
    pub rho_p: f64,
}

impl SynthSpec {
    pub fn test_default(names: usize, cuts: usize) -> SynthSpec {
        SynthSpec { names, cuts, with_3y: cuts.saturating_sub(1), factor_share: 0.2, rank_persist: 0.3, window_years: 3.0, gap_years: 1.0, presence: 0.85, rival_rho: 0.02, rho_p: 0.7 }
    }
}

/// A synthetic panel: `names` slots in each of `cuts` cuts (years 2017 and after). The excess return of a point is `sqrt(s) F + sqrt(1 - s) e`:
/// `F` the sum of the monthly factor numbers over the window of the point (the windows of the cuts overlap by `1 - gap / window`; the
/// filing month in the cut is uniform), `e` the AR(1) chain of the company across cuts. A slot keeps its company to the next cut with the
/// probability `presence`, else it holds a new company. The first `with_3y` cuts have the 3-year return, all have the 1-year return (its
/// part of `e` has the correlation sqrt(1/3) with that of the 3-year return). The rivals are signals with `rival_rho` and the persistence
/// `rho_p`. `ratio` is 0: the power code replaces it.
pub fn synth_panel(s: &SynthSpec, seed: u64) -> (Vec<Pt>, Vec<i32>) {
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
            pts.push(Pt { cut: 2017 + t as i32, company: slot[j].0, day: (t * 365 + u * 30 + j % 30) as i64, ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: Some(r1), r3: (t < s.with_3y).then_some(r3) });
        }
    }
    let cuts: Vec<i32> = (0..s.cuts as i32).map(|t| 2017 + t).collect();
    // the rivals: signals of strength `rival_rho`, with the persistence `rho_p` (the same code as the signal of the test)
    let prep = Prep::new(&pts, &cuts);
    let ar = ar_coef(s.rho_p);
    let a = calibrate_a(&prep, ar, s.rival_rho, 50);
    for k in 0..3u64 {
        let sig = signal_points(&prep, &noise(&prep, ar, RIVAL_SEED + seed + k), a);
        for (p, q) in pts.iter_mut().zip(&sig) {
            match k {
                0 => p.fcf_yield = Some(q.ratio),
                1 => p.earnings_yield = Some(q.ratio),
                _ => p.book_to_price = Some(q.ratio),
            }
        }
    }
    (pts, cuts)
}

// ---------------------------------------------------------------------------------------------
// The points file (the real points are read from here; the real P50 / price enters only through its persistence)
// ---------------------------------------------------------------------------------------------

pub const POINTS_HEADER: &str = "cut,company,day,ratio,fcf_yield,earnings_yield,book_to_price,r1,r3";

pub fn points_csv(pts: &[Pt]) -> String {
    let o = |x: Option<f64>| x.map_or(String::new(), |v| format!("{v:?}"));
    let mut s = format!("{POINTS_HEADER}\n");
    for p in pts {
        let _ = writeln!(s, "{},{},{},{:?},{},{},{},{},{}", p.cut, p.company, p.day, p.ratio, o(p.fcf_yield), o(p.earnings_yield), o(p.book_to_price), o(p.r1), o(p.r3));
    }
    s
}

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
        let _ = writeln!(o, "Size check at strength 0: V1 pass share {} is outside 1% to 9%.\n\nSTOP: V1 pass share {:.1}% at strength 0. No power curve for this variant.", pw(v.rows[0].v1, n), 100.0 * rate);
        return;
    }
    let _ = writeln!(o, "Size check at strength 0: V1 pass share {}, inside 1% to 9%: ok.", pw(v.rows[0].v1, n));
    let _ = writeln!(o, "Critical values: {}.\n", if v.own_values { "the reuse check failed: each strength has its OWN critical values (500 + 500 placebo runs for each strength)" } else { "reused from the set at strength 0 of this variant (500 + 500 placebo runs, once)" });
    let _ = writeln!(o, "| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut all = v.rows.clone();
    all.extend(v.fine.iter().cloned());
    all.sort_by(|a, b| a.strength.total_cmp(&b.strength));
    for r in &all {
        let fine = if v.fine.iter().any(|f| f.strength == r.strength) { " (fine grid)" } else { "" };
        let _ = writeln!(
            o,
            "| {:.2}{fine} | {:.3} | {} | {} | {} | {} | {} | {} | {} | {:.4} | {:.4} | {:.3}, {:.3}, {:.3} | {:.3} |",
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
    if v.name.starts_with('b') && !v.fine.is_empty() {
        let (lo, hi) = v.bracket.unwrap_or((f64::NAN, f64::NAN));
        let _ = writeln!(o, "80% strength of V1 interpolated on the grid strengths {lo:.2} and {hi:.2} and the 4 strengths between them (200 simulations each; used only for this number): {}.", fmt_s(v.fine80_v1));
    } else if v.name.starts_with('b') && v.bracket.is_none() && v.s80_v1.is_none() {
        let _ = writeln!(o, "80% is not reached at {:.2}.", all.last().map_or(0.15, |r| r.strength));
    }
    for r in all.iter().filter(|r| !r.all_computable()) {
        let _ = writeln!(o, "Strength {:.2}: not computable for: {}.", r.strength, missing_names(r));
    }
    for rep in &v.reuse {
        render_reuse(o, rep);
    }
    if v.reuse.is_empty() {
        let _ = writeln!(o, "\nReuse check: not run (--check-reuse 0).");
    }
}

fn missing_names(r: &PowerRow) -> String {
    let v: Vec<&str> = CONDITION_NAMES.iter().zip(&r.missing).filter(|(_, m)| **m).map(|(n, _)| *n).collect();
    if v.is_empty() { "nothing".into() } else { v.join(", ") }
}

fn render_reuse(o: &mut String, r: &ReuseReport) {
    let _ = writeln!(o, "\nReuse check at strength {:.3}, {} simulations with their own 500 + 500 placebo runs: {}.", r.strength, r.k, if r.ok { "PASS (each checked reused value is inside the spread of the new values)" } else { "FAIL (a reused value is outside the spread: each strength gets its own critical values)" });
    let _ = writeln!(o, "V1 pass share with the reused values {} and with the own values {}; V1+V2+V3 {} and {}.", pw(r.v1_reused, r.k), pw(r.v1_own, r.k), pw(r.all_reused, r.k), pw(r.all_own, r.k));
    let _ = writeln!(o, "\n| Value | reused | min of new | max of new | largest difference | checked | inside |\n|---|---|---|---|---|---|---|");
    for i in &r.items {
        let _ = writeln!(o, "| {} | {:.4} | {:.4} | {:.4} | {:.4} | {} | {} |", i.name, i.reused, i.min, i.max, i.max_abs_diff, if i.checked { "yes" } else { "no" }, if i.inside { "yes" } else { "no" });
    }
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
    let _ = writeln!(o, "- Simulations for each strength and cell: {}; placebo runs for each critical value: {} in-cut + {} persistent.", inp.sims, inp.runs, inp.runs);
    let _ = writeln!(o, "- Strengths (Spearman with the 3-year excess return inside each cut): {:?}; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).", STRENGTHS);
    let _ = writeln!(o, "- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence {:.3} (Spearman between adjacent cuts; {}). Variant b decides.", inp.spec.rho_p, inp.rho_p_source);
    let _ = writeln!(o, "- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut {:.2} ({}); persistence of the return ranks of a company {:.2} ({}); window {:.1} years, cuts {:.1} years apart, so the windows overlap by {:.0}% ({}); share of companies present in adjacent cuts {:.0}% ({}); rival Spearman with the 3-year excess {:.3} ({}).", inp.spec.factor_share, src(&inp.source_note), inp.spec.rank_persist, src(&inp.source_note), inp.spec.window_years, inp.spec.gap_years, 100.0 * (1.0 - inp.spec.gap_years / inp.spec.window_years).max(0.0), src(&inp.source_note), 100.0 * inp.spec.presence, src(&inp.source_note), inp.spec.rival_rho, src(&inp.source_note));
    if let Some((n, c)) = inp.real {
        let _ = writeln!(o, "- Real points: {n} points in {c} cuts (a points file). The real P50 / price is read only for its persistence.");
    }
    let _ = writeln!(o, "- Counts of the cells: see each cell ({}).", src(&inp.source_note));
    let _ = writeln!(o, "- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here.");
    let _ = writeln!(o, "- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads \"not computable\"; no rule is changed to make it compute.");
    if let (Some(r), Some(c)) = (real, cells.first()) {
        let _ = writeln!(o, "\n## Calibration check (read first)\n\n{}", calibration_sentence(r, c));
    } else {
        let _ = writeln!(o, "\n## Calibration check (read first)\n\nNot run: no real points given. The cell 340 x 7 is printed first.");
    }
    if let Some(r) = real {
        let _ = writeln!(o, "\n## Real points ({} points, {} cuts, {} with 3-year returns)", r.points, r.cuts, r.with_3y);
        for v in &r.variants {
            render_variant(&mut o, v, inp.sims);
        }
    }
    for c in cells {
        let _ = writeln!(o, "\n## Cell {}: {} points, {} cuts{}, {} with 3-year returns", c.label, c.points, c.cuts, size_label(c.cuts), c.with_3y);
        for v in &c.variants {
            render_variant(&mut o, v, inp.sims);
        }
    }
    let _ = writeln!(o, "\n## Limits\n\nThe power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.");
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

fn command_inner(_repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let flags = ["--panel-synth"];
    let known = ["--points-csv", "--names", "--cuts", "--cuts-with-3y", "--source-note", "--factor-share", "--rank-persist", "--rho-p", "--window-years", "--cut-gap-years", "--presence", "--rival-rho", "--sims", "--placebo-runs", "--cal-sims", "--check-reuse", "--check-strength", "--seed", "--out"];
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
    let csv = opt(args, "--points-csv");
    if !panel && csv.is_none() {
        return Err(DcfError("give --points-csv FILE or --panel-synth".into()));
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
    let real_pts = match csv {
        Some(f) => Some(read_points_csv(&std::fs::read_to_string(f).map_err(|e| DcfError(format!("{f}: {e}")))?)?),
        None => None,
    };
    let real_cuts: Vec<i32> = real_pts.as_ref().map_or(vec![], |p| p.iter().map(|x| x.cut).collect::<std::collections::BTreeSet<_>>().into_iter().collect());
    let measured = real_pts.as_ref().and_then(|p| measure_rho_p(p, &real_cuts));
    let (rho_p, rho_src) = match (opt(args, "--rho-p"), measured) {
        (Some(v), _) => (v.parse().map_err(|_| DcfError(format!("bad --rho-p '{v}'")))?, "given as an option".to_string()),
        (None, Some(m)) => (m, "measured on the real points: the mean Spearman of P50 / price for the same companies between adjacent cuts".to_string()),
        (None, None) => (0.7, "default for a test, not measured".to_string()),
    };
    if let Some(m) = measured {
        println!("Measured persistence of the real P50 / price between adjacent cuts: {m:.4}");
    }
    let cfg = Cfg {
        strengths: STRENGTHS.to_vec(),
        sims: num(args, "--sims", 200)?,
        runs: num(args, "--placebo-runs", 500)?,
        cal_sims: num(args, "--cal-sims", 200)?,
        check_k: num(args, "--check-reuse", 10)?,
        check_strength: opt(args, "--check-strength").map(|v| v.parse().map_err(|_| DcfError(format!("bad --check-strength '{v}'")))).transpose()?,
        rho_p,
        seed: num(args, "--seed", 0)?,
    };
    let spec = SynthSpec {
        factor_share: num(args, "--factor-share", 0.2)?,
        rank_persist: num(args, "--rank-persist", 0.3)?,
        window_years: num(args, "--window-years", 3.0)?,
        gap_years: num(args, "--cut-gap-years", 1.0)?,
        presence: num(args, "--presence", 0.85)?,
        rival_rho: num(args, "--rival-rho", 0.02)?,
        rho_p,
        ..SynthSpec::test_default(0, 0)
    };
    let mut cells_spec: Vec<(usize, usize, usize)> = Vec::new();
    if panel {
        for n in &names {
            for (k, c) in cuts_l.iter().enumerate() {
                cells_spec.push((*n, *c, with3y_l.as_ref().map_or(c.saturating_sub(1), |v| v[k])));
            }
        }
    }
    // the cell 340 x 7 is the calibration check: it is read first, and it is run when real points are given
    if real_pts.is_some() && !cells_spec.iter().any(|c| c.0 == 340 && c.1 == 7) {
        cells_spec.push((340, 7, 6));
    }
    cells_spec.sort_by_key(|c| !(c.0 == 340 && c.1 == 7));
    let real = real_pts.as_ref().map(|p| run_cell("real points", p, &real_cuts, &cfg, false));
    let mut cells = Vec::new();
    for (n, c, w) in cells_spec {
        let sp = SynthSpec { names: n, cuts: c, with_3y: w.min(c), ..spec.clone() };
        let (pts, cuts) = synth_panel(&sp, 1);
        cells.push(run_cell(&format!("{n} names x {c} cuts"), &pts, &cuts, &cfg, n == 340 && c == 7));
    }
    let inp = Inputs {
        args: format!("fa dcf walkforward-power {}", args.join(" ")),
        spec,
        rho_p_source: rho_src,
        source_note: opt(args, "--source-note").map(str::to_string),
        sims: cfg.sims,
        runs: cfg.runs,
        real: real_pts.as_ref().map(|p| (p.len(), real_cuts.len())),
    };
    let page = render(&inp, real.as_ref(), &cells);
    print!("{page}");
    if let Some(path) = opt(args, "--out") {
        std::fs::write(path, &page).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_cfg(sims: usize, runs: usize) -> Cfg {
        Cfg { strengths: vec![0.0, 0.1, 0.15], sims, runs, cal_sims: 40, check_k: 0, check_strength: None, rho_p: 0.7, seed: 0 }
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
    fn t5_the_reuse_check_prints_a_number_and_fails_when_a_reused_value_is_outside_the_spread() {
        let (pts, cuts) = panel(100, 5);
        let prep = Prep::new(&pts, &cuts);
        let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, 40);
        let rep = reuse_check(&prep, 0.0, 0.05, calibrate_a(&prep, 0.0, 0.05, 20), 2, 40, &crit, 0);
        assert_eq!(rep.k, 2);
        let checked: Vec<&ReuseItem> = rep.items.iter().filter(|i| i.checked).collect();
        assert_eq!(checked.len(), 9);
        assert!(checked.iter().all(|i| i.max_abs_diff.is_finite() && i.min <= i.max));
        let mut o = String::new();
        render_reuse(&mut o, &rep);
        assert!(o.contains("largest difference"), "{o}");
        // a reused value far above the spread of the new values: the check fails
        let mut bad = crit.clone();
        bad[1].pers_q[2] += 100.0;
        let rep = reuse_check(&prep, 0.0, 0.05, calibrate_a(&prep, 0.0, 0.05, 20), 2, 40, &bad, 0);
        assert!(!rep.ok);
        assert!(rep.items.iter().any(|i| i.checked && !i.inside && i.max_abs_diff > 90.0));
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
        let inp = Inputs { args: "x".into(), spec: sp, rho_p_source: "t".into(), source_note: None, sims: 10, runs: 30, real: None };
        let page = render(&inp, None, &[cell]);
        assert!(page.contains("not computable"), "{page}");
        assert!(page.contains("a table of that size"));
    }

    #[test]
    fn the_page_starts_with_the_fixed_line_and_the_links_and_the_points_file_round_trips() {
        let (pts, cuts) = panel(60, 3);
        let inp = Inputs { args: "x".into(), spec: SynthSpec::test_default(60, 3), rho_p_source: "t".into(), source_note: Some("a note".into()), sims: 10, runs: 30, real: None };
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
        let row = |s: f64, v1: usize| PowerRow { strength: s, a: s, sims: 200, v1, v2: 0, v3: [0; 3], v3_all: 0, all: 0, missing: [false; CONDITIONS], real_v1: s, real_v1_sd: 0.0, real_v2: 0.0, rivals: [0.0; 3], persist: 0.0 };
        let var = |rows: Vec<PowerRow>| VariantResult { name: "b".into(), rho_p: 0.7, size_rate: Some(0.05), size_ok: true, stop: false, not_computable: false, rows, fine: vec![], s80_v1: None, s80_all: None, fine80_v1: None, bracket: None, reuse: vec![], own_values: false };
        let cell = |rows| CellResult { label: "340 names x 7 cuts".into(), points: 0, cuts: 7, with_3y: 6, variants: vec![var(vec![]), var(rows)] };
        let same = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 104), row(0.10, 188)]));
        assert!(same.contains("inside"), "{same}");
        let diff = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 150), row(0.10, 188)]));
        assert!(diff.contains("OUTSIDE") && diff.contains("0.05") && !diff.contains("0.10"), "{diff}");
    }
}
