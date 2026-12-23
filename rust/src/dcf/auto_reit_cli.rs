//! The test of the REIT model, `fa dcf pit --template reit` (design
//! `analysis/priors/reit_value_model_design_2026-12-23.md`; section 8 wins). Three separate steps:
//! - `--counts-only`: the set on a date. No score.
//! - `--simulate`: the strength of the test, with the model as the truth. It uses the growth of the years up to `TRUTH_YEAR`
//!   and the COUNTS of the cells. No value of a test year goes into it: `simulate_power` takes `ReitClass` and `Counts` only,
//!   and `Counts` holds no number of a company (`cell_counts`).
//! - `--score --simulation FILE`: the score against the outcomes, with the limits that the simulation record fixed.
//!
//! The date of a cut `T`: facts filed on or before 30 June of `T+1`. An outcome of year `t`, and the base value of year `T`,
//! come from the first 10-K that reports the year (`outcomes`). The price is never read.

use super::auto_reit::*;
use super::auto_utility::gap_days;
use super::auto_utility_cli::Cell;
use super::nprandom::Pcg64;
use super::stats::{median, percentile, sorted_copy};
use super::DcfError;
use mapcheck::facts::{CompanyFacts, Forms};
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The cuts of the cells at T+1 and at T+3 (section 7, point 2).
pub const CUTS_T1: std::ops::RangeInclusive<i32> = 2016..=2024;
pub const CUTS_T3: std::ops::RangeInclusive<i32> = 2016..=2022;
pub const FIRST_CUT: i32 = 2016;
/// The true model of the simulation: the fiscal years up to this year, from the facts of 30 June of the next year
/// (section 8, point 6: the years filed before the first cut, growth of about 2011 to 2015).
pub const TRUTH_YEAR: i32 = 2015;
/// The FFO years in sequence that a base year needs (design section 5).
pub const NEED_FFO_YEARS: usize = 5;
pub const HORIZONS: usize = 3;
pub const SEED: u64 = 7;
pub const SIMULATIONS: usize = 1000;
/// The paths of the band of the simulation, and of the band of the score.
pub const BAND_PATHS: usize = 200_000;
pub const SCORE_PATHS: usize = 2000;
/// The common shocks of the true world come in blocks of this many consecutive years (design section 9).
pub const BLOCK_YEARS: usize = 3;
/// The number of the run of the simulation that this program makes (run 1 took the shocks in sequence).
pub const RUN: u32 = 2;
/// The names with no value by the written tax rule (design section 9). The page lists them.
pub const NO_VALUE_NAMES: &str = "NO VALUE: CCI, SLG, DHC, GNL, NHP. Their tax base over 3 years (net income + depreciation + tax) is small or negative, thus the written tax rule takes them out of the set. This is not a fail of the model.";
/// The share of the base years with no real value above which a cell is not representative (section 8).
pub const OUT_LIMIT: f64 = 10.0;

/// The four pass cells: name, horizon, the last cut, and `true` for the dividend quantity.
pub const CELLS: [(&str, usize, i32, bool); 4] = [("P1", 1, 2024, false), ("P2", 1, 2024, true), ("P3", 3, 2022, false), ("P4", 3, 2022, true)];
/// The measures of a cell, in percent.
pub const MEASURES: [&str; 4] = ["inside", "below", "above", "below50"];
/// `[cell][measure]` = (low, high), in percent, both included.
pub type Limits = [[(f64, f64); 4]; 4];
/// Inside P10-P90 75 to 85, each tail 5 to 15, below P50 40 to 60 (section 8, point 1).
pub const DESIGN_LIMITS: Limits = [[(75.0, 85.0), (5.0, 15.0), (5.0, 15.0), (40.0, 60.0)]; 4];
/// The cap of the one widening (section 8, point 2).
pub const CAP_LIMITS: Limits = [[(70.0, 90.0), (3.0, 20.0), (3.0, 20.0), (35.0, 65.0)]; 4];
/// The models of the simulation: the correct one and the four wrong ones (section 8, point 3).
pub const MODELS: [&str; 5] = ["correct model", "band 1.5 times too wide", "band 1.5 times too narrow", "median 0.3 sd too high", "median 0.3 sd too low"];

/// The groups of the information rows (a list by hand from the names; no rule).
const GROUPS: [(&str, &str); 2] = [("hotels", "APLE DRH HST PEB PK RHP RLJ XHR"), ("offices", "BXP CDP CUZ DEI ESBA ESRT HIW KRC PDM SLG VNO")];

fn group_of(ticker: &str) -> &'static str {
    GROUPS.iter().find(|(_, t)| t.split_whitespace().any(|x| x == ticker)).map_or("others", |g| g.0)
}

/// The date of a cut.
pub fn cut_date(cut: i32) -> String {
    format!("{}-06-30", cut + 1)
}

// ---------------------------------------------------------------------------------------------
// The data of a cut (facts filed on or before the date of the cut)
// ---------------------------------------------------------------------------------------------

/// The set of one cut.
pub struct CutSet {
    pub cut: i32,
    /// The members: (index of the candidate, fiscal years up to the cut).
    pub members: Vec<(usize, Vec<ReitYear>)>,
    /// The members with a base year at the cut: indexes into `members`.
    pub bases: Vec<usize>,
    /// The members with a fiscal year of the cut and FFO a share not above 0: no forecast.
    pub not_above_zero: Vec<usize>,
    /// The other members with no base year, by reason.
    pub refused: BTreeMap<&'static str, usize>,
    pub class: Option<ReitClass>,
}

fn class_of(members: &[(usize, Vec<ReitYear>)], max_year: i32) -> Option<ReitClass> {
    let slices: Vec<&[ReitYear]> = members.iter().map(|(_, y)| y.as_slice()).collect();
    class_numbers(&slices, max_year)
}

/// The last `n` years are in sequence and have FFO.
fn ffo_run(years: &[ReitYear], n: usize) -> bool {
    years.len() >= n && years[years.len() - n..].iter().all(|y| y.ffo_ps.is_some()) && years[years.len() - n..].windows(2).all(|w| gap_days(&w[0].end, &w[1].end).is_some_and(|g| (350..=380).contains(&g)))
}

pub fn cut_set(registry: &Registry, cands: &[Candidate], cache: &Path, splits: &Splits, cut: i32) -> CutSet {
    let mut found = members(registry, cands, cache, splits, &cut_date(cut));
    for m in &mut found {
        m.1.retain(|y| y.year <= cut);
    }
    let class = class_of(&found, cut);
    let (mut bases, mut not_above_zero, mut refused) = (Vec::new(), Vec::new(), BTreeMap::new());
    for (n, (_, years)) in found.iter().enumerate() {
        let why = match years.last() {
            Some(y) if y.year == cut => match y.ffo_ps {
                None => Some("no FFO in the year of the cut"),
                Some(f) if f <= 0.0 => {
                    not_above_zero.push(n);
                    continue;
                }
                Some(_) if !ffo_run(years, NEED_FFO_YEARS) => Some("fewer than 5 FFO years in sequence"),
                Some(_) if class.as_ref().is_none_or(|c| payout(years, c).is_none()) => Some("no payout (3 years of FFO above 0 and dividend)"),
                Some(_) => None,
            },
            _ => Some("no fiscal year of the cut in the facts of the date"),
        };
        match why {
            Some(w) => *refused.entry(w).or_default() += 1,
            None => bases.push(n),
        }
    }
    CutSet { cut, members: found, bases, not_above_zero, refused, class }
}

// ---------------------------------------------------------------------------------------------
// The outcomes (the values of the test years)
// ---------------------------------------------------------------------------------------------

/// One fiscal year, from the first 10-K that reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub ffo_ps: Result<f64, &'static str>,
    pub dps: Option<f64>,
}

/// By label year. A year with no 10-K has no entry.
pub type Outcomes = BTreeMap<i32, Outcome>;

pub const NO_10K: &str = "no later 10-K";
pub const NO_BASE: &str = "no FFO above 0 in the first 10-K of the base year";
pub const NO_DIVIDEND: &str = "no dividend";

/// The filing date of the first 10-K that reports the fiscal year that ends on `end`.
fn first_filing(registry: &Registry, facts: &CompanyFacts, end: &str) -> Option<String> {
    registry.anchors.iter().flat_map(|a| facts.entries(a, "USD")).filter(|f| f.end == end && Forms::Annual.has(f.form.as_deref())).filter_map(|f| f.filed.clone()).min()
}

pub fn outcomes(registry: &Registry, c: &Candidate, cache: &Path, splits: &Splits) -> Outcomes {
    let to = splits.to(cache, &c.ticker);
    let basis = super::share_basis::Basis { splits: &splits.table, ticker: &c.ticker, to: &to };
    let mut out = Outcomes::new();
    for end in mapcheck::facts::period_ends(&c.facts, &registry.anchors, Forms::Annual, None) {
        let Some(filed) = first_filing(registry, &c.facts, &end) else { continue };
        let cut = c.facts.filed_up_to(&filed);
        let p = mapcheck::mapper::resolve_period_with(registry, &cut, &end, Forms::Annual, None);
        let y = reit_year(registry, &p, &basis);
        out.insert(label(&end), Outcome { ffo_ps: y.ffo_ps.ok_or(y.why.unwrap_or(NO_SHARES)), dps: y.dps });
    }
    out
}

/// The base value: FFO a share of year `T` from its first 10-K, above 0.
fn base_value(o: &Outcomes, cut: i32) -> Option<f64> {
    o.get(&cut)?.ffo_ps.ok().filter(|f| *f > 0.0)
}

/// The real values of year `T+h` as ratios to the base value: (FFO, dividend), or why there is none.
fn real(o: &Outcomes, cut: i32, h: usize) -> Result<(f64, Option<f64>), &'static str> {
    let base = base_value(o, cut).ok_or(NO_BASE)?;
    let later = o.get(&(cut + h as i32)).ok_or(NO_10K)?;
    let f = later.ffo_ps?;
    Ok((f / base, later.dps.map(|d| d / base)))
}

// ---------------------------------------------------------------------------------------------
// The counts (all that the simulation gets from the test years)
// ---------------------------------------------------------------------------------------------

/// One base year: which real values exist. No value.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseCount {
    pub company: usize,
    pub cut: i32,
    pub ffo: [bool; HORIZONS],
    pub dividend: [bool; HORIZONS],
    /// Why `ffo` is false, or why `dividend` is false.
    pub why: [Option<&'static str>; HORIZONS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    pub companies: usize,
    pub bases: Vec<BaseCount>,
}

impl BaseCount {
    fn new(company: usize, cut: i32, outcomes: &Outcomes) -> BaseCount {
        let mut b = BaseCount { company, cut, ffo: [false; HORIZONS], dividend: [false; HORIZONS], why: [None; HORIZONS] };
        for h in 0..HORIZONS {
            match real(outcomes, cut, h + 1) {
                Ok((_, d)) => {
                    b.ffo[h] = true;
                    b.dividend[h] = d.is_some();
                    b.why[h] = d.is_none().then_some(NO_DIVIDEND);
                }
                Err(w) => b.why[h] = Some(w),
            }
        }
        b
    }

    fn in_cell(&self, cell: usize) -> bool {
        let (_, h, last, dividend) = CELLS[cell];
        self.cut <= last && if dividend { self.dividend[h - 1] } else { self.ffo[h - 1] }
    }
}

fn all_outcomes(registry: &Registry, cands: &[Candidate], cache: &Path, splits: &Splits, sets: &[CutSet]) -> BTreeMap<usize, Outcomes> {
    let used: BTreeSet<usize> = sets.iter().flat_map(|s| s.bases.iter().chain(&s.not_above_zero).map(|&m| s.members[m].0)).collect();
    used.par_iter().map(|&i| (i, outcomes(registry, &cands[i], cache, splits))).collect()
}

/// The ONLY door from the test years to the simulation: the outcomes go in, and only their presence comes out.
pub fn cell_counts(companies: usize, sets: &[CutSet], found: &BTreeMap<usize, Outcomes>) -> Counts {
    let bases = sets.iter().flat_map(|s| s.bases.iter().map(|&m| (s.members[m].0, s.cut))).map(|(i, cut)| BaseCount::new(i, cut, &found[&i])).collect();
    Counts { companies, bases }
}

// ---------------------------------------------------------------------------------------------
// The simulation
// ---------------------------------------------------------------------------------------------

/// P10, P50, P90 and the standard deviation of one quantity of the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub q: [f64; 3],
    pub sd: f64,
}

impl Band {
    pub fn of(values: &[f64]) -> Band {
        let s = sorted_copy(values);
        let m = s.iter().sum::<f64>() / s.len() as f64;
        Band { q: [percentile(&s, 10.0), percentile(&s, 50.0), percentile(&s, 90.0)], sd: (s.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / s.len() as f64).sqrt() }
    }
}

/// The band of each horizon of `f(T+h) / f(T)` of the model with the width `width` of `c` and `e`.
fn bands(class: &ReitClass, width: f64, paths: usize, seed: u64) -> [Band; HORIZONS] {
    let p = class.ratio_paths(HORIZONS, paths, seed, width);
    std::array::from_fn(|h| Band::of(&p.iter().map(|x| x[h]).collect::<Vec<_>>()))
}

/// The bands of the five models (`MODELS`): `[model][horizon]`.
pub fn model_bands(class: &ReitClass, paths: usize, seed: u64) -> [[[f64; 3]; HORIZONS]; 5] {
    let correct = bands(class, 1.0, paths, seed);
    let (wide, narrow) = (bands(class, 1.5, paths, seed), bands(class, 1.0 / 1.5, paths, seed));
    let shifted = |sign: f64| std::array::from_fn(|h| correct[h].q.map(|x| x + sign * 0.3 * correct[h].sd));
    [correct.map(|b| b.q), wide.map(|b| b.q), narrow.map(|b| b.q), shifted(1.0), shifted(-1.0)]
}

/// The shares of a cell in percent, in the sequence of `MEASURES`.
fn shares(c: &Cell) -> [f64; 4] {
    let p = |x: usize| x as f64 / c.n.max(1) as f64 * 100.0;
    [p(c.inside), p(c.below), p(c.above), p(c.below_p50)]
}

/// `[model][cell][measure]` of one simulation.
pub type Draw = [[[f64; 4]; 4]; 5];

/// The common shocks of `years` years of the true world (design section 9): blocks of `BLOCK_YEARS` consecutive values of
/// `c`. `pick(n)` gives the start of a block, from 0 to n - 1; a block does not go past the last value.
pub fn block_shocks(c: &[(i32, f64)], years: usize, mut pick: impl FnMut(usize) -> usize) -> Vec<f64> {
    let starts = c.len() + 1 - BLOCK_YEARS;
    let mut out = Vec::with_capacity(years + BLOCK_YEARS);
    while out.len() < years {
        let start = pick(starts);
        out.extend(c[start..start + BLOCK_YEARS].iter().map(|x| x.1));
    }
    out.truncate(years);
    out
}

/// The simulation of the four cells with the model as the truth. It gets the numbers of the class and the counts; it gets
/// no value of a company. In one simulation all companies of one calendar year have the same common shock (`block_shocks`),
/// each company-year has its own residual, and the real dividend is `p f` (the
/// model), so that the dividend cell has the same ratio as the FFO cell.
pub fn simulate_power(class: &ReitClass, counts: &Counts, sims: usize, band_paths: usize, seed: u64) -> Vec<Draw> {
    let bands = model_bands(class, band_paths, seed);
    let first_year = FIRST_CUT + 1;
    let years = (*CUTS_T1.end() + HORIZONS as i32 - first_year + 1) as usize;
    let mut rng = Pcg64::new(seed.wrapping_add(1));
    let pick = |rng: &mut Pcg64, n: usize| rng.bounded(n as u64 - 1).expect("fewer than 2^32 values") as usize;
    (0..sims)
        .map(|_| {
            let common = block_shocks(&class.c, years, |n| pick(&mut rng, n));
            let growth: Vec<f64> = (0..counts.companies * years).map(|i| (class.mu + common[i % years] + class.e[pick(&mut rng, class.e.len())]).max(-1.0)).collect();
            let mut cells = [[Cell::default(); 4]; 5];
            for base in &counts.bases {
                let first = (base.cut + 1 - first_year) as usize;
                let mut ratio = [1.0; HORIZONS];
                let mut f = 1.0;
                for (j, r) in ratio.iter_mut().enumerate() {
                    f *= 1.0 + growth[base.company * years + (first + j).min(years - 1)];
                    *r = f;
                }
                for (c, &(_, h, _, _)) in CELLS.iter().enumerate() {
                    if base.in_cell(c) {
                        for (m, cell) in cells.iter_mut().enumerate() {
                            cell[c].add(ratio[h - 1], bands[m][h - 1]);
                        }
                    }
                }
            }
            cells.map(|model| model.map(|c| shares(&c)))
        })
        .collect()
}

fn within(x: f64, (lo, hi): (f64, f64)) -> bool {
    x >= lo - 1e-9 && x <= hi + 1e-9
}

/// The percent of the simulations in which model `m` passes the four cells together.
pub fn chance(draws: &[Draw], m: usize, limits: &Limits) -> f64 {
    let pass = draws.iter().filter(|d| (0..4).all(|c| (0..4).all(|x| within(d[m][c][x], limits[c][x])))).count();
    pass as f64 / draws.len().max(1) as f64 * 100.0
}

/// The central 90% range of each measure of each cell under the correct model.
pub fn ranges(draws: &[Draw]) -> Limits {
    let mut out = DESIGN_LIMITS;
    for (c, cell) in out.iter_mut().enumerate() {
        for (x, range) in cell.iter_mut().enumerate() {
            let v = sorted_copy(&draws.iter().map(|d| d[0][c][x]).collect::<Vec<_>>());
            *range = (percentile(&v, 5.0), percentile(&v, 95.0));
        }
    }
    out
}

/// The one widening (section 8, point 2): each limit goes to the 90% range when the range is wider than the design limit,
/// and not past the cap. A limit does not get narrower.
pub fn widen(range: &Limits) -> Limits {
    let mut out = DESIGN_LIMITS;
    for c in 0..4 {
        for x in 0..4 {
            let (design, cap, r) = (DESIGN_LIMITS[c][x], CAP_LIMITS[c][x], range[c][x]);
            out[c][x] = (design.0.min(r.0).max(cap.0), design.1.max(r.1).min(cap.1));
        }
    }
    out
}

/// The limits of the test and whether the test can decide: a correct model passes in 50% or more, and each wrong model in
/// 20% or fewer.
pub fn decide(draws: &[Draw]) -> (Limits, bool) {
    let limits = if chance(draws, 0, &DESIGN_LIMITS) < 50.0 { widen(&ranges(draws)) } else { DESIGN_LIMITS };
    let can = chance(draws, 0, &limits) >= 50.0 && (1..5).all(|m| chance(draws, m, &limits) <= 20.0);
    (limits, can)
}

/// The commit of the store (`.git` of the cache folder), for the record.
pub fn store_commit(cache: &Path) -> String {
    let git = cache.join(".git");
    let read = |p: &Path| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let Some(head) = read(&git.join("HEAD")) else { return "unknown (no .git in the cache folder)".into() };
    let Some(name) = head.strip_prefix("ref: ") else { return head };
    read(&git.join(name))
        .or_else(|| read(&git.join("packed-refs"))?.lines().find(|l| l.ends_with(name)).and_then(|l| l.split_whitespace().next()).map(str::to_string))
        .unwrap_or_else(|| "unknown".into())
}

fn program_sha256() -> String {
    std::env::current_exe().ok().and_then(|p| std::fs::read(p).ok()).map_or("unknown".into(), |b| crate::portfolio::harness::sha256_hex(&b))
}

/// The set and the counts of the cells.
fn counts_text(s: &mut String, sets: &[CutSet], counts: &Counts) {
    let _ = writeln!(s, "\nSET AT EACH CUT (cut: members, base years, FFO a share not above 0): {}", sets.iter().map(|x| format!("{}: {}, {}, {}", x.cut, x.members.len(), x.bases.len(), x.not_above_zero.len())).collect::<Vec<_>>().join("; "));
    let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
    for (w, n) in sets.iter().flat_map(|x| &x.refused) {
        *refused.entry(w).or_default() += n;
    }
    let _ = writeln!(s, "MEMBERS WITH NO BASE YEAR, all cuts: {}", refused.iter().map(|(w, n)| format!("{w}: {n}")).collect::<Vec<_>>().join("; "));
    let _ = writeln!(s, "\nBASE YEARS IN THE PASS CELLS (cell: total; by cut)");
    for (c, &(name, h, last, dividend)) in CELLS.iter().enumerate() {
        let by_cut: Vec<String> = (FIRST_CUT..=last).map(|cut| format!("{cut}: {}", counts.bases.iter().filter(|b| b.cut == cut && b.in_cell(c)).count())).collect();
        let companies: BTreeSet<usize> = counts.bases.iter().filter(|b| b.in_cell(c)).map(|b| b.company).collect();
        let _ = writeln!(s, "COUNT {name} ({} at T+{h}): {} base years of {} companies; {}", if dividend { "dividend(T+h)/f(T)" } else { "f(T+h)/f(T)" }, counts.bases.iter().filter(|b| b.in_cell(c)).count(), companies.len(), by_cut.join(", "));
    }
    let _ = writeln!(s, "\nBASE YEARS WITH NO REAL VALUE, by reason (share of the base years of the cuts of the horizon; above {OUT_LIMIT:.0}% the cell is not representative)");
    for (c, &(name, h, last, dividend)) in CELLS.iter().enumerate() {
        let all: Vec<&BaseCount> = counts.bases.iter().filter(|b| b.cut <= last).collect();
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        for b in all.iter().filter(|b| !b.in_cell(c)) {
            if let Some(w) = b.why[h - 1].filter(|w| dividend || *w != NO_DIVIDEND) {
                *why.entry(w).or_default() += 1;
            }
        }
        let p = |n: usize| n as f64 / all.len().max(1) as f64 * 100.0;
        let total: usize = why.values().sum();
        let _ = writeln!(s, "  {name}: {total} of {} ({:.1}%, {}){}", all.len(), p(total), if p(total) > OUT_LIMIT { "NOT REPRESENTATIVE" } else { "representative" }, why.iter().map(|(w, n)| format!("; {w}: {n} ({:.1}%)", p(*n))).collect::<String>());
    }
}

fn limits_line(name: &str, l: &[(f64, f64); 4]) -> String {
    format!("LIMIT {name}{}", MEASURES.iter().zip(l).map(|(m, (lo, hi))| format!(" {m} {lo:.2} {hi:.2}")).collect::<String>())
}

/// The class with the common shocks multiplied by `x`.
fn scaled(class: &ReitClass, x: f64) -> ReitClass {
    ReitClass { c: class.c.iter().map(|(y, c)| (*y, c * x)).collect(), ..class.clone() }
}

/// The text of the numbers of the simulation from the true class and the counts.
pub fn simulation_text(class: &ReitClass, counts: &Counts, sims: usize, band_paths: usize, seed: u64) -> String {
    let draws = simulate_power(class, counts, sims, band_paths, seed);
    let (limits, can) = decide(&draws);
    let others: Vec<Vec<Draw>> = [0.5, 2.0].iter().map(|&x| simulate_power(&scaled(class, x), counts, sims, band_paths, seed)).collect();
    let mut s = String::new();
    let _ = writeln!(s, "\nTHE TRUE MODEL (fiscal years up to {TRUTH_YEAR}): {}", class.text());
    let _ = writeln!(s, "  The common shocks are of the label years {:?}.", class.c.iter().map(|x| x.0).collect::<Vec<_>>());
    let _ = writeln!(
        s,
        "  RULE OF THE TRUE WORLD (design section 9, run {RUN}): blocks of {BLOCK_YEARS} consecutive years; each block has a new start, uniform from the {} starts {} to {}; no block goes past {}. The band of the model is that of design section 3.",
        class.c.len() + 1 - BLOCK_YEARS,
        class.c[0].0,
        class.c[class.c.len() - BLOCK_YEARS].0,
        class.c[class.c.len() - 1].0
    );
    for (name, d) in [("c as estimated", &draws), ("c x 0.5", &others[0]), ("c x 2", &others[1])] {
        let range = ranges(d);
        let _ = writeln!(s, "\nCENTRAL 90% RANGE OF THE CORRECT MODEL, {name}, percent (cell: inside | below P10 | above P90 | below P50)");
        for (c, cell) in CELLS.iter().enumerate() {
            let _ = writeln!(s, "  {}: {}", cell.0, range[c].iter().map(|(a, b)| format!("{a:.1} to {b:.1}")).collect::<Vec<_>>().join(" | "));
        }
        let mean = |c: usize, x: usize, m: usize| d.iter().map(|v| v[m][c][x]).sum::<f64>() / d.len().max(1) as f64;
        let _ = writeln!(s, "MEAN COVERAGE OF THE CORRECT MODEL, {name}, percent (cell: inside | below P10 | above P90 | below P50)");
        for (c, cell) in CELLS.iter().enumerate() {
            let _ = writeln!(s, "  {}: {}", cell.0, (0..4).map(|x| format!("{:.1}", mean(c, x, 0))).collect::<Vec<_>>().join(" | "));
        }
    }
    let _ = writeln!(s, "\nCHANCE TO PASS THE FOUR COVERAGE CELLS TOGETHER, percent of {sims} simulations");
    let _ = writeln!(s, "  model | design limits, c | fixed limits, c (sets the decision) | cap limits, c | design, c x 0.5 | fixed, c x 0.5 | design, c x 2 | fixed, c x 2");
    for (m, name) in MODELS.iter().enumerate() {
        let _ = writeln!(
            s,
            "  {name} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1}",
            chance(&draws, m, &DESIGN_LIMITS),
            chance(&draws, m, &limits),
            chance(&draws, m, &CAP_LIMITS),
            chance(&others[0], m, &DESIGN_LIMITS),
            chance(&others[0], m, &limits),
            chance(&others[1], m, &DESIGN_LIMITS),
            chance(&others[1], m, &limits)
        );
    }
    let _ = writeln!(s, "\nTHE LIMITS: {}", if limits != DESIGN_LIMITS { "widened one time (a correct model passes fewer than 50% at the design limits)" } else { "the design limits" });
    for (c, cell) in CELLS.iter().enumerate() {
        let _ = writeln!(s, "{}", limits_line(cell.0, &limits[c]));
    }
    let _ = writeln!(s, "DECIDES {} (yes: a correct model passes 50% or more and each wrong model 20% or less at the fixed limits; no: the model is a labelled screen with any score)", if can { "yes" } else { "no" });
    let _ = writeln!(s, "\nREAD WITH THE NUMBERS");
    let _ = writeln!(s, "  - In the true model the real dividend is p f. Thus P2 is the same draw as P1, and P4 as P3, for the base years that both have. The simulation does not show the chance that a real dividend leaves p f.");
    let _ = writeln!(s, "  - The true model has the common shocks of the years up to {TRUTH_YEAR} only. They hold the crash of 2009 and 2010 and no crash after 2010. If the test years are worse, the test looks stronger here than it is.");
    let _ = writeln!(s, "  - The true model and the model of each cut have the same numbers: the error of the estimates at a cut is not in the simulation.");
    let _ = writeln!(s, "  - P1 and P2 have one common draw for each year. P3 and P4 use windows of 3 years that overlap: about 3 independent periods. The lists hold the names of today. A pass is weak evidence.");
    s
}

/// `--simulate`.
pub fn simulate_report(cache: &Path, tickers: &[String], sims: usize, band_paths: usize, seed: u64) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = Splits::load(cache);
    let cands = load(cache, tickers);
    let sets: Vec<CutSet> = CUTS_T1.map(|cut| cut_set(&registry, &cands, cache, &splits, cut)).collect();
    let truth_members = members(&registry, &cands, cache, &splits, &cut_date(TRUTH_YEAR));
    let class = class_of(&truth_members, TRUTH_YEAR).ok_or_else(|| DcfError(format!("no class numbers from the fiscal years up to {TRUTH_YEAR}")))?;
    if class.c.len() < BLOCK_YEARS || class.c.windows(2).any(|w| w[1].0 != w[0].0 + 1) {
        return Err(DcfError(format!("the blocks need {BLOCK_YEARS} or more common shocks of consecutive years")));
    }
    let counts = cell_counts(cands.len(), &sets, &all_outcomes(&registry, &cands, cache, &splits, &sets));
    let mut s = String::new();
    let _ = writeln!(s, "REIT MODEL: SIMULATION OF THE STRENGTH OF THE TEST (design sections 8 and 9), run {RUN}. NO SCORE: no value of a test year is used.");
    let _ = writeln!(s, "RECORD command: fa dcf pit --template reit --simulate --cache {}", cache.display());
    let _ = writeln!(s, "RECORD store commit: {}", store_commit(cache));
    let _ = writeln!(s, "RECORD seed: {seed}");
    let _ = writeln!(s, "RECORD simulations: {sims}; paths of the band: {band_paths}");
    let _ = writeln!(s, "RECORD code commit: (to add after the commit)");
    let _ = writeln!(s, "RECORD SHA-256 of the program: {}", program_sha256());
    let _ = writeln!(s, "RECORD candidates (the lists of today, a property tag of the template): {} of {} tickers", cands.len(), tickers.len());
    let _ = writeln!(s, "RECORD years: cuts {FIRST_CUT} to {} (T+1) and to {} (T+3); true model up to {TRUTH_YEAR}, {} members", CUTS_T1.end(), CUTS_T3.end(), truth_members.len());
    let _ = writeln!(s, "{NO_VALUE_NAMES}");
    counts_text(&mut s, &sets, &counts);
    s.push_str(&simulation_text(&class, &counts, sims, band_paths, seed));
    Ok(s)
}

/// `--counts-only`: the set on a date.
pub fn set_report(cache: &Path, tickers: &[String], date: &str) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = Splits::load(cache);
    let cands = load(cache, tickers);
    let found: Vec<(&str, Result<(), String>)> = cands
        .par_iter()
        .filter_map(|c| view(&registry, c, cache, &splits, date).map(|v| (c.ticker.as_str(), v)))
        .filter(|(_, v)| v.template == "reit")
        .map(|(t, v)| (t, set_rule(&v)))
        .collect();
    let set: Vec<&str> = found.iter().filter(|x| x.1.is_ok()).map(|x| x.0).collect();
    let mut s = String::new();
    let _ = writeln!(s, "REIT MODEL: THE SET on {date} (no score). Store commit {}. {} of {} tickers have a property tag; {} have the template reit.", store_commit(cache), cands.len(), tickers.len(), found.len());
    let _ = writeln!(s, "MEMBERS ({}): {}", set.len(), set.join(" "));
    for (t, r) in found.iter().filter(|x| x.1.is_err()) {
        let _ = writeln!(s, "OUT {t}: {}", r.as_ref().err().map_or("", String::as_str));
    }
    Ok(s)
}

// ---------------------------------------------------------------------------------------------
// The score
// ---------------------------------------------------------------------------------------------

/// The record of the simulation: the limits and whether the test can decide.
pub fn parse_simulation(text: &str) -> R<(Limits, bool)> {
    let bad = |m: &str| DcfError(format!("--simulation: the file has no record of a simulation ({m})"));
    if !text.lines().any(|l| l.starts_with("REIT MODEL: SIMULATION")) || !text.lines().any(|l| l.starts_with("RECORD seed:")) || !text.lines().any(|l| l.starts_with("RECORD store commit:")) {
        return Err(bad("no header or RECORD lines of the REIT simulation"));
    }
    let mut limits = DESIGN_LIMITS;
    for (c, cell) in CELLS.iter().enumerate() {
        let head = format!("LIMIT {} ", cell.0);
        let line = text.lines().find_map(|l| l.strip_prefix(&head)).ok_or_else(|| bad("no LIMIT line for each cell"))?;
        let words: Vec<&str> = line.split_whitespace().collect();
        for (x, name) in MEASURES.iter().enumerate() {
            let at = |i: usize| words.get(3 * x + i).copied().unwrap_or("");
            let num = |i: usize| at(i).parse::<f64>().map_err(|_| bad("a LIMIT line is not complete"));
            if at(0) != *name {
                return Err(bad("a LIMIT line is not complete"));
            }
            limits[c][x] = (num(1)?, num(2)?);
        }
    }
    let can = match text.lines().find_map(|l| l.strip_prefix("DECIDES ")).and_then(|l| l.split_whitespace().next()) {
        Some("yes") => true,
        Some("no") => false,
        _ => return Err(bad("no DECIDES line")),
    };
    Ok((limits, can))
}

/// One base year and one horizon of the score.
#[derive(Debug, Clone, PartialEq)]
pub struct Obs {
    pub ticker: String,
    pub cut: i32,
    pub h: usize,
    /// (real value, P10/P50/P90) of `f(T+h)/f(T)`; a real FFO not above 0 is below P10 (the real value is kept).
    pub ffo: Option<(f64, [f64; 3])>,
    pub dividend: Option<(f64, [f64; 3])>,
    /// The simple rule (ii): `(1 + the own mean growth of the last 5 years)^h`.
    pub own_growth: f64,
    pub why: Option<&'static str>,
}

/// The observations of one base year.
pub fn observe(ticker: &str, cut: i32, years: &[ReitYear], class: &ReitClass, bands: &[Band; HORIZONS], outcomes: &Outcomes) -> Vec<Obs> {
    let Some(p) = payout(years, class) else { return Vec::new() };
    let n = years.len();
    let own: Vec<f64> = (n.saturating_sub(5)..n).filter_map(|i| growth(years, i)).collect();
    let mean = own.iter().sum::<f64>() / own.len().max(1) as f64;
    (1..=HORIZONS)
        .map(|h| {
            let q = bands[h - 1].q;
            let (ffo, dividend, why) = match real(outcomes, cut, h) {
                Ok((f, d)) => (Some((f, q)), d.map(|d| (d, q.map(|x| p * x))), d.is_none().then_some(NO_DIVIDEND)),
                Err(w) => (None, None, Some(w)),
            };
            Obs { ticker: ticker.to_string(), cut, h, ffo, dividend, own_growth: (1.0 + mean).powi(h as i32), why }
        })
        .collect()
}

fn cell_of<'a>(obs: impl Iterator<Item = &'a Obs>, dividend: bool) -> Cell {
    let mut c = Cell::default();
    for o in obs {
        if dividend {
            if let Some((x, q)) = o.dividend {
                c.add(x, q);
            }
        } else if let Some((x, q)) = o.ffo {
            // a known FFO not above 0 counts below P10
            c.add(if x <= 0.0 { f64::NEG_INFINITY } else { x }, q);
        }
    }
    c
}

const HEADER: &str = "row | base years | inside P10-P90 % | below P10 % | above P90 % | below P50 % | rule";

fn row(s: &mut String, name: &str, c: &Cell, rule: &str) {
    let v = shares(c);
    let _ = writeln!(s, "{name} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {rule}", c.n, v[0], v[1], v[2], v[3]);
}

/// The pass cells, T4, the branches and the information rows.
pub fn score_tables(obs: &[Obs], limits: &Limits, can: bool) -> String {
    let mut s = String::new();
    let in_cell = |c: usize| {
        let (_, h, last, _) = CELLS[c];
        obs.iter().filter(move |o| o.h == h && o.cut <= last)
    };
    let _ = writeln!(s, "\nPASS CELLS (limits of the simulation record)\n{HEADER}");
    let mut passed = [false; 4];
    let mut representative = true;
    for (c, &(name, h, last, dividend)) in CELLS.iter().enumerate() {
        let cell = cell_of(in_cell(c), dividend);
        passed[c] = cell.n > 0 && shares(&cell).iter().zip(limits[c]).all(|(x, l)| within(*x, l));
        let quantity = if dividend { "dividend(T+h)/f(T)" } else { "f(T+h)/f(T)" };
        row(&mut s, &format!("{name} {quantity} T+{h}, cuts {FIRST_CUT} to {last}"), &cell, if passed[c] { "pass" } else { "FAIL" });
        let out = 100.0 * (1.0 - cell.n as f64 / in_cell(c).count().max(1) as f64);
        if out > OUT_LIMIT {
            representative = false;
            let _ = writeln!(s, "  {name}: {out:.1}% of the base years have no real value: the cell is NOT REPRESENTATIVE");
        }
    }
    let _ = writeln!(s, "\nT4 (median absolute error of f(T+h)/f(T)) | base years | median of the model | f stays | own growth | verdict");
    let mut use_ok = true;
    for c in [0usize, 2] {
        let v: Vec<(f64, f64, f64)> = in_cell(c).filter_map(|o| o.ffo.map(|(x, q)| ((q[1] - x).abs(), (1.0 - x).abs(), (o.own_growth - x).abs()))).collect();
        let m = |f: fn(&(f64, f64, f64)) -> f64| median(&v.iter().map(f).collect::<Vec<_>>()).unwrap_or(f64::NAN);
        let (model, stays, own) = (m(|x| x.0), m(|x| x.1), m(|x| x.2));
        let ok = model < stays && model < own;
        use_ok &= ok;
        let _ = writeln!(s, "T4 in {} | {} | {model:.4} | {stays:.4} | {own:.4} | {}", CELLS[c].0, v.len(), if ok { "pass" } else { "FAIL" });
    }
    let coverage = passed.iter().all(|x| *x);
    let all = coverage && use_ok && can && representative;
    let _ = writeln!(s, "\nRESULT: coverage {}; T4 {}; the cells are {}representative; the simulation says that the test {} decide. {}", if coverage { "pass" } else { "FAIL" }, if use_ok { "pass" } else { "FAIL" }, if representative { "" } else { "NOT " }, if can { "can" } else { "CANNOT" }, if all { "All rules pass: Quality and Risk decides the label." } else { "The model is a labelled screen, not for a decision, off by default." });

    let _ = writeln!(s, "\nBRANCHES, by cut and horizon, percent of the base years (real value; of which FFO not above 0; no real value by reason)");
    for cut in CUTS_T1 {
        for h in 1..=HORIZONS {
            let v: Vec<&Obs> = obs.iter().filter(|o| o.cut == cut && o.h == h).collect();
            if v.is_empty() {
                continue;
            }
            let p = |n: usize| n as f64 / v.len() as f64 * 100.0;
            let mut why: BTreeMap<&str, usize> = BTreeMap::new();
            v.iter().filter_map(|o| o.why).for_each(|w| *why.entry(w).or_default() += 1);
            let _ = writeln!(s, "cut {cut} T+{h}: {} base years; real {:.1}; not above 0 {:.1}{}", v.len(), p(v.iter().filter(|o| o.ffo.is_some()).count()), p(v.iter().filter(|o| o.ffo.is_some_and(|f| f.0 <= 0.0)).count()), why.iter().map(|(w, n)| format!("; {w} {:.1}", p(*n))).collect::<String>());
        }
    }

    let _ = writeln!(s, "\nINFORMATION ROWS, no pass rule\n{HEADER}");
    let both = |s: &mut String, name: &str, keep: &dyn Fn(&Obs) -> bool| {
        row(s, &format!("{name}, f"), &cell_of(obs.iter().filter(|o| keep(o)), false), "none");
        row(s, &format!("{name}, dividend"), &cell_of(obs.iter().filter(|o| keep(o)), true), "none");
    };
    for cut in [2017, 2020] {
        for h in 1..=HORIZONS {
            both(&mut s, &format!("cut {cut}, T+{h}"), &|o| o.cut == cut && o.h == h);
        }
    }
    for h in [1, 3] {
        for cut in CUTS_T1 {
            both(&mut s, &format!("each year: cut {cut}, T+{h}"), &|o| o.cut == cut && o.h == h);
        }
    }
    for group in ["hotels", "offices", "others"] {
        for c in [0usize, 2] {
            let (_, h, last, _) = CELLS[c];
            both(&mut s, &format!("{group}, T+{h} (the cuts of {})", CELLS[c].0), &|o| group_of(&o.ticker) == group && o.h == h && o.cut <= last);
        }
    }
    s
}

/// `--score`.
pub fn score_report(cache: &Path, tickers: &[String], limits: &Limits, can: bool, paths: usize, seed: u64) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = Splits::load(cache);
    let cands = load(cache, tickers);
    let sets: Vec<CutSet> = CUTS_T1.map(|cut| cut_set(&registry, &cands, cache, &splits, cut)).collect();
    let found = all_outcomes(&registry, &cands, cache, &splits, &sets);
    let counts = cell_counts(cands.len(), &sets, &found);
    let mut obs = Vec::new();
    let mut zero = String::new();
    let mut s = String::new();
    let _ = writeln!(s, "REIT MODEL: POINT-IN-TIME SCORE (design sections 7 and 8). Store commit {}, seed {seed}, {paths} paths.", store_commit(cache));
    let _ = writeln!(s, "RECORD SHA-256 of the program: {}", program_sha256());
    let _ = writeln!(s, "{NO_VALUE_NAMES}");
    for set in &sets {
        let Some(class) = &set.class else {
            let _ = writeln!(s, "cut {}: no class numbers, no observation", set.cut);
            continue;
        };
        let _ = writeln!(s, "cut {}: {}", set.cut, class.text());
        let b = bands(class, 1.0, paths, seed);
        for &m in &set.bases {
            let (i, years) = &set.members[m];
            obs.extend(observe(&cands[*i].ticker, set.cut, years, class, &b, &found[i]));
        }
        for &m in &set.not_above_zero {
            let i = set.members[m].0;
            let later: Vec<String> = (1..=HORIZONS as i32).map(|h| found[&i].get(&(set.cut + h)).map_or(NO_10K.into(), |o| o.ffo_ps.as_ref().map_or_else(|w| w.to_string(), |f| format!("{f:.2}")))).collect();
            let _ = writeln!(zero, "{} cut {}: FFO a share of T+1 to T+3: {}", cands[i].ticker, set.cut, later.join(" | "));
        }
    }
    counts_text(&mut s, &sets, &counts);
    s.push_str(&score_tables(&obs, limits, can));
    let _ = writeln!(s, "\nBASE YEARS WITH FFO A SHARE NOT ABOVE 0 (no forecast, not in the cells; information)\n{zero}");
    let _ = writeln!(s, "LIMITS");
    let _ = writeln!(s, "  - The lists hold the names of today (survivor bias); the template is that of the date of the cut.");
    let _ = writeln!(s, "  - P1 and P2 have one common draw for each year. P3 and P4 use windows of 3 years that overlap: about 3 independent periods. A pass is weak evidence.");
    Ok(s)
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

/// `fa dcf pit --template reit ...`.
pub(super) fn command(repo: &Path, args: &[String]) -> R<()> {
    let o = super::auto_cli::Opts::parse(args, &["--template", "--cache", "--out", "--simulation", "--date"], &["--counts-only", "--simulate", "--score"])?;
    let steps = [o.flag("--counts-only"), o.flag("--simulate"), o.flag("--score")];
    if steps.iter().filter(|x| **x).count() != 1 {
        return Err(DcfError("--template reit needs exactly one of --counts-only, --simulate and --score".into()));
    }
    let cache = super::auto_cli::cache_dir(repo, &o);
    let tickers = universe_tickers();
    let text = if o.flag("--counts-only") {
        let date = o.get("--date").map_or_else(crate::market::today_iso, str::to_string);
        set_report(&cache, &tickers, &date)?
    } else if o.flag("--simulate") {
        simulate_report(&cache, &tickers, SIMULATIONS, BAND_PATHS, SEED)?
    } else {
        // the record of the simulation is necessary, and the guard of the blind years, both before any read of the store
        let file = o.get("--simulation").ok_or_else(|| DcfError("--score needs --simulation FILE: the recorded output of --simulate".into()))?;
        let record = std::fs::read_to_string(file).map_err(|x| DcfError(format!("--simulation {file}: {x}")))?;
        let (limits, can) = parse_simulation(&record)?;
        super::blind::guard_scored_years("fa dcf pit --template reit --score", Some(FIRST_CUT), Some(*CUTS_T1.end()))?;
        score_report(&cache, &tickers, &limits, can, SCORE_PATHS, SEED)?
    };
    print!("{text}");
    if let Some(path) = o.get("--out") {
        std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}
