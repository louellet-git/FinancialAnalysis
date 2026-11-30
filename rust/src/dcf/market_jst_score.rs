//! The scoring of the JST panel: R-6 (statistic, bootstrap, out-of-sample R2), R-8 (country tests, leave-one-out),
//! R-9 (block 20, size simulation) and the report. Frozen design: `analysis/macro/2026-11-21-jst-design.md`.
//! Reader and predictors: `market_jst.rs`. The price is not an input of any rule here; the premium is the measurement.

use super::market_jst::*;
use super::market_score::holm;
use super::nprandom::Pcg64;
use super::stats::{mean, percentile, sorted_copy};
use super::DcfError;
use rayon::prelude::*;
use std::fmt::Write as _;

type R<T> = Result<T, DcfError>;

/// Bootstrap draws, seed and one-sided level (R-6).
pub const REPS: usize = 10_000;
pub const SEED: u64 = 20_261_121;
pub const ALPHA: f64 = 0.05;
/// Phases (one horizon) and the bootstrap block of the primary, in calendar years (R-6).
pub const PHASES: usize = 10;
pub const BLOCK: usize = 10;
/// The block of the fragility check (R-9).
pub const BLOCK_FRAGILE: usize = 20;
/// "Fragile" when the primary passes and the p at block 20 is above this (R-9).
pub const FRAGILE_P: f64 = 0.10;
/// A country starts its out-of-sample forecast with this many complete pairs (R-5.5).
pub const MIN_PAIRS_OOS: usize = 20;
/// A country is in the Holm family with this many pairs in at least one phase (R-8).
pub const MIN_WINDOWS_FAMILY: usize = 8;
/// R-9 size simulation: panels, bootstrap draws for each panel, AR(1) coefficient, the correlation of the innovations
/// of premium and return (Stambaugh), the correlation between two countries, the burn-in of the AR(1), the rejection
/// rate above which the size condition holds. The design gives 1,000 panels and K = 999 (R-9); the burn-in is a choice.
pub const SIM_PANELS: usize = 1_000;
pub const SIM_K: usize = 999;
pub const SIM_RHO: f64 = 0.9;
pub const SIM_CORR_INNOVATIONS: f64 = -0.7;
pub const SIM_CORR_COUNTRIES: f64 = 0.5;
pub const SIM_BURN_IN: usize = 100;
pub const SIM_SIZE_LIMIT: f64 = 0.10;
/// The terms of the data (design section 2): licence, citation and the use limit. Each output that holds a JST value or a
/// value derived from JST starts with this text.
pub const NOTICE: &str = "\
JST Macrohistory Database, release R6 (2022), https://www.macrohistory.net/database/. Licence CC BY-NC-SA 4.0.
Cite: Jordà, Schularick and Taylor (2017), NBER Macroeconomics Annual 2016, vol. 31. Also Jordà, Knoll, Kuvshinov, Schularick and Taylor (2019), QJE 134(3), 1225-1298.
research use; not an input of a real-money decision (CC BY-NC)
";

/// The notice as comment lines (prefix \"# \") for the first lines of a CSV file.
pub fn notice_comment() -> String {
    NOTICE.lines().map(|l| format!("# {l}\n")).collect()
}
/// Length of the descriptive blocks (R-8).
pub const DESCRIPTIVE_BLOCK_YEARS: i32 = 30;

/// One pair (premium, outcome) or none, by calendar index of the index year.
pub type Cell = Option<(f64, f64)>;
/// A panel: one row for each country, one cell for each index year.
pub type Panel = Vec<Vec<Cell>>;

/// The run settings. `Config::design()` gives the frozen values; a test can use a smaller `reps` or `sim_panels`.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub series_end: i32,
    pub reps: usize,
    pub seed: u64,
    pub sim_panels: usize,
    pub sim_k: usize,
}

impl Config {
    pub fn design() -> Config {
        Config { series_end: SERIES_END, reps: REPS, seed: SEED, sim_panels: SIM_PANELS, sim_k: SIM_K }
    }
}

// ---------------------------------------------------------------------------
// R-6: the statistic
// ---------------------------------------------------------------------------

/// b_hat: the mean over the phases of b_k, with b_k = sum(x - xbar_ik)(y - ybar_ik) / sum (x - xbar_ik)^2, the means
/// within country and phase. A country enters a phase with at least 2 pairs. A phase without variance of x is not
/// counted. The phase of calendar position `pos` is `pos mod 10`. `src` maps the position of a pseudo-sample to the
/// calendar index that it copies (all countries use the same years); `None` is the identity.
pub fn b_hat(panel: &[Vec<Cell>], src: Option<&[usize]>) -> Option<f64> {
    let t = panel.first()?.len();
    let mut acc = vec![[0.0f64; 5]; panel.len() * PHASES];
    for (i, row) in panel.iter().enumerate() {
        for pos in 0..t {
            let s = src.map_or(pos, |v| v[pos]);
            if let Some((x, y)) = row[s] {
                let a = &mut acc[i * PHASES + pos % PHASES];
                a[0] += 1.0;
                a[1] += x;
                a[2] += y;
                a[3] += x * x;
                a[4] += x * y;
            }
        }
    }
    let mut bs = Vec::new();
    for k in 0..PHASES {
        let (mut num, mut den, mut scale) = (0.0, 0.0, 0.0);
        for i in 0..panel.len() {
            let a = acc[i * PHASES + k];
            if a[0] >= 2.0 {
                den += a[3] - a[1] * a[1] / a[0];
                num += a[4] - a[1] * a[2] / a[0];
                scale += a[3];
            }
        }
        if scale > 0.0 && den > 1e-12 * scale {
            bs.push(num / den);
        }
    }
    if bs.is_empty() {
        None
    } else {
        Some(mean(&bs))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    pub b_hat: f64,
    pub p: f64,
}

/// The circular block bootstrap (R-6): blocks of `block` consecutive calendar years, start uniform on the circle, the
/// same years for all countries. One-sided p = (1 + #{b* - b_hat >= b_hat}) / (K + 1). A pseudo-sample without a statistic
/// is not counted as an exceedance.
pub fn bootstrap(panel: &[Vec<Cell>], block: usize, reps: usize, seed: u64) -> Option<Boot> {
    let b0 = b_hat(panel, None)?;
    let t = panel[0].len();
    let mut rng = Pcg64::new(seed);
    let nb = t.div_ceil(block);
    let mut src = vec![0usize; t];
    let mut count = 0usize;
    for _ in 0..reps {
        for blk in 0..nb {
            let u = rng.bounded((t - 1) as u64)? as usize;
            for j in 0..block {
                let pos = blk * block + j;
                if pos >= t {
                    break;
                }
                src[pos] = (u + j) % t;
            }
        }
        if let Some(b) = b_hat(panel, Some(&src)) {
            if b - b0 >= b0 {
                count += 1;
            }
        }
    }
    Some(Boot { b_hat: b0, p: (1.0 + count as f64) / (reps as f64 + 1.0) })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oos {
    pub r2: f64,
    pub forecasts: usize,
}

/// The expanding-window out-of-sample R2 (R-6). At index position t the fit uses the pairs with s + 10 <= t. The forecast
/// of country i is ybar_i + b(t) (x_i(t) - xbar_i); b(t) is the pooled within-country OLS slope of those pairs (all
/// countries); the benchmark is ybar_i. A country forecasts with at least 20 pairs (R-5.5). R2 = 1 - SSE_model / SSE_bench, pooled.
pub fn oos_r2(panel: &[Vec<Cell>]) -> Option<Oos> {
    let t = panel.first()?.len();
    let c = panel.len();
    let mut acc = vec![[0.0f64; 5]; c];
    let (mut sse_m, mut sse_b, mut cnt) = (0.0, 0.0, 0usize);
    for pos in 0..t {
        if pos >= HORIZON as usize {
            for (i, row) in panel.iter().enumerate() {
                if let Some((x, y)) = row[pos - HORIZON as usize] {
                    let a = &mut acc[i];
                    a[0] += 1.0;
                    a[1] += x;
                    a[2] += y;
                    a[3] += x * x;
                    a[4] += x * y;
                }
            }
        }
        let (mut num, mut den) = (0.0, 0.0);
        for a in &acc {
            if a[0] >= 1.0 {
                den += a[3] - a[1] * a[1] / a[0];
                num += a[4] - a[1] * a[2] / a[0];
            }
        }
        if den <= 0.0 {
            continue;
        }
        let b = num / den;
        for (i, row) in panel.iter().enumerate() {
            let Some((x, y)) = row[pos] else { continue };
            let a = acc[i];
            if (a[0] as usize) < MIN_PAIRS_OOS {
                continue;
            }
            let (xm, ym) = (a[1] / a[0], a[2] / a[0]);
            sse_m += (y - (ym + b * (x - xm))).powi(2);
            sse_b += (y - ym).powi(2);
            cnt += 1;
        }
    }
    if cnt == 0 || sse_b <= 0.0 {
        return None;
    }
    Some(Oos { r2: 1.0 - sse_m / sse_b, forecasts: cnt })
}

// ---------------------------------------------------------------------------
// Panels from entries
// ---------------------------------------------------------------------------

/// A panel of a kind from the entries of the countries. A pair needs a covered entry and a premium.
pub fn panel_of(entries: &[Vec<Entry>], kind: Kind) -> Panel {
    entries.iter().map(|es| es.iter().map(|en| if en.covered() { Some((premium(&en.inputs?, kind).ok()?, en.outcome?)) } else { None }).collect()).collect()
}

/// Coverage: the pair has its inputs and outcome and R-7 does not remove it (no value test). Used for the family size m.
pub fn coverage_of(entries: &[Vec<Entry>]) -> Vec<Vec<bool>> {
    entries.iter().map(|es| es.iter().map(Entry::covered).collect()).collect()
}

/// R-8: the country is in the Holm family with at least 8 pairs in at least one phase.
pub fn in_family(cov: &[bool]) -> bool {
    (0..PHASES).any(|k| cov.iter().skip(k).step_by(PHASES).filter(|b| **b).count() >= MIN_WINDOWS_FAMILY)
}

/// R-3: the counts of dropped pairs of a country for the engine: covered pairs without a premium, by reason.
pub fn drop_counts(es: &[Entry], kind: Kind) -> Vec<(Why, usize)> {
    let mut v: Vec<(Why, usize)> = Vec::new();
    for en in es.iter().filter(|e| e.covered()) {
        if let Err(w) = premium(&en.inputs.expect("covered"), kind) {
            match v.iter_mut().find(|(k, _)| *k == w) {
                Some(x) => x.1 += 1,
                None => v.push((w, 1)),
            }
        }
    }
    v.sort();
    v
}

/// Code review: every covered pair has a premium or a named drop reason, never a silent drop. `Err` names the country.
pub fn check_accounting(names: &[String], entries: &[Vec<Entry>], panel: &[Vec<Cell>], kind: Kind) -> R<()> {
    for (n, (es, row)) in names.iter().zip(entries.iter().zip(panel)) {
        let covered = es.iter().filter(|e| e.covered()).count();
        let dropped: usize = drop_counts(es, kind).iter().map(|x| x.1).sum();
        if covered != count_pairs(row) + dropped {
            return Err(DcfError(format!("{n}: {covered} covered pairs, {} premiums and {dropped} named drops", count_pairs(row))));
        }
    }
    Ok(())
}

pub fn count_pairs(row: &[Cell]) -> usize {
    row.iter().filter(|c| c.is_some()).count()
}

// ---------------------------------------------------------------------------
// R-9: size simulation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Sim {
    pub panels: usize,
    pub rejection_rate: f64,
    pub mean_b_hat: f64,
    pub p95_b_hat: f64,
    /// Panels that gave no slope (no phase with variance in x): dropped from the rate, and counted here.
    pub no_slope: usize,
}

/// The simulated series of one panel: premium `x` (AR(1)), its innovations `eps`, and the annual excess return `r`, for
/// `c` countries and `steps` years. Both innovations have a common factor: two countries correlate 0.5. The return has no
/// link to the premium level; its innovation has correlation -0.7 with the premium innovation of the same country-year.
#[derive(Debug, Clone)]
pub struct SimSeries {
    pub x: Vec<Vec<f64>>,
    pub eps: Vec<Vec<f64>>,
    pub r: Vec<Vec<f64>>,
}

pub fn simulate_series(c: usize, steps: usize, rng: &mut Pcg64) -> SimSeries {
    let (a, b) = (SIM_CORR_COUNTRIES.sqrt(), (1.0 - SIM_CORR_COUNTRIES).sqrt());
    let w = (1.0 - SIM_CORR_INNOVATIONS * SIM_CORR_INNOVATIONS).sqrt();
    let mut out = SimSeries { x: vec![vec![0.0; steps]; c], eps: vec![vec![0.0; steps]; c], r: vec![vec![0.0; steps]; c] };
    for s in 0..steps {
        let (f1, f2) = (rng.standard_normal(), rng.standard_normal());
        for i in 0..c {
            let eps = a * f1 + b * rng.standard_normal();
            let wi = a * f2 + b * rng.standard_normal();
            out.eps[i][s] = eps;
            out.r[i][s] = SIM_CORR_INNOVATIONS * eps + w * wi;
            out.x[i][s] = eps + if s > 0 { SIM_RHO * out.x[i][s - 1] } else { 0.0 };
        }
    }
    out
}

/// The panel of one simulation: index position `t` is series step `burn + t`; the predictor is the premium of that step and
/// the outcome is the mean of the next 10 annual returns. A pair exists where `mask` is true.
pub fn sim_panel(x: &[Vec<f64>], r: &[Vec<f64>], mask: &[Vec<bool>], burn: usize) -> Panel {
    (0..mask.len())
        .map(|i| {
            (0..mask[i].len())
                .map(|t| {
                    let s = burn + t;
                    mask[i][t].then(|| (x[i][s], r[i][s + 1..=s + HORIZON as usize].iter().sum::<f64>() / HORIZON as f64))
                })
                .collect()
        })
        .collect()
}

/// The bootstrap seed of simulated panel `i` (1, 2, ...): the fixed base seed plus the panel index (record R0b item 15).
pub fn panel_seed(base: u64, i: usize) -> u64 {
    base + i as u64
}

/// The bootstrap of each simulated panel: panel `i` (from 1) uses `panel_seed(base, i)`. `size_simulation` uses this function.
pub fn panel_boots(all: &[Panel], k: usize, base: u64) -> Vec<Option<Boot>> {
    all.par_iter().enumerate().map(|(i, p)| bootstrap(p, BLOCK, k, panel_seed(base, i + 1))).collect()
}

/// The size simulation on the pattern of pairs `mask[i][t]`. The data stream is seeded with `base`; panel `i` (from 1)
/// bootstraps with `panel_seed(base, i)` and `k` draws. The statistic and bootstrap are those of the primary. The rejection
/// rate is the share of panels with p < 0.05 among the panels with a slope; the others are counted in `no_slope`.
pub fn size_simulation(mask: &[Vec<bool>], panels: usize, k: usize, base: u64) -> Option<Sim> {
    let c = mask.len();
    let t = mask.first()?.len();
    let steps = SIM_BURN_IN + t + HORIZON as usize;
    let mut rng = Pcg64::new(base);
    let all: Vec<Panel> = (0..panels)
        .map(|_| {
            let s = simulate_series(c, steps, &mut rng);
            sim_panel(&s.x, &s.r, mask, SIM_BURN_IN)
        })
        .collect();
    sim_from_boots(panel_boots(&all, k, base))
}

/// The summary of the panel bootstraps: a panel without a slope (`None`) is not in the rate and is counted in `no_slope`.
pub fn sim_from_boots(res: Vec<Option<Boot>>) -> Option<Sim> {
    let no_slope = res.iter().filter(|b| b.is_none()).count();
    let boots: Vec<Boot> = res.into_iter().flatten().collect();
    if boots.is_empty() {
        return None;
    }
    let bs: Vec<f64> = boots.iter().map(|b| b.b_hat).collect();
    let rej = boots.iter().filter(|b| b.p < ALPHA).count() as f64 / boots.len() as f64;
    Some(Sim { panels: boots.len(), rejection_rate: rej, mean_b_hat: mean(&bs), p95_b_hat: percentile(&sorted_copy(&bs), 95.0), no_slope })
}

// ---------------------------------------------------------------------------
// The rule of a test and the class
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Test {
    pub boot: Option<Boot>,
    pub oos: Option<Oos>,
}

/// R-6: p < 0.05 AND OOS R2 > 0; and when the simulated rejection rate is above 0.10, b_hat above the 95th percentile.
pub fn meets_rule(t: &Test, sim: Option<&Sim>) -> bool {
    let base = t.boot.is_some_and(|b| b.p < ALPHA) && t.oos.is_some_and(|o| o.r2 > 0.0);
    let size_ok = match sim {
        Some(s) if s.rejection_rate > SIM_SIZE_LIMIT => t.boot.is_some_and(|b| b.b_hat > s.p95_b_hat),
        _ => true,
    };
    base && size_ok
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Pass,
    Mixed,
    Fail,
}

/// Section 5 of the design.
pub fn classify(primary_meets: bool, engine_oos_below_p1: bool, any_country_rejects: bool, fragile: bool) -> Class {
    if !primary_meets || engine_oos_below_p1 {
        Class::Fail
    } else if any_country_rejects && !fragile {
        Class::Pass
    } else {
        Class::Mixed
    }
}

/// One country of the family step: its bootstrap result and whether it is in the Holm family.
#[derive(Debug, Clone, Copy)]
pub struct CountryRow {
    pub boot: Option<Boot>,
    pub in_family: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decisions {
    /// Holm-adjusted p of each country; `None` outside the family. A family country without a result counts as p = 1.
    pub adjusted: Vec<Option<f64>>,
    /// At least one family country has an adjusted p below 0.05.
    pub any_reject: bool,
    /// Countries with a positive slope (any country with a slope, in the family or not).
    pub positive: usize,
}

/// R-8: the Holm family, the rejection count and the positive-slope count, from the country results.
pub fn country_decisions(rows: &[CountryRow]) -> Decisions {
    let idx: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].in_family).collect();
    let ps: Vec<f64> = idx.iter().map(|i| rows[*i].boot.map_or(1.0, |b| b.p)).collect();
    let adj = holm(&ps);
    let mut adjusted = vec![None; rows.len()];
    for (k, i) in idx.iter().enumerate() {
        adjusted[*i] = Some(adj[k]);
    }
    Decisions { any_reject: adjusted.iter().flatten().any(|a| *a < ALPHA), positive: rows.iter().filter(|r| r.boot.is_some_and(|b| b.b_hat > 0.0)).count(), adjusted }
}

/// R-9: "fragile" when the primary meets the rule and the p at block 20 is above 0.10 (0.10 itself is not fragile). A missing
/// p at block 20 is not fragile.
pub fn is_fragile(primary_meets: bool, p20: Option<f64>) -> bool {
    primary_meets && p20.is_some_and(|p| p > FRAGILE_P)
}

/// The engine-failure comparison: the engine OOS R2 is below that of P1. A missing R2 on either side counts as below (the
/// engine does not show a better R2).
pub fn oos_below(engine: Option<Oos>, p1: Option<Oos>) -> bool {
    match (engine, p1) {
        (Some(a), Some(b)) => a.r2 < b.r2,
        _ => true,
    }
}

/// Record R0b item 13: the two panels restricted to the pairs where both premiums exist (the same cells in both).
pub fn common_panels(a: &[Vec<Cell>], b: &[Vec<Cell>]) -> (Panel, Panel) {
    let pick = |x: &[Vec<Cell>], y: &[Vec<Cell>]| -> Panel { x.iter().zip(y).map(|(r, q)| r.iter().zip(q).map(|(c, d)| if d.is_some() { *c } else { None }).collect()).collect() };
    (pick(a, b), pick(b, a))
}

fn run_test(panel: &[Vec<Cell>], cfg: &Config) -> Test {
    Test { boot: bootstrap(panel, BLOCK, cfg.reps, cfg.seed), oos: oos_r2(panel) }
}

fn f4(x: Option<f64>) -> String {
    x.map_or("n/a".to_string(), |v| format!("{v:.4}"))
}

pub struct Report {
    pub text: String,
    pub pairs_csv: String,
    pub class: Option<Class>,
}

/// The state of one country at R1, with its reason. Never silent: each country of the file and of the design list gets one.
pub fn country_states(conv: &Convention, absent: &[&str], names: &[String], v: &Variant) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for r in &conv.rows {
        let design = COUNTRIES.contains(&r.country.as_str());
        let r0 = if r.checked == 0 {
            let m: Vec<&str> = r.missing.iter().copied().filter(|c| ["eq_tr", "eq_capgain", "eq_div_rtn"].contains(c)).collect();
            if m.is_empty() { String::new() } else { format!("; R-0 checked 0 years, no value in any year of {}", m.join(", ")) }
        } else {
            String::new()
        };
        let state = if !design {
            // the primary is the 15 countries of design section 2 (COUNTRIES); `run_with` takes no other
            if r.country == "USA" {
                "not in the design list (R0 item 11: the USA is not in the 15 by design)".to_string()
            } else if r.missing.is_empty() {
                "not in the design list (the 15 countries of design section 2)".to_string()
            } else {
                format!("not in the design list (the 15 countries of design section 2); missing input {} (no value in any year)", r.missing.join(", "))
            }
        } else if r.out {
            format!("out by R-0: {} of {} checked years fail", r.failed, r.checked)
        } else if let Some(es) = names.iter().position(|n| *n == r.country).map(|i| &v.entries[i]) {
            let n = es.iter().filter(|e| e.covered()).count();
            if n > 0 {
                format!("in the primary: {n} covered pairs{r0}")
            } else if !r.missing.is_empty() {
                format!("no covered pair: missing input {} (no value in any year){r0}", r.missing.join(", "))
            } else {
                let why = if !es.iter().any(|e| e.inputs.is_some()) {
                    "no index year has all predictor inputs (a segment, 11 years of D and cpi, or the long rate is short)"
                } else if !es.iter().any(|e| e.outcome.is_some()) {
                    "no index year has the 10 outcome years (eq_tr, bill_rate, cpi)"
                } else {
                    "R-7 removes every pair that has inputs and outcome"
                };
                format!("no covered pair: {why}{r0}")
            }
        } else {
            "in the file but not in the primary list of this run (no entries)".to_string()
        };
        out.push((r.country.clone(), state));
    }
    out.extend(absent.iter().map(|c| (c.to_string(), "absent from the file".to_string())));
    out
}

/// Code review, country level: each country of the file and each country of the design list has exactly one state.
pub fn check_country_states(conv: &Convention, absent: &[&str], states: &[(String, String)]) -> R<()> {
    let want = conv.rows.iter().map(|r| r.country.as_str()).chain(absent.iter().copied()).chain(COUNTRIES.iter().copied());
    for c in want {
        let k = states.iter().filter(|(n, s)| n == c && !s.is_empty()).count();
        if k != 1 {
            return Err(DcfError(format!("{c}: {k} country states, not exactly one")));
        }
    }
    Ok(())
}

pub struct Variant {
    pub y0: i32,
    pub entries: Vec<Vec<Entry>>,
    pub engine: Panel,
    pub p1: Panel,
}

pub fn variant(ctries: &[Ctry], lag: i32, r7: bool, cfg: &Config) -> R<Variant> {
    let y_last = cfg.series_end - HORIZON;
    let y0 = ctries.iter().filter_map(|c| c.first_index_year(lag)).min().ok_or_else(|| DcfError("no country has a first index year".into()))?;
    if y0 > y_last {
        return Err(DcfError(format!("the first index year {y0} is after the last index year {y_last}")));
    }
    let entries: Vec<Vec<Entry>> = ctries.iter().map(|c| entries(c, y0, y_last, lag, r7)).collect();
    let engine = panel_of(&entries, ENGINE);
    let p1 = panel_of(&entries, Kind::P1);
    Ok(Variant { y0, entries, engine, p1 })
}

/// R-0 and R-5, R-7, R-3 and the family size: the facts that need no outcome value and no score. `names` are the countries
/// of the primary after R-0.
pub fn r1_text(conv: &Convention, stats: &ReadStats, absent: &[&str], v: &Variant, names: &[String], full: &Variant, cfg: &Config) -> String {
    format!("{NOTICE}{}", r1_body(conv, stats, absent, v, names, full, cfg))
}

fn r1_body(conv: &Convention, stats: &ReadStats, absent: &[&str], v: &Variant, names: &[String], full: &Variant, cfg: &Config) -> String {
    let mut t = String::new();
    let w = &mut t;
    let _ = writeln!(w, "R1 ITEMS (design section 9; none reads a score)");
    let _ = writeln!(w, "0. Cells read: numeric {}, text {}, error (read as missing) {}, boolean {}, without a cell reference (skipped) {}.", stats.numeric_cells, stats.text_cells, stats.error_cells, stats.bool_cells, stats.no_ref_cells);
    let _ = writeln!(w, "1. R-0 convention check: |eq_tr - (eq_capgain + eq_div_rtn)| <= {CONVENTION_TOL}; a country leaves the primary above {:.0}% of its checked years.", CONVENTION_MAX_SHARE * 100.0);
    let _ = writeln!(w, "   Unit check: median |bill_rate| {:.6}, median |eq_tr| {:.6}; bill_rate scale {}.", conv.median_abs_bill, conv.median_abs_tr, conv.bill_scale);
    for r in &conv.rows {
        // "in" only for a country of the 15 that passes with at least one year checked; item 7 gives the final state
        let verdict = if r.checked == 0 {
            "no year checked (0 of 0)"
        } else if r.out {
            "OUT of the primary"
        } else if !COUNTRIES.contains(&r.country.as_str()) {
            "in (R-0 only)"
        } else {
            "in"
        };
        let _ = writeln!(w, "   {:<12} checked {:>4}  failed {:>4}  {verdict}", r.country, r.checked, r.failed);
    }
    let out: Vec<&str> = conv.rows.iter().filter(|r| r.out && COUNTRIES.contains(&r.country.as_str())).map(|r| r.country.as_str()).collect();
    let _ = writeln!(w, "2. Excluded countries (R-0): {}. Absent from the file: {}.", if out.is_empty() { "none".to_string() } else { out.join(", ") }, if absent.is_empty() { "none".to_string() } else { absent.join(", ") });
    let cov = coverage_of(&v.entries);
    let m = cov.iter().filter(|c| in_family(c)).count();
    let fam: Vec<&str> = names.iter().zip(&cov).filter(|(_, c)| in_family(c)).map(|(n, _)| n.as_str()).collect();
    let _ = writeln!(w, "3. m, the size of the Holm family (R-8, from coverage): {m} ({}).", fam.join(", "));
    let removed: Vec<usize> = v.entries.iter().zip(&full.entries).map(|(a, b)| b.iter().zip(a).filter(|(f, p)| f.covered() && !p.covered()).count()).collect();
    let _ = writeln!(w, "4. First index year of the test (R-5.2, smallest of the countries): {}. Last index year: {}.", v.y0, cfg.series_end - HORIZON);
    for ((n, es), rm) in names.iter().zip(&v.entries).zip(&removed) {
        let first = es.iter().find(|e| e.covered()).map(|e| e.year);
        let _ = writeln!(w, "   {n:<12} first covered pair {:>5}  covered pairs {:>4}  removed by R-7 {rm}", first.map_or("-".to_string(), |y| y.to_string()), es.iter().filter(|e| e.covered()).count());
    }
    let _ = writeln!(w, "   Pairs that R-7 removes, total: {}.", removed.iter().sum::<usize>());
    let _ = writeln!(w, "   Of these, removed only because the shortened P1 window touches a span (R0b item 14, R0c), by country; and covered pairs with fewer than 20 P1 values:");
    for (n, es) in names.iter().zip(&v.entries) {
        let lost = es.iter().filter(|e| e.excluded_by_p1 && e.inputs.is_some() && e.outcome.is_some()).count();
        let under = es.iter().filter(|e| e.covered() && e.inputs.is_some_and(|i| i.p1_from.is_none())).count();
        let _ = writeln!(w, "   {n:<12} lost {lost}  under20 {under}");
    }
    let _ = writeln!(w, "   Pairs without an outcome because an annual return is at or below -1 (X not finite), by country:");
    for (n, es) in names.iter().zip(&v.entries) {
        let c = es.iter().filter(|e| e.bad_return && e.inputs.is_some() && !e.excluded).count();
        let _ = writeln!(w, "   {n:<12} bad_return {c}");
    }
    let _ = writeln!(w, "5. Dropped pairs of the engine (R-3: no root, root at an end, r <= L, no positive dividend), covered pairs only:");
    for (n, es) in names.iter().zip(&v.entries) {
        let d = drop_counts(es, ENGINE);
        let s: Vec<String> = d.iter().map(|(k, c)| format!("{k} {c}")).collect();
        let total: usize = d.iter().map(|x| x.1).sum();
        let _ = writeln!(w, "   {n:<12} dropped {total}: {}", if s.is_empty() { "none".to_string() } else { s.join(", ") });
    }
    let _ = writeln!(w, "6. Size simulation: {} panels, K = {} bootstrap draws for each panel. Base seed {} (the data stream); panel i bootstraps with seed base + i.", cfg.sim_panels, cfg.sim_k, cfg.seed);
    let _ = writeln!(w, "   Simulation constants (conventions, not fitted to JST): AR(1) coefficient {SIM_RHO}, correlation of the innovations of premium and return {SIM_CORR_INNOVATIONS}, correlation between two countries {SIM_CORR_COUNTRIES}, burn-in {SIM_BURN_IN} years, size limit {SIM_SIZE_LIMIT}.");
    let _ = writeln!(w, "7. State of each country of the file and of the design list (one state and one reason each; the USA and any country outside the 15 are named, not dropped):");
    let states = country_states(conv, absent, names, v);
    for (c, s) in &states {
        let _ = writeln!(w, "   {c:<12} {s}");
    }
    if let Err(DcfError(m)) = check_country_states(conv, absent, &states) {
        let _ = writeln!(w, "   COUNTRY ACCOUNTING FAILED: {m}");
    }
    t
}

/// The full run. `j` is the data after `convention_check` and `to_decimals` have not run yet: this function runs them.
pub fn run(j: Jst, cfg: &Config, r1_only: bool) -> R<Report> {
    run_with(j, &ReadStats::default(), cfg, r1_only)
}

/// `run` with the cell counts of the reader (printed in the report).
pub fn run_with(mut j: Jst, stats: &ReadStats, cfg: &Config, r1_only: bool) -> R<Report> {
    let conv = convention_check(&j)?;
    to_decimals(&mut j, conv.bill_scale);
    let absent: Vec<&str> = COUNTRIES.iter().copied().filter(|c| !j.contains_key(*c)).collect();
    let names: Vec<String> = COUNTRIES.iter().filter(|c| j.contains_key(**c) && !conv.rows.iter().any(|r| r.country == **c && r.out)).map(|c| c.to_string()).collect();
    if names.is_empty() {
        return Err(DcfError("no country is left in the primary".into()));
    }
    let ctries = prepare(&j, &names);
    let prim = variant(&ctries, 1, true, cfg)?;
    #[cfg(test)]
    let prim = test_seam::silent_drop(prim);
    let full = variant(&ctries, 1, false, cfg)?;
    let mut t = String::from(NOTICE);
    let w = &mut t;
    let _ = writeln!(w, "JST SCORE of the engine premium. Design analysis/macro/2026-11-21-jst-design.md (frozen). A measurement; no JST value is in the repo.");
    let _ = writeln!(w, "Bootstrap: circular blocks of {BLOCK} calendar years shared by all countries, K = {}, seed {}, PCG64 (repo nprandom). Phases {PHASES}.", cfg.reps, cfg.seed);
    t += &r1_body(&conv, stats, &absent, &prim, &names, &full, cfg);
    let states = country_states(&conv, &absent, &names, &prim);
    #[cfg(test)]
    let states = test_seam::drop_state(states);
    check_country_states(&conv, &absent, &states)?;
    check_accounting(&names, &prim.entries, &prim.engine, ENGINE)?;
    let mut pairs_csv = notice_comment();
    pairs_csv.push_str("country,year,premium_engine,premium_p1,premium_gordon,outcome,status\n");
    for (n, es) in names.iter().zip(&prim.entries) {
        for en in es {
            let (eng, p1, gor) = match en.inputs {
                Some(i) => (premium(&i, ENGINE), premium(&i, Kind::P1), premium(&i, Kind::Gordon)),
                None => (Err("no_input"), Err("no_input"), Err("no_input")),
            };
            let f = |x: Result<f64, Why>| x.map_or(String::new(), |v| format!("{v:.8}"));
            let status = if en.excluded { "r7" } else if en.inputs.is_none() { "no_input" } else if en.outcome.is_none() { "no_outcome" } else { eng.err().unwrap_or("ok") };
            let _ = writeln!(pairs_csv, "{n},{},{},{},{},{},{status}", en.year, f(eng), f(p1), f(gor), en.outcome.map_or(String::new(), |v| format!("{v:.8}")));
        }
    }
    if r1_only {
        return Ok(Report { text: t, pairs_csv, class: None });
    }
    let w = &mut t;

    // primary tests and size simulation
    let eng_t = run_test(&prim.engine, cfg);
    let p1_t = run_test(&prim.p1, cfg);
    let mask = |p: &Panel| -> Vec<Vec<bool>> { p.iter().map(|r| r.iter().map(|c| c.is_some()).collect()).collect() };
    let sim_e = size_simulation(&mask(&prim.engine), cfg.sim_panels, cfg.sim_k, cfg.seed);
    let sim_p = size_simulation(&mask(&prim.p1), cfg.sim_panels, cfg.sim_k, cfg.seed);
    let line = |w: &mut String, name: &str, p: &Panel, tt: &Test| {
        let _ = writeln!(w, "  {name:<28} pairs {:>5}  b_hat {:>9}  p {:>8}  OOS R2 {:>9} ({} forecasts)", p.iter().map(|r| count_pairs(r)).sum::<usize>(), f4(tt.boot.map(|b| b.b_hat)), f4(tt.boot.map(|b| b.p)), f4(tt.oos.map(|o| o.r2)), tt.oos.map_or(0, |o| o.forecasts));
    };
    let _ = writeln!(w, "\nSIZE SIMULATION (R-9; the pattern of pairs of each primary test)");
    for (nm, s) in [("engine", &sim_e), ("P1", &sim_p)] {
        match s {
            Some(s) => {
                let _ = writeln!(w, "  {nm}: {} panels, rejection rate at {ALPHA}: {:.4}, mean b_hat under H0 (bias) {:.4}, 95th percentile of b_hat {:.4}; size condition {}; panels without a slope (dropped, counted): {}", s.panels, s.rejection_rate, s.mean_b_hat, s.p95_b_hat, if s.rejection_rate > SIM_SIZE_LIMIT { "ON (b_hat must be above the 95th percentile)" } else { "off" }, s.no_slope);
            }
            None => {
                let _ = writeln!(w, "  {nm}: no simulation");
            }
        }
    }
    let _ = writeln!(w, "\nPRIMARY (R-6: p < {ALPHA} AND OOS R2 > 0, plus the size condition)");
    line(w, "P1", &prim.p1, &p1_t);
    let p1_meets = meets_rule(&p1_t, sim_p.as_ref());
    let _ = writeln!(w, "  P1 rule: {}", if p1_meets { "PASS" } else { "FAIL" });
    line(w, "engine (L 2%, N 10)", &prim.engine, &eng_t);
    let eng_meets = meets_rule(&eng_t, sim_e.as_ref());
    // record R0b item 13: the engine-failure rule compares the two OOS R2 on the common pairs (both premiums present)
    let (eng_c, p1_c) = common_panels(&prim.engine, &prim.p1);
    let (oos_ec, oos_pc) = (oos_r2(&eng_c), oos_r2(&p1_c));
    let below = oos_below(oos_ec, oos_pc);
    let _ = writeln!(w, "  OOS R2 on each own pairs (descriptive): engine {} ({} forecasts), P1 {} ({} forecasts)", f4(eng_t.oos.map(|o| o.r2)), eng_t.oos.map_or(0, |o| o.forecasts), f4(p1_t.oos.map(|o| o.r2)), p1_t.oos.map_or(0, |o| o.forecasts));
    let _ = writeln!(w, "  OOS R2 on the common pairs (R0b item 13, {} pairs; this decides the engine-failure rule): engine {} ({} forecasts), P1 {} ({} forecasts)", eng_c.iter().map(|r| count_pairs(r)).sum::<usize>(), f4(oos_ec.map(|o| o.r2)), oos_ec.map_or(0, |o| o.forecasts), f4(oos_pc.map(|o| o.r2)), oos_pc.map_or(0, |o| o.forecasts));
    let _ = writeln!(w, "  engine rule: {}; engine OOS R2 below P1 OOS R2 (common pairs): {}", if eng_meets { "PASS" } else { "FAIL" }, below);

    // block 20
    let b20 = bootstrap(&prim.engine, BLOCK_FRAGILE, cfg.reps, cfg.seed);
    let fragile = is_fragile(eng_meets, b20.map(|b| b.p));
    let _ = writeln!(w, "\nBLOCK-20 CHECK (R-9): engine b_hat {}, p {} at block {BLOCK_FRAGILE}; fragile: {fragile}", f4(b20.map(|b| b.b_hat)), f4(b20.map(|b| b.p)));

    // countries
    let cov = coverage_of(&prim.entries);
    let _ = writeln!(w, "\nCOUNTRY TESTS (R-8; the engine, one-sided bootstrap of the country, Holm over the family)");
    let mut results = Vec::new();
    for (i, _) in names.iter().enumerate() {
        let bt = bootstrap(&prim.engine[i..i + 1], BLOCK, cfg.reps, cfg.seed);
        results.push(CountryRow { boot: bt, in_family: in_family(&cov[i]) });
    }
    let dec = country_decisions(&results);
    let (any_reject, positive) = (dec.any_reject, dec.positive);
    for (i, n) in names.iter().enumerate() {
        let (bt, a) = (results[i].boot, dec.adjusted[i]);
        let _ = writeln!(w, "  {n:<12} pairs {:>4}  slope {:>9}  p {:>8}  {}", count_pairs(&prim.engine[i]), f4(bt.map(|b| b.b_hat)), f4(bt.map(|b| b.p)), match a {
            Some(a) => format!("family, Holm p {a:.4}{}", if a < ALPHA { " REJECT" } else { "" }),
            None => "not in the family".to_string(),
        });
    }
    let _ = writeln!(w, "  Countries with a positive slope: {positive} of {} (descriptive; the countries are dependent). At least one rejection in the family: {any_reject}.", names.len());

    // leave one out
    let _ = writeln!(w, "\nLEAVE-ONE-COUNTRY-OUT (R-8, descriptive; {} runs)", names.len());
    let loo: Vec<Option<Boot>> = (0..names.len())
        .into_par_iter()
        .map(|o| {
            let rest: Panel = prim.engine.iter().enumerate().filter(|(i, _)| *i != o).map(|(_, r)| r.clone()).collect();
            bootstrap(&rest, BLOCK, cfg.reps, cfg.seed)
        })
        .collect();
    let bs: Vec<f64> = loo.iter().flatten().map(|b| b.b_hat).collect();
    let keep = loo.iter().flatten().filter(|b| b.p < ALPHA).count();
    if bs.is_empty() {
        let _ = writeln!(w, "  no run has a slope");
    } else {
        let _ = writeln!(w, "  slope min {:.4}, max {:.4}; {keep} of {} runs keep p < {ALPHA}", bs.iter().cloned().fold(f64::INFINITY, f64::min), bs.iter().cloned().fold(f64::NEG_INFINITY, f64::max), loo.len());
    }

    // sensitivities (not scored)
    let _ = writeln!(w, "\nSENSITIVITIES (R-2, R-7; pre-registered, not scored; the same rule without the size condition)");
    let sens = |name: &str, v: &Variant, w: &mut String| -> bool {
        let e = run_test(&v.engine, cfg);
        let p = run_test(&v.p1, cfg);
        line(w, &format!("{name}, engine"), &v.engine, &e);
        line(w, &format!("{name}, P1"), &v.p1, &p);
        meets_rule(&e, None)
    };
    let lag0 = variant(&ctries, 0, true, cfg)?;
    let s_lag0 = sens("R-2 inputs at Y and Y-1", &lag0, w);
    let s_full = sens("R-7 full sample", &full, w);
    let _ = writeln!(w, "  Reading R-2: primary {} / sensitivity {}.{}", if eng_meets { "pass" } else { "fail" }, if s_lag0 { "pass" } else { "fail" }, if eng_meets && !s_lag0 { " A primary pass with a failing sensitivity is reported as it is." } else if !eng_meets && s_lag0 { " A primary fail with a passing sensitivity is not a pass." } else { "" });
    let _ = writeln!(w, "  Reading R-7: primary {} / full sample {}.{}", if eng_meets { "pass" } else { "fail" }, if s_full { "pass" } else { "fail" }, if eng_meets && !s_full { " Depends on the war years." } else if !eng_meets && s_full { " A primary fail with a passing full sample is not a pass." } else { "" });

    // descriptive
    let _ = writeln!(w, "\nDESCRIPTIVE ONLY (R-8; not scored, no family)");
    let _ = writeln!(w, "  P1 for each country:");
    for (i, n) in names.iter().enumerate() {
        let bt = bootstrap(&prim.p1[i..i + 1], BLOCK, cfg.reps, cfg.seed);
        let _ = writeln!(w, "    {n:<12} slope {:>9}  p {:>8}", f4(bt.map(|b| b.b_hat)), f4(bt.map(|b| b.p)));
    }
    let _ = writeln!(w, "  US engine family on the pooled panel (L 1%, L 3%, N 5, N 20, erp_gordon):");
    for (nm, kind) in [("L 1%", Kind::Engine { l: 0.01, n: 10 }), ("L 3%", Kind::Engine { l: 0.03, n: 10 }), ("N 5", Kind::Engine { l: 0.02, n: 5 }), ("N 20", Kind::Engine { l: 0.02, n: 20 }), ("erp_gordon", Kind::Gordon)] {
        let p = panel_of(&prim.entries, kind);
        let bt = bootstrap(&p, BLOCK, cfg.reps, cfg.seed);
        let _ = writeln!(w, "    {nm:<12} b_hat {:>9}  p {:>8}", f4(bt.map(|b| b.b_hat)), f4(bt.map(|b| b.p)));
    }
    let t_all = prim.engine[0].len() as i32;
    let _ = writeln!(w, "  Blocks of {DESCRIPTIVE_BLOCK_YEARS} years from {} (the last block ends at {}; its length is stated):", prim.y0, cfg.series_end - HORIZON);
    let mut s = 0i32;
    while s < t_all {
        let e_ = (s + DESCRIPTIVE_BLOCK_YEARS).min(t_all);
        let slice = |p: &Panel| -> Panel { p.iter().map(|r| r[s as usize..e_ as usize].to_vec()).collect() };
        let (be, bp) = (bootstrap(&slice(&prim.engine), BLOCK, cfg.reps, cfg.seed), bootstrap(&slice(&prim.p1), BLOCK, cfg.reps, cfg.seed));
        let _ = writeln!(w, "    {}-{} ({} years): engine b_hat {} p {}; P1 b_hat {} p {}", prim.y0 + s, prim.y0 + e_ - 1, e_ - s, f4(be.map(|b| b.b_hat)), f4(be.map(|b| b.p)), f4(bp.map(|b| b.b_hat)), f4(bp.map(|b| b.p)));
        s = e_;
    }
    let _ = writeln!(w, "  The US check (JST against Shiller) is not made by this command.");

    let class = classify(eng_meets, below, any_reject, fragile);
    let _ = writeln!(w, "\nCLASS (section 5): {:?}  (primary meets R-6: {eng_meets}; engine OOS R2 below P1: {below}; a country rejects: {any_reject}; fragile: {fragile})", class);
    let _ = writeln!(w, "  If the primary does not meet R-6, a country rejection is description only: no pooled support.");
    Ok(Report { text: t, pairs_csv, class: Some(class) })
}

pub const JST_USAGE: &str = "\
fa dcf market --jst FILE [--jst-sheet NAME] (--score FILE | --r1-only) [--pairs-out FILE]
  The JST test of the engine premium (design analysis/macro/2026-11-21-jst-design.md, frozen). The US engine is used unchanged.
  --jst FILE        JSTdatasetR6.xlsx (first sheet, or --jst-sheet NAME) or a CSV with the columns
                    country, year, eq_tr, eq_capgain, eq_div_rtn, bill_rate, ltrate, cpi
  --r1-only         print the facts of record R1 (R-0 check, excluded countries, m, first index year, pairs that R-7 removes,
                    dropped pairs, simulation settings) and stop: no statistic, no bootstrap, no score
  --score FILE      the full score (R-6, R-8, R-9, sensitivities) into FILE and on stdout
  --pairs-out FILE  CSV of the country-years of the primary (premium, outcome, status): derived values, keep it local; its first lines are the JST notice, as comments with the prefix \"# \"
  No random choice is free: K 10,000, block 10 years, seed 20261121 (PCG64); size simulation 1,000 panels, K 999.";

/// The command line of `fa dcf market --jst`.
pub fn command(args: &[String]) -> R<()> {
    let o = super::auto_cli::Opts::parse(args, &["--jst", "--jst-sheet", "--score", "--pairs-out"], &["--r1-only"])?;
    let file = o.get("--jst").ok_or_else(|| DcfError("--jst FILE is needed".into()))?;
    let r1 = o.flag("--r1-only");
    if r1 == o.get("--score").is_some() {
        return Err(DcfError("give exactly one of --score FILE and --r1-only".into()));
    }
    let j = read_file(file, o.get("--jst-sheet"))?;
    let rep = run_with(j.0, &j.1, &Config::design(), r1)?;
    if let Some(p) = o.get("--pairs-out") {
        std::fs::write(p, &rep.pairs_csv).map_err(|x| DcfError(format!("{p}: {x}")))?;
    }
    if let Some(sc) = o.get("--score") {
        std::fs::write(sc, &rep.text).map_err(|x| DcfError(format!("{sc}: {x}")))?;
    }
    print!("{}", rep.text);
    Ok(())
}

#[cfg(test)]
#[path = "market_jst_score_tests.rs"]
mod tests;

/// Test seam (test builds only): drops one engine premium without a named reason, so a test can show that `run_with`
/// stops on the accounting check. Real data cannot make this case; the seam guards the wiring of the check.
#[cfg(test)]
pub mod test_seam {
    use super::Variant;
    use std::cell::Cell as StdCell;
    thread_local! { pub static SILENT_DROP: StdCell<bool> = const { StdCell::new(false) }; }
    thread_local! { pub static DROP_STATE: StdCell<bool> = const { StdCell::new(false) }; }
    /// Removes the first country state, so a test can show that `run_with` stops on the country accounting.
    pub fn drop_state(mut s: Vec<(String, String)>) -> Vec<(String, String)> {
        if DROP_STATE.with(StdCell::get) && !s.is_empty() {
            s.remove(0);
        }
        s
    }
    pub fn silent_drop(mut v: Variant) -> Variant {
        if SILENT_DROP.with(StdCell::get) {
            if let Some(c) = v.engine.iter_mut().flat_map(|r| r.iter_mut()).find(|c| c.is_some()) {
                *c = None;
            }
        }
        v
    }
}
