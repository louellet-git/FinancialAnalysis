//! The test of the insurer model, `fa dcf pit --template insurer` (design
//! `analysis/priors/insurer_value_model_design_2026-12-23.md`; sections 10 and 11 win). Three separate steps:
//! - `--counts-only`: the set and the numbers of observations.
//! - `--simulate`: the strength of the test, with the model as the truth. It uses the numbers of the class at the first cut
//!   (facts filed on or before 30 June 2015) and the COUNTS of the cells. No value of a test year goes into it:
//!   `simulate_power` takes `InsurerClass` and `Counts` only, and `Counts` holds no number of a company (`cell_counts`).
//! - `--score --simulation FILE`: the score against the outcomes, with the limits that the simulation record fixed.
//!
//! The date of a cut `T`: facts filed on or before 30 June of `T+1`. An outcome of year `t` and its opening equity come from
//! the first 10-K that reports year `t` (`outcomes`). The price is never read.

use super::auto::*;
use super::auto_insurer::*;
use super::auto_utility::{gap_days, roe_years_in};
use super::auto_utility_cli::Cell;
use super::excess_return::Excess;
use super::nprandom::Pcg64;
use super::stats::{median, percentile, sorted_copy};
use super::DcfError;
use mapcheck::facts::{CompanyFacts, Forms};
use mapcheck::registry::{Registry, Tag};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The cuts of the cells at T+1 and at T+3 (section 10, point 3).
pub const CUTS_T1: std::ops::RangeInclusive<i32> = 2014..=2024;
pub const CUTS_T3: std::ops::RangeInclusive<i32> = 2014..=2022;
pub const FIRST_CUT: i32 = 2014;
/// The fiscal years with a row that a company needs at a cut.
pub const NEED_YEARS: usize = 5;
pub const HORIZONS: usize = 3;
pub const SEED: u64 = 7;
pub const SIMULATIONS: usize = 1000;
/// The paths of the band of the simulation, and of the band of the score.
pub const BAND_PATHS: usize = 200_000;
pub const SCORE_PATHS: usize = 2000;

/// The four pass cells: name, horizon, the last cut, and `true` for the equity quantity.
pub const CELLS: [(&str, usize, i32, bool); 4] = [("P1", 1, 2024, false), ("P2", 1, 2024, true), ("P3", 3, 2022, false), ("P4", 3, 2022, true)];
/// The measures of a cell, in percent.
pub const MEASURES: [&str; 4] = ["inside", "below", "above", "below50"];
/// `[cell][measure]` = (low, high), in percent, both included.
pub type Limits = [[(f64, f64); 4]; 4];
/// Inside P10-P90 75 to 85, each tail 5 to 15, below P50 40 to 60 (section 11, point 1).
pub const DESIGN_LIMITS: Limits = [[(75.0, 85.0), (5.0, 15.0), (5.0, 15.0), (40.0, 60.0)]; 4];
/// The cap of the one widening (section 11, point 2).
pub const CAP_LIMITS: Limits = [[(70.0, 90.0), (3.0, 20.0), (3.0, 20.0), (35.0, 65.0)]; 4];
/// The models of the simulation: the correct one and the four wrong ones (section 11, point 3).
pub const MODELS: [&str; 5] = ["correct model", "band 1.5 times too wide", "band 1.5 times too narrow", "median 0.3 sd too high", "median 0.3 sd too low"];

/// The groups of the information rows (the table of the data study; no rule).
const GROUPS: [(&str, &str); 4] = [
    ("property", "ACGL AFG AIG ALL AXS CB CINF CNA HIG KNSL KMPR MKL PGR RLI SIGI THG TRV WRB SAFT UVE HCI UFCS HMN PLMR SKWD BOW ASIC SLDE LMND WTM ORI"),
    ("life", "BHF CNO FG GL JXN LNC MET PRI PRU RGA VOYA EQH CRBG GNW AFL UNM PFG"),
    ("mortgage", "MTG NMIH RDN ESNT ACT AGO"),
    ("reinsurers", "RNR EG SPNT HG"),
];

fn group_of(ticker: &str) -> &'static str {
    GROUPS.iter().find(|(_, t)| t.split_whitespace().any(|x| x == ticker)).map_or("other", |g| g.0)
}

/// The label year of a fiscal year end (the calendar year of the middle of the year).
fn label(end: &str) -> i32 {
    super::backtest::add_days(end, -182).get(..4).and_then(|x| x.parse().ok()).unwrap_or(0)
}

/// The date of a cut.
pub fn cut_date(cut: i32) -> String {
    format!("{}-06-30", cut + 1)
}

// ---------------------------------------------------------------------------------------------
// The data of a cut (facts filed on or before the date of the cut)
// ---------------------------------------------------------------------------------------------

/// A company that can be in the set.
pub struct Candidate {
    pub ticker: String,
    pub sic: Option<u32>,
    pub facts: CompanyFacts,
}

pub fn load(cache: &Path) -> Vec<Candidate> {
    insurer_tickers().par_iter().filter_map(|t| candidate_facts(cache, t).map(|facts| Candidate { ticker: t.clone(), sic: super::auto_bank::sic_of(cache, t), facts })).collect()
}

/// The set of one cut.
pub struct CutSet {
    pub cut: i32,
    /// The members: (index of the candidate, rows).
    pub members: Vec<(usize, Vec<InsurerYear>)>,
    /// The members with a base year at the cut: indexes into `members`.
    pub bases: Vec<usize>,
}

/// The set on the date of the cut: template of that date and SIC code of today. A base year: `NEED_YEARS` rows or more, the
/// latest fiscal year of the facts is the year of the cut and has a row, and `B` is above 0.
pub fn cut_set(registry: &Registry, cands: &[Candidate], cut: i32) -> CutSet {
    let date = cut_date(cut);
    let found: Vec<(usize, View)> = cands.par_iter().enumerate().filter_map(|(i, c)| view(registry, &c.facts, Some(&date)).filter(|v| set_rule(v.template, c.sic).is_ok()).map(|v| (i, v))).collect();
    let (mut members, mut bases) = (Vec::new(), Vec::new());
    for (i, v) in found {
        let base = v.years.len() >= NEED_YEARS && label(&v.last_end) == cut && v.years.last().is_some_and(|r| r.y.end == v.last_end && r.y.equity_common.is_some_and(|b| b > 0.0));
        if base {
            bases.push(members.len());
        }
        members.push((i, v.years));
    }
    CutSet { cut, members, bases }
}

impl CutSet {
    pub fn class(&self, cands: &[Candidate]) -> Option<InsurerClass> {
        insurer_class(&self.members.iter().map(|(i, y)| (cands[*i].ticker.clone(), y.clone())).collect::<Vec<_>>())
    }
}

// ---------------------------------------------------------------------------------------------
// The outcomes (the values of the test years). Read by the score only.
// ---------------------------------------------------------------------------------------------

/// The outcome of one fiscal year, all from the first 10-K that reports the year.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// Net income to common.
    pub income: f64,
    /// Net income to common - dividends to common - buybacks: the change of `B*`.
    pub flow: f64,
    /// `B` at the start (above 0) and at the end.
    pub b_open: f64,
    pub b_close: f64,
    pub aoci_open: f64,
    pub aoci_close: f64,
}

/// By label year: the outcome, or why there is none. A year with no 10-K has no entry.
pub type Outcomes = BTreeMap<i32, Result<Outcome, &'static str>>;

pub const NO_10K: &str = "no 10-K for a later year";
pub const NO_ROW: &str = "a later year has no equity or AOCI";
pub const NO_OPEN: &str = "no year before in sequence, or equity at the start not above 0";
pub const NO_INCOME: &str = "a later year has no net income";

/// The filing date of the first 10-K that reports the fiscal year that ends on `end`.
fn first_filing(registry: &Registry, facts: &CompanyFacts, end: &str) -> Option<String> {
    registry.anchors.iter().flat_map(|a| facts.entries(a, "USD")).filter(|f| f.end == end && Forms::Annual.has(f.form.as_deref())).filter_map(|f| f.filed.clone()).min()
}

pub fn outcomes(registry: &Registry, facts: &CompanyFacts) -> Outcomes {
    let mut out = Outcomes::new();
    for end in mapcheck::facts::period_ends(facts, &registry.anchors, Forms::Annual, None) {
        let Some(filed) = first_filing(registry, facts, &end) else { continue };
        let Some(v) = view(registry, facts, Some(&filed)) else { continue };
        let one = || -> Result<Outcome, &'static str> {
            let i = v.years.iter().position(|r| r.y.end == end).ok_or(NO_ROW)?;
            let before = i.checked_sub(1).map(|j| &v.years[j]).filter(|p| gap_days(&p.y.end, &end).is_some_and(|g| (350..=380).contains(&g))).ok_or(NO_OPEN)?;
            let (row, b_open) = (&v.years[i], before.y.equity_common.filter(|b| *b > 0.0).ok_or(NO_OPEN)?);
            let income = row.y.net_income_common.ok_or(NO_INCOME)?;
            Ok(Outcome { income, flow: income - row.y.dividends.unwrap_or(0.0) - row.y.buybacks.unwrap_or(0.0), b_open, b_close: row.y.equity_common.ok_or(NO_ROW)?, aoci_open: before.aoci, aoci_close: row.aoci })
        };
        out.insert(label(&end), one());
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The counts (all that the simulation gets from the test years)
// ---------------------------------------------------------------------------------------------

/// One base year: which outcomes exist. No value.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseCount {
    pub company: usize,
    pub cut: i32,
    /// An outcome for the ROE of T+h, and for `B*(T+h)` (all years up to T+h).
    pub roe: [bool; HORIZONS],
    pub growth: [bool; HORIZONS],
    /// Why `growth` is false.
    pub why: [Option<&'static str>; HORIZONS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    pub companies: usize,
    pub bases: Vec<BaseCount>,
}

impl BaseCount {
    fn new(company: usize, cut: i32, outcomes: &Outcomes) -> BaseCount {
        let mut b = BaseCount { company, cut, roe: [false; HORIZONS], growth: [false; HORIZONS], why: [None; HORIZONS] };
        let mut why = None;
        for h in 0..HORIZONS {
            let o = outcomes.get(&(cut + 1 + h as i32));
            b.roe[h] = matches!(o, Some(Ok(_)));
            why = why.or(match o {
                None => Some(NO_10K),
                Some(Err(x)) => Some(*x),
                Some(Ok(_)) => None,
            });
            b.growth[h] = why.is_none();
            b.why[h] = why;
        }
        b
    }

    fn in_cell(&self, cell: usize) -> bool {
        let (_, h, last, equity) = CELLS[cell];
        self.cut <= last && if equity { self.growth[h - 1] } else { self.roe[h - 1] }
    }
}

/// The ONLY door from the test years to the simulation: the outcomes are read here, and only their presence leaves.
pub fn cell_counts(registry: &Registry, cands: &[Candidate], sets: &[CutSet]) -> Counts {
    let used: std::collections::BTreeSet<usize> = sets.iter().flat_map(|s| s.bases.iter().map(|&m| s.members[m].0)).collect();
    let found: BTreeMap<usize, Outcomes> = used.par_iter().map(|&i| (i, outcomes(registry, &cands[i].facts))).collect();
    let bases = sets.iter().flat_map(|s| s.bases.iter().map(|&m| (s.members[m].0, s.cut))).map(|(i, cut)| BaseCount::new(i, cut, &found[&i])).collect();
    Counts { companies: cands.len(), bases }
}

// ---------------------------------------------------------------------------------------------
// The simulation
// ---------------------------------------------------------------------------------------------

/// The correlation inside a year by the one-way random-effects estimator (analysis of variance), cut to 0 to 0.5. 0 with
/// fewer than 2 years or no degree of freedom inside the years.
pub fn common_part(values: &[(i32, f64)]) -> f64 {
    let mut groups: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    for &(y, x) in values {
        groups.entry(y).or_default().push(x);
    }
    let (k, n) = (groups.len(), values.len());
    if k < 2 || n <= k {
        return 0.0;
    }
    let grand = values.iter().map(|v| v.1).sum::<f64>() / n as f64;
    let (mut between, mut within, mut squares) = (0.0, 0.0, 0.0);
    for g in groups.values() {
        let m = g.iter().sum::<f64>() / g.len() as f64;
        between += g.len() as f64 * (m - grand) * (m - grand);
        within += g.iter().map(|x| (x - m) * (x - m)).sum::<f64>();
        squares += (g.len() * g.len()) as f64;
    }
    let (msb, msw) = (between / (k - 1) as f64, within / (n - k) as f64);
    let n0 = (n as f64 - squares / n as f64) / (k - 1) as f64;
    let denominator = msb + (n0 - 1.0) * msw;
    if denominator > 0.0 {
        ((msb - msw) / denominator).clamp(0.0, 0.5)
    } else {
        0.0
    }
}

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

    /// The band of the wrong model `m` (`MODELS`).
    pub fn wrong(&self, m: usize) -> [f64; 3] {
        let [a, b, c] = self.q;
        match m {
            1 => [b + 1.5 * (a - b), b, b + 1.5 * (c - b)],
            2 => [b + (a - b) / 1.5, b, b + (c - b) / 1.5],
            3 => [a + 0.3 * self.sd, b + 0.3 * self.sd, c + 0.3 * self.sd],
            4 => [a - 0.3 * self.sd, b - 0.3 * self.sd, c - 0.3 * self.sd],
            _ => self.q,
        }
    }
}

/// The shares of a cell in percent, in the sequence of `MEASURES`.
fn shares(c: &Cell) -> [f64; 4] {
    let p = |x: usize| x as f64 / c.n.max(1) as f64 * 100.0;
    [p(c.inside), p(c.below), p(c.above), p(c.below_p50)]
}

/// `[model][cell][measure]` of one simulation.
pub type Draw = [[[f64; 4]; 4]; 5];

/// The simulation of the four cells with the model as the truth. It gets the numbers of the class at the first cut and the
/// counts; it gets no value of a company.
///
/// The company of the simulation is one generic company (ROE start and long run = the class mean ROE, payout yield = the
/// class median): the band of the ROE does not depend on these numbers, and the band of the equity depends on them little.
/// The common part: a Gaussian copula on the draw from the pool (sorted by `e`): `z = sqrt(rho) f(year) + sqrt(1 - rho)
/// eps(company, year)`, the pair at the quantile of `z`. The marginal distribution is the pool. One true path serves all
/// five models and all cuts that hold its calendar years.
pub fn simulate_power(class: &InsurerClass, counts: &Counts, rho: f64, sims: usize, band_paths: usize, seed: u64) -> Vec<Draw> {
    let (mu, phi, d) = (class.mean_roe, class.base.phi, class.d_median);
    let ex = Excess { b0: 1.0, r0: mu, mu, phi, sigma: 0.0, sigma_x: 0.0, payout: 0.0, payout_yield: Some(d), k: 0.1, g_cap: 0.0, years: HORIZONS };
    let paths = ex.shocked_paths_pool(&class.pool, band_paths, seed);
    let bands: Vec<[Band; 2]> = (0..HORIZONS).map(|h| [Band::of(&paths.iter().map(|p| p.0[h]).collect::<Vec<_>>()), Band::of(&paths.iter().map(|p| p.1[h + 1] - 1.0).collect::<Vec<_>>())]).collect();
    let mut pool = class.pool.clone();
    pool.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let first_year = FIRST_CUT + 1;
    let years = (*CUTS_T1.end() + HORIZONS as i32 - first_year + 1) as usize;
    let mut rng = Pcg64::new(seed.wrapping_add(1));
    (0..sims)
        .map(|_| {
            let common: Vec<f64> = (0..years).map(|_| rng.standard_normal()).collect();
            let pairs: Vec<(f64, f64)> = (0..counts.companies * years)
                .map(|i| {
                    let z = rho.sqrt() * common[i % years] + (1.0 - rho).sqrt() * rng.standard_normal();
                    pool[((crate::trading::pricing::norm_cdf(z) * pool.len() as f64) as usize).min(pool.len() - 1)]
                })
                .collect();
            let mut cells = [[Cell::default(); 4]; 5];
            for base in &counts.bases {
                let start = (base.cut + 1 - first_year) as usize;
                let (mut r, mut b) = (mu, 1.0);
                let mut truth = [[0.0; 2]; HORIZONS];
                for (j, t) in truth.iter_mut().enumerate() {
                    let (e, u) = pairs[base.company * years + (start + j).min(years - 1)];
                    r = mu + phi * (r - mu) + e;
                    b *= 1.0 + r - (d + u).max(0.0);
                    *t = [r, b - 1.0];
                }
                for (c, &(_, h, _, equity)) in CELLS.iter().enumerate() {
                    if base.in_cell(c) {
                        let q = usize::from(equity);
                        for (m, cell) in cells.iter_mut().enumerate() {
                            cell[c].add(truth[h - 1][q], bands[h - 1][q].wrong(m));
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

/// The one widening (section 11, point 2): each limit goes to the 90% range when the range is wider than the design limit,
/// and not past the cap. A limit does not get narrower.
pub fn widen(range: &Limits) -> Limits {
    let mut out = DESIGN_LIMITS;
    for c in 0..4 {
        for x in 0..4 {
            let (design, cap, r) = (DESIGN_LIMITS[c][x], CAP_LIMITS[c][x], range[c][x]);
            // two decimals, the form of the record: the score reads the same numbers as the decision here
            out[c][x] = ((design.0.min(r.0).max(cap.0) * 100.0).floor() / 100.0, (design.1.max(r.1).min(cap.1) * 100.0).ceil() / 100.0);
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

fn counts_text(s: &mut String, sets: &[CutSet], counts: &Counts) {
    let _ = writeln!(s, "\nSET AT EACH CUT (cut: members, base years): {}", sets.iter().map(|x| format!("{}: {}, {}", x.cut, x.members.len(), x.bases.len())).collect::<Vec<_>>().join("; "));
    let _ = writeln!(s, "\nCOMPANY-YEARS OF THE PASS CELLS (cell: total; by cut)");
    for (c, &(name, h, last, equity)) in CELLS.iter().enumerate() {
        let by_cut: Vec<String> = (FIRST_CUT..=last).map(|cut| format!("{cut}: {}", counts.bases.iter().filter(|b| b.cut == cut && b.in_cell(c)).count())).collect();
        let companies: std::collections::BTreeSet<usize> = counts.bases.iter().filter(|b| b.in_cell(c)).map(|b| b.company).collect();
        let _ = writeln!(s, "COUNT {name} ({} at T+{h}): {} company-years of {} companies; {}", if equity { "B*(T+h)/B(T)" } else { "ROE" }, counts.bases.iter().filter(|b| b.in_cell(c)).count(), companies.len(), by_cut.join(", "));
    }
    let _ = writeln!(s, "\nBASE YEARS WITH NO OUTCOME, by reason (share of the base years of the cuts of the horizon)");
    for (h, last) in [(1usize, *CUTS_T1.end()), (3, *CUTS_T3.end())] {
        let all: Vec<&BaseCount> = counts.bases.iter().filter(|b| b.cut <= last).collect();
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        for b in &all {
            if let Some(w) = b.why[h - 1] {
                *why.entry(w).or_default() += 1;
            }
        }
        let p = |n: usize| n as f64 / all.len().max(1) as f64 * 100.0;
        let total: usize = why.values().sum();
        let _ = writeln!(s, "  T+{h}: {total} of {} ({:.1}%){}", all.len(), p(total), why.iter().map(|(w, n)| format!("; {w}: {n} ({:.1}%)", p(*n))).collect::<String>());
    }
}

fn limits_line(name: &str, l: &[(f64, f64); 4]) -> String {
    format!("LIMIT {name}{}", MEASURES.iter().zip(l).map(|(m, (lo, hi))| format!(" {m} {lo:.2} {hi:.2}")).collect::<String>())
}

/// The text of `--simulate` from the first-cut class and the counts.
pub fn simulation_text(class: &InsurerClass, counts: &Counts, sims: usize, band_paths: usize, seed: u64) -> String {
    let past: Vec<(i32, f64)> = class.standardized.iter().copied().filter(|v| v.0 <= FIRST_CUT).collect();
    let rho = common_part(&past);
    let years: std::collections::BTreeSet<i32> = past.iter().map(|v| v.0).collect();
    let draws = simulate_power(class, counts, rho, sims, band_paths, seed);
    let (limits, can) = decide(&draws);
    let range = ranges(&draws);
    let mut s = String::new();
    let _ = writeln!(s, "\nCLASS NUMBERS AT THE FIRST CUT (facts filed on or before {}): {}", cut_date(FIRST_CUT), class.text());
    let _ = writeln!(s, "COMMON PART: correlation inside a year of the standardized ROE residuals = {rho:.4} ({} residuals, years {:?}; one-way random effects, cut to 0 to 0.5)", past.len(), years);
    let _ = writeln!(s, "\nCENTRAL 90% RANGE OF THE CORRECT MODEL, percent (cell: inside | below P10 | above P90 | below P50)");
    for (c, cell) in CELLS.iter().enumerate() {
        let _ = writeln!(s, "  {}: {}", cell.0, range[c].iter().map(|(a, b)| format!("{a:.1} to {b:.1}")).collect::<Vec<_>>().join(" | "));
    }
    let halves = [(rho * 0.5).min(0.5), (rho * 2.0).min(0.5)];
    let others: Vec<Vec<Draw>> = halves.iter().map(|&r| simulate_power(class, counts, r, sims, band_paths, seed)).collect();
    let _ = writeln!(s, "\nCHANCE TO PASS THE FOUR COVERAGE CELLS TOGETHER, percent of {sims} simulations");
    let _ = writeln!(s, "  model | design limits | fixed limits | fixed limits, rho {:.4} (0.5x) | fixed limits, rho {:.4} (2x, not above 0.5)", halves[0], halves[1]);
    for (m, name) in MODELS.iter().enumerate() {
        let _ = writeln!(s, "  {name} | {:.1} | {:.1} | {:.1} | {:.1}", chance(&draws, m, &DESIGN_LIMITS), chance(&draws, m, &limits), chance(&others[0], m, &limits), chance(&others[1], m, &limits));
    }
    let widened = limits != DESIGN_LIMITS;
    let _ = writeln!(s, "\nTHE LIMITS: {}", if widened { "widened one time (a correct model passes fewer than 50% at the design limits)" } else { "the design limits (a correct model passes 50% or more)" });
    for (c, cell) in CELLS.iter().enumerate() {
        let _ = writeln!(s, "{}", limits_line(cell.0, &limits[c]));
    }
    let _ = writeln!(s, "WEAK EVIDENCE in each case: P1 and P2 have one common draw for each year; P3 and P4 use windows of 3 years that overlap (about 3 independent periods); the lists hold the names of today.");
    let _ = writeln!(s, "DECIDES {} (yes: a correct model passes 50% or more and each wrong model 20% or less at the fixed limits; no: the model is a labelled screen with any score)", if can { "yes" } else { "no" });
    s
}

/// `--simulate`: the record, the counts and the simulation. The values that it reads are those filed on or before the date of
/// the first cut (the class) and, inside `cell_counts` only, the presence of the outcomes.
pub fn simulate_report(cache: &Path, sims: usize, band_paths: usize, seed: u64) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let cands = load(cache);
    let sets: Vec<CutSet> = CUTS_T1.map(|cut| cut_set(&registry, &cands, cut)).collect();
    let class = sets[0].class(&cands).ok_or_else(|| DcfError(format!("no class numbers at the first cut {FIRST_CUT} (fewer than 25 companies with a pair of ROE values)")))?;
    let counts = cell_counts(&registry, &cands, &sets);
    let mut s = String::new();
    let _ = writeln!(s, "INSURER MODEL: SIMULATION OF THE STRENGTH OF THE TEST (design section 11). NO SCORE: no value of a test year is used.");
    let _ = writeln!(s, "RECORD command: fa dcf pit --template insurer --simulate --cache {}", cache.display());
    let _ = writeln!(s, "RECORD store commit: {}", store_commit(cache));
    let _ = writeln!(s, "RECORD seed: {seed}");
    let _ = writeln!(s, "RECORD simulations: {sims}; paths of the band: {band_paths}");
    let _ = writeln!(s, "RECORD code commit: (to add after the commit)");
    let _ = writeln!(s, "RECORD SHA-256 of the program: (to add after the commit)");
    let _ = writeln!(s, "RECORD runs of the simulation on the store: (to add; the page counts each run)");
    let _ = writeln!(s, "RECORD candidates (lists of today, SIC code of today, a tag of the template): {}", cands.len());
    counts_text(&mut s, &sets, &counts);
    let last = sets.last().expect("there is a cut");
    let _ = writeln!(s, "\nMEMBERS AT CUT {} ({}): {}", last.cut, last.members.len(), last.members.iter().map(|(i, _)| cands[*i].ticker.as_str()).collect::<Vec<_>>().join(" "));
    s.push_str(&simulation_text(&class, &counts, sims, band_paths, seed));
    Ok(s)
}

/// `--counts-only`.
pub fn counts_report(cache: &Path) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let cands = load(cache);
    let sets: Vec<CutSet> = CUTS_T1.map(|cut| cut_set(&registry, &cands, cut)).collect();
    let counts = cell_counts(&registry, &cands, &sets);
    let mut s = String::new();
    let _ = writeln!(s, "INSURER MODEL: COUNTS ONLY (no score, no simulation). Store commit {}. {} candidates.", store_commit(cache), cands.len());
    counts_text(&mut s, &sets, &counts);
    let _ = writeln!(s, "\nSIZE OF THE CLASS AT EACH CUT (cut: companies, pairs of ROE values, pairs (e, u) of the pool):");
    for set in &sets {
        let _ = writeln!(s, "  {}: {}", set.cut, set.class(&cands).map_or("no class numbers".into(), |c| format!("{}, {}, {}", c.base.companies, c.base.pairs, c.pool.len())));
    }
    for set in &sets {
        let _ = writeln!(s, "Members at cut {}: {}", set.cut, set.members.iter().map(|(i, _)| cands[*i].ticker.as_str()).collect::<Vec<_>>().join(" "));
    }
    Ok(s)
}

// ---------------------------------------------------------------------------------------------
// The score
// ---------------------------------------------------------------------------------------------

/// The limits and the decision of a recorded simulation.
pub fn parse_simulation(text: &str) -> R<(Limits, bool)> {
    let bad = |m: &str| DcfError(format!("--simulation: the file has no record of a simulation ({m})"));
    if !text.lines().any(|l| l.starts_with("RECORD seed:")) || !text.lines().any(|l| l.starts_with("RECORD store commit:")) {
        return Err(bad("no RECORD lines"));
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

/// One company-year of the score.
#[derive(Debug, Clone, PartialEq)]
pub struct Obs {
    pub ticker: String,
    pub cut: i32,
    pub h: usize,
    pub roe: Option<(f64, [f64; 3])>,
    /// `B*(T+h)/B(T) - 1`; the same with all of AOCI in the equity; the two against the band of the model.
    pub growth: Option<(f64, [f64; 3])>,
    pub with_aoci: Option<(f64, [f64; 3])>,
    pub last_roe: Option<f64>,
    pub class_median: f64,
}

/// The observations of one base year against its outcomes.
pub fn observe(ticker: &str, cut: i32, window: &[YearData], class: &InsurerClass, outcomes: &Outcomes, paths: usize, seed: u64) -> Vec<Obs> {
    let own = own_numbers(window, class);
    let Some(b0) = window.last().and_then(|y| y.equity_common).filter(|b| *b > 0.0) else { return Vec::new() };
    let ex = Excess { b0, r0: own.r0.unwrap_or(own.mu), mu: own.mu, phi: class.base.phi, sigma: class.base.sigma, sigma_x: 0.0, payout: 0.0, payout_yield: Some(own.d), k: 0.1, g_cap: 0.0, years: HORIZONS };
    let sim = ex.shocked_paths_pool(&class.pool, paths, seed);
    let last_roe = roe_years_in(window, (f64::NEG_INFINITY, f64::INFINITY)).last().and_then(|y| y.roe);
    let (mut flows, mut aoci_change, mut open) = (0.0, 0.0, None);
    let mut complete = true;
    (1..=HORIZONS)
        .map(|h| {
            let roe_band = Band::of(&sim.iter().map(|p| p.0[h - 1]).collect::<Vec<_>>()).q;
            let growth_band = Band::of(&sim.iter().map(|p| p.1[h] / p.1[0] - 1.0).collect::<Vec<_>>()).q;
            let o = outcomes.get(&(cut + h as i32)).and_then(|o| o.as_ref().ok());
            match o {
                Some(o) => {
                    flows += o.flow;
                    aoci_change += o.aoci_close - o.aoci_open;
                    open = open.or(Some((o.b_open, o.aoci_open)));
                }
                None => complete = false,
            }
            let base = open.filter(|_| complete);
            Obs {
                ticker: ticker.into(),
                cut,
                h,
                roe: o.map(|o| (o.income / o.b_open, roe_band)),
                growth: base.map(|(b, _)| (flows / b, growth_band)),
                with_aoci: base.filter(|(b, a)| b + a > 0.0).map(|(b, a)| ((flows + aoci_change) / (b + a), growth_band)),
                last_roe,
                class_median: class.base.median_roe,
            }
        })
        .collect()
}

/// One quantity of an observation: (the real value, P10, P50, P90 of the model).
type Quantity = fn(&Obs) -> Option<(f64, [f64; 3])>;

fn cell_of<'a>(obs: impl Iterator<Item = &'a Obs>, get: Quantity) -> Cell {
    let mut c = Cell::default();
    for (real, q) in obs.filter_map(get) {
        c.add(real, q);
    }
    c
}

fn row(s: &mut String, name: &str, c: &Cell, verdict: &str) {
    let v = shares(c);
    let _ = writeln!(s, "{name} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {verdict}", c.n, v[1], v[0], v[2], v[3]);
}

const HEADER: &str = "quantity | company-years | below P10 % | inside P10-P90 % | above P90 % | below P50 % | verdict";

/// The score tables of a set of observations with the fixed limits.
pub fn score_tables(obs: &[Obs], limits: &Limits, can: bool) -> String {
    let mut s = String::new();
    let in_cell = |c: usize| {
        let (_, h, last, _) = CELLS[c];
        obs.iter().filter(move |o| o.h == h && o.cut <= last)
    };
    let _ = writeln!(s, "\nPASS CELLS (limits of the simulation record)\n{HEADER}");
    let mut passed = [false; 4];
    for (c, &(name, h, last, equity)) in CELLS.iter().enumerate() {
        let get: Quantity = if equity { |o| o.growth } else { |o| o.roe };
        let cell = cell_of(in_cell(c), get);
        passed[c] = cell.n > 0 && shares(&cell).iter().zip(limits[c]).all(|(x, l)| within(*x, l));
        let quantity = if equity { "B*(T+h)/B(T)" } else { "ROE" };
        row(&mut s, &format!("{name} {quantity} T+{h}, cuts {FIRST_CUT} to {last}"), &cell, if passed[c] { "pass" } else { "FAIL" });
        if equity {
            row(&mut s, &format!("{name} the same with all of AOCI in the equity (information only)"), &cell_of(in_cell(c), |o| o.with_aoci), "none");
        }
    }
    let _ = writeln!(s, "  P2 and P4 use the base without AOCI: they CANNOT show the loss from a rise of the interest rates, which is the largest risk of an insurer.");
    let _ = writeln!(s, "\nC5 (mean absolute error of the ROE, points) | company-years | median of the model | last ROE | class median | verdict");
    let mut use_ok = true;
    for c in [0usize, 2] {
        let v: Vec<(f64, f64, f64, f64)> = in_cell(c).filter_map(|o| o.roe.zip(o.last_roe).map(|((real, q), last)| ((q[1] - real).abs(), (last - real).abs(), (o.class_median - real).abs(), real))).collect();
        let mean = |f: fn(&(f64, f64, f64, f64)) -> f64| v.iter().map(f).sum::<f64>() / v.len().max(1) as f64 * 100.0;
        let (model, last, class) = (mean(|x| x.0), mean(|x| x.1), mean(|x| x.2));
        let ok = !v.is_empty() && model < last && model < class;
        use_ok &= ok;
        let _ = writeln!(s, "C5 in {} | {} | {model:.2} | {last:.2} | {class:.2} | {}", CELLS[c].0, v.len(), if ok { "pass" } else { "FAIL" });
    }
    let all = passed.iter().all(|x| *x) && use_ok && can;
    let _ = writeln!(s, "\nRESULT: coverage {}; C5 {}; the simulation says that the test {} decide. {}", if passed.iter().all(|x| *x) { "pass" } else { "FAIL" }, if use_ok { "pass" } else { "FAIL" }, if can { "can" } else { "CANNOT" }, if all { "All rules pass: Quality and Risk decides the label." } else { "The model is a labelled screen, not for a decision, off by default." });

    let _ = writeln!(s, "\nINFORMATION ROWS, no pass rule\n{HEADER}");
    let both = |s: &mut String, name: &str, keep: &dyn Fn(&Obs) -> bool| {
        row(s, &format!("{name}, ROE"), &cell_of(obs.iter().filter(|o| keep(o)), |o| o.roe), "none");
        row(s, &format!("{name}, B*"), &cell_of(obs.iter().filter(|o| keep(o)), |o| o.growth), "none");
    };
    for h in 1..=HORIZONS {
        both(&mut s, &format!("all cuts, T+{h}"), &|o| o.h == h);
    }
    both(&mut s, "R2: cut 2017, T+1 to T+3", &|o| o.cut == 2017);
    both(&mut s, "R3: cut 2020, T+1 to T+3", &|o| o.cut == 2020);
    for cut in CUTS_T1 {
        both(&mut s, &format!("cut {cut}, T+1"), &|o| o.cut == cut && o.h == 1);
    }
    for (group, _) in GROUPS.iter().chain([("other", "")].iter()) {
        for &(name, h, last, _) in [CELLS[0], CELLS[2]].iter() {
            both(&mut s, &format!("{group}, T+{h} (the cuts of {name})"), &|o| group_of(&o.ticker) == *group && o.h == h && o.cut <= last);
        }
    }
    let _ = writeln!(s, "\nCHANGE OF BASIS OF 2023 (long-duration contracts): P4 of the cuts 2020 to 2022, whose outcomes reach 2023 to 2025 (information only)\n{HEADER}");
    both(&mut s, "cuts 2020 to 2022, T+3", &|o| o.h == 3 && (2020..=2022).contains(&o.cut));
    s
}

/// The tag of a part of AOCI that is not the securities part (information table only; no model reads it).
const OTHER_PARTS: [&str; 2] = ["AccumulatedOtherComprehensiveIncomeLossForeignCurrencyTranslationAdjustmentNetOfTax", "AccumulatedOtherComprehensiveIncomeLossDefinedBenefitPensionAndOtherPostretirementPlansNetOfTax"];

/// The information tables of the equity: the yearly change with AOCI and without, the change of basis of 2023, and the part of
/// AOCI that is not from securities.
pub fn equity_tables(all: &[(String, Outcomes)], other: &[(String, i32, f64)]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "\nCHANGE OF THE EQUITY IN A YEAR, median over the companies (percent of the equity at the start; information only; 2022 is the year of the rate rise)\nyear | companies | equity with AOCI | B (without AOCI)");
    let years: std::collections::BTreeSet<i32> = all.iter().flat_map(|(_, o)| o.keys().copied()).collect();
    for year in years {
        let v: Vec<(f64, f64)> = all.iter().filter_map(|(_, o)| o.get(&year)?.as_ref().ok()).filter(|o| o.b_open + o.aoci_open > 0.0).map(|o| ((o.b_close + o.aoci_close) / (o.b_open + o.aoci_open) - 1.0, o.b_close / o.b_open - 1.0)).collect();
        let m = |f: fn(&(f64, f64)) -> f64| median(&v.iter().map(f).collect::<Vec<_>>()).unwrap_or(f64::NAN) * 100.0;
        let _ = writeln!(s, "{year}{} | {} | {:.1} | {:.1}", if year == 2022 { " (rate rise)" } else { "" }, v.len(), m(|x| x.0), m(|x| x.1));
    }
    let _ = writeln!(s, "\nCHANGE OF BASIS OF 2023: B at the end of 2022 as first filed (10-K of 2022) and as filed again (10-K of 2023)\nticker | first filed, billions | filed again, billions | change %");
    let restated: Vec<(&str, f64, f64)> = all.iter().filter_map(|(t, o)| Some((t.as_str(), o.get(&2022)?.as_ref().ok()?.b_close, o.get(&2023)?.as_ref().ok()?.b_open))).collect();
    let large = restated.iter().filter(|(_, a, b)| (b / a - 1.0).abs() > 0.02).count();
    for (t, a, b) in restated.iter().filter(|(_, a, b)| (b / a - 1.0).abs() > 0.02) {
        let _ = writeln!(s, "{t} | {:.2} | {:.2} | {:.1}", a / 1e9, b / 1e9, (b / a - 1.0) * 100.0);
    }
    let _ = writeln!(s, "{large} of {} companies changed by more than 2%.", restated.len());
    let _ = writeln!(s, "\nTHE PART OF AOCI THAT IS NOT FROM SECURITIES (currency + pension, where the tags of the parts exist; percent of the equity with AOCI)\nticker | year | percent");
    for (t, year, share) in other {
        let _ = writeln!(s, "{t} | {year} | {:.1}", share * 100.0);
    }
    s
}

/// (ticker, label year, share) of the two other parts of AOCI in the equity, for 2022 and the latest year. The tags of the
/// parts have no standard variable: this table reads them from the facts, and nothing else does.
fn other_parts(registry: &Registry, cands: &[(String, &CompanyFacts)]) -> Vec<(String, i32, f64)> {
    let mut out = Vec::new();
    for (ticker, facts) in cands {
        let ends = mapcheck::facts::period_ends(facts, &registry.anchors, Forms::Annual, None);
        let latest = ends.last().map(|e| label(e));
        for end in ends.iter().filter(|e| label(e) == 2022 || Some(label(e)) == latest) {
            let parts: Vec<f64> = OTHER_PARTS
                .iter()
                .filter_map(|name| {
                    let tag = Tag { full: format!("us-gaap/{name}"), namespace: "us-gaap".into(), name: (*name).into() };
                    mapcheck::facts::select_instant(facts.entries(&tag, "USD"), end, Forms::Annual).map(|x| x.value)
                })
                .collect();
            let equity = mapcheck::mapper::resolve_period_with(registry, facts, end, Forms::Annual, None).get(registry, "equity");
            if let Some(e) = equity.filter(|e| *e > 0.0 && !parts.is_empty()) {
                out.push((ticker.clone(), label(end), parts.iter().sum::<f64>() / e));
            }
        }
    }
    out
}

/// The text of `--score`. `limits` and `can` come from the recorded simulation.
pub fn score_report(cache: &Path, limits: &Limits, can: bool, paths: usize, seed: u64) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let cands = load(cache);
    let sets: Vec<CutSet> = CUTS_T1.map(|cut| cut_set(&registry, &cands, cut)).collect();
    let used: std::collections::BTreeSet<usize> = sets.iter().flat_map(|s| s.members.iter().map(|m| m.0)).collect();
    let found: BTreeMap<usize, Outcomes> = used.par_iter().map(|&i| (i, outcomes(&registry, &cands[i].facts))).collect();
    let counts = cell_counts(&registry, &cands, &sets);
    let mut obs = Vec::new();
    let mut s = String::new();
    let _ = writeln!(s, "INSURER MODEL: POINT-IN-TIME SCORE (design sections 10 and 11). Store commit {}, seed {seed}, {paths} paths.", store_commit(cache));
    for set in &sets {
        let Some(class) = set.class(&cands) else {
            let _ = writeln!(s, "cut {}: no class numbers, no observation", set.cut);
            continue;
        };
        let one: Vec<Vec<Obs>> = set
            .bases
            .par_iter()
            .map(|&m| {
                let (i, rows) = &set.members[m];
                observe(&cands[*i].ticker, set.cut, &window(rows), &class, &found[i], paths, seed)
            })
            .collect();
        obs.extend(one.into_iter().flatten());
    }
    counts_text(&mut s, &sets, &counts);
    s.push_str(&score_tables(&obs, limits, can));
    let all: Vec<(String, Outcomes)> = found.iter().map(|(i, o)| (cands[*i].ticker.clone(), o.clone())).collect();
    let facts: Vec<(String, &CompanyFacts)> = found.keys().map(|&i| (cands[i].ticker.clone(), &cands[i].facts)).collect();
    s.push_str(&equity_tables(&all, &other_parts(&registry, &facts)));
    let _ = writeln!(s, "\nLIMITS");
    let _ = writeln!(s, "  - The lists hold the names of today (survivor bias); the SIC code is the code of today; the template is that of the date of the cut.");
    let _ = writeln!(s, "  - P1 and P2 have one common draw for each year. P3 and P4 use windows of 3 years that overlap: about 3 independent periods.");
    let _ = writeln!(s, "  - A pass is weak evidence for these reasons.");
    Ok(s)
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

/// `fa dcf pit --template insurer ...`.
pub(super) fn command(repo: &Path, args: &[String]) -> R<()> {
    let o = super::auto_cli::Opts::parse(args, &["--template", "--cache", "--out", "--simulation"], &["--counts-only", "--simulate", "--score"])?;
    let steps = [o.flag("--counts-only"), o.flag("--simulate"), o.flag("--score")];
    if steps.iter().filter(|x| **x).count() != 1 {
        return Err(DcfError("--template insurer needs exactly one of --counts-only, --simulate and --score".into()));
    }
    let cache = super::auto_cli::cache_dir(repo, &o);
    let text = if o.flag("--counts-only") {
        counts_report(&cache)?
    } else if o.flag("--simulate") {
        simulate_report(&cache, SIMULATIONS, BAND_PATHS, SEED)?
    } else {
        // the record of the simulation is necessary, and the guard of the blind years, both before any read of the store
        let file = o.get("--simulation").ok_or_else(|| DcfError("--score needs --simulation FILE: the recorded output of --simulate".into()))?;
        let record = std::fs::read_to_string(file).map_err(|x| DcfError(format!("--simulation {file}: {x}")))?;
        let (limits, can) = parse_simulation(&record)?;
        super::blind::guard_scored_years("fa dcf pit --template insurer --score", Some(FIRST_CUT), Some(*CUTS_T1.end()))?;
        score_report(&cache, &limits, can, SCORE_PATHS, SEED)?
    };
    print!("{text}");
    if let Some(path) = o.get("--out") {
        std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}
