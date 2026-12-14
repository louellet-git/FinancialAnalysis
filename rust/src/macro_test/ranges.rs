//! `fa macro ranges`: the 1-month ranges of section 2 of the E7 design page (gold, uranium, GLD, URA) and their tests.
//! Design: `analysis/macro/2026-12-06-e7-macro-model-design.md` (sections 1 to 3, 10) and record R1
//! (`analysis/macro/2026-12-06-e7-r1.md`). Ticket `T-20261214-e7-range-engine` (story E7.S3).
//!
//! The command reads files only (plus the IMF read at run time for uranium; it fails under cache-only). It gives
//! a test of a range and no forecast, no price target and no order. Not in this step: the challenger (HQM reader), the
//! driver test (H.10 reader), the signals, the option range.
//!
//! Fixed by the page and R1: zero centre; EWMA scale (funds: daily, weight 0.94, times sqrt(21), 60-return warm-up;
//! gold and uranium: monthly, weight 0.97); shape = expanding empirical quantiles of the standardised return, the
//! normal quantiles until 24 standardised returns exist; 80% and 50% ranges; static benchmark = quantiles of the
//! calibration returns; coverage band nominal +/- 1.96 SE; pinball loss at 9 deciles; paired block bootstrap (block 3,
//! 10,000 draws, seed 20261206, one-sided); "calibrated" = both coverages in the band AND the primary loss below the
//! static loss with p below 0.10; the windows of Table 3 and of R1 Table 2.
//!
//! Choices that the page and R1 do not make (listed in the report of the ticket; each is a named constant or one
//! function):
//! 1. EWMA start: the variance starts at the first squared return, then `s2 = w s2 + (1 - w) r^2` (C1).
//! 2. Monthly warm-up (gold, uranium): `MONTHLY_WARMUP` = 12 returns before the first scale is used (C2).
//! 3. Quantile of a sample: linear interpolation between order statistics, `h = (n - 1) p` (C3).
//! 4. Bootstrap form: circular blocks, the mean of d centred to 0 under the null, p = (1 + count) / (1 + draws) where
//!    count = draws with a centred mean at or above the observed mean; the generator is `ratemodels::rng::Rng` (C4).
//! 5. Fund returns: month-end close to month-end close (last close of the calendar month); the origin of a range is a
//!    month end, the target is the next month (C5).
//! 6. The shape sample for the range of target month k holds the standardised returns of the targets of the window
//!    start to k-1 only (known at the origin); for the funds and uranium the window start is the first target with a
//!    scale (C6).
//! 7. A gold or uranium month with no price, or a gap, stops the run (no fill) (C7).

use super::CmdError;
use crate::market::{commodity, price_cache};
use crate::ratemodels::rng::Rng;
use crate::trading::stats::norm_inv;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa macro ranges [--cache DIR] [--calibration-only]
  The 1-month ranges (80% and 50%) of the E7 design page for gold, uranium (IMF, read now), GLD and URA, with the static
  benchmark and the tests of section 2 (coverage, pinball loss, paired block bootstrap, the word \"calibrated\").
  --calibration-only   print only the calibration-window outputs (counts, first range date, coverage on the calibration
                       months). No return of a test month is read.
  --cache DIR          default <repo>/data/raw (GLD and URA closes, the World Bank gold file)
  The last full month is 2026-10. Cache-only (FA_CACHE_ONLY=1) stops the uranium read: the series is then \"not read\".";

pub const LAST_MONTH: &str = "2026-10";
pub const LAMBDA_DAILY: f64 = 0.94;
pub const LAMBDA_MONTHLY: f64 = 0.97;
pub const DAYS_PER_MONTH: f64 = 21.0;
pub const WARMUP_DAILY: usize = 60;
pub const MONTHLY_WARMUP: usize = 12;
pub const MIN_EMPIRICAL: usize = 24;
pub const BLOCK: usize = 3;
pub const DRAWS: usize = 10_000;
pub const SEED: u64 = 20_261_206;
pub const P_PASS: f64 = 0.10;
const DECILES: [f64; 9] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];

/// One series with its windows (months "YYYY-MM"). The calibration start of a fund is the page date; the first month
/// with a scale can be later.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Gold,
    Uranium,
    Fund(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    pub kind: Kind,
    pub cal: (&'static str, &'static str),
    pub test: (&'static str, &'static str),
}

pub const CASES: [Case; 4] = [
    Case { name: "gold (World Bank, as published)", kind: Kind::Gold, cal: ("1975-01", "2009-12"), test: ("2010-01", LAST_MONTH) },
    Case { name: "uranium (IMF)", kind: Kind::Uranium, cal: ("1992-01", "2012-12"), test: ("2013-01", LAST_MONTH) },
    Case { name: "GLD (branch 2)", kind: Kind::Fund("GLD"), cal: ("2016-12", "2019-12"), test: ("2020-01", LAST_MONTH) },
    Case { name: "URA (branch 2)", kind: Kind::Fund("URA"), cal: ("2016-12", "2020-12"), test: ("2021-01", LAST_MONTH) },
];

/// The check of the page: the gold test to 2025-05 (before the source change of 2025-06).
pub const GOLD_CHECK: Case = Case { name: "gold (check: to 2025-05)", kind: Kind::Gold, cal: ("1975-01", "2009-12"), test: ("2010-01", "2025-05") };

// ----------------------------------------------------------------------------------------------
// Month helpers
// ----------------------------------------------------------------------------------------------

fn month_index(m: &str) -> Result<i64, String> {
    let (y, mo) = m.split_once('-').ok_or_else(|| format!("bad month '{m}'"))?;
    match (y.parse::<i64>(), mo.parse::<i64>()) {
        (Ok(y), Ok(mo)) if (1..=12).contains(&mo) && y.len_ok() => Ok(y * 12 + mo - 1),
        _ => Err(format!("bad month '{m}'")),
    }
}

trait LenOk {
    fn len_ok(&self) -> bool;
}
impl LenOk for i64 {
    fn len_ok(&self) -> bool {
        (1000..=9999).contains(self)
    }
}

pub fn month_of_index(i: i64) -> String {
    format!("{:04}-{:02}", i.div_euclid(12), i.rem_euclid(12) + 1)
}

/// Months from `a` to `b`, both included (0 if `b` is before `a`).
pub fn months_between(a: &str, b: &str) -> usize {
    match (month_index(a), month_index(b)) {
        (Ok(x), Ok(y)) if y >= x => (y - x + 1) as usize,
        _ => 0,
    }
}

// ----------------------------------------------------------------------------------------------
// Scale, quantiles, scores
// ----------------------------------------------------------------------------------------------

/// The EWMA standard deviation after each return (choice C1: the variance starts at the first squared return).
pub fn ewma_scales(returns: &[f64], w: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(returns.len());
    let mut s2 = 0.0;
    for (k, r) in returns.iter().enumerate() {
        s2 = if k == 0 { r * r } else { w * s2 + (1.0 - w) * r * r };
        out.push(s2.sqrt());
    }
    out
}

/// The quantile of a sample by linear interpolation, `h = (n - 1) p` (choice C3). The sample is not sorted.
pub fn quantile7(xs: &[f64], p: f64) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let h = (n as f64 - 1.0) * p;
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(n - 1);
    v[lo] + (h - lo as f64) * (v[hi] - v[lo])
}

/// The quantile of the standardised return: empirical when `z` holds at least `MIN_EMPIRICAL` values, else normal.
pub fn shape_quantile(z: &[f64], p: f64) -> f64 {
    if z.len() >= MIN_EMPIRICAL {
        quantile7(z, p)
    } else {
        norm_inv(p)
    }
}

/// The pinball loss of the quantile `q` at level `tau` for the outcome `y`.
pub fn pinball(y: f64, q: f64, tau: f64) -> f64 {
    if y >= q {
        tau * (y - q)
    } else {
        (1.0 - tau) * (q - y)
    }
}

/// The mean pinball loss over the 9 deciles; `q` gives the quantile of each level.
pub fn mean_pinball(y: f64, q: &dyn Fn(f64) -> f64) -> f64 {
    DECILES.iter().map(|&t| pinball(y, q(t), t)).sum::<f64>() / DECILES.len() as f64
}

/// The standard error of a coverage `p` over `n` months.
pub fn coverage_se(p: f64, n: usize) -> f64 {
    (p * (1.0 - p) / n as f64).sqrt()
}

/// The band (nominal +/- 1.96 SE) and the smallest miscoverage found with 80% power (2.8 SE).
pub fn coverage_band(p: f64, n: usize) -> (f64, f64, f64) {
    let se = coverage_se(p, n);
    (p - 1.96 * se, p + 1.96 * se, 2.8 * se)
}

/// The one-sided p of a paired block bootstrap of the mean of `d` (null: mean at or below 0; choice C4). Circular
/// blocks of `block` months, the mean of `d` removed, `draws` draws. p = (1 + count) / (1 + draws), count = draws with a
/// mean at or above the observed mean.
pub fn block_bootstrap_p(d: &[f64], block: usize, draws: usize, seed: u64) -> f64 {
    let n = d.len();
    if n == 0 {
        return f64::NAN;
    }
    let mean = d.iter().sum::<f64>() / n as f64;
    let c: Vec<f64> = d.iter().map(|x| x - mean).collect();
    let mut rng = Rng::for_path(seed, 0);
    let nb = n.div_ceil(block);
    let mut count = 0usize;
    for _ in 0..draws {
        let mut sum = 0.0;
        let mut k = 0;
        'outer: for _ in 0..nb {
            let s = ((u128::from(rng.next_u64()) * n as u128) >> 64) as usize;
            for j in 0..block {
                sum += c[(s + j) % n];
                k += 1;
                if k == n {
                    break 'outer;
                }
            }
        }
        if sum / n as f64 >= mean {
            count += 1;
        }
    }
    (1.0 + count as f64) / (1.0 + draws as f64)
}

// ----------------------------------------------------------------------------------------------
// Targets: the scale at the origin and the return of the next month
// ----------------------------------------------------------------------------------------------

/// A month to forecast. `sigma` is the scale at the origin (the month end before), already for one month.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub month: String,
    pub sigma: f64,
    pub y: f64,
}

/// The targets of a monthly series ("YYYY-MM" to price). Only months up to `end` are used. The origin of the target
/// month m is the month m-1; the scale holds the returns up to m-1 and needs `MONTHLY_WARMUP` returns (C2). A gap stops (C7).
pub fn monthly_targets(prices: &std::collections::BTreeMap<String, f64>, end: &str) -> Result<Vec<Target>, String> {
    let end_i = month_index(end)?;
    let mut months: Vec<(i64, f64)> = vec![];
    for (m, p) in prices {
        let i = month_index(m)?;
        if i > end_i {
            continue;
        }
        if !(p.is_finite() && *p > 0.0) {
            return Err(format!("month {m}: price {p} is not positive"));
        }
        if let Some((j, _)) = months.last() {
            if i != j + 1 {
                return Err(format!("gap before {m} (no price for {}), the run stops", month_of_index(j + 1)));
            }
        }
        months.push((i, *p));
    }
    let r: Vec<f64> = months.windows(2).map(|w| (w[1].1 / w[0].1).ln()).collect();
    let sig = ewma_scales(&r, LAMBDA_MONTHLY);
    // r[k] is the return of month months[k+1]; the scale after r[k] is the scale at the origin months[k+1].
    let mut out = vec![];
    for k in 0..r.len().saturating_sub(1) {
        if k + 1 >= MONTHLY_WARMUP {
            out.push(Target { month: month_of_index(months[k + 2].0), sigma: sig[k], y: r[k + 1] });
        }
    }
    Ok(out)
}

/// The targets of a fund from daily closes (date, close). Only closes up to the end of month `end` are used. The origin
/// is a month end with at least `WARMUP_DAILY` daily returns (the last close of the month); the scale is the daily EWMA
/// at that close times sqrt(21); the target is the log return to the next month end (C5).
pub fn fund_targets(closes: &[(String, f64)], end: &str) -> Result<Vec<Target>, String> {
    let rows: Vec<&(String, f64)> = closes.iter().filter(|(d, _)| d.len() >= 7 && &d[..7] <= end).collect();
    if rows.iter().any(|(_, c)| !(c.is_finite() && *c > 0.0)) {
        return Err("a close is not positive".into());
    }
    let r: Vec<f64> = rows.windows(2).map(|w| (w[1].1 / w[0].1).ln()).collect();
    let sig = ewma_scales(&r, LAMBDA_DAILY);
    // The last close index of each calendar month.
    let mut ends: Vec<(String, usize)> = vec![];
    for (i, (d, _)) in rows.iter().enumerate() {
        let m = d[..7].to_string();
        match ends.last_mut() {
            Some(last) if last.0 == m => last.1 = i,
            _ => ends.push((m, i)),
        }
    }
    let mut out = vec![];
    for w in ends.windows(2) {
        let (_, i0) = &w[0];
        let (m1, i1) = &w[1];
        if month_index(m1)? != month_index(&w[0].0)? + 1 {
            return Err(format!("no close in the month after {}", w[0].0));
        }
        // returns up to close i0: r[..i0]; the count is i0.
        if *i0 >= WARMUP_DAILY {
            out.push(Target { month: m1.clone(), sigma: sig[i0 - 1] * DAYS_PER_MONTH.sqrt(), y: (rows[*i1].1 / rows[*i0].1).ln() });
        }
    }
    Ok(out)
}

// ----------------------------------------------------------------------------------------------
// The ranges
// ----------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub month: String,
    pub y: f64,
    pub lo80: f64,
    pub hi80: f64,
    pub lo50: f64,
    pub hi50: f64,
    pub pin: f64,
}

fn row_of(month: &str, y: f64, q: &dyn Fn(f64) -> f64) -> Row {
    Row { month: month.to_string(), y, lo80: q(0.1), hi80: q(0.9), lo50: q(0.25), hi50: q(0.75), pin: mean_pinball(y, q) }
}

/// The primary ranges for the targets with a month in `[from, to]`. The shape sample for a target holds the
/// standardised returns of the targets from `from` up to the target before it (C6).
pub fn primary_rows(targets: &[Target], from: &str, to: &str) -> Vec<Row> {
    let mut z: Vec<f64> = vec![];
    let mut rows = vec![];
    for t in targets.iter().filter(|t| t.month.as_str() >= from && t.month.as_str() <= to) {
        let q = |p: f64| t.sigma * shape_quantile(&z, p);
        rows.push(row_of(&t.month, t.y, &q));
        z.push(t.y / t.sigma);
    }
    rows
}

/// The static ranges: the quantiles of the returns of the calibration targets `[cal_from, cal_to]`, the same for each
/// target of `[from, to]`.
pub fn static_rows(targets: &[Target], cal: (&str, &str), from: &str, to: &str) -> Vec<Row> {
    let ys: Vec<f64> = targets.iter().filter(|t| t.month.as_str() >= cal.0 && t.month.as_str() <= cal.1).map(|t| t.y).collect();
    if ys.is_empty() {
        return vec![];
    }
    let q = |p: f64| quantile7(&ys, p);
    targets.iter().filter(|t| t.month.as_str() >= from && t.month.as_str() <= to).map(|t| row_of(&t.month, t.y, &q)).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Coverage {
    pub n: usize,
    pub cov80: f64,
    pub cov50: f64,
}

pub fn coverage(rows: &[Row]) -> Coverage {
    let n = rows.len();
    let share = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count() as f64 / n.max(1) as f64;
    Coverage { n, cov80: share(&|r| r.y >= r.lo80 && r.y <= r.hi80), cov50: share(&|r| r.y >= r.lo50 && r.y <= r.hi50) }
}

/// What the calibration window gives (no test month is read).
#[derive(Debug, Clone)]
pub struct CalOut {
    pub first_range: String,
    pub rows: Vec<Row>,
    pub cov: Coverage,
}

/// The calibration output. `targets` must end at or before the calibration end (the caller slices the data).
pub fn calibration_out(targets: &[Target], cal: (&str, &str)) -> Option<CalOut> {
    let rows = primary_rows(targets, cal.0, cal.1);
    let first = rows.first()?.month.clone();
    let cov = coverage(&rows);
    Some(CalOut { first_range: first, rows, cov })
}

#[derive(Debug, Clone)]
pub struct TestOut {
    pub cov: Coverage,
    pub in80: bool,
    pub in50: bool,
    pub loss_primary: f64,
    pub loss_static: f64,
    pub mean_d: f64,
    pub p: f64,
    pub calibrated: bool,
}

/// The full test on the test months. The primary shape sample runs on from the calibration start (expanding).
pub fn test_out(targets: &[Target], cal: (&str, &str), test: (&str, &str)) -> Option<TestOut> {
    let all = primary_rows(targets, cal.0, test.1);
    let prim: Vec<Row> = all.into_iter().filter(|r| r.month.as_str() >= test.0).collect();
    let stat = static_rows(targets, cal, test.0, test.1);
    if prim.is_empty() || prim.len() != stat.len() {
        return None;
    }
    let cov = coverage(&prim);
    let band = |p: f64| coverage_band(p, cov.n);
    let (l80, h80, _) = band(0.8);
    let (l50, h50, _) = band(0.5);
    let (in80, in50) = ((l80..=h80).contains(&cov.cov80), (l50..=h50).contains(&cov.cov50));
    let n = prim.len() as f64;
    let loss_primary = prim.iter().map(|r| r.pin).sum::<f64>() / n;
    let loss_static = stat.iter().map(|r| r.pin).sum::<f64>() / n;
    let d: Vec<f64> = stat.iter().zip(&prim).map(|(s, p)| s.pin - p.pin).collect();
    let mean_d = d.iter().sum::<f64>() / n;
    let p = block_bootstrap_p(&d, BLOCK, DRAWS, SEED);
    let calibrated = in80 && in50 && loss_primary < loss_static && p < P_PASS;
    Some(TestOut { cov, in80, in50, loss_primary, loss_static, mean_d, p, calibrated })
}

// ----------------------------------------------------------------------------------------------
// Data and report
// ----------------------------------------------------------------------------------------------

pub struct Uranium {
    pub months: std::collections::BTreeMap<String, f64>,
    pub read_date: String,
    pub sha256: String,
}

fn gold_months(cache: &Path) -> Result<(PathBuf, std::collections::BTreeMap<String, f64>), String> {
    let p = commodity::newest(&commodity::series_dir(cache)).ok_or("no World Bank file in the cache (ask Technology: fa sync)")?;
    let b = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok((p, commodity::read_series(&b, &commodity::SERIES[0])?.months))
}

fn fund_closes(cache: &Path, t: &str) -> Result<Vec<(String, f64)>, String> {
    let rows = price_cache::history(cache, t).ok_or_else(|| format!("{t}: no price file in the cache"))?;
    Ok(rows.into_iter().map(|r| (r.date, r.close)).collect())
}

fn flat_months(targets: &[Target], from: &str, to: &str) -> usize {
    targets.iter().filter(|t| t.month.as_str() >= from && t.month.as_str() <= to && t.y == 0.0).count()
}

/// The targets of a case, cut at `end` (the calibration end in the calibration-only mode).
fn targets_of(c: &Case, end: &str, gold: &Option<std::collections::BTreeMap<String, f64>>, ura: &Option<Uranium>, cache: &Path) -> Result<Vec<Target>, String> {
    match c.kind {
        Kind::Gold => monthly_targets(gold.as_ref().ok_or("gold: not read")?, end),
        Kind::Uranium => monthly_targets(&ura.as_ref().ok_or("uranium: not read")?.months, end),
        Kind::Fund(t) => fund_targets(&fund_closes(cache, t)?, end),
    }
}

fn pct(x: f64) -> String {
    format!("{:.1}%", 100.0 * x)
}

/// The report. `cal_only` stops before any test month.
pub fn report(cache: &Path, cal_only: bool, u_reader: &dyn Fn() -> Result<Uranium, String>) -> String {
    let mut s = String::new();
    let mode = if cal_only { "CALIBRATION ONLY: no return of a test month is read; no verdict" } else { "FULL RUN" };
    let _ = writeln!(s, "fa macro ranges: 1-month ranges, E7 design page section 2 and R1. {mode}.");
    let _ = writeln!(s, "Primary: zero centre, EWMA scale, expanding empirical shape (normal below {MIN_EMPIRICAL} standardised returns). Log returns; ranges are for log returns. Last full month {LAST_MONTH}.");
    let gold = match gold_months(cache) {
        Ok((p, m)) => {
            let _ = writeln!(s, "gold: {} ({} months, {} to {}); source break {}", p.display(), m.len(), m.keys().next().map_or("", |k| k), m.keys().last().map_or("", |k| k), commodity::GOLD_BREAK_MONTH);
            Some(m)
        }
        Err(e) => {
            let _ = writeln!(s, "gold: NOT READ: {e}");
            None
        }
    };
    let ura = match u_reader() {
        Ok(u) => {
            let _ = writeln!(s, "uranium: IMF PCPS G001.PURAN.USD.M read {} ; SHA-256 {} ; {} months", u.read_date, u.sha256, u.months.len());
            Some(u)
        }
        Err(e) => {
            let _ = writeln!(s, "uranium: NOT READ: {e}");
            None
        }
    };
    let mut cases = CASES.to_vec();
    if !cal_only {
        cases.insert(1, GOLD_CHECK);
    }
    for c in &cases {
        let _ = writeln!(s, "\n== {} == calibration {} to {}{}", c.name, c.cal.0, c.cal.1, if cal_only { String::new() } else { format!(", test {} to {} ({} months)", c.test.0, c.test.1, months_between(c.test.0, c.test.1)) });
        let end = if cal_only { c.cal.1 } else { c.test.1 };
        let targets = match targets_of(c, end, &gold, &ura, cache) {
            Ok(t) => t,
            Err(e) => {
                let _ = writeln!(s, "  not run: {e}");
                continue;
            }
        };
        let Some(cal) = calibration_out(&targets, c.cal) else {
            let _ = writeln!(s, "  not run: no target with a scale in the calibration window");
            continue;
        };
        let n = cal.cov.n;
        let _ = writeln!(s, "  calibration months with a range: {n} (page count {}); first range: {}", months_between(c.cal.0, c.cal.1), cal.first_range);
        if c.kind == Kind::Uranium {
            let _ = writeln!(s, "  flat months (zero change) in the calibration window: {}", flat_months(&targets, c.cal.0, c.cal.1));
        }
        let (l80, h80, _) = coverage_band(0.8, n);
        let (l50, h50, _) = coverage_band(0.5, n);
        let _ = writeln!(s, "  coverage on the calibration months (descriptive, expanding shape, no verdict): 80% range {} (band {} to {}); 50% range {} (band {} to {}); SE {:.3} / {:.3}", pct(cal.cov.cov80), pct(l80), pct(h80), pct(cal.cov.cov50), pct(l50), pct(h50), coverage_se(0.8, n), coverage_se(0.5, n));
        if cal_only {
            continue;
        }
        if c.kind == Kind::Uranium {
            let _ = writeln!(s, "  flat months in the test window: {}", flat_months(&targets, c.test.0, c.test.1));
        }
        match test_out(&targets, c.cal, c.test) {
            None => {
                let _ = writeln!(s, "  test not run: no test months");
            }
            Some(t) => {
                let (l80, h80, m80) = coverage_band(0.8, t.cov.n);
                let (l50, h50, m50) = coverage_band(0.5, t.cov.n);
                let _ = writeln!(s, "  test months N = {}", t.cov.n);
                let _ = writeln!(s, "  coverage 80%: {} (band {} to {}, SE {:.3}; smallest miscoverage found {:.1} points) {}", pct(t.cov.cov80), pct(l80), pct(h80), coverage_se(0.8, t.cov.n), 100.0 * m80, if t.in80 { "inside" } else { "OUTSIDE" });
                let _ = writeln!(s, "  coverage 50%: {} (band {} to {}, SE {:.3}; smallest miscoverage found {:.1} points) {}", pct(t.cov.cov50), pct(l50), pct(h50), coverage_se(0.5, t.cov.n), 100.0 * m50, if t.in50 { "inside" } else { "OUTSIDE" });
                let _ = writeln!(s, "  mean pinball loss (9 deciles, log-return units): primary {:.5}, static {:.5}; mean d (static - primary) {:.5}; one-sided p {:.4} (block {BLOCK}, {DRAWS} draws, seed {SEED})", t.loss_primary, t.loss_static, t.mean_d, t.p);
                let _ = writeln!(s, "  verdict: {}", if t.calibrated { "calibrated (no miscoverage above the power limit found; primary beats static)" } else { "not calibrated / not shown" });
            }
        }
    }
    s
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::Usage;
    if args.iter().any(|x| x == "-h" || x == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let mut i = 0;
    let mut cal_only = false;
    while i < args.len() {
        match args[i].as_str() {
            "--calibration-only" => i += 1,
            "--cache" => {
                if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                    return Err(Usage("--cache needs a value".into()));
                }
                i += 2;
            }
            o => return Err(Usage(format!("unknown argument '{o}'"))),
        }
    }
    if args.iter().any(|a| a == "--calibration-only") {
        cal_only = true;
    }
    let cache = flag(args, "--cache").map_or_else(|| repo.join("data").join("raw"), |c| if PathBuf::from(&c).is_absolute() { PathBuf::from(c) } else { repo.join(c) });
    let reader = || {
        let r = crate::market::imf_pcps::read_logged(&cache)?;
        Ok(Uranium { months: r.parsed.months, read_date: r.read_date, sha256: r.sha256 })
    };
    print!("{}", report(&cache, cal_only, &reader));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use crate::macro_test::data::{fmt_date, parse_date};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn ewma_scale_by_hand() {
        // r = 0.02, 0.01: s2 = 0.0004; then 0.94 x 0.0004 + 0.06 x 0.0001 = 0.000382.
        let s = ewma_scales(&[0.02, 0.01], 0.94);
        assert!(close(s[0], 0.02));
        assert!(close(s[1], 0.000382_f64.sqrt()));
        // Monthly weight: 0.97 x 0.0004 + 0.03 x 0.0001 = 0.000391.
        assert!(close(ewma_scales(&[0.02, 0.01], 0.97)[1], 0.000391_f64.sqrt()));
    }

    #[test]
    fn quantile_and_normal_fallback() {
        let v: Vec<f64> = (1..=24).rev().map(f64::from).collect();
        assert!(close(quantile7(&v, 0.5), 12.5)); // h = 11.5
        assert!(close(quantile7(&v, 0.1), 3.3)); // h = 2.3
        assert!(close(quantile7(&v, 0.0), 1.0));
        assert!(close(quantile7(&v, 1.0), 24.0));
        // 24 values: empirical. 23 values: normal (1.2815515...).
        assert!(close(shape_quantile(&v, 0.5), 12.5));
        assert!((shape_quantile(&v[..23], 0.9) - 1.2815515655).abs() < 1e-8);
        assert!(shape_quantile(&[], 0.5).abs() < 1e-9);
    }

    #[test]
    fn pinball_by_hand() {
        assert!(close(pinball(0.02, 0.01, 0.9), 0.009));
        assert!(close(pinball(0.0, 0.01, 0.1), 0.009));
        assert!(close(pinball(0.01, 0.01, 0.3), 0.0));
        // Mean over 9 deciles of a constant quantile 0 and y = 1: mean of the deciles = 0.5.
        assert!(close(mean_pinball(1.0, &|_| 0.0), 0.5));
    }

    #[test]
    fn coverage_se_and_band() {
        let se = coverage_se(0.8, 202);
        assert!((se - 0.028_1).abs() < 5e-5);
        let (lo, hi, m) = coverage_band(0.8, 202);
        assert!((lo - 0.745).abs() < 5e-4 && (hi - 0.855).abs() < 5e-4);
        assert!((m - 0.0788).abs() < 5e-4);
        let (lo, hi, m) = coverage_band(0.5, 82);
        assert!((lo - 0.392).abs() < 5e-4 && (hi - 0.608).abs() < 5e-4 && (m - 0.1546).abs() < 5e-4);
    }

    #[test]
    fn bootstrap_is_deterministic_and_has_hand_cases() {
        // All d equal and positive: centred to 0, no draw reaches the mean: p = 1 / 10001.
        assert!(close(block_bootstrap_p(&[0.5; 12], 3, 10_000, SEED), 1.0 / 10_001.0));
        // All d zero: every draw reaches the mean 0: p = 1.
        assert!(close(block_bootstrap_p(&[0.0; 12], 3, 10_000, SEED), 1.0));
        let d = [0.3, -0.1, 0.2, 0.4, -0.2, 0.1, 0.5, 0.0, 0.2, 0.3];
        let (a, b) = (block_bootstrap_p(&d, 3, 2_000, SEED), block_bootstrap_p(&d, 3, 2_000, SEED));
        assert_eq!(a, b);
        assert!(a < 0.05, "p {a}");
        // A negative mean gives a large p.
        let neg: Vec<f64> = d.iter().map(|x| -x).collect();
        assert!(block_bootstrap_p(&neg, 3, 2_000, SEED) > 0.8);
    }

    /// Weekday closes (no holidays) from a start date to an end date, a fixed pseudo-random walk.
    fn weekday_closes(from: &str, to: &str) -> Vec<(String, f64)> {
        let (a, b) = (parse_date(from).unwrap(), parse_date(to).unwrap());
        let mut out = vec![];
        let mut c = 100.0;
        let mut x: u64 = 12345;
        for d in a..=b {
            if (d + 4).rem_euclid(7) >= 5 {
                continue; // 1970-01-01 was a Thursday: (d + 4) mod 7 = 0 is Monday
            }
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let u = ((x >> 11) as f64 / (1u64 << 53) as f64) - 0.5;
            c *= (0.02 * u).exp();
            out.push((fmt_date(d), c));
        }
        out
    }

    #[test]
    fn window_counts_of_r1() {
        let gld = weekday_closes("2016-11-28", "2026-11-25");
        let ura = weekday_closes("2016-11-21", "2026-11-20");
        let g = fund_targets(&gld, LAST_MONTH).unwrap();
        let u = fund_targets(&ura, LAST_MONTH).unwrap();
        let (gc, uc) = (&CASES[2], &CASES[3]);
        assert_eq!(primary_rows(&g, gc.cal.0, gc.cal.1).len(), 34);
        assert_eq!(primary_rows(&g, gc.test.0, gc.test.1).len(), 82);
        assert_eq!(primary_rows(&u, uc.cal.0, uc.cal.1).len(), 46);
        assert_eq!(primary_rows(&u, uc.test.0, uc.test.1).len(), 70);
        assert_eq!(g[0].month, "2017-03");
        assert_eq!(u[0].month, "2017-03");
        // The page counts of the windows themselves.
        assert_eq!(months_between("1975-01", "2009-12"), 420);
        assert_eq!(months_between("2010-01", LAST_MONTH), 202);
        assert_eq!(months_between("1992-01", "2012-12"), 252);
        assert_eq!(months_between("2013-01", LAST_MONTH), 166);
    }

    #[test]
    fn data_after_the_cut_does_not_change_the_calibration() {
        let a = weekday_closes("2016-11-28", "2026-11-25");
        let mut b = a.clone();
        for (d, c) in b.iter_mut() {
            if d.as_str() > "2019-12-31" {
                *c *= 1000.0; // poison
            }
        }
        let cal = &CASES[2];
        let ta = fund_targets(&a, cal.cal.1).unwrap();
        let tb = fund_targets(&b, cal.cal.1).unwrap();
        assert_eq!(ta, tb);
        let (oa, ob) = (calibration_out(&ta, cal.cal).unwrap(), calibration_out(&tb, cal.cal).unwrap());
        assert_eq!(oa.cov, ob.cov);
        assert_eq!(oa.rows.len(), 34);
        assert_eq!(oa.first_range, "2017-03");
    }

    #[test]
    fn monthly_targets_gap_and_warmup() {
        let mut m = BTreeMap::new();
        for i in 0..30 {
            m.insert(month_of_index(1992 * 12 + i), 100.0 + i as f64);
        }
        let t = monthly_targets(&m, "2099-12").unwrap();
        // 30 prices, 29 returns; a target needs an origin scale with 12 returns: targets from the 13th return.
        assert_eq!(t.len(), 29 - MONTHLY_WARMUP);
        assert_eq!(t[0].month, month_of_index(1992 * 12 + 13));
        m.remove("1992-05");
        assert!(monthly_targets(&m, "2099-12").unwrap_err().contains("gap"));
    }

    #[test]
    fn expanding_shape_uses_only_earlier_targets() {
        // 30 targets, y = sigma x z. The 25th target has 24 earlier z values: empirical; the first 24 use the normal.
        let ts: Vec<Target> = (0..30).map(|i| Target { month: month_of_index(2000 * 12 + i), sigma: 1.0, y: (i as f64 - 14.5) / 10.0 }).collect();
        let rows = primary_rows(&ts, &ts[0].month, &ts[29].month);
        assert!(close(rows[0].hi80, norm_inv(0.9)));
        assert!(close(rows[23].hi80, norm_inv(0.9)));
        let z: Vec<f64> = ts[..24].iter().map(|t| t.y).collect();
        assert!(close(rows[24].hi80, quantile7(&z, 0.9)));
    }
}
