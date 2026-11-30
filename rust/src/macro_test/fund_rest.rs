//! `fa macro fund-drivers --rest`: the three tests of the frozen design `analysis/macro/2026-11-30-fund-rest-design.md`
//! (section 4, record R1). It adds to `fund_drivers.rs` and changes none of its rules.
//!
//! The command reads files only. It starts no download and sends no order. A fit is not a cause.
//!
//! Choices where the design is not explicit:
//! 1. Test A outcome = ln(1 + NAV return of the quarter) (layer 2, `decompose`); F = (ounces at the end - ounces at the start) /
//!    ounces at the start, with the ounces as read from the filing (`DocValues.ounces`, no settlement adjustment).
//! 2. Test B: P = the mean of the two monthly log returns of CEG and VST (equal weight). The model without P and the model with P
//!    both use `fund_drivers::analyse` (Newey-West lag 3, the expanding window of 24 fit months).
//! 3. Test C: daily returns are simple returns. The abnormal return is r - beta x r(SPY); beta = cov / var (OLS with an intercept)
//!    over the 250 trading days before 2025-05-23, with the days of the news windows of the same series taken out. A 2-day
//!    abnormal return is the sum of the two daily abnormal returns; the measure is its absolute value.
//! 4. Test C pool: all 2-day windows that do not touch a news-window day, taken without overlap from the start of the period
//!    (day i and i+1, then i+2 and i+3, a window that touches a news day is skipped by one day). The permutation draws from
//!    all consecutive 2-day windows of the period (they overlap), without replacement inside one draw.
//! 5. Test C p = (1 + count of random sets with a mean at or above the news mean) / (1 + 10000). Random source: the xoshiro256++
//!    stream of `ratemodels::rng` (seed 20261130, path 0); an index in 0..n is the high word of a 64 x 64 bit product.
//! 6. The URA-R basket weights: start-of-quarter N-PORT weights (record R3), buy and hold, each weight drifting with its price
//!    day by day. A member without a close in the quarter is left out of that quarter and the rest is renormalised.

use super::fund_drivers::{analyse, month_ends, monthly_group_outcomes, shifts, ticker_map, u_changes, Model, URead, URA_R};
use super::CmdError;
use crate::market::fund_attribution::{close_on, positions};
use crate::market::fund_gold::{cached_points, decompose, Point};
use crate::market::prices::PricePoint;
use crate::market::price_cache;
use crate::ratemodels::rng::Rng;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa macro fund-drivers --rest [--cache DIR] [--wgc FILE] [--exclude-event DATE]... [--out FILE]

The three tests of the frozen design analysis/macro/2026-11-30-fund-rest-design.md (A: GLD quarterly on fund flow and central-bank
buying; B: URA-R monthly with the AI-power proxy P; C: news-day moves of URA-R and GLD). The command reads files only.
  --cache DIR          default <repo>/data/raw (closes of CEG, VST, SPY, GLD and the 7 URA-R names; N-PORT reports; the GLD trust files)
  --wgc FILE           private CSV, outside the repo: quarter end YYYY-MM-DD, tonnes (12 rows). Without it test A runs with F only.
  --exclude-event DATE drop one news day from the tables of test C (the auditor's primary-source check); can be repeated
  --out FILE           JSON of the results only
A fit is not a cause. Four tests at 10%: one false positive is possible.";

/// Test A: the 12 quarter ends.
pub const A_ENDS: [&str; 12] = [
    "2023-12-31", "2024-03-31", "2024-06-30", "2024-09-30", "2024-12-31", "2025-03-31", "2025-06-30", "2025-09-30", "2025-12-31", "2026-03-31", "2026-06-30", "2026-09-30",
];
/// Test C: the URA-R news days (design 4.4 and record R2: 2026-08-06 is out; 5 days).
pub const URA_R_EVENTS: [&str; 5] = ["2025-05-23", "2025-05-29", "2025-08-12", "2026-01-09", "2026-07-06"];
/// Test C: the GLD news days, the FOMC decision days from 2025-05-01 to 2026-10-30.
/// Source: federalreserve.gov FOMC calendar (design record R2); the list agrees with the table of `s13_fomc_drift.rs`.
pub const GLD_EVENTS: [&str; 13] = [
    "2025-05-07", "2025-06-18", "2025-07-30", "2025-09-17", "2025-10-29", "2025-12-10", "2026-01-28", "2026-03-18", "2026-04-29", "2026-06-17", "2026-07-29", "2026-09-16", "2026-10-28",
];
pub const PERIOD: (&str, &str) = ("2025-05-01", "2026-10-30");
/// The 250 trading days of the beta end before this date.
pub const BETA_BEFORE: &str = "2025-05-23";
pub const BETA_DAYS: usize = 250;
pub const SEED: u64 = 20_261_130;
pub const N_PERM: usize = 10_000;
/// The first day of the daily series (the start of the quarter that holds the beta window).
const CALC_START: &str = "2024-04-30";
const P_LIMIT: f64 = 0.10;
/// Test B placebo: P alone, circular shifts 6..=30.
const B_MIN_SHIFT: usize = 6;

// ----------------------------------------------------------------------------------------------
// Test A
// ----------------------------------------------------------------------------------------------

/// F: the change of the ounces in the quarter as a fraction of the ounces at the start.
pub fn flow_f(oz_start: f64, oz_end: f64) -> f64 {
    (oz_end - oz_start) / oz_start
}

/// The WGC file: lines `YYYY-MM-DD,tonnes` (a header line, empty lines and `#` lines are skipped). Returns the tonnes in the
/// order of `ends`; a missing or doubled quarter is an error.
pub fn parse_wgc(text: &str, ends: &[&str]) -> Result<Vec<f64>, String> {
    let mut found: Vec<(String, f64)> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split(',');
        let (d, v) = (it.next().unwrap_or("").trim(), it.next().unwrap_or("").trim());
        let Some(t) = v.parse::<f64>().ok().filter(|x| x.is_finite()) else {
            if n == 0 || found.is_empty() {
                continue; // header
            }
            return Err(format!("WGC file line {}: no finite number (the value is not printed)", n + 1));
        };
        if crate::market::parse_date(d).is_none() {
            return Err(format!("WGC file line {}: no date YYYY-MM-DD", n + 1));
        }
        found.push((d.to_string(), t));
    }
    ends.iter()
        .map(|e| {
            let hits: Vec<f64> = found.iter().filter(|(d, _)| d == e).map(|(_, t)| *t).collect();
            match hits.as_slice() {
                [t] => Ok(*t),
                [] => Err(format!("WGC file: no row for the quarter end {e}")),
                _ => Err(format!("WGC file: the quarter end {e} is there more than once")),
            }
        })
        .collect()
}

/// Select the rows (quarter end, y, F) of the wanted quarter ends; a missing quarter is an error.
pub fn select_quarters(rows: &[(String, f64, f64)], ends: &[&str]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let (mut y, mut f) = (vec![], vec![]);
    for e in ends {
        let r = rows.iter().find(|r| r.0 == *e).ok_or_else(|| format!("test A: no quarter ending {e} (a filing is missing or flagged)"))?;
        y.push(r.1);
        f.push(r.2);
    }
    Ok((y, f))
}

/// The quarter rows of the trust: (period end, ln(1 + NAV return), F) for each pair of consecutive filings 85 to 100 days apart.
pub fn trust_quarters(points: &[Point]) -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    for w in points.windows(2) {
        let gap = crate::market::parse_date(&w[1].period_end).zip(crate::market::parse_date(&w[0].period_end)).map(|(b, a)| b - a);
        if !gap.is_some_and(|g| (85..=100).contains(&g)) {
            continue;
        }
        let d = decompose(&w[0], &w[1]);
        out.push((w[1].period_end.clone(), (1.0 + d.nav_ret).ln(), flow_f(w[0].doc.ounces, w[1].doc.ounces)));
    }
    out
}

#[derive(Debug, Serialize)]
pub struct TestA {
    pub model: Model,
    pub used_central_banks: bool,
    pub note: String,
}

pub fn test_a(y: &[f64], f: &[f64], cb: Option<&[f64]>) -> Result<TestA, String> {
    let labels: Vec<String> = A_ENDS.iter().map(|s| s.to_string()).collect();
    let (model, note) = match cb {
        Some(cb) => (analyse("GLD-A (F, CB)", y, &["F", "CB"], &[f, cb], &labels, true)?, String::new()),
        None => (analyse("GLD-A (F only)", y, &["F"], &[f], &labels, true)?, "no --wgc file: central-bank buying (CB) is not in the model; F only".to_string()),
    };
    Ok(TestA { used_central_banks: cb.is_some(), model, note })
}

// ----------------------------------------------------------------------------------------------
// Test B
// ----------------------------------------------------------------------------------------------

/// P: the equal-weight log return of two names (the mean of the two log returns).
pub fn equal_weight(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| (x + y) / 2.0).collect()
}

/// R2 gains of the shifted P: the count at or above the true gain and the p value. `r2_with` is called with a shifted P.
pub fn p_only_placebo(n: usize, gain_true: f64, gain_of_shift: &dyn Fn(usize) -> f64) -> (usize, usize, f64) {
    let sh = shifts(n, B_MIN_SHIFT);
    let count = sh.iter().filter(|k| gain_of_shift(**k) >= gain_true).count();
    (sh.len(), count, (1.0 + count as f64) / (1.0 + sh.len() as f64))
}

/// The words of test B.
pub fn words_b(p: f64, oos_with: f64, oos_without: f64) -> &'static str {
    if p < P_LIMIT && oos_with > oos_without {
        "consistent with the AI-power driver beyond the market and chips"
    } else {
        "not shown with this proxy"
    }
}

#[derive(Debug, Serialize)]
pub struct TestB {
    pub with_p: Model,
    pub without_p: Model,
    pub r2_gain: f64,
    pub shifts: usize,
    pub shifts_at_or_above: usize,
    pub placebo_p: f64,
    pub oos_r2_with: f64,
    pub oos_r2_without: f64,
    pub words: String,
}

pub fn test_b(y: &[f64], u: &[f64], s: &[f64], c: &[f64], p: &[f64], labels: &[String]) -> Result<TestB, String> {
    let n = y.len();
    let with_p = analyse("URA-R on U, S, C, P", y, &["U", "S", "C", "P"], &[u, s, c, p], labels, false)?;
    let without_p = analyse("URA-R on U, S, C", y, &["U", "S", "C"], &[u, s, c], labels, false)?;
    let gain_true = with_p.r2 - without_p.r2;
    let gain_of = |k: usize| -> f64 {
        let shifted: Vec<f64> = (0..n).map(|t| p[(t + n - k) % n]).collect();
        let r2 = analyse_r2(y, &[u, s, c, &shifted]);
        r2 - without_p.r2
    };
    let (n_sh, count, pv) = p_only_placebo(n, gain_true, &gain_of);
    let (ow, owo) = (with_p.oos.as_ref().map_or(f64::NAN, |o| o.r2), without_p.oos.as_ref().map_or(f64::NAN, |o| o.r2));
    Ok(TestB {
        r2_gain: gain_true,
        shifts: n_sh,
        shifts_at_or_above: count,
        placebo_p: pv,
        oos_r2_with: ow,
        oos_r2_without: owo,
        words: words_b(pv, ow, owo).to_string(),
        with_p,
        without_p,
    })
}

fn analyse_r2(y: &[f64], cols: &[&[f64]]) -> f64 {
    let x: Vec<Vec<f64>> = (0..y.len()).map(|t| std::iter::once(1.0).chain(cols.iter().map(|c| c[t])).collect()).collect();
    super::stats::ols(&x, y).map_or(f64::NAN, |f| f.r2)
}

// ----------------------------------------------------------------------------------------------
// Test C
// ----------------------------------------------------------------------------------------------

/// The 2-day window of an event: the first trading day on or after the event date (the first close after the event; the event
/// day itself if it is a trading day) and the next trading day. None if the second day is not in the list.
pub fn news_window(days: &[String], event: &str) -> Option<(usize, usize)> {
    let i = days.partition_point(|d| d.as_str() < event);
    (i + 1 < days.len()).then_some((i, i + 1))
}

/// The slope cov(r, m) / var(m).
pub fn beta_of(r: &[f64], m: &[f64]) -> f64 {
    let n = r.len() as f64;
    let (mr, mm) = (r.iter().sum::<f64>() / n, m.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (a, b) in r.iter().zip(m) {
        sxy += (a - mr) * (b - mm);
        sxx += (b - mm).powi(2);
    }
    sxy / sxx
}

/// The daily returns of a buy-and-hold basket. A member is (start weight, closes): closes[0] is the close at the start and
/// closes[1..] are the closes of the days. The weight of day j is the start weight x closes[j-1] / closes[0]; the return of
/// the day is sum(weight x return) / sum(weight).
pub fn basket_daily_returns(members: &[(f64, Vec<f64>)]) -> Vec<f64> {
    let n = members.first().map_or(0, |m| m.1.len().saturating_sub(1));
    (0..n)
        .map(|j| {
            let (mut num, mut den) = (0.0, 0.0);
            for (w, p) in members {
                let wj = w * p[j] / p[0];
                num += wj * (p[j + 1] / p[j] - 1.0);
                den += wj;
            }
            num / den
        })
        .collect()
}

/// An index in 0..n from a 64-bit draw (the high word of the product).
fn index_below(rng: &mut Rng, n: usize) -> usize {
    ((u128::from(rng.next_u64()) * n as u128) >> 64) as usize
}

/// The permutation: `n_perm` random sets of `k` distinct values of `vals`; the count of sets with a mean at or above `observed`.
/// Returns (count, p) with p = (1 + count) / (1 + n_perm).
pub fn permutation_p(vals: &[f64], k: usize, observed: f64, n_perm: usize, seed: u64) -> (usize, f64) {
    let mut rng = Rng::for_path(seed, 0);
    let mut idx: Vec<usize> = (0..vals.len()).collect();
    let mut count = 0;
    for _ in 0..n_perm {
        let mut sum = 0.0;
        for j in 0..k {
            let r = j + index_below(&mut rng, idx.len() - j);
            idx.swap(j, r);
            sum += vals[idx[j]];
        }
        if sum / k as f64 >= observed {
            count += 1;
        }
    }
    (count, (1.0 + count as f64) / (1.0 + n_perm as f64))
}

pub struct CParams<'a> {
    pub period: (&'a str, &'a str),
    pub beta_before: &'a str,
    pub beta_days: usize,
    pub n_perm: usize,
    pub seed: u64,
}

#[derive(Debug, Serialize)]
pub struct TestC {
    pub label: String,
    pub events_used: Vec<String>,
    pub windows: Vec<(String, String)>,
    pub beta: f64,
    pub beta_days_used: usize,
    pub news_windows: usize,
    pub mean_abs_news_pp: f64,
    pub pool_windows: usize,
    pub mean_abs_pool_pp: f64,
    pub permutations: usize,
    pub count_at_or_above: usize,
    pub p: f64,
    pub words: String,
}

/// Test C for one series. `days`, `ret` and `spy` are aligned: day i, the return of the series and of SPY on that day.
pub fn test_c(label: &str, days: &[String], ret: &[f64], spy: &[f64], events: &[String], prm: &CParams) -> Result<TestC, String> {
    let lo = days.partition_point(|d| d.as_str() < prm.period.0);
    let hi = days.partition_point(|d| d.as_str() <= prm.period.1).checked_sub(1).ok_or("test C: no day in the period")?;
    if hi <= lo {
        return Err(format!("{label}: no day in the period"));
    }
    let mut windows = vec![];
    for e in events {
        let (i, j) = news_window(days, e).ok_or_else(|| format!("{label}: no trading day after the event {e}"))?;
        if i < lo || j > hi {
            return Err(format!("{label}: the window of the event {e} ({} and {}) is outside the period", days[i], days[j]));
        }
        windows.push((i, j));
    }
    if windows.is_empty() {
        return Err(format!("{label}: no news day (the table is empty)"));
    }
    let news_days: BTreeSet<usize> = windows.iter().flat_map(|(i, j)| [*i, *j]).collect();
    // The windows of the beta sample: events inside the beta days are taken out too, so the table dates before the beta end count.
    let beta_end = days.partition_point(|d| d.as_str() < prm.beta_before);
    if beta_end < prm.beta_days {
        return Err(format!("{label}: only {beta_end} trading days before {}, need {}", prm.beta_before, prm.beta_days));
    }
    let mut early: BTreeSet<usize> = BTreeSet::new();
    for e in events {
        if let Some((i, j)) = news_window(days, e) {
            early.extend([i, j]);
        }
    }
    let idx: Vec<usize> = (beta_end - prm.beta_days..beta_end).filter(|i| !early.contains(i)).collect();
    let (br, bm): (Vec<f64>, Vec<f64>) = idx.iter().map(|i| (ret[*i], spy[*i])).unzip();
    let beta = beta_of(&br, &bm);
    let abn: Vec<f64> = ret.iter().zip(spy).map(|(r, m)| r - beta * m).collect();
    let two = |i: usize| (abn[i] + abn[i + 1]).abs();
    let all: Vec<f64> = (lo..hi).map(two).collect();
    let news: Vec<f64> = windows.iter().map(|(i, _)| two(*i)).collect();
    let news_mean = news.iter().sum::<f64>() / news.len() as f64;
    // The pool: windows without a news day, without overlap.
    let (mut pool, mut i) = (vec![], lo);
    while i < hi {
        if news_days.contains(&i) || news_days.contains(&(i + 1)) {
            i += 1;
        } else {
            pool.push(two(i));
            i += 2;
        }
    }
    if pool.is_empty() {
        return Err(format!("{label}: the pool of other windows is empty"));
    }
    let pool_mean = pool.iter().sum::<f64>() / pool.len() as f64;
    let (count, p) = permutation_p(&all, news.len(), news_mean, prm.n_perm, prm.seed);
    Ok(TestC {
        label: label.into(),
        events_used: events.to_vec(),
        windows: windows.iter().map(|(i, j)| (days[*i].clone(), days[*j].clone())).collect(),
        beta,
        beta_days_used: idx.len(),
        news_windows: news.len(),
        mean_abs_news_pp: news_mean * 100.0,
        pool_windows: pool.len(),
        mean_abs_pool_pp: pool_mean * 100.0,
        permutations: prm.n_perm,
        count_at_or_above: count,
        p,
        words: if p < P_LIMIT { "larger moves on the news days" } else { "not shown" }.to_string(),
    })
}

// ----------------------------------------------------------------------------------------------
// Data and run
// ----------------------------------------------------------------------------------------------

/// The aligned daily series from the cache: the trading days of SPY after `CALC_START` to the end of the period, the SPY
/// return, the GLD return and the URA-R basket return.
pub struct Daily {
    pub days: Vec<String>,
    pub spy: Vec<f64>,
    pub gld: Vec<f64>,
    pub ura_r: Vec<f64>,
    pub notes: Vec<String>,
}

fn closes_on(rows: &[PricePoint], q0: &str, days: &[&String]) -> Option<Vec<f64>> {
    std::iter::once(close_on(rows, q0)).chain(days.iter().map(|d| close_on(rows, d))).collect()
}

pub fn daily_from_cache(cache: &Path) -> Result<Daily, String> {
    let need = |t: &str| price_cache::history(cache, t).ok_or_else(|| format!("{t}: no price file in the cache"));
    let spy_rows = need("SPY")?;
    let gld_rows = need("GLD")?;
    let first = spy_rows.partition_point(|r| r.date.as_str() <= CALC_START);
    if first == 0 {
        return Err("SPY: no close on or before the start of the daily series".into());
    }
    let last = spy_rows.partition_point(|r| r.date.as_str() <= PERIOD.1);
    let days: Vec<String> = spy_rows[first..last].iter().map(|r| r.date.clone()).collect();
    let spy: Vec<f64> = (first..last).map(|i| spy_rows[i].close / spy_rows[i - 1].close - 1.0).collect();
    let gld: Vec<f64> = (first..last)
        .map(|i| match (close_on(&gld_rows, &spy_rows[i].date), close_on(&gld_rows, &spy_rows[i - 1].date)) {
            (Some(b), Some(a)) => Ok(b / a - 1.0),
            _ => Err(format!("GLD: no close on {}", spy_rows[i].date)),
        })
        .collect::<Result<_, _>>()?;
    // URA-R basket, quarter by quarter.
    let (reports, _) = super::fund_drivers::load_ura_reports(cache)?;
    let map = ticker_map();
    let qd = month_ends();
    let rows: Vec<(&str, Vec<PricePoint>)> = URA_R.iter().map(|t| (*t, price_cache::history(cache, t).unwrap_or_default())).collect();
    let mut ura_r: Vec<f64> = vec![];
    let mut notes = vec![];
    for k in 2..N_QUARTERS {
        let (q0, q1) = (&qd[3 * k], &qd[3 * k + 3]);
        let qdays: Vec<&String> = days.iter().filter(|d| d.as_str() > q0.as_str() && d.as_str() <= q1.as_str()).collect();
        if qdays.is_empty() {
            continue;
        }
        let r0 = super::fund_drivers::weight_report(&reports, q0).ok_or_else(|| format!("URA: no N-PORT report of {q0} (the weights of the quarter)"))?;
        let net0 = r0.net_assets.filter(|n| *n > 0.0).ok_or_else(|| format!("URA {}: no net assets", r0.report_date))?;
        let (pos, _) = positions(r0);
        let mut members: Vec<(f64, Vec<f64>)> = vec![];
        let mut left_out: Vec<String> = vec![];
        for p in &pos {
            let Some(t) = map.get(&p.isin).or_else(|| map.get(&p.cusip)) else { continue };
            let Some((_, prows)) = rows.iter().find(|(n, _)| *n == t.as_str()) else { continue };
            match closes_on(prows, q0, &qdays) {
                Some(c) if c.iter().all(|v| *v > 0.0) => members.push((p.val_usd / net0, c)),
                _ => left_out.push(t.clone()),
            }
        }
        if members.is_empty() {
            return Err(format!("URA-R: no member with closes in the quarter to {q1}"));
        }
        if !left_out.is_empty() {
            notes.push(format!("URA-R daily, quarter to {q1}: left out for a missing close: {}", left_out.join(", ")));
        }
        ura_r.extend(basket_daily_returns(&members));
    }
    if ura_r.len() != days.len() {
        return Err(format!("URA-R daily series has {} days, SPY has {}", ura_r.len(), days.len()));
    }
    Ok(Daily { days, spy, gld, ura_r, notes })
}

const N_QUARTERS: usize = 12;

#[derive(Debug, Serialize)]
pub struct RestResults {
    pub design: &'static str,
    pub test_a: Option<TestA>,
    pub test_b: Option<TestB>,
    pub test_c_ura_r: Option<TestC>,
    pub test_c_gld: Option<TestC>,
    pub not_run: Vec<String>,
    pub notes: Vec<String>,
}

pub struct RestOptions {
    pub wgc: Option<PathBuf>,
    pub exclude: Vec<String>,
}

fn events_of(table: &[&str], exclude: &[String]) -> Vec<String> {
    table.iter().filter(|d| !exclude.iter().any(|e| e == **d)).map(|d| d.to_string()).collect()
}

pub fn run_rest(cache: &Path, o: &RestOptions, u_reader: &dyn Fn() -> Result<URead, String>) -> RestResults {
    let mut res = RestResults { design: "analysis/macro/2026-11-30-fund-rest-design.md (R1)", test_a: None, test_b: None, test_c_ura_r: None, test_c_gld: None, not_run: vec![], notes: vec![] };
    if !o.exclude.is_empty() {
        res.notes.push(format!("news days excluded by --exclude-event: {}", o.exclude.join(", ")));
    }
    // Test A.
    let a = (|| -> Result<TestA, String> {
        let (points, errors) = cached_points(cache)?;
        let rows = trust_quarters(&points);
        let (y, f) = select_quarters(&rows, &A_ENDS)?;
        let cb = match &o.wgc {
            Some(p) => Some(parse_wgc(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?, &A_ENDS)?),
            None => None,
        };
        let mut t = test_a(&y, &f, cb.as_deref())?;
        // No yearly fits for test A: 4 points for 3 numbers in a year, and the output must stay results only (record R1).
        t.model.yearly.clear();
        if !errors.is_empty() {
            t.note = format!("{} {} filing(s) not read", t.note, errors.len()).trim().to_string();
        }
        Ok(t)
    })();
    match a {
        Ok(t) => res.test_a = Some(t),
        Err(e) => res.not_run.push(format!("test A: {e}")),
    }
    // Test B.
    let b = (|| -> Result<TestB, String> {
        let dates = month_ends();
        let u = u_reader()?;
        let um = u_changes(&u.months, &dates)?;
        let out = monthly_group_outcomes(cache, &dates)?;
        let ret = |t: &str| super::fund_drivers::log_returns_of(cache, t, &dates);
        let p = equal_weight(&ret("CEG")?, &ret("VST")?);
        let labels: Vec<String> = dates[1..].to_vec();
        test_b(&out.r, &um, &ret("SPY")?, &ret("SMH")?, &p, &labels)
    })();
    match b {
        Ok(t) => res.test_b = Some(t),
        Err(e) => res.not_run.push(format!("test B: {e}")),
    }
    // Test C.
    match daily_from_cache(cache) {
        Ok(d) => {
            res.notes.extend(d.notes.clone());
            let prm = CParams { period: PERIOD, beta_before: BETA_BEFORE, beta_days: BETA_DAYS, n_perm: N_PERM, seed: SEED };
            let ura_ev = events_of(&URA_R_EVENTS, &o.exclude);
            match test_c("URA-R basket", &d.days, &d.ura_r, &d.spy, &ura_ev, &prm) {
                Ok(t) => res.test_c_ura_r = Some(t),
                Err(e) => res.not_run.push(format!("test C URA-R: {e}")),
            }
            let gld_ev = events_of(&GLD_EVENTS, &o.exclude);
            if gld_ev.is_empty() {
                res.not_run.push("test C GLD: the FOMC table is empty (TODO of the head)".into());
            } else {
                match test_c("GLD", &d.days, &d.gld, &d.spy, &gld_ev, &prm) {
                    Ok(t) => res.test_c_gld = Some(t),
                    Err(e) => res.not_run.push(format!("test C GLD: {e}")),
                }
            }
        }
        Err(e) => res.not_run.push(format!("test C: {e}")),
    }
    res
}

pub fn report_text(r: &RestResults) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "FUND REST (frozen design {}): a fit is not a cause; rates and returns as decimals in the fits, percentage points where named", r.design);
    let ran = [r.test_a.is_some(), r.test_b.is_some(), r.test_c_ura_r.is_some(), r.test_c_gld.is_some()].iter().filter(|b| **b).count();
    let _ = writeln!(s, "Tests in the design: 4 (A, B, C for URA-R, C for GLD); tests that ran: {ran}. With four tests at 10%, one false positive is possible.");
    if let Some(a) = &r.test_a {
        let m = &a.model;
        let _ = writeln!(s, "\nTEST A, GLD quarterly NAV return on {}: n {}, df {}, Newey-West lag {}", if a.used_central_banks { "F and CB" } else { "F only" }, m.n, m.df, m.lag);
        if !a.note.is_empty() {
            let _ = writeln!(s, "  note: {}", a.note);
        }
        let _ = writeln!(s, "  R2 {:.3}", m.r2);
        for c in &m.coefs {
            let _ = writeln!(s, "  {:<10} {:>9.4}  se {:>8.4}  t {:>6.2}", c.name, c.beta, c.se_nw, c.t);
        }
        let _ = writeln!(s, "  placebo (all drivers shifted together, 2 to 10): {} shifts, {} at or above the true R2, p {:.3}; the smallest possible p is 0.10", m.shifts, m.shifts_at_or_above, m.placebo_p);
        let _ = writeln!(s, "  no out-of-sample check (12 points). words: {}", m.words);
        let _ = writeln!(s, "  direction: the flow of the same quarter can follow the price (buyers follow a rise), so the direction is not shown.");
    }
    if let Some(b) = &r.test_b {
        let _ = writeln!(s, "\nTEST B, URA-R monthly on U, S, C and P (CEG and VST, equal weight): n {}, df {}, Newey-West lag {}", b.with_p.n, b.with_p.df, b.with_p.lag);
        for c in &b.with_p.coefs {
            let _ = writeln!(s, "  {:<10} {:>9.4}  se {:>8.4}  t {:>6.2}", c.name, c.beta, c.se_nw, c.t);
        }
        let _ = writeln!(s, "  R2 with P {:.3}; without P {:.3}; gain of P {:+.3}", b.with_p.r2, b.without_p.r2, b.r2_gain);
        let _ = writeln!(s, "  placebo (P alone, circular shifts 6 to 30): {} shifts, {} with a gain at or above the true gain, p {:.3}", b.shifts, b.shifts_at_or_above, b.placebo_p);
        let _ = writeln!(s, "  out of sample (expanding window): R2 with P {:.3}; without P {:.3}", b.oos_r2_with, b.oos_r2_without);
        let _ = writeln!(s, "  words: {}", b.words);
        let _ = writeln!(s, "  limit: the shift of P alone cuts its link with S and C, so the placebo is conservative; P is a proxy of two power producers.");
    }
    for t in [&r.test_c_ura_r, &r.test_c_gld].into_iter().flatten() {
        let _ = writeln!(s, "\nTEST C, {}: beta to SPY {:.3} ({} days of the 250 before {BETA_BEFORE}, no news day)", t.label, t.beta, t.beta_days_used);
        let _ = writeln!(s, "  news windows (2 days each): {}; mean absolute 2-day abnormal return {:.3} pp", t.news_windows, t.mean_abs_news_pp);
        let _ = writeln!(s, "  other non-overlapping 2-day windows: {}; mean {:.3} pp", t.pool_windows, t.mean_abs_pool_pp);
        let _ = writeln!(s, "  permutation: {} random sets of {} windows, seed {SEED}; {} at or above the news mean; p {:.4}", t.permutations, t.news_windows, t.count_at_or_above, t.p);
        let _ = writeln!(s, "  words: {}", t.words);
        let w: Vec<String> = t.windows.iter().map(|(a, b)| format!("{a}+{b}")).collect();
        let _ = writeln!(s, "  windows: {}", w.join(", "));
    }
    for n in r.not_run.iter().chain(&r.notes) {
        let _ = writeln!(s, "note: {n}");
    }
    let _ = writeln!(s, "limits: 12 quarters is a very weak test; P is a proxy; the news days came from the press after the moves; a fit is not a cause.");
    s
}

fn flags(args: &[String], name: &str) -> Vec<String> {
    args.iter().enumerate().filter(|(_, a)| *a == name).filter_map(|(i, _)| args.get(i + 1).cloned()).collect()
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--rest" => i += 1,
            "--cache" | "--out" | "--wgc" | "--exclude-event" => {
                if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                    return Err(Usage(format!("{} needs a value", args[i])));
                }
                i += 2;
            }
            other => return Err(Usage(format!("unknown argument '{other}'"))),
        }
    }
    let one = |name: &str| flags(args, name).into_iter().next();
    let cache = one("--cache").map_or_else(|| repo.join("data").join("raw"), |c| if PathBuf::from(&c).is_absolute() { PathBuf::from(c) } else { repo.join(c) });
    let exclude = flags(args, "--exclude-event");
    for e in &exclude {
        if crate::market::parse_date(e).is_none() {
            return Err(Usage(format!("--exclude-event '{e}' is not a date YYYY-MM-DD")));
        }
    }
    let o = RestOptions { wgc: one("--wgc").map(PathBuf::from), exclude };
    let res = run_rest(&cache, &o, &|| super::fund_drivers::imf_u_reader(&cache));
    print!("{}", report_text(&res));
    if o.wgc.is_none() {
        println!("no --wgc file: test A ran with F only.");
    }
    if let Some(out) = one("--out") {
        let json = serde_json::to_string_pretty(&res).map_err(|e| Data(e.to_string()))?;
        std::fs::write(&out, json + "\n").map_err(|e| Data(format!("cannot write {out}: {e}")))?;
        println!("\nwrote {out}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    fn days(n: usize) -> Vec<String> {
        // Trading days Mon-Fri from 2025-05-01 (a Thursday): 05-01, 05-02, 05-05, ...
        let mut out = vec![];
        let mut d = mapcheck::dates::days_from_civil(2025, 5, 1);
        while out.len() < n {
            if (d + 3).rem_euclid(7) < 5 {
                out.push(mapcheck::dates::format(d));
            }
            d += 1;
        }
        out
    }

    /// 100 -> 103 ounces: F = 0.03. A fall of 10 of 200 is -0.05.
    #[test]
    fn flow_f_fixed_answer() {
        assert!(close(flow_f(100.0, 103.0), 0.03));
        assert!(close(flow_f(200.0, 190.0), -0.05));
    }

    #[test]
    fn wgc_file_is_read_by_quarter_end() {
        let ends = ["2024-03-31", "2024-06-30"];
        let t = parse_wgc("quarter_end,tonnes\n# note\n2024-06-30,20.5\n\n2024-03-31,-3.25\n", &ends).unwrap();
        assert_eq!(t, vec![-3.25, 20.5]);
        assert!(parse_wgc("2024-03-31,1\n", &ends).unwrap_err().contains("2024-06-30"));
        assert!(parse_wgc("2024-03-31,1\n2024-03-31,2\n2024-06-30,1\n", &ends).unwrap_err().contains("more than once"));
        assert!(parse_wgc("2024-03-31,1\nxx,2\n2024-06-30,1\n", &ends).is_err());
    }

    #[test]
    fn quarters_are_selected_by_end() {
        let rows = vec![("a".to_string(), 0.1, 0.2), ("b".to_string(), 0.3, 0.4)];
        assert_eq!(select_quarters(&rows, &["b", "a"]).unwrap(), (vec![0.3, 0.1], vec![0.4, 0.2]));
        assert!(select_quarters(&rows, &["c"]).is_err());
        assert_eq!(A_ENDS.len(), 12);
    }

    /// Test A on 12 points with y = 2 F + 1: R2 = 1, no shift reaches 1, count 0, p = 0.1, words as the quarterly rule.
    #[test]
    fn test_a_perfect_driver() {
        let f: Vec<f64> = (0..12).map(|i| ((i * 5 + 2) % 7) as f64 / 100.0).collect();
        let y: Vec<f64> = f.iter().map(|v| 1.0 + 2.0 * v).collect();
        let t = test_a(&y, &f, None).unwrap();
        assert!(close(t.model.r2, 1.0) && t.model.n == 12 && t.model.df == 10 && t.model.lag == 1);
        assert_eq!((t.model.shifts, t.model.shifts_at_or_above), (9, 0));
        assert!(close(t.model.placebo_p, 0.1));
        assert_eq!(t.model.words, "consistent with the drivers");
        assert!(t.note.contains("F only") && !t.used_central_banks);
        let cb: Vec<f64> = (0..12).map(|i| ((i * 3 + 1) % 5) as f64).collect();
        let t2 = test_a(&y, &f, Some(&cb)).unwrap();
        assert_eq!(t2.model.df, 9);
    }

    #[test]
    fn equal_weight_is_the_mean() {
        assert_eq!(equal_weight(&[0.1, -0.2], &[0.3, 0.0]), vec![0.2, -0.1]);
    }

    /// 25 shifts (6..=30 of 36). Gain at the true 0.5; shifts k give gain k/100 (below 0.5) except k = 7, 11 (0.5, 0.6): count 2,
    /// p = 3 / 26.
    #[test]
    fn p_only_placebo_count_and_p() {
        let g = |k: usize| match k {
            7 => 0.5,
            11 => 0.6,
            _ => k as f64 / 100.0,
        };
        let (n, count, p) = p_only_placebo(36, 0.5, &g);
        assert_eq!((n, count), (25, 2));
        assert!(close(p, 3.0 / 26.0));
        let (_, c0, p0) = p_only_placebo(36, 0.9, &g);
        assert_eq!(c0, 0);
        assert!(close(p0, 1.0 / 26.0));
    }

    #[test]
    fn word_rule_b() {
        assert_eq!(words_b(0.05, 0.2, 0.1), "consistent with the AI-power driver beyond the market and chips");
        assert_eq!(words_b(0.10, 0.2, 0.1), "not shown with this proxy");
        assert_eq!(words_b(0.05, 0.1, 0.1), "not shown with this proxy");
        assert_eq!(words_b(0.05, 0.0, 0.1), "not shown with this proxy");
    }

    /// P = a perfect part of y that U, S, C miss: the gain is large, and shifted P gives less, so p = 1 / 26 on a clean fixture.
    #[test]
    fn test_b_runs_on_a_fixture() {
        let w = |i: usize, k: usize| (((i * 37 + k * 11 + i * i * 3) % 17) as f64 - 8.0) / 100.0;
        let col = |k: usize| -> Vec<f64> { (0..36).map(|i| w(i, k)).collect() };
        let (u, s, c, p) = (col(1), col(2), col(3), col(4));
        let y: Vec<f64> = (0..36).map(|i| 0.3 * u[i] + 0.2 * s[i] + 2.0 * p[i]).collect();
        let labels = month_ends()[1..].to_vec();
        let t = test_b(&y, &u, &s, &c, &p, &labels).unwrap();
        assert!(close(t.with_p.r2, 1.0));
        assert!(t.r2_gain > 0.5);
        assert_eq!(t.shifts, 25);
        assert_eq!(t.shifts_at_or_above, 0);
        assert!(close(t.placebo_p, 1.0 / 26.0));
        assert_eq!(t.with_p.df, 31);
        assert!(t.oos_r2_with > t.oos_r2_without);
        assert!(t.words.starts_with("consistent"));
    }

    /// 2025-05-01 is a Thursday; 05-03 is a Saturday, 05-04 a Sunday. The window of a Saturday event is Monday and Tuesday;
    /// the window of a trading-day event is that day and the next; Friday gives Friday and Monday.
    #[test]
    fn window_rule_with_a_weekend_event() {
        let d = days(10);
        assert_eq!(d[0], "2025-05-01");
        assert_eq!(d[2], "2025-05-05");
        assert_eq!(news_window(&d, "2025-05-03"), Some((2, 3)));
        assert_eq!(news_window(&d, "2025-05-04"), Some((2, 3)));
        assert_eq!(news_window(&d, "2025-05-01"), Some((0, 1)));
        assert_eq!(news_window(&d, "2025-05-02"), Some((1, 2)));
        assert_eq!(news_window(&d, "2030-01-01"), None);
        assert_eq!(news_window(&d, &d[9]), None);
    }

    /// r = 2 m + 0 gives beta 2; r = 0.5 m + a constant gives beta 0.5; the abnormal return of r = 2 m is 0.
    #[test]
    fn beta_fixed_answer() {
        let m = [0.01, -0.02, 0.03, 0.0, -0.01];
        let r: Vec<f64> = m.iter().map(|x| 2.0 * x).collect();
        assert!(close(beta_of(&r, &m), 2.0));
        let r2: Vec<f64> = m.iter().map(|x| 0.5 * x + 0.004).collect();
        assert!((beta_of(&r2, &m) - 0.5).abs() < 1e-12);
        // m = 1, 2, 3, 4 and r = 2, 1, 4, 3: cov = 0.8 x ... slope = Sxy / Sxx = 3 / 5 = 0.6.
        assert!(close(beta_of(&[2.0, 1.0, 4.0, 3.0], &[1.0, 2.0, 3.0, 4.0]), 0.6));
    }

    /// Weights 1 and 3; closes A 100, 110, 121; B 100, 100, 100. Day 1: (1 x 0.10 + 3 x 0) / 4 = 0.025.
    /// Day 2: A has drifted to 1.1: (1.1 x 0.10 + 0) / 4.1.
    #[test]
    fn basket_daily_drift() {
        let r = basket_daily_returns(&[(1.0, vec![100.0, 110.0, 121.0]), (3.0, vec![100.0, 100.0, 100.0])]);
        assert_eq!(r.len(), 2);
        assert!(close(r[0], 0.025));
        assert!((r[1] - 0.11 / 4.1).abs() < 1e-12);
    }

    #[test]
    fn permutation_is_fixed_by_the_seed() {
        // Ten windows, the news window is the largest: a set of one reaches it only by drawing it, probability 1/10.
        let vals: Vec<f64> = (1..=10).map(|v| v as f64).collect();
        let (c1, p1) = permutation_p(&vals, 1, 10.0, 10_000, SEED);
        let (c2, p2) = permutation_p(&vals, 1, 10.0, 10_000, SEED);
        assert_eq!((c1, p1), (c2, p2));
        assert!((800..=1200).contains(&c1), "{c1}");
        assert!(close(p1, (1.0 + c1 as f64) / 10_001.0));
        let (c3, _) = permutation_p(&vals, 1, 10.0, 10_000, SEED + 1);
        assert_ne!(c1, c3);
        // All windows in the set: every set has the same mean, so every set is at or above it: p = 1.
        let (call, pall) = permutation_p(&vals, 10, 5.5, 200, SEED);
        assert_eq!(call, 200);
        assert!(close(pall, 1.0));
        // An impossible observed value: p = 1 / (1 + n).
        let (c0, p0) = permutation_p(&vals, 3, 11.0, 99, SEED);
        assert_eq!(c0, 0);
        assert!(close(p0, 0.01));
    }

    fn series(n: usize, news_idx: &[usize]) -> (Vec<String>, Vec<f64>, Vec<f64>) {
        let d = days(n);
        let spy: Vec<f64> = (0..n).map(|i| ((i * 7 + 3) % 11) as f64 / 1000.0 - 0.005).collect();
        // The series = 1.5 SPY on normal days; on the news days a large extra move.
        let ret: Vec<f64> = (0..n).map(|i| 1.5 * spy[i] + if news_idx.contains(&i) { 0.05 } else { 0.0 }).collect();
        (d, ret, spy)
    }

    /// 400 trading days from 2025-05-01 would not give 250 days before the event: the fixture starts the day list with a long
    /// history by moving the period and the beta end. Beta 1.5 (exact), abnormal return 0 on normal days and 0.05 on news days.
    #[test]
    fn test_c_on_a_fixture() {
        let n = 400;
        let news_idx = [300usize, 301, 340, 341];
        let (d, ret, spy) = series(n, &news_idx);
        // Events: the days d[300] and d[340]. Windows (300, 301), (340, 341); the abnormal sum of each is 0.10.
        let events = vec![d[300].clone(), d[340].clone()];
        let prm = CParams { period: (&d[260], &d[399]), beta_before: &d[290], beta_days: 250, n_perm: 2000, seed: SEED };
        let t = test_c("fixture", &d, &ret, &spy, &events, &prm).unwrap();
        assert!((t.beta - 1.5).abs() < 1e-9, "{}", t.beta);
        assert_eq!(t.beta_days_used, 250);
        assert_eq!(t.news_windows, 2);
        assert!((t.mean_abs_news_pp - 10.0).abs() < 1e-9, "{}", t.mean_abs_news_pp);
        assert!(t.mean_abs_pool_pp.abs() < 1e-9);
        // Window starts 260..398 are 139 windows; the sets of 2 with a mean at or above 0.10 hold both news windows (300, 340)
        // or a window that touches a news day: starts 299, 300, 301 (299+300 holds the move once: 0.05), so only the exact
        // pair counts. The count is small: p <= 0.01.
        assert!(t.p < 0.10 && t.words == "larger moves on the news days", "p {}", t.p);
        // A different window rule would not change the beta: an event inside the beta days is taken out of the beta sample.
        let (d2, ret2, spy2) = series(n, &[200, 201, 300, 301]);
        let ev2 = vec![d2[200].clone(), d2[300].clone()];
        let prm2 = CParams { period: (&d2[260], &d2[399]), beta_before: &d2[290], beta_days: 250, n_perm: 100, seed: SEED };
        let t2 = test_c("fixture2", &d2, &ret2, &spy2, &ev2, &prm2);
        assert!(t2.is_err(), "an event outside the period is an error");
        // Too few days before the beta end.
        let prm3 = CParams { beta_before: &d[100], ..prm };
        assert!(test_c("x", &d, &ret, &spy, &events, &prm3).unwrap_err().contains("need 250"));
    }

    /// The beta sample takes out the days of the news windows that lie inside it.
    #[test]
    fn beta_sample_drops_news_days() {
        let n = 400;
        let (d, ret, spy) = series(n, &[100, 101, 300, 301]);
        let events = vec![d[100].clone(), d[300].clone()];
        let prm = CParams { period: (&d[50], &d[399]), beta_before: &d[290], beta_days: 250, n_perm: 100, seed: SEED };
        let t = test_c("fixture", &d, &ret, &spy, &events, &prm).unwrap();
        assert_eq!(t.beta_days_used, 248);
        assert!((t.beta - 1.5).abs() < 1e-9);
    }

    #[test]
    fn event_tables_are_the_design_tables() {
        assert_eq!(URA_R_EVENTS.len(), 5);
        assert_eq!(URA_R_EVENTS[0], "2025-05-23");
        assert!(GLD_EVENTS.iter().all(|d| *d >= PERIOD.0 && *d <= PERIOD.1));
        assert_eq!(events_of(&URA_R_EVENTS, &["2026-07-06".to_string()]).len(), 4);
        assert_eq!(SEED, 20_261_130);
    }

    #[test]
    fn report_prints_the_count_and_the_caveat() {
        let r = RestResults { design: "d", test_a: None, test_b: None, test_c_ura_r: None, test_c_gld: None, not_run: vec!["test A: x".into()], notes: vec![] };
        let t = report_text(&r);
        assert!(t.contains("Tests in the design: 4") && t.contains("one false positive is possible") && t.contains("note: test A: x"));
    }
}
