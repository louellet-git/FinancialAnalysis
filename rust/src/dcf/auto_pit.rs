//! The point-in-time test of the automatic model (ticket `T-20261119-dcf-auto-model`, part 3). `fa dcf pit`.
//!
//! For each company of the standard template and each fiscal year `T` that has 5 fiscal years in sequence up to `T`
//! and 3 after it (the rule of `calib_bands`), the automatic model is made from the data of the fiscal years up to
//! `T` only (`model_at`), and the P10, P50 and P90 of the revenue and of the free cash flow of `T+1` to `T+3` are
//! compared with the values that the company reported later.
//!
//! The free cash flow of the test is the one of the model (`fcff_of_rules`): `OCF - capex_total + (1 - t) (interest paid -
//! interest income) - SBC` with the default rules.
//!
//! Limits (they are printed with the result):
//! - The parameter table of the model was estimated on all years of the cache (also the years after `T`). The
//!   test is not out of sample. With `--cut YEAR` the table is estimated again from the years up to `YEAR` only, and
//!   only base years from `YEAR` on are used.
//! - The mapping takes, for a fiscal year, the value of the latest filing. A later restatement of a year before `T`
//!   enters the data of `T`. The effect is not measured.
//! - The companies are those that exist now (survivorship, see `docs/ARCHITECTURE.md`).
//! - The value is not tested here: `fa dcf returns` (`auto_returns.rs`) tests the P50 against the later returns.

use super::auto::*;
use super::auto_cli::load_table;
use super::calib_report::fade_cells;
use super::calibrate::{estimate_table, Ar1Params, FadeCell, ProcessTable, TableMeta, MARGIN_LIMIT};
use super::paths::{Mods, PathEngine, F_FCFF, F_REV};
use super::panel::{bucket, build_panel, clean_series, CompanyPanel, RuleCounts, BUCKET_LABELS};
use super::process::PathsSpec;
use super::stats::{median, percentile, sorted_copy};
use super::DcfError;
use mapcheck::checks::filer_template;
use mapcheck::facts::{period_ends, Forms};
use mapcheck::mapper::resolve_period_with;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

type R<T> = Result<T, DcfError>;

pub const HORIZON: usize = 3;
/// Fiscal years in sequence up to `T` that the test needs.
pub const NEED_BEFORE: usize = 5;

pub const USAGE: &str = "\
fa dcf pit [OPTIONS]
  Point-in-time test of the automatic model: for each company of the standard template and each fiscal year T with
  5 fiscal years up to T and 3 after, make the model from the data up to T only, and place the real revenue and free
  cash flow of T+1 to T+3 against the P10 to P90 band of the model. No network.
  --cache DIR      company facts (default <repo>/data/raw)
  --table FILE     parameter table (default analysis/priors/process_priors_2026-11-19.toml)
  --cut YEAR       estimate the table again from the years up to YEAR; use base years from YEAR on (out of sample)
  --base-to YEAR   score the base years up to YEAR only (with --cut: the years from the cut to YEAR; the table does not change)
  --paths N (2000) paths for each model         --seed S (7)
  --rules K=V,..   change a rule; each is a number (a flag is 0 or 1). The list: `fa dcf auto --help`
  --out FILE       write the text of the result to FILE
  --limit N        use the first N companies only (a quick check)
  --half H         use the companies of one half only: H = 0 or 1, the parity of the FNV-1a hash of the ticker (a fixed rule)
  --diag NAME      add a diagnosis after the table: `decline` (what follows a year of falling revenue), `nu` (the weight of the
                   table shock in the shock size of the margin, tested on the panel with the margin of the next year)
  --freeze FILE    score nothing: write the forecast of the LAST fiscal year of each company (P10, P50, P90 of the revenue
                   and the free cash flow of the 3 years after it) to FILE, for a score when the real values are filed
  --min-end DATE   with --freeze: only companies whose last fiscal year ends on or after DATE (default 2025-01-01)
  --template utility  test the utilities (template `utility`) instead of the standard template: the bands of the ROE and of
                   the growth of the book value for each share at T+1 to T+3 of the excess-return model, with the class numbers of the
                   utilities from the fiscal years up to --cut (needed); the other options of this test do not apply
  --template bank  the tests B3 and B4 of the bank model (the bands of the ROE and of B*, the error of the median ROE against the
                   last ROE and the class median); without --cut the cuts 2017 and 2020. --counts-only: the set and the number of
                   observations only, no score
  --template insurer  the test of the insurer model, in separate steps (design section 11): --counts-only (the set and the
                   numbers of observations), --simulate [--out FILE] (the strength of the test; it reads no value of a test
                   year), --score --simulation FILE (the score; FILE is the recorded output of --simulate). Also --cache, --out
  --template reit  the test of the REIT model, in separate steps (design section 8): --counts-only [--date DATE] (the set),
                   --simulate [--out FILE] (the strength of the test; it reads no value of a test year), --score --simulation
                   FILE (the score; FILE is the recorded output of --simulate). Also --cache, --out";

/// One base year of one company, with the model band and the real values.
#[derive(Debug, Clone, PartialEq)]
pub struct PitObs {
    pub ticker: String,
    pub year: i32,
    pub size: usize,
    pub base: f64,
    /// Growth of the base year (`None`: a jump left out, or no year before).
    pub g_last: Option<f64>,
    /// Range of the free cash flow margin over the last 5 years.
    pub margin_range: f64,
    pub has_jump: bool,
    /// The model year-1 growth mean and the company mean of the growth (the summary of the model).
    pub g_start: f64,
    pub g_mu: f64,
    /// Mean of `acquisitions_net_of_cash` / revenue over the last 5 years up to T (a missing value counts as 0).
    pub acq_past: f64,
    /// Mean of the same ratio over the 3 years after T (the real spend that the charge pays for; a measurement only).
    pub acq_next: f64,
    /// P10, P50, P90 of the revenue of T+1 to T+3.
    pub rev_q: [[f64; 3]; HORIZON],
    pub rev_act: [f64; HORIZON],
    pub fcff_q: [[f64; 3]; HORIZON],
    pub fcff_act: [Option<f64>; HORIZON],
    /// `acquisitions_net_of_cash` of T+1 to T+3 over the revenue of T (a missing value counts as 0). A diagnosis only.
    pub acq_act: [f64; HORIZON],
    /// The real free cash flow like for like with the model: less `f` times the real spend (the part that the model
    /// charges), not the whole spend. A diagnostic row; the row of record is `fcff_act`.
    pub fcff_act_ll: [Option<f64>; HORIZON],
    /// The model warns "large acquirer" (a year of the history with a spend above `LARGE_DEAL`).
    pub large_acquirer: bool,
    /// The model has no charge (f = 0: no spend in the history), so the like-for-like value adds back the whole later spend.
    pub no_charge: bool,
}

/// The free cash flow of a fiscal year as the model defines it.
pub fn fcff_of(y: &YearData, tax: f64) -> Option<f64> {
    Some(y.operating_cash_flow? - y.capex? + (1.0 - tax) * y.interest.unwrap_or(0.0) - y.sbc.map_or(0.0, f64::abs))
}

/// The free cash flow of a fiscal year as the model of `rules` defines it: `fcff_of`, less the after-tax interest income
/// (`no_interest_income`), less the cash paid for businesses (`acq_charge`), with no SBC cost when `sbc_cost` is off.
pub fn fcff_of_rules(y: &YearData, tax: f64, rules: &Rules) -> Option<f64> {
    let mut v = fcff_of(y, tax)?;
    if !rules.sbc_cost {
        v += y.sbc.map_or(0.0, f64::abs);
    }
    if rules.no_interest_income {
        v -= (1.0 - tax) * y.interest_income.unwrap_or(0.0);
    }
    if rules.acq_charge || rules.acq_f.is_some() || rules.acq_w {
        v -= y.acq_spend(rules.acq_second);
    }
    Some(v)
}

/// The model of a company at the end of a fiscal year, from the years up to and including `years[b]` only. Nothing of
/// the years after `b` enters (a test changes them and checks that the model is the same).
pub fn model_at(ticker: &str, years: &[YearData], b: usize, table: &ProcessTable, fade: &[FadeCell], rules: &Rules) -> Result<AutoModel, Refusal> {
    let inputs = AutoInputs { ticker: ticker.to_string(), template: "standard".into(), status: "PASS".into(), years: years[..=b].to_vec(), ..Default::default() };
    build(&inputs, table, fade, &Market::default(), rules, BuildOptions { valuation: false })
}

/// The base years of a company that the test uses: the index `b` in `years` and the label year of the fiscal year.
pub fn base_years(years: &[YearData]) -> Vec<(usize, i32, bool)> {
    let mut counts = RuleCounts::default();
    let rows = clean_series(raw_years(years), &mut counts);
    let idx_of = |end: &str| years.iter().position(|y| y.end == end);
    let mut out = Vec::new();
    for b in (NEED_BEFORE - 1)..rows.len().saturating_sub(HORIZON) {
        let lo = b + 1 - (NEED_BEFORE - 1);
        if !rows[lo..=b + HORIZON].iter().all(|r| r.prev_ok) {
            continue;
        }
        let has_jump = rows[lo..=b + HORIZON].iter().any(|r| r.jump);
        if let Some(i) = idx_of(&rows[b].end) {
            out.push((i, rows[b].year, has_jump));
        }
    }
    out
}

/// What a run of the test needs besides the data and the table.
pub struct PitParams<'a> {
    pub rules: &'a Rules,
    /// Paths of each model.
    pub paths: usize,
    pub seed: u64,
    /// Base years before this label year are not used (the out of sample test).
    pub min_year: Option<i32>,
    /// Base years after this label year are not used (`--base-to`). The table and the models do not change.
    pub max_year: Option<i32>,
}

/// All observations of one company.
pub fn company_observations(ticker: &str, years: &[YearData], table: &ProcessTable, fade: &[FadeCell], p: &PitParams) -> Vec<PitObs> {
    let mut counts = RuleCounts::default();
    let rows = clean_series(raw_years(years), &mut counts);
    let mut out = Vec::new();
    for (b, year, has_jump) in base_years(years) {
        if p.min_year.is_some_and(|m| year < m) || p.max_year.is_some_and(|m| year > m) {
            continue;
        }
        let Ok(model) = model_at(ticker, years, b, table, fade, p.rules) else { continue };
        let Ok(mut spec) = PathsSpec::from_toml(&model.toml) else { continue };
        spec.projection_years = HORIZON;
        let Ok(eng) = PathEngine::new(&spec) else { continue };
        let Ok(sim) = eng.simulate_one_thread(p.paths, p.seed, &Mods::default(), true) else { continue };
        let q = |t: usize, f: usize| -> [f64; 3] {
            let s = sorted_copy(&sim.column(t, f));
            [percentile(&s, 10.0), percentile(&s, 50.0), percentile(&s, 90.0)]
        };
        // the later years: the years after `b` in sequence
        let later: Vec<&YearData> = years[b + 1..].iter().take(HORIZON).collect();
        if later.len() < HORIZON {
            continue;
        }
        let tax = model.summary.tax;
        let mut obs = PitObs {
            ticker: ticker.to_string(),
            year,
            size: bucket(model.summary.base_revenue),
            base: model.summary.base_revenue,
            g_last: None,
            margin_range: 0.0,
            has_jump,
            g_start: model.summary.growth_start,
            g_mu: model.summary.growth_company_mean,
            acq_past: years[..=b].iter().rev().take(5).map(|y| y.acq_spend(p.rules.acq_second) / y.revenue.filter(|r| *r > 0.0).unwrap_or(f64::INFINITY)).sum::<f64>() / years[..=b].iter().rev().take(5).count() as f64,
            acq_next: later.iter().map(|y| y.acq_spend(p.rules.acq_second) / y.revenue.filter(|r| *r > 0.0).unwrap_or(f64::INFINITY)).sum::<f64>() / later.len() as f64,
            rev_q: [[0.0; 3]; HORIZON],
            rev_act: [0.0; HORIZON],
            fcff_q: [[0.0; 3]; HORIZON],
            fcff_act: [None; HORIZON],
            acq_act: [0.0; HORIZON],
            fcff_act_ll: [None; HORIZON],
            large_acquirer: model.warnings.iter().any(|w| w.starts_with("large acquirer")),
            no_charge: model.summary.acq_share == 0.0,
        };
        let mut ok = true;
        for (h, year_h) in later.iter().enumerate() {
            obs.rev_q[h] = q(h, F_REV);
            obs.fcff_q[h] = q(h, F_FCFF);
            match year_h.revenue {
                Some(r) => obs.rev_act[h] = r,
                None => ok = false,
            }
            obs.fcff_act[h] = fcff_of_rules(year_h, tax, p.rules);
            let charged = p.rules.acq_charge || p.rules.acq_f.is_some() || p.rules.acq_w;
            obs.fcff_act_ll[h] = obs.fcff_act[h].map(|v| if charged { v + (1.0 - model.summary.acq_share) * year_h.acq_spend(p.rules.acq_second) } else { v });
            obs.acq_act[h] = year_h.acquisitions.unwrap_or(0.0).abs() / model.summary.base_revenue;
        }
        if !ok {
            continue;
        }
        // growth of the base year and the margin range from the data up to T
        let k = rows.iter().position(|r| r.end == years[b].end);
        if let Some(k) = k {
            obs.g_last = if rows[k].prev_ok { rows[k].growth_organic() } else { None };
        }
        let margins: Vec<f64> = years[..=b].iter().rev().take(5).filter_map(|y| y.fcf_margin()).collect();
        if margins.len() >= 2 {
            let (lo, hi) = (margins.iter().cloned().fold(f64::INFINITY, f64::min), margins.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            obs.margin_range = hi - lo;
        }
        out.push(obs);
    }
    out
}

/// Counts of a set of observations at one horizon.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cover {
    pub n: usize,
    pub below: usize,
    pub inside: usize,
    pub above: usize,
    /// The real value is below the P50.
    pub below_p50: usize,
}

impl Cover {
    fn add(&mut self, actual: f64, q: &[f64; 3]) {
        self.n += 1;
        if actual < q[0] {
            self.below += 1;
        } else if actual > q[2] {
            self.above += 1;
        } else {
            self.inside += 1;
        }
        if actual < q[1] {
            self.below_p50 += 1;
        }
    }
    pub fn shares(&self) -> [f64; 3] {
        let n = self.n.max(1) as f64;
        [self.below as f64 / n * 100.0, self.inside as f64 / n * 100.0, self.above as f64 / n * 100.0]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Series {
    Revenue,
    Fcff,
    /// The free cash flow against the like-for-like real value (`fcff_act_ll`): a diagnostic.
    FcffLikeForLike,
}

/// Coverage of the observations that pass `keep`, at horizon `h`.
pub fn coverage(obs: &[PitObs], s: Series, h: usize, keep: &dyn Fn(&PitObs) -> bool) -> Cover {
    let mut c = Cover::default();
    for o in obs.iter().filter(|o| keep(o)) {
        match s {
            Series::Revenue => c.add(o.rev_act[h], &o.rev_q[h]),
            Series::Fcff => {
                if let Some(a) = o.fcff_act[h] {
                    c.add(a, &o.fcff_q[h]);
                }
            }
            Series::FcffLikeForLike => {
                if let Some(a) = o.fcff_act_ll[h] {
                    c.add(a, &o.fcff_q[h]);
                }
            }
        }
    }
    c
}

/// Median error of the P50: revenue as a share (`actual / P50 - 1`); free cash flow as a share of the base revenue.
pub fn median_error(obs: &[PitObs], s: Series, h: usize, keep: &dyn Fn(&PitObs) -> bool) -> Option<f64> {
    let mut v: Vec<f64> = obs
        .iter()
        .filter(|o| keep(o))
        .filter_map(|o| match s {
            Series::Revenue => Some(o.rev_act[h] / o.rev_q[h][1] - 1.0),
            Series::Fcff => o.fcff_act[h].map(|a| (a - o.fcff_q[h][1]) / o.base),
            Series::FcffLikeForLike => o.fcff_act_ll[h].map(|a| (a - o.fcff_q[h][1]) / o.base),
        })
        .collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    Some(percentile(&v, 50.0))
}

fn growth_class(o: &PitObs) -> usize {
    match o.g_last {
        None => 5,
        Some(g) if g < 0.0 => 0,
        Some(g) if g < 0.10 => 1,
        Some(g) if g < 0.20 => 2,
        Some(g) if g < 0.50 => 3,
        Some(_) => 4,
    }
}

const GROWTH_CLASSES: [&str; 6] = ["growth < 0%", "0 to 10%", "10 to 20%", "20 to 50%", "above 50%", "no growth value"];

fn margin_class(o: &PitObs) -> usize {
    if o.margin_range < 0.05 {
        0
    } else if o.margin_range < 0.10 {
        1
    } else {
        2
    }
}

fn acq_class(o: &PitObs) -> usize {
    if o.acq_past < 0.005 {
        0
    } else if o.acq_past < 0.02 {
        1
    } else if o.acq_past < 0.05 {
        2
    } else {
        3
    }
}

const ACQ_CLASSES: [&str; 4] = ["spend < 0.5%", "0.5% to 2%", "2% to 5%", "above 5%"];

const MARGIN_CLASSES: [&str; 3] = ["margin range < 5 pt", "5 to 10 pt", "above 10 pt"];

fn pct_cell(c: &Cover) -> String {
    if c.n == 0 {
        return "      -        ".to_string();
    }
    let s = c.shares();
    format!("{:>4.1}/{:>4.1}/{:>4.1}", s[0], s[1], s[2])
}

fn err_cell(x: Option<f64>) -> String {
    x.map_or("     -".to_string(), |v| format!("{:>+6.1}%", v * 100.0))
}

/// A subset of the observations.
type SizeFilter = Box<dyn Fn(&PitObs) -> bool>;

/// The text of the result.
pub fn render(obs: &[PitObs], header: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{header}");
    let _ = writeln!(out, "Observations: {} company-years of {} companies.", obs.len(), obs.iter().map(|o| o.ticker.as_str()).collect::<std::collections::BTreeSet<_>>().len());
    let _ = writeln!(out, "Cells: real value below P10 / inside P10 to P90 / above P90, in percent (target 10 / 80 / 10). n is the number of company-years.");
    let all = |_: &PitObs| true;
    let nojump = |o: &PitObs| !o.has_jump;
    for (s, name) in [(Series::Revenue, "REVENUE"), (Series::Fcff, "FREE CASH FLOW (model definition)")] {
        let _ = writeln!(out, "\n{name} by size bucket (revenue of T) and horizon");
        let _ = writeln!(out, "  {:<8} {:>6}  {:^15} {:^15} {:^15}   {:>7} {:>7} {:>7}   real below P50: h1 h2 h3 (target 50%)", "size", "n", "T+1", "T+2", "T+3", "err T+1", "err T+2", "err T+3");
        let mut rows: Vec<(String, SizeFilter)> = (0..5).map(|b| (BUCKET_LABELS[b].to_string(), Box::new(move |o: &PitObs| o.size == b) as SizeFilter)).collect();
        rows.push(("all".into(), Box::new(all)));
        rows.push(("no jump".into(), Box::new(nojump)));
        for (label, keep) in &rows {
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, s, h, keep.as_ref())).collect();
            if c[0].n == 0 {
                continue;
            }
            let _ = writeln!(
                out,
                "  {:<8} {:>6}  {:^15} {:^15} {:^15}   {} {} {}   {:>5.1}% {:>5.1}% {:>5.1}%",
                label,
                c[0].n,
                pct_cell(&c[0]),
                pct_cell(&c[1]),
                pct_cell(&c[2]),
                err_cell(median_error(obs, s, 0, keep.as_ref())),
                err_cell(median_error(obs, s, 1, keep.as_ref())),
                err_cell(median_error(obs, s, 2, keep.as_ref())),
                c[0].below_p50 as f64 / c[0].n as f64 * 100.0,
                c[1].below_p50 as f64 / c[1].n.max(1) as f64 * 100.0,
                c[2].below_p50 as f64 / c[2].n.max(1) as f64 * 100.0,
            );
        }
        if s == Series::Fcff {
            // V2: the row of record is "all" above; this row is a diagnostic
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, Series::FcffLikeForLike, h, &all)).collect();
            if c[0].n > 0 {
                let _ = writeln!(out, "  like for like (real free cash flow less w times the real spend), a diagnostic: {:>6}  {:^15} {:^15} {:^15}", c[0].n, pct_cell(&c[0]), pct_cell(&c[1]), pct_cell(&c[2]));
                // a company with no charge (f = 0) gets its whole later spend added back: a first large deal is out of this row
                let first = obs.iter().filter(|o| o.no_charge && o.acq_act.iter().any(|a| *a > 0.0)).count();
                let _ = writeln!(out, "    of these, {first} company-years have no charge in the history (f = 0) and a spend after T: the whole spend is added back, so a first large deal is out of the diagnostic");
            }
            let large = |o: &PitObs| o.large_acquirer;
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, Series::Fcff, h, &large)).collect();
            if c[0].n > 0 {
                let _ = writeln!(out, "  with the warning \"large acquirer\" (row of record):                  {:>6}  {:^15} {:^15} {:^15}", c[0].n, pct_cell(&c[0]), pct_cell(&c[1]), pct_cell(&c[2]));
            }
        }
        let _ = writeln!(out, "  (err = median of the real value over the P50 less 1, for revenue; median of (real - P50) / revenue of T, for the free cash flow)");
        let _ = writeln!(out, "\n{name} by growth of the base year (organic)");
        for (k, label) in GROWTH_CLASSES.iter().enumerate() {
            let keep = move |o: &PitObs| growth_class(o) == k;
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, s, h, &keep)).collect();
            if c[0].n < 20 {
                continue;
            }
            let _ = writeln!(
                out,
                "  {:<16} {:>6}  {:^15} {:^15} {:^15}   {} {} {}",
                label,
                c[0].n,
                pct_cell(&c[0]),
                pct_cell(&c[1]),
                pct_cell(&c[2]),
                err_cell(median_error(obs, s, 0, &keep)),
                err_cell(median_error(obs, s, 1, &keep)),
                err_cell(median_error(obs, s, 2, &keep))
            );
        }
        let _ = writeln!(out, "\n{name} by acquisition spend of the last 5 years (mean of acquisitions_net_of_cash / revenue)");
        for (k, label) in ACQ_CLASSES.iter().enumerate() {
            let keep = move |o: &PitObs| acq_class(o) == k;
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, s, h, &keep)).collect();
            if c[0].n < 20 {
                continue;
            }
            let _ = writeln!(
                out,
                "  {:<22} {:>6}  {:^15} {:^15} {:^15}   {} {} {}   real below P50: {:>5.1}% {:>5.1}% {:>5.1}%",
                label,
                c[0].n,
                pct_cell(&c[0]),
                pct_cell(&c[1]),
                pct_cell(&c[2]),
                err_cell(median_error(obs, s, 0, &keep)),
                err_cell(median_error(obs, s, 1, &keep)),
                err_cell(median_error(obs, s, 2, &keep)),
                c[0].below_p50 as f64 / c[0].n as f64 * 100.0,
                c[1].below_p50 as f64 / c[1].n.max(1) as f64 * 100.0,
                c[2].below_p50 as f64 / c[2].n.max(1) as f64 * 100.0
            );
        }
        let _ = writeln!(out, "\n{name} by range of the free cash flow margin of the last 5 years (a cyclical or unstable margin has a large range)");
        for (k, label) in MARGIN_CLASSES.iter().enumerate() {
            let keep = move |o: &PitObs| margin_class(o) == k;
            let c: Vec<Cover> = (0..HORIZON).map(|h| coverage(obs, s, h, &keep)).collect();
            if c[0].n < 20 {
                continue;
            }
            let _ = writeln!(
                out,
                "  {:<22} {:>6}  {:^15} {:^15} {:^15}   {} {} {}",
                label,
                c[0].n,
                pct_cell(&c[0]),
                pct_cell(&c[1]),
                pct_cell(&c[2]),
                err_cell(median_error(obs, s, 0, &keep)),
                err_cell(median_error(obs, s, 1, &keep)),
                err_cell(median_error(obs, s, 2, &keep))
            );
        }
    }
    out
}

/// The half (0 or 1) of a ticker: the parity of the FNV-1a 64-bit hash of its bytes. A fixed rule, written before the
/// results were seen. It splits the companies for a development half and a scoring half.
pub fn ticker_half(ticker: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in ticker.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h & 1
}

/// Growth of year `T+1+h` as the model (P50 ratio) and as the real revenue: `(model, real)`.
fn step_growth(o: &PitObs, h: usize) -> (f64, f64) {
    if h == 0 {
        (o.rev_q[0][1] / o.base - 1.0, o.rev_act[0] / o.base - 1.0)
    } else {
        (o.rev_q[h][1] / o.rev_q[h - 1][1] - 1.0, o.rev_act[h] / o.rev_act[h - 1] - 1.0)
    }
}

/// Least squares of `y` on `x`: (intercept, slope) with the intercept, and the slope through the origin.
pub fn ols(xy: &[(f64, f64)]) -> Option<((f64, f64), f64)> {
    let n = xy.len() as f64;
    if xy.len() < 3 {
        return None;
    }
    let (mx, my) = (xy.iter().map(|p| p.0).sum::<f64>() / n, xy.iter().map(|p| p.1).sum::<f64>() / n);
    let sxx: f64 = xy.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = xy.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sqq: f64 = xy.iter().map(|p| p.0 * p.0).sum();
    let sqy: f64 = xy.iter().map(|p| p.0 * p.1).sum();
    if sxx <= 0.0 || sqq <= 0.0 {
        return None;
    }
    let b = sxy / sxx;
    Some(((my - b * mx, b), sqy / sqq))
}

/// The persistence of the spend: the mean ratio of the 3 years after T against the mean ratio of the 5 years up to T, for
/// the base years of the test (one row for each company-year). Least squares with an intercept and through the origin, for
/// all company-years and for the companies of 10B and above (the rule of the panel of the conventions study, 2.1), and the
/// ratio of the means for the classes of the past spend. The fit of a rule is made on one half and scored on the other
/// (`--half`, `--cut`).
pub fn render_acq_persistence(obs: &[PitObs]) -> String {
    let mut t = String::from("\nPERSISTENCE OF THE ACQUISITION SPEND (next 3 years mean against past 5 years mean, ratio to revenue of each year)\n");
    let mean = |v: &[&PitObs], f: &dyn Fn(&PitObs) -> f64| if v.is_empty() { f64::NAN } else { v.iter().map(|o| f(o)).sum::<f64>() / v.len() as f64 };
    let sets: [(&str, Vec<&PitObs>); 3] = [
        ("all sizes", obs.iter().collect()),
        ("10B and above", obs.iter().filter(|o| o.base >= 1e10).collect()),
        ("below 10B", obs.iter().filter(|o| o.base < 1e10).collect()),
    ];
    for (label, v) in &sets {
        let xy: Vec<(f64, f64)> = v.iter().map(|o| (o.acq_past, o.acq_next)).collect();
        match ols(&xy) {
            Some(((a, b), k)) => t.push_str(&format!("  {label:<14} n {:>5}  next = {:.4} + {:.4} x past   next = {:.4} x past (through the origin)\n", v.len(), a, b, k)),
            None => t.push_str(&format!("  {label:<14} n {:>5}  no fit\n", v.len())),
        }
    }
    for cap in [0.10, 0.25, 0.5] {
        let xy: Vec<(f64, f64)> = obs.iter().filter(|o| o.base >= 1e9).map(|o| (o.acq_past.min(cap), o.acq_next.min(cap))).collect();
        if let Some(((a, b), k)) = ols(&xy) {
            t.push_str(&format!("  1B and above, both means capped at {:.0}%  n {:>5}  next = {:.4} + {:.4} x past   next = {:.4} x past\n", cap * 100.0, xy.len(), a, b, k));
        }
    }
    t.push_str("  class of the past spend    n   mean past  mean next  ratio of means  median of next / past\n");
    for (label, lo, hi) in [("below 0.5%", 0.0, 0.005), ("0.5% to 2%", 0.005, 0.02), ("2% to 5%", 0.02, 0.05), ("above 5%", 0.05, f64::INFINITY)] {
        let v: Vec<&PitObs> = obs.iter().filter(|o| o.acq_past >= lo && o.acq_past < hi).collect();
        let ratios: Vec<f64> = v.iter().filter(|o| o.acq_past > 0.0).map(|o| o.acq_next / o.acq_past).collect();
        let (mp, mn) = (mean(&v, &|o| o.acq_past), mean(&v, &|o| o.acq_next));
        t.push_str(&format!("  {label:<22} {:>5}  {:>8.2}%  {:>8.2}%  {:>14.2}  {:>6.2}\n", v.len(), mp * 100.0, mn * 100.0, mn / mp, median(&ratios).unwrap_or(f64::NAN)));
    }
    t
}

fn pc(x: Option<f64>) -> String {
    x.map_or("     -".to_string(), |v| format!("{:>+6.1}", v * 100.0))
}

/// The diagnosis of the revenue after a year of decline (`--diag decline`): for the base years with organic growth below 0,
/// the growth of each following year as the model predicts it (the ratio of the P50 values) and as it was (medians, in
/// percent), by the size of the decline and by the calendar year of the base year.
pub fn render_decline(obs: &[PitObs]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "\nDIAGNOSIS: revenue growth of T+1, T+2, T+3 after a base year with organic growth below 0 (medians, percent)");
    let _ = writeln!(out, "  model = ratio of the P50 values; real = ratio of the real revenues; g_mu = company mean of the growth, g_1 = model year-1 mean");
    let head = format!("  {:<22} {:>5} {:>6} {:>6} {:>6}   {:^20} {:^20} {:^20}", "group", "n", "g_last", "g_mu", "g_1", "T+1 model/real", "T+2 model/real", "T+3 model/real");
    let line = |label: String, set: &[&PitObs]| -> Option<String> {
        if set.is_empty() {
            return None;
        }
        let med = |f: &dyn Fn(&PitObs) -> f64| median(&set.iter().map(|o| f(o)).collect::<Vec<f64>>());
        let mut s = format!("  {:<22} {:>5} {} {} {}  ", label, set.len(), pc(med(&|o| o.g_last.unwrap_or(0.0))), pc(med(&|o| o.g_mu)), pc(med(&|o| o.g_start)));
        for h in 0..HORIZON {
            let _ = write!(s, " {} /{}        ", pc(med(&|o| step_growth(o, h).0)), pc(med(&|o| step_growth(o, h).1)));
        }
        Some(s)
    };
    let dec: Vec<&PitObs> = obs.iter().filter(|o| o.g_last.is_some_and(|g| g < 0.0)).collect();
    let _ = writeln!(out, "{head}");
    let buckets: [(&str, f64, f64); 4] = [("decline > 20%", -9.0, -0.20), ("decline 10 to 20%", -0.20, -0.10), ("decline 5 to 10%", -0.10, -0.05), ("decline 0 to 5%", -0.05, 0.0)];
    for (label, lo, hi) in buckets {
        let set: Vec<&PitObs> = dec.iter().copied().filter(|o| o.g_last.is_some_and(|g| g >= lo && g < hi)).collect();
        if let Some(l) = line(label.to_string(), &set) {
            let _ = writeln!(out, "{l}");
        }
    }
    let rest: Vec<&PitObs> = obs.iter().filter(|o| o.g_last.is_some_and(|g| g >= 0.0)).collect();
    if let Some(l) = line("growth >= 0 (compare)".to_string(), &rest) {
        let _ = writeln!(out, "{l}");
    }
    let _ = writeln!(out, "\nDIAGNOSIS: the same, by the calendar year of the base year (a common shock shows as a year with many declines)");
    let _ = writeln!(out, "{head}   share of all base years of the year");
    let years: std::collections::BTreeSet<i32> = dec.iter().map(|o| o.year).collect();
    for y in years {
        let set: Vec<&PitObs> = dec.iter().copied().filter(|o| o.year == y).collect();
        let all_y = obs.iter().filter(|o| o.year == y).count();
        if set.len() < 15 {
            continue;
        }
        if let Some(l) = line(format!("base year {y}"), &set) {
            let _ = writeln!(out, "{l}  {:>3.0}%", set.len() as f64 / all_y.max(1) as f64 * 100.0);
        }
    }
    out
}

/// The values of the weight `nu` (years) that the diagnosis `--diag nu` tries.
pub const NU_GRID: [f64; 10] = [0.0, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// One test of the shock size of the margin on the panel: for each company and each year `t` with 5 margin values in sequence
/// up to `t` and the margin of `t + 1`, the model of the margin (`ar1_fit_w` with the shock size `own_sigma(.., nu)`) predicts
/// `t + 1`. Returns, for each `nu` of `grid` and each class of the margin range (0: below 5 points, 1: 5 to 10, 2: above 10,
/// 3: all): the number of cases, the sum of the log density of the real margin under the normal of the model, and the number
/// inside the P10 to P90 band of the model. Only target years up to `max_year` are used. No pit run, no price.
pub fn sigma_nu_scan(companies: &[CompanyPanel], table: &ProcessTable, rules: &Rules, max_year: Option<i32>, grid: &[f64]) -> Vec<[(usize, f64, usize); 4]> {
    let mut out = vec![[(0usize, 0.0f64, 0usize); 4]; grid.len()];
    for c in companies.iter().filter(|c| c.template == "standard") {
        let rows = &c.rows;
        for j in (HIST_MARGIN - 1)..rows.len().saturating_sub(1) {
            let t = j + 1;
            if max_year.is_some_and(|y| rows[t].year > y) {
                continue;
            }
            if !rows[j + 1 - HIST_MARGIN..=t].iter().skip(1).all(|r| r.prev_ok) {
                continue;
            }
            let ms: Vec<Option<f64>> = rows[j + 1 - HIST_MARGIN..=t].iter().map(|r| r.fcf_margin()).collect();
            if ms.iter().any(|m| m.is_none_or(|v| v.abs() > MARGIN_LIMIT)) {
                continue;
            }
            let ms: Vec<f64> = ms.into_iter().flatten().collect();
            let (hist, next) = (&ms[..HIST_MARGIN], ms[HIST_MARGIN]);
            let Some((mp, _)) = margin_params(table, BUCKET_LABELS[bucket(rows[j].revenue)], "standard", rules.margin_pool_se) else { continue };
            let range = hist.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - hist.iter().cloned().fold(f64::INFINITY, f64::min);
            let class = if range < 0.05 { 0 } else if range < 0.10 { 1 } else { 2 };
            for (g, nu) in grid.iter().enumerate() {
                let sg = own_sigma(hist, &mp, *nu);
                let fit = ar1_fit_w(hist, Some(hist[HIST_MARGIN - 1]), &Ar1Params { sigma: sg, ..mp.clone() }, None);
                let z = (next - fit.start_mean) / fit.start_sd;
                let ll = -0.5 * (2.0 * std::f64::consts::PI * fit.start_sd * fit.start_sd).ln() - 0.5 * z * z;
                for k in [class, 3] {
                    out[g][k].0 += 1;
                    out[g][k].1 += ll;
                    out[g][k].2 += (z.abs() <= 1.281_551_565_5) as usize;
                }
            }
        }
    }
    out
}

/// The position of a real revenue in the band of the model on the scale of one normal standard deviation:
/// `ln(a / P50) / (ln(P90 / P10) / 2.5631)` (2.5631 = twice the 90th percentile of the standard normal). 1 = one sd of the
/// band. `None` if the band or the value is not positive.
pub fn band_z(a: f64, q: &[f64; 3]) -> Option<f64> {
    if a > 0.0 && q[0] > 0.0 && q[1] > 0.0 && q[2] > q[0] {
        Some((a / q[1]).ln() / ((q[2] / q[0]).ln() / 2.563_103_131))
    } else {
        None
    }
}

/// The text of `--diag rev`: the revenue of T+1 to T+3 on the scale of the band (`band_z`), for all rows, by the width of
/// the band of T+1 and by the sign of the growth of the base year. For each cell: n, the mean of z, and the root mean
/// square of z below 0 and above 0 (a calibrated normal band has 1.00 and 1.00).
pub fn render_rev_diag(obs: &[PitObs]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "\nDIAGNOSIS: the revenue band on the scale of one standard deviation of the band");
    let _ = writeln!(out, "  z = ln(real / P50) / (ln(P90 / P10) / 2.563). Cells: n, the percentiles 10, 25, 75, 90 of z (a calibrated normal band: -1.28 -0.67 +0.67 +1.28).");
    let width = |o: &PitObs| (o.rev_q[0][2] / o.rev_q[0][0]).ln() / 2.563_103_131;
    let classes: Vec<(&str, SizeFilter)> = vec![
        ("all", Box::new(|_| true)),
        ("band T+1 sd < 6%", Box::new(move |o| width(o) < 0.06)),
        ("band T+1 sd 6 to 10%", Box::new(move |o| (0.06..0.10).contains(&width(o)))),
        ("band T+1 sd 10 to 15%", Box::new(move |o| (0.10..0.15).contains(&width(o)))),
        ("band T+1 sd 15 to 25%", Box::new(move |o| (0.15..0.25).contains(&width(o)))),
        ("band T+1 sd >= 25%", Box::new(move |o| width(o) >= 0.25)),
        ("growth of T < 0%", Box::new(|o| o.g_last.is_some_and(|g| g < 0.0))),
        ("growth of T >= 0%", Box::new(|o| o.g_last.is_some_and(|g| g >= 0.0))),
    ];
    for (name, keep) in &classes {
        let mut cells = Vec::new();
        for h in 0..HORIZON {
            let z: Vec<f64> = obs.iter().filter(|o| keep(o)).filter_map(|o| band_z(o.rev_act[h], &o.rev_q[h])).collect();
            let s = sorted_copy(&z);
            if s.is_empty() {
                cells.push(format!("T+{} n    0", h + 1));
                continue;
            }
            cells.push(format!("T+{} n {:>4} {:>+5.2} {:>+5.2} {:>+5.2} {:>+5.2}", h + 1, s.len(), percentile(&s, 10.0), percentile(&s, 25.0), percentile(&s, 75.0), percentile(&s, 90.0)));
        }
        let _ = writeln!(out, "  {:<22} {}", name, cells.join("   "));
    }
    out
}

/// The text of `--diag nu`.
pub fn render_sigma_nu(scan: &[[(usize, f64, usize); 4]], grid: &[f64], label: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "\nDIAGNOSIS: weight of the table shock in the shock size of the margin ({label})");
    let _ = writeln!(out, "  The margin of the next year against the normal of the model: mean log density, and the share inside P10 to P90 (target 80%). nu = 0 is the table value only.");
    let names = ["range < 5 pt", "5 to 10 pt", "above 10 pt", "all"];
    let _ = write!(out, "  {:>6}", "nu");
    for n in names {
        let _ = write!(out, " | {:^22}", n);
    }
    let _ = writeln!(out);
    for (g, nu) in grid.iter().enumerate() {
        let _ = write!(out, "  {:>6.3}", nu);
        for (n, ll, inside) in scan[g].iter().copied() {
            let _ = write!(out, " | {:>9.4} {:>6.1}% n{:<5}", ll / n.max(1) as f64, inside as f64 / n.max(1) as f64 * 100.0, n);
        }
        let _ = writeln!(out);
    }
    for k in 0..4 {
        let best = (0..grid.len()).max_by(|a, b| (scan[*a][k].1).total_cmp(&scan[*b][k].1)).unwrap_or(0);
        let _ = writeln!(out, "  best nu by mean log density, {}: {}", names[k], grid[best]);
    }
    out
}

/// The standardised one-year margin residuals of the panel: for each company and each target year with 5 margin values in
/// sequence before it, `(next - start_mean) / start_sd` of the margin model with the default shock size. Returns
/// `(target year, z, margin range class)`. No pit run, no price.
pub fn margin_z_rows(companies: &[CompanyPanel], table: &ProcessTable, rules: &Rules) -> Vec<(i32, f64, usize)> {
    let mut out = Vec::new();
    for c in companies.iter().filter(|c| c.template == "standard") {
        let rows = &c.rows;
        for j in (HIST_MARGIN - 1)..rows.len().saturating_sub(1) {
            let t = j + 1;
            if !rows[j + 1 - HIST_MARGIN..=t].iter().skip(1).all(|r| r.prev_ok) {
                continue;
            }
            let ms: Vec<Option<f64>> = rows[j + 1 - HIST_MARGIN..=t].iter().map(|r| r.fcf_margin()).collect();
            if ms.iter().any(|m| m.is_none_or(|v| v.abs() > MARGIN_LIMIT)) {
                continue;
            }
            let ms: Vec<f64> = ms.into_iter().flatten().collect();
            let (hist, next) = (&ms[..HIST_MARGIN], ms[HIST_MARGIN]);
            let Some((mp, _)) = margin_params(table, BUCKET_LABELS[bucket(rows[j].revenue)], "standard", rules.margin_pool_se) else { continue };
            let range = hist.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - hist.iter().cloned().fold(f64::INFINITY, f64::min);
            let class = if range < 0.05 { 0 } else if range < 0.10 { 1 } else { 2 };
            let sg = own_sigma(hist, &mp, rules.margin_sigma_nu.unwrap_or(rules.own_sigma_nu));
            let fit = ar1_fit_w(hist, Some(hist[HIST_MARGIN - 1]), &Ar1Params { sigma: sg, ..mp.clone() }, None);
            out.push((rows[t].year, (next - fit.start_mean) / fit.start_sd, class));
        }
    }
    out
}

/// The position of a real value in the band, as the share of the half-width: `(P50 - a) / (P50 - P10)` below the P50 and
/// `(a - P50) / (P90 - P50)` above it, with the side. A value on the P10 or the P90 is 1.
fn band_position(a: f64, q: &[f64; 3]) -> Option<(bool, f64)> {
    if a < q[1] {
        (q[1] > q[0]).then(|| (true, (q[1] - a) / (q[1] - q[0])))
    } else {
        (q[2] > q[1]).then(|| (false, (a - q[1]) / (q[2] - q[1])))
    }
}

/// The text of `--diag fcf`: (a) the bands by base year; (b) the width of the band that the real values need on each
/// side (the position of the value at the 90th percentile over all values, counted on that side: a band with this factor
/// on that side has 10% of all values outside on that side); (c) the margin of the next year against the normal of the
/// model, by target year, with the share below the P10, above the P90, and the standard deviation of z.
pub fn render_fcf_diag(obs: &[PitObs], z: &[(i32, f64, usize)], cut: Option<i32>) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "\nDIAGNOSIS: the free cash flow band");
    let _ = writeln!(out, "  (a) by base year (below P10 / inside / above P90, percent), free cash flow T+1 and T+3, and revenue T+3");
    let mut years: Vec<i32> = obs.iter().map(|o| o.year).collect();
    years.sort();
    years.dedup();
    for y in years {
        let keep = move |o: &PitObs| o.year == y;
        let (f1, f3, r3) = (coverage(obs, Series::Fcff, 0, &keep), coverage(obs, Series::Fcff, 2, &keep), coverage(obs, Series::Revenue, 2, &keep));
        let _ = writeln!(out, "  {y}  n {:>5}   fcf T+1 {}   fcf T+3 {}   rev T+3 {}", f1.n, pct_cell(&f1), pct_cell(&f3), pct_cell(&r3));
    }
    let _ = writeln!(out, "  (b) width factor of each side of the band that gives 10% outside on that side (1.00 = the band of the model)");
    for (s, name) in [(Series::Fcff, "fcf"), (Series::Revenue, "rev")] {
        for h in 0..HORIZON {
            let (mut lo, mut hi, mut n) = (Vec::new(), Vec::new(), 0usize);
            for o in obs {
                let (a, q) = match s {
                    Series::Fcff => match o.fcff_act[h] {
                        Some(a) => (a, o.fcff_q[h]),
                        None => continue,
                    },
                    Series::FcffLikeForLike => match o.fcff_act_ll[h] {
                        Some(a) => (a, o.fcff_q[h]),
                        None => continue,
                    },
                    Series::Revenue => (o.rev_act[h], o.rev_q[h]),
                };
                n += 1;
                match band_position(a, &q) {
                    Some((true, p)) => lo.push(p),
                    Some((false, p)) => hi.push(p),
                    None => {}
                }
            }
            let side = |v: &mut Vec<f64>| -> f64 {
                v.sort_by(|a, b| a.total_cmp(b));
                // 10% of all n values are above the factor: the value at rank (len - 0.1 n)
                let k = v.len() as f64 - 0.1 * n as f64;
                if v.is_empty() || k < 1.0 { 0.0 } else { v[(k.floor() as usize - 1).min(v.len() - 1)] }
            };
            let _ = writeln!(out, "  {name} T+{}: lower side {:.2}, upper side {:.2}  (n {n})", h + 1, side(&mut lo), side(&mut hi));
        }
    }
    let _ = writeln!(out, "  (d) free cash flow below P10 / inside / above P90 by the acquisition spend of the target year (share of the revenue of T)");
    for (label, lo, hi) in [("none or below 0.5%", 0.0, 0.005), ("0.5% to 2%", 0.005, 0.02), ("2% to 5%", 0.02, 0.05), ("above 5%", 0.05, f64::INFINITY)] {
        let mut cells = Vec::new();
        for h in 0..HORIZON {
            let c = coverage(obs, Series::Fcff, h, &move |o: &PitObs| o.acq_act[h] >= lo && o.acq_act[h] < hi);
            cells.push(format!("T+{} n {:>5} {}", h + 1, c.n, pct_cell(&c)));
        }
        let _ = writeln!(out, "  {:<20} {}", label, cells.join("   "));
    }
    let _ = writeln!(out, "  (c) margin of the next year against the normal of the model (z); the normal has 10.0% below -1.28, 10.0% above +1.28, sd 1");
    let line = |sel: &dyn Fn(&(i32, f64, usize)) -> bool| -> Option<String> {
        let v: Vec<f64> = z.iter().filter(|x| sel(x)).map(|x| x.1).collect();
        if v.len() < 20 {
            return None;
        }
        let n = v.len() as f64;
        let m = v.iter().sum::<f64>() / n;
        let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
        let lo = v.iter().filter(|x| **x < -1.281_551_565_5).count() as f64 / n * 100.0;
        let hi = v.iter().filter(|x| **x > 1.281_551_565_5).count() as f64 / n * 100.0;
        Some(format!("n {:>5}  below {:>5.1}%  above {:>5.1}%  mean {:>+6.2}  sd {:.2}", v.len(), lo, hi, m, sd))
    };
    let c = cut.unwrap_or(i32::MAX);
    let mut ty: Vec<i32> = z.iter().map(|x| x.0).collect();
    ty.sort();
    ty.dedup();
    if let Some(t) = line(&move |x| x.0 <= c) {
        let _ = writeln!(out, "  targets up to the cut : {t}");
    }
    if let Some(t) = line(&move |x| x.0 > c) {
        let _ = writeln!(out, "  targets after the cut : {t}");
    }
    for y in ty.into_iter().filter(|y| *y > c.saturating_sub(4)) {
        if let Some(t) = line(&move |x| x.0 == y) {
            let _ = writeln!(out, "  target {y}: {t}");
        }
    }
    out
}

pub const LIMITS: &str = "\
LIMITS
  - Not fully out of sample unless the result says OUT OF SAMPLE: the parameter table was estimated on all years of the cache.
  - Restated years: the mapping takes the value of the latest filing for each year, so a restatement after T enters the data of T.
  - Survivorship: the cache has the companies that exist now.
  - The value (the P50) is not tested here: `fa dcf returns` tests it against the later stock returns.
  - The model of the test has no failure hazard, no price and a fixed default rate; the revenue and the free cash flow do not depend on them.";

/// The fiscal years of a ticker. The share counts are on the basis of the price file of the ticker (`splits`, up to the
/// last date of the price file: `share_basis::basis_to`).
pub fn load_company_years(registry: &Registry, cache: &Path, ticker: &str, splits: &[crate::market::splits::Split]) -> Option<(String, Vec<YearData>)> {
    let to = super::share_basis::to_for(cache, ticker, splits);
    let path = mapcheck::run::facts_path(cache, ticker)?;
    let facts = mapcheck::run::read_facts(&path).ok()?;
    if !facts.has_us_gaap() {
        return None;
    }
    let ends = period_ends(&facts, &registry.anchors, Forms::Annual, None);
    let periods: Vec<_> = ends.iter().map(|e| resolve_period_with(registry, &facts, e, Forms::Annual, None)).collect();
    let template = periods.last().map(|p| filer_template(registry, p)).unwrap_or("standard").to_string();
    Some((template, periods.iter().map(|p| YearData::from_period(registry, p, &super::share_basis::Basis { splits, ticker, to: &to })).collect()))
}

/// The rules of a `--rules` text.
pub fn parse_rules(text: &str) -> R<Rules> {
    let mut r = Rules::default();
    for part in text.split(',').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').ok_or_else(|| DcfError(format!("--rules: expected K=V, got '{part}'")))?;
        // `off` is 0, only for `long_run` (0 or less is off) and for the flags (0 or 1 rules); any other key is an error
        const OFF_KEYS: [&str; 24] = [
            "long_run", "history_organic", "fade_to_cap", "equity_weight_one", "terminal_rf", "margin_last", "sbc_cost", "bridge_lti", "bridge_leases",
            "no_interest_income", "shares_latest", "stub", "mid_year", "acq_charge", "acq_w", "acq_fade", "acq_second", "acq_keep",
            "acq_persist", "acq_cv", "base_roll", "debt_market", "lender_refusal",
            "tg_cap_fade",
        ];
        let x: f64 = if v == "off" {
            if !OFF_KEYS.contains(&k) {
                return Err(DcfError(format!("--rules: '{k}=off' is not allowed (only long_run and the flags take 'off'); give a number")));
            }
            0.0
        } else {
            v.parse().map_err(|_| DcfError(format!("--rules: bad number '{v}'")))?
        };
        match k {
            "base_roll" => r.base_roll = x != 0.0,
            "debt_market" => r.debt_market = x != 0.0,
            "lender_refusal" => r.lender_refusal = x != 0.0,
            "tg_cap_fade" => {
                if ![0.0, 1.0, 2.0].contains(&x) {
                    return Err(DcfError(format!("--rules: tg_cap_fade must be 0, 1 or 2, got '{v}'")));
                }
                r.tg_cap_fade = x as u8;
            }
            "roll_days" => r.roll_limits.days = x as i64,
            "roll_scope" => r.roll_limits.scope = x,
            "roll_shorter" => r.roll_limits.shorter = x.max(0.0) as usize,
            "history_organic" => r.history_organic = x != 0.0,
            "margin_pool_se" => r.margin_pool_se = x,
            "fade_to_cap" => r.fade_to_cap = x != 0.0,
            "own_sigma_nu" => r.own_sigma_nu = x,
            "level_kappa" => r.level_kappa = x,
            "band_q" => r.band_q = x != 0.0,
            "erp" => r.erp.0 = x,
            "beta_weight" => r.beta_weight = x,
            // an explicit mean terminal growth is the old model for that number: it turns the one long-run growth off
            // (a later `long_run=` turns it on again)
            "terminal_growth" => {
                r.terminal_growth.0 = x;
                r.long_run = None;
            }
            "years" => r.years = (x as usize).clamp(3, 40),
            "rf" => r.rf_fixed = Some(x),
            "equity_weight_one" => r.equity_weight_one = x != 0.0,
            "ew_value" => r.ew_value = if x > 0.0 { Some(x) } else { None },
            "ew_fixed_point" => r.ew_fixed_point = x != 0.0,
            "bank_model" => r.bank_model = x != 0.0,
            "insurer_model" => r.insurer_model = x != 0.0,
            "reit_model" => r.reit_model = x != 0.0,
            "terminal_rf" => r.terminal_rf = x != 0.0,
            "long_cap" => r.long_cap = Some(x),
            "long_run" => r.long_run = if x > 0.0 { Some(x) } else { None },
            "fade_years" => r.fade_years = Some(x as usize),
            "growth_w" => r.growth_w = Some(x),
            "growth_phi" => r.growth_phi = Some(x),
            "margin_w" => r.margin_w = Some(x),
            "margin_last" => r.margin_last = x != 0.0,
            "sbc_cost" => r.sbc_cost = x != 0.0,
            "bridge_lti" => r.bridge_lti = x != 0.0,
            "bridge_leases" => r.bridge_leases = x != 0.0,
            "no_interest_income" => r.no_interest_income = x != 0.0,
            "shares_latest" => r.shares_latest = x != 0.0,
            "stub" => r.stub = x != 0.0,
            "mid_year" => r.mid_year = x != 0.0,
            "acq_charge" => r.acq_charge = x != 0.0,
            "acq_f" => r.acq_f = Some(x),
            "acq_mult" => r.acq_mult = x,
            "acq_w" => r.acq_w = x != 0.0,
            "acq_fade" => r.acq_fade = x != 0.0,
            "acq_second" => r.acq_second = x != 0.0,
            "acq_keep" => r.acq_keep = x != 0.0,
            // `acq_persist=off`: the charge base is the past spend (the rule before 2026-11-21)
            "acq_persist" => {
                if x != 0.0 {
                    return Err(DcfError(format!("--rules: acq_persist takes only off (set acq_persist_a and acq_persist_b for a fit), got '{v}'")));
                }
                r.acq_persist = None
            }
            // after `acq_persist=off`, one number set takes the default of the other number
            "acq_persist_a" => r.acq_persist.get_or_insert(ACQ_PERSIST_DEFAULT).0 = x,
            "acq_persist_b" => r.acq_persist.get_or_insert(ACQ_PERSIST_DEFAULT).1 = x,
            "acq_cv" => r.acq_cv = x != 0.0,
            "last_floor" => {
                if !x.is_finite() {
                    return Err(DcfError(format!("--rules: last_floor must be a finite number, got '{v}'")));
                }
                r.last_floor = if x <= -1.0 { None } else { Some(x) }
            }
            "margin_sigma_nu" => {
                if !x.is_finite() || x < 0.0 {
                    return Err(DcfError(format!("--rules: margin_sigma_nu must be 0 or more, got '{v}'")));
                }
                r.margin_sigma_nu = Some(x)
            }
            _ => return Err(DcfError(format!("--rules: unknown rule '{k}'"))),
        }
    }
    Ok(r)
}

use crate::args::opt;

/// The companies, the parameter table and the fade cells of one point-in-time test (they do not depend on the rules).
pub struct PitSetup {
    pub companies: Vec<(String, Vec<YearData>)>,
    pub table: ProcessTable,
    pub fade: Vec<FadeCell>,
    pub label: String,
    pub cut: Option<i32>,
    /// Score only the base years up to this label year (`--base-to`). `None`: all.
    pub base_to: Option<i32>,
}

/// Load the companies of the standard template and the table (`cut`: estimated again from the years up to `cut`). `only`: keep these tickers. `half`: one half of the tickers (`ticker_half`).
pub fn pit_setup(cache: &Path, table_file: &Path, cut: Option<i32>, limit: Option<usize>, only: Option<&[String]>, half: Option<u64>) -> R<PitSetup> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let mut tickers = super::panel::cache_tickers(cache).map_err(DcfError)?;
    if let Some(o) = only {
        tickers.retain(|t| o.contains(t));
    }
    if let Some(l) = limit {
        tickers.truncate(l);
    }
    // No split factor here (empty splits) on purpose: this test scores revenue and free cash flow, which are not per-share
    // values and have no price. The share counts of these years are never read by the scored series.
    let companies: Vec<(String, Vec<YearData>)> = tickers
        .par_iter()
        .filter_map(|t| load_company_years(&registry, cache, t, &[]).filter(|(tpl, _)| tpl == "standard").map(|(_, y)| (t.clone(), y)))
        .filter(|(t, _)| half.is_none_or(|h| ticker_half(t) == h))
        .collect();
    let (table, fade, label) = match cut {
        None => {
            let (t, f) = load_table(table_file)?;
            (t, f, format!("IN SAMPLE: parameter table {} (estimated on all years)", table_file.display()))
        }
        Some(y) => {
            let trunc = build_panel(cache, None).map_err(DcfError)?.up_to_year(y).companies;
            let cells = estimate_table(&trunc, 2);
            let fade = fade_cells(&trunc, &cells);
            let meta = TableMeta { date: String::new(), command: format!("estimated from the years up to {y}"), companies: trunc.len(), company_years: 0, growth_observations: 0, note: String::new() };
            let shapes: Vec<String> = cells
                .iter()
                .filter_map(|c| c.growth.as_ref().and_then(|g| g.shape.map(|(s, m)| format!("{} {} {:.2}/{:.2} tau {:.3}", c.template, c.size, s, m, g.mean_sd_units))))
                .collect();
            (ProcessTable { meta, cell: cells }, fade, format!("OUT OF SAMPLE: parameter table estimated from the years up to {y}; base years {y} and later\nShape ratios of the growth (shock / company means) and tau by cell: {}", shapes.join("; ")))
        }
    };
    Ok(PitSetup { companies, table, fade, label, cut, base_to: None })
}

/// One frozen forecast: the model at the end of the LAST fiscal year of a company (its base year), with the P10, P50
/// and P90 of the revenue and of the free cash flow of the `HORIZON` years after it. The real values do not exist yet.
#[derive(Debug, Clone, PartialEq)]
pub struct Frozen {
    pub ticker: String,
    pub base_end: String,
    pub base_filed: String,
    pub base_revenue: f64,
    pub rev_q: [[f64; 3]; HORIZON],
    pub fcff_q: [[f64; 3]; HORIZON],
}

/// The frozen forecast of one company, or `None`: the last fiscal year ends before `min_end` (a company with no new
/// report), the `NEED_BEFORE` years up to it are not in sequence, or the model refuses the company. Only the years up
/// to the base year enter the model (as in `model_at`).
pub fn freeze_company(ticker: &str, years: &[YearData], table: &ProcessTable, fade: &[FadeCell], p: &PitParams, min_end: &str) -> Option<Frozen> {
    let mut counts = RuleCounts::default();
    let rows = clean_series(raw_years(years), &mut counts);
    let k = rows.len().checked_sub(1)?;
    if k + 1 < NEED_BEFORE || !rows[k + 1 - NEED_BEFORE + 1..=k].iter().all(|r| r.prev_ok) || rows[k].end.as_str() < min_end {
        return None;
    }
    let b = years.iter().position(|y| y.end == rows[k].end)?;
    let model = model_at(ticker, years, b, table, fade, p.rules).ok()?;
    let mut spec = PathsSpec::from_toml(&model.toml).ok()?;
    spec.projection_years = HORIZON;
    let sim = PathEngine::new(&spec).ok()?.simulate_one_thread(p.paths, p.seed, &Mods::default(), true).ok()?;
    let q = |t: usize, f: usize| -> [f64; 3] {
        let s = sorted_copy(&sim.column(t, f));
        [percentile(&s, 10.0), percentile(&s, 50.0), percentile(&s, 90.0)]
    };
    let mut fr = Frozen { ticker: ticker.to_string(), base_end: years[b].end.clone(), base_filed: years[b].filed.clone(), base_revenue: model.summary.base_revenue, rev_q: [[0.0; 3]; HORIZON], fcff_q: [[0.0; 3]; HORIZON] };
    for h in 0..HORIZON {
        fr.rev_q[h] = q(h, F_REV);
        fr.fcff_q[h] = q(h, F_FCFF);
    }
    Some(fr)
}

/// The file of the frozen forecasts: comment lines with `#`, then one CSV row for each company (US dollars, no rounding
/// of the percentiles below one dollar).
pub fn freeze_text(rows: &[Frozen], header: &str) -> String {
    let mut s = String::new();
    for l in header.lines() {
        s.push_str(&format!("# {l}\n"));
    }
    s.push_str("ticker,base_end,base_filed,base_revenue");
    for (name, _) in [("rev", 0), ("fcff", 1)] {
        for h in 1..=HORIZON {
            s.push_str(&format!(",{name}_p10_t{h},{name}_p50_t{h},{name}_p90_t{h}"));
        }
    }
    s.push('\n');
    for r in rows {
        s.push_str(&format!("{},{},{},{:.0}", r.ticker, r.base_end, r.base_filed, r.base_revenue));
        for q in r.rev_q.iter().chain(r.fcff_q.iter()) {
            s.push_str(&format!(",{:.0},{:.0},{:.0}", q[0], q[1], q[2]));
        }
        s.push('\n');
    }
    s
}

/// The observations of the test for one set of rules.
pub fn pit_observations(setup: &PitSetup, paths: usize, seed: u64, rules: &Rules) -> Vec<PitObs> {
    setup.companies.par_iter().flat_map(|(t, years)| company_observations(t, years, &setup.table, &setup.fade, &PitParams { rules, paths, seed, min_year: setup.cut, max_year: setup.base_to })).collect()
}

/// `fa dcf pit`. Returns the exit code.
pub fn command(repo: &Path, args: &[String]) -> u8 {
    match command_inner(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

fn command_inner(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    if opt(args, "--template") == Some("insurer") {
        return super::auto_insurer_cli::command(repo, args);
    }
    if opt(args, "--template") == Some("reit") {
        return super::auto_reit_cli::command(repo, args);
    }
    let known = ["--cache", "--table", "--cut", "--paths", "--seed", "--rules", "--out", "--limit", "--half", "--diag", "--base-to", "--freeze", "--min-end", "--template"];
    let mut i = 0;
    while i < args.len() {
        // the one option with no value
        if args[i] == "--counts-only" {
        } else if known.contains(&args[i].as_str()) {
            i += 1;
        } else {
            return Err(DcfError(format!("unknown option '{}'", args[i])));
        }
        i += 1;
    }
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let table_file = opt(args, "--table").map(PathBuf::from).unwrap_or_else(|| repo.join(DEFAULT_TABLE));
    let paths: usize = opt(args, "--paths").map_or(Ok(2000), |v| v.parse().map_err(|_| DcfError(format!("bad --paths '{v}'"))))?;
    let seed: u64 = opt(args, "--seed").map_or(Ok(7), |v| v.parse().map_err(|_| DcfError(format!("bad --seed '{v}'"))))?;
    let cut: Option<i32> = opt(args, "--cut").map(|v| v.parse().map_err(|_| DcfError(format!("bad --cut '{v}'")))).transpose()?;
    let limit: Option<usize> = opt(args, "--limit").map(|v| v.parse().map_err(|_| DcfError(format!("bad --limit '{v}'")))).transpose()?;
    let rules = parse_rules(opt(args, "--rules").unwrap_or(""))?;
    let half: Option<u64> = opt(args, "--half").map(|v| match v { "0" => Ok(0), "1" => Ok(1), _ => Err(DcfError(format!("bad --half '{v}': 0 or 1"))) }).transpose()?;
    // The guard of the blind years (finding G4): a bounded range of scored base years that holds a blind year is refused before any store read.
    // A run with neither --cut nor --base-to (the recorded full-range command) is not bounded and is not refused here. `--freeze` scores nothing.
    let base_to_arg: Option<i32> = opt(args, "--base-to").map(|v| v.parse().map_err(|_| DcfError(format!("bad --base-to '{v}'")))).transpose()?;
    if (cut.is_some() || base_to_arg.is_some()) && opt(args, "--freeze").is_none() {
        super::blind::guard_scored_years("fa dcf pit", cut, base_to_arg)?;
    }
    let diag = opt(args, "--diag");
    if diag.is_some_and(|d| d != "decline" && d != "nu" && d != "acq" && d != "fcf" && d != "rev") {
        return Err(DcfError("--diag: the names are decline, nu, acq, fcf and rev".into()));
    }

    let counts_only = args.iter().any(|a| a == "--counts-only");
    if counts_only && opt(args, "--template") != Some("bank") {
        return Err(DcfError("--counts-only needs --template bank".into()));
    }
    match opt(args, "--template") {
        None | Some("standard") => {}
        Some("bank") => {
            let cuts = cut.map_or_else(|| super::auto_bank_cli::CUTS.to_vec(), |c| vec![c]);
            let text = super::auto_bank_cli::pit_report(&cache, &cuts, paths, seed, &rules, counts_only)?;
            print!("{text}");
            if let Some(path) = opt(args, "--out") {
                std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
            }
            return Ok(());
        }
        Some("utility") => {
            let cut = cut.ok_or_else(|| DcfError("--template utility needs --cut YEAR".into()))?;
            let text = super::auto_utility_cli::pit_report(&cache, cut, paths, seed, &rules)?;
            print!("{text}");
            if let Some(path) = opt(args, "--out") {
                std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
            }
            return Ok(());
        }
        Some(t) => return Err(DcfError(format!("--template: '{t}' is not standard, utility or bank"))),
    }
    let t0 = Instant::now();
    let base_to: Option<i32> = opt(args, "--base-to").map(|v| v.parse().map_err(|_| DcfError(format!("bad --base-to '{v}'")))).transpose()?;
    let mut setup = pit_setup(&cache, &table_file, cut, limit, None, half)?;
    setup.base_to = base_to;
    if let Some(b) = base_to {
        setup.label.push_str(&format!("; scored base years up to {b} only"));
    }
    let load_s = t0.elapsed().as_secs_f64();
    if let Some(path) = opt(args, "--freeze") {
        // the forecasts of the last fiscal year of each company; nothing is scored
        let min_end = opt(args, "--min-end").unwrap_or("2025-01-01");
        let mut rows: Vec<Frozen> = setup.companies.par_iter().filter_map(|(t, years)| freeze_company(t, years, &setup.table, &setup.fade, &PitParams { rules: &rules, paths, seed, min_year: None, max_year: None }, min_end)).collect();
        rows.sort_by(|a, b| a.ticker.cmp(&b.ticker));
        let header = format!(
            "FROZEN FORECASTS of the automatic model (nothing is scored). {}\nCommand: fa dcf pit {}\nRules: {:?}\n{} of {} companies of the standard template have a forecast (last fiscal year ending on or after {min_end}, {NEED_BEFORE} years in sequence up to it, a model); {paths} paths each, seed {seed}.\nColumns: the base year (its end and its filing date), its revenue, then the P10, P50 and P90 of the revenue and of the free cash flow (model definition) of the {HORIZON} years after it, in US dollars.",
            setup.label,
            args.join(" "),
            rules,
            rows.len(),
            setup.companies.len()
        );
        let text = freeze_text(&rows, &header);
        std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
        println!("{} forecasts written to {path} ({} companies loaded in {load_s:.1} s)", rows.len(), setup.companies.len());
        return Ok(());
    }
    let t1 = Instant::now();
    let obs = pit_observations(&setup, paths, seed, &rules);
    let run_s = t1.elapsed().as_secs_f64();
    let (companies, label) = (&setup.companies, &setup.label);
    let header = format!(
        "POINT-IN-TIME TEST of the automatic model. {label}\nCommand: fa dcf pit {}\nRules: {:?}\n{} companies of the standard template; load {load_s:.1} s, models and paths {run_s:.1} s ({paths} paths each, seed {seed}).",
        args.join(" "),
        rules,
        companies.len()
    );
    let mut text = render(&obs, &header);
    if diag == Some("decline") {
        text.push_str(&render_decline(&obs));
    }
    if diag == Some("acq") {
        text.push_str(&render_acq_persistence(&obs));
    }
    if diag == Some("rev") {
        text.push_str(&render_rev_diag(&obs));
    }
    if diag == Some("fcf") {
        let panel = build_panel(&cache, None).map_err(DcfError)?;
        let comps: Vec<CompanyPanel> = panel.companies.into_iter().filter(|c| half.is_none_or(|h| ticker_half(&c.ticker) == h)).collect();
        let z = margin_z_rows(&comps, &setup.table, &rules);
        text.push_str(&render_fcf_diag(&obs, &z, cut));
    }
    if diag == Some("nu") {
        let panel = build_panel(&cache, None).map_err(DcfError)?;
        let comps: Vec<CompanyPanel> = panel.companies.into_iter().filter(|c| half.is_none_or(|h| ticker_half(&c.ticker) == h)).collect();
        let grid = NU_GRID;
        let scan = sigma_nu_scan(&comps, &setup.table, &rules, cut, &grid);
        text.push_str(&render_sigma_nu(&scan, &grid, &format!("{} companies, target years up to {}", comps.len(), cut.map_or("all".to_string(), |y| y.to_string()))));
    }
    text.push('\n');
    text.push_str(LIMITS);
    text.push('\n');
    print!("{text}");
    if let Some(path) = opt(args, "--out") {
        std::fs::write(path, &text).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// G4: a bounded range of scored base years that holds a year of 2012 to 2015 is refused before any store read.
    #[test]
    fn a_bounded_pit_range_with_a_blind_base_year_is_refused_and_a_range_outside_is_not() {
        let run = |extra: &[&str]| {
            let mut v = vec!["--cache", "/nonexistent"];
            v.extend(extra);
            command_inner(Path::new("/nonexistent"), &a(&v)).unwrap_err().to_string()
        };
        for extra in [&["--cut", "2013"][..], &["--cut", "2011", "--base-to", "2014"], &["--base-to", "2013"], &["--cut", "2015", "--base-to", "2015"], &["--cut", "2012", "--template", "utility"]] {
            let e = run(extra);
            assert!(e.contains("blind years") && e.contains("fa dcf pit"), "{extra:?}: {e}");
        }
        // outside the blind years (or --freeze, which scores nothing): the guard lets the run go on (it fails later: no store)
        for extra in [&["--cut", "2016"][..], &["--cut", "2016", "--base-to", "2018"], &["--cut", "2008", "--base-to", "2011"], &["--cut", "2013", "--freeze", "/nonexistent/x"]] {
            let e = run(extra);
            assert!(!e.contains("blind years"), "{extra:?}: {e}");
        }
    }
}
