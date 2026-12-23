//! `fa portfolio calibrate`: the calibration of the weekly rule (A-009) against what happened. Tests T2 to T4 of
//! `PLANNING/board/T-20261121-blind-projection-test.md` (Revision 1).
//!
//! For each rebalance week the scorer gives the score of each ticker from a [`View`] of that day (the prices before the
//! day, the SEC facts filed before it). The rank inside the sector is made from these scores. Only after that, the
//! outcome is read: the close of the rebalance day and the close 13 weeks (91 days) later. The outcome is never an input
//! of a score. The entries are those of `weekly_step`, the function of the strategy `value-rank-weekly` (one
//! implementation).
//!
//! Limits: the outcome is a price return (no dividends); the list is today's list (survivorship); a ticker that stops
//! trading keeps its last close (no failure loss), as in the backtest; a week with fewer than 91 days of data after it
//! has no outcome and is not in the statistics.

use super::strategies::{rank_in_sector, weekly_step, WEEKLY_HOLD_DAYS};
use super::{Prices, View, STALE_DAYS};
use crate::dcf::auto_pit::ticker_half;
use crate::ratemodels::rng::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The horizon of the outcome in days: 13 weeks, the hold of the rule.
pub const HORIZON_DAYS: i64 = WEEKLY_HOLD_DAYS;

/// One scored ticker in one week.
#[derive(Debug, Clone, PartialEq)]
pub struct RankRow {
    pub date: i64,
    pub ticker: String,
    pub sector: String,
    /// The rank inside the sector (A-009 item 3).
    pub rank: f64,
    /// The P50 / price.
    pub ratio: f64,
    /// The outcome: the return from the close of `date` to the close 91 days later. `None` if the data end before it.
    pub fwd: Option<f64>,
    /// The outcome less the mean outcome of the scored list of that week.
    pub excess: Option<f64>,
}

/// One entry of the weekly rule.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryRow {
    pub row: RankRow,
    /// The ticker was in the book and was dropped by the 91-day exit of the same call, then chosen again.
    pub reentry: bool,
}

/// The return of a ticker from the close of `day` (a fresh close) to the last close on or before `day + 91`. `None` if
/// there is no fresh close on `day`, or if `day + 91` is after `last_day` (the data are not there yet).
pub fn forward_return(prices: &Prices, ticker: &str, day: i64, last_day: i64) -> Option<f64> {
    if day + HORIZON_DAYS > last_day {
        return None;
    }
    let (pd, p0) = prices.asof(ticker, day)?;
    if day - pd > STALE_DAYS || p0 <= 0.0 {
        return None;
    }
    let (_, p1) = prices.asof(ticker, day + HORIZON_DAYS)?;
    Some(p1 / p0 - 1.0)
}

/// The score of each ticker for the view of one rebalance day.
pub type Scorer<'a> = dyn Fn(&View, &[String]) -> Vec<(String, f64)> + 'a;

/// The rows of each rebalance day in `rdays` (date order) and the entries of the weekly rule. The score of a day is made
/// first, from the view of that day; the outcomes are read after it.
pub fn collect(prices: &Prices, universe: &[String], score: &Scorer, sector_of: &BTreeMap<String, String>, rdays: &[i64], last_day: i64) -> (Vec<RankRow>, Vec<EntryRow>) {
    let mut rows = Vec::new();
    let mut entries = Vec::new();
    let mut open: BTreeMap<String, i64> = BTreeMap::new();
    for &d in rdays {
        let scored = score(&View::new(d, prices), universe); // the score is fixed here
        let ranked = rank_in_sector(&scored, sector_of);
        let before = open.clone();
        let new = weekly_step(&mut open, d, &scored, sector_of);
        // the outcomes, read after the scores
        let fwd: Vec<Option<f64>> = ranked.iter().map(|r| forward_return(prices, &r.ticker, d, last_day)).collect();
        let known: Vec<f64> = fwd.iter().flatten().copied().collect();
        let ew = (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64);
        let day_rows: Vec<RankRow> = ranked
            .iter()
            .zip(&fwd)
            .map(|(r, f)| RankRow { date: d, ticker: r.ticker.clone(), sector: r.sector.clone(), rank: r.rank, ratio: r.score, fwd: *f, excess: f.zip(ew).map(|(a, b)| a - b) })
            .collect();
        for t in new {
            if let Some(row) = day_rows.iter().find(|r| r.ticker == t) {
                entries.push(EntryRow { row: row.clone(), reentry: before.contains_key(&t) });
            }
        }
        rows.extend(day_rows);
    }
    (rows, entries)
}

fn opt_num(x: Option<f64>) -> String {
    x.map_or(String::new(), |v| format!("{v:.6}"))
}

/// The CSV of the rank rows: date, ticker, sector, rank, ratio, fwd_13w, excess_13w.
pub fn ranks_csv(rows: &[RankRow]) -> String {
    let mut s = String::from("date,ticker,sector,rank,ratio,fwd_13w,excess_13w\n");
    for r in rows {
        let _ = writeln!(s, "{},{},{},{:.6},{:.6},{},{}", mapcheck::dates::format(r.date), r.ticker, r.sector, r.rank, r.ratio, opt_num(r.fwd), opt_num(r.excess));
    }
    s
}

/// The CSV of the entries: date, ticker, sector, rank, ratio, reentry, fwd_13w, excess_13w.
pub fn entries_csv(entries: &[EntryRow]) -> String {
    let mut s = String::from("date,ticker,sector,rank,ratio,reentry,fwd_13w,excess_13w\n");
    for e in entries {
        let r = &e.row;
        let _ = writeln!(s, "{},{},{},{:.6},{:.6},{},{},{}", mapcheck::dates::format(r.date), r.ticker, r.sector, r.rank, r.ratio, e.reentry, opt_num(r.fwd), opt_num(r.excess));
    }
    s
}

/// A stress window (descriptive only): a name and the first and last day.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub name: String,
    pub start: i64,
    pub end: i64,
}

/// The windows of a CSV text `name,start,end` (YYYY-MM-DD); a line that starts with `#` and the header `name,...` are skipped.
pub fn parse_windows(text: &str) -> Result<Vec<Window>, String> {
    let mut out = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("name,")) {
        let f: Vec<&str> = l.split(',').map(str::trim).collect();
        let day = |i: usize| f.get(i).and_then(|t| mapcheck::dates::parse(t)).ok_or_else(|| format!("window line '{l}': name,start,end with dates YYYY-MM-DD"));
        out.push(Window { name: f[0].to_string(), start: day(1)?, end: day(2)? });
    }
    Ok(out)
}

/// The parameters of the statistics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatParams {
    /// The length of a block of the primary circular bootstrap, in weeks (26 by Revision 1). The blocks 13 and 52 are
    /// reported as checks.
    pub block_weeks: usize,
    /// The seed of the bootstrap.
    pub seed: u64,
    /// The number of resamples.
    pub reps: usize,
}

/// The blocks of the checks of T2, in weeks.
pub const CHECK_BLOCKS: [usize; 2] = [13, 52];
/// The first week of the expanding-window tail test.
pub const TAIL_FROM: &str = "2019-01-01";
/// The expanding window needs at least this many closed entries to state a P10 and a P5.
pub const MIN_TAIL: usize = 30;
/// The periods of T4 (first year, last year).
pub const PERIODS: [(i64, i64); 3] = [(2018, 2020), (2021, 2023), (2024, 2026)];

/// The result of a bootstrap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    /// The statistic of the data: the sum of the numerators over the sum of the counts.
    pub stat: f64,
    /// The standard error: the standard deviation of the statistic over the resamples.
    pub se: f64,
    /// One-sided p: the share of resamples whose centered statistic is at least `stat`.
    pub p: f64,
    /// The 2.5% and the 97.5% points of the statistic over the resamples.
    pub lo: f64,
    pub hi: f64,
    /// The number of resamples (a p of 0 means: below 1 / reps).
    pub reps: usize,
}

/// The text of a one-sided bootstrap p: a p of 0 is "below 1/reps" (the resamples cannot show a smaller p).
pub fn p_text(p: f64, reps: usize) -> String {
    if p > 0.0 {
        format!("{p:.4}")
    } else {
        format!("below 1/{reps}")
    }
}

/// A circular block bootstrap of a ratio statistic. `series` has one `(sum, count)` for each week, in date order; the
/// statistic is the total sum over the total count (a mean of weekly values: `(x, 1)`; a share: `(hits, entries)`).
/// A resample takes blocks of `block` consecutive weeks (wrapping at the end) from random starts, until it has as many weeks
/// as the series. The null value is `null`: the resample distribution is moved so that its centre is at `null`, and p is the
/// share of resamples at or above the observed statistic. The stream of random numbers depends on `seed` only.
pub fn block_bootstrap(series: &[(f64, f64)], block: usize, reps: usize, seed: u64, null: f64) -> Option<Boot> {
    let n = series.len();
    let (s0, c0) = series.iter().fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
    if n == 0 || c0 <= 0.0 || reps == 0 {
        return None;
    }
    let block = block.clamp(1, n);
    let stat = s0 / c0;
    let mut rng = Rng::for_path(seed, 0);
    let mut stats = Vec::with_capacity(reps);
    for _ in 0..reps {
        let (mut s, mut c, mut taken) = (0.0, 0.0, 0usize);
        while taken < n {
            let start = (rng.next_u64() % n as u64) as usize;
            for j in 0..block.min(n - taken) {
                let x = series[(start + j) % n];
                s += x.0;
                c += x.1;
                taken += 1;
            }
        }
        if c > 0.0 {
            stats.push(s / c);
        }
    }
    if stats.is_empty() {
        return None;
    }
    let m = stats.len() as f64;
    let mean = stats.iter().sum::<f64>() / m;
    let se = (stats.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (m - 1.0).max(1.0)).sqrt();
    let p = stats.iter().filter(|x| **x - mean + null >= stat - 1e-12).count() as f64 / m;
    stats.sort_by(|a, b| a.total_cmp(b));
    Some(Boot { stat, se, p, lo: percentile(&stats, 0.025), hi: percentile(&stats, 0.975), reps: stats.len() })
}

/// The decile of a rank: 0 for the rank below 0.1, 9 for the rank of 0.9 or more.
pub fn decile(rank: f64) -> usize {
    ((rank * 10.0).floor().max(0.0) as usize).min(9)
}

/// The weekly spread d_w: for each date, the mean outcome (excess) of the top decile less that of the bottom decile (rows
/// with no outcome are left out; a date that lacks one of the two deciles gives no spread). In date order.
pub fn weekly_spreads(rows: &[&RankRow]) -> Vec<(i64, f64)> {
    let mut by_day: BTreeMap<i64, ([f64; 2], [usize; 2])> = BTreeMap::new();
    for r in rows {
        let Some(x) = r.excess else { continue };
        let k = match decile(r.rank) {
            9 => 0,
            0 => 1,
            _ => continue,
        };
        let e = by_day.entry(r.date).or_default();
        e.0[k] += x;
        e.1[k] += 1;
    }
    by_day.into_iter().filter(|(_, (_, n))| n[0] > 0 && n[1] > 0).map(|(d, (s, n))| (d, s[0] / n[0] as f64 - s[1] / n[1] as f64)).collect()
}

/// The mean outcome and the count of each decile over the rows with an outcome.
pub fn decile_means(rows: &[&RankRow]) -> [(f64, usize); 10] {
    let mut out = [(0.0, 0usize); 10];
    for r in rows {
        if let Some(x) = r.excess {
            let k = decile(r.rank);
            out[k].0 += x;
            out[k].1 += 1;
        }
    }
    out.map(|(s, n)| (if n > 0 { s / n as f64 } else { f64::NAN }, n))
}

/// The means of the 13 phases of a weekly series: phase `k` has the weeks with the index `k`, `k + 13`, `k + 26`, ... in the
/// list (the outcomes of one phase do not overlap). A phase with no week is left out.
pub fn phase_means(series: &[(i64, f64)]) -> Vec<f64> {
    (0..13)
        .filter_map(|k| {
            let v: Vec<f64> = series.iter().skip(k).step_by(13).map(|x| x.1).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        })
        .collect()
}

/// The percentile `q` (0 to 1) of a sorted list, with linear steps between the points (the "type 7" rule).
pub fn percentile(sorted: &[f64], q: f64) -> f64 {
    match sorted.len() {
        0 => f64::NAN,
        1 => sorted[0],
        n => {
            let h = q * (n as f64 - 1.0);
            let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
            sorted[lo] + (sorted[hi] - sorted[lo]) * (h - lo as f64)
        }
    }
}

/// The count, the hit rate (the share above 0), the mean, P10 and P5 of a list of outcomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dist {
    pub n: usize,
    pub hit: f64,
    pub mean: f64,
    pub p10: f64,
    pub p5: f64,
}

pub fn dist(xs: &[f64]) -> Dist {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let nn = n.max(1) as f64;
    Dist { n, hit: s.iter().filter(|x| **x > 0.0).count() as f64 / nn, mean: if n > 0 { s.iter().sum::<f64>() / nn } else { f64::NAN }, p10: percentile(&s, 0.10), p5: percentile(&s, 0.05) }
}

/// The calendar year of a day number.
pub fn year_of(day: i64) -> i64 {
    mapcheck::dates::format(day)[..4].parse().unwrap_or(0)
}

/// T3, part 1: for each week with at least one entry with an outcome, the hit rate of the entries (the share with an
/// excess above 0) less the share of all scored names with an excess above 0 in that week (the base rate). In date order.
pub fn base_rate_differences(rows: &[RankRow], entries: &[EntryRow]) -> Vec<(i64, f64)> {
    let mut base: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for r in rows {
        if let Some(x) = r.excess {
            let e = base.entry(r.date).or_default();
            e.0 += usize::from(x > 0.0);
            e.1 += 1;
        }
    }
    let mut hit: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for e in entries {
        if let Some(x) = e.row.excess {
            let h = hit.entry(e.row.date).or_default();
            h.0 += usize::from(x > 0.0);
            h.1 += 1;
        }
    }
    hit.into_iter().filter_map(|(d, (h, n))| base.get(&d).map(|(b, m)| (d, h as f64 / n as f64 - *b as f64 / *m as f64))).collect()
}

/// One week of the expanding-window tail test: the stated P10 and P5 (from the entries that closed before the week) and
/// how many of the entries of the week fell below each.
#[derive(Debug, Clone, PartialEq)]
pub struct TailWeek {
    pub date: i64,
    /// The number of closed entries behind the stated figures.
    pub closed: usize,
    pub p10: f64,
    pub p5: f64,
    /// The entries of the week with an outcome.
    pub n: usize,
    pub below10: usize,
    pub below5: usize,
}

/// The tail test. For each week `W` from `from` on with entries that have an outcome: the stated P10 and P5 are the
/// percentiles of the excess of all entries that closed before `W` (`date + 91 < W`, with an outcome); a week with fewer
/// than `MIN_TAIL` closed entries is left out. Then the entries of `W` are counted below the stated figures. In date order.
pub fn tail_weeks(entries: &[EntryRow], from: i64) -> Vec<TailWeek> {
    let known: Vec<(i64, f64)> = entries.iter().filter_map(|e| e.row.excess.map(|x| (e.row.date, x))).collect();
    let weeks: BTreeSet<i64> = known.iter().map(|x| x.0).filter(|d| *d >= from).collect();
    let mut out = Vec::new();
    for w in weeks {
        let mut closed: Vec<f64> = known.iter().filter(|(d, _)| d + HORIZON_DAYS < w).map(|x| x.1).collect();
        if closed.len() < MIN_TAIL {
            continue;
        }
        closed.sort_by(|a, b| a.total_cmp(b));
        let (p10, p5) = (percentile(&closed, 0.10), percentile(&closed, 0.05));
        let now: Vec<f64> = known.iter().filter(|(d, _)| *d == w).map(|x| x.1).collect();
        out.push(TailWeek { date: w, closed: closed.len(), p10, p5, n: now.len(), below10: now.iter().filter(|x| **x < p10).count(), below5: now.iter().filter(|x| **x < p5).count() });
    }
    out
}

/// The mean of a list of numbers (NaN if it is empty).
fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn pct(x: f64) -> String {
    format!("{:+.2}%", 100.0 * x)
}

fn verdict(b: bool) -> &'static str {
    if b {
        "PASS"
    } else {
        "FAIL"
    }
}

fn boot_line(label: &str, b: Option<Boot>) -> String {
    match b {
        Some(b) => format!("{label}: mean {}, bootstrap se {}, one-sided p {}\n", pct(b.stat), pct(b.se), p_text(b.p, b.reps)),
        None => format!("{label}: no data\n"),
    }
}

/// The share of weeks `(below, n)` as one ratio, with the interval of the bootstrap.
fn share(weeks: &[(f64, f64)], p: &StatParams) -> Option<Boot> {
    block_bootstrap(weeks, p.block_weeks, p.reps, p.seed, 0.0)
}

/// The tail coverage in a set of weeks: the shares below the stated P10 and P5 and the count of entries.
fn coverage(weeks: &[&TailWeek]) -> (f64, f64, usize) {
    let n: usize = weeks.iter().map(|w| w.n).sum();
    let nn = n.max(1) as f64;
    (weeks.iter().map(|w| w.below10).sum::<usize>() as f64 / nn, weeks.iter().map(|w| w.below5).sum::<usize>() as f64 / nn, n)
}

/// A group of the statistics of T4: the mean entry excess and the mean d_w (NaN if empty).
fn group_means(entries: &[&EntryRow], spreads: &[(i64, f64)]) -> (f64, usize, f64, usize) {
    let xs: Vec<f64> = entries.iter().filter_map(|e| e.row.excess).collect();
    (mean(&xs), xs.len(), mean(&spreads.iter().map(|x| x.1).collect::<Vec<_>>()), spreads.len())
}

/// The whole text of the calibration: each test with its pass rule, its value, and pass or fail, then the headline.
/// `rows` and `entries` come from [`collect`]; the rows and entries with no outcome are left out of the statistics. T1 is
/// another command (`fa dcf pit --cut 2015`): the headline here covers T2 to T4.
pub fn summary(rows: &[RankRow], entries: &[EntryRow], windows: &[Window], p: &StatParams) -> String {
    let mut t = String::new();
    let sel: Vec<&RankRow> = rows.iter().filter(|r| r.excess.is_some()).collect();
    let ent: Vec<&EntryRow> = entries.iter().filter(|e| e.row.excess.is_some()).collect();
    let _ = writeln!(
        t,
        "CALIBRATION of the weekly rule (A-009). Block {} weeks (checks {:?}), seed {}, {} resamples. Outcome = 13-week (91 days) return less the equal weight of the scored list of that week. Price returns, today's list (survivorship), today's SIC sector.",
        p.block_weeks, CHECK_BLOCKS, p.seed, p.reps
    );
    let _ = writeln!(t, "{} observations and {} entries with an outcome (of {} and {}).", sel.len(), ent.len(), rows.len(), entries.len());

    // ---- T2 ----
    let dw = weekly_spreads(&sel);
    let dw_series: Vec<(f64, f64)> = dw.iter().map(|x| (x.1, 1.0)).collect();
    let primary = block_bootstrap(&dw_series, p.block_weeks, p.reps, p.seed, 0.0);
    let t2 = primary.is_some_and(|b| b.stat > 0.0 && b.p < 0.05);
    let _ = writeln!(t, "\nT2. THE RANK AGAINST THE OUTCOME. Rule: mean(d_w) > 0 with one-sided p < 0.05 (block {} weeks). d_w = mean excess of the top decile less that of the bottom decile of the week.", p.block_weeks);
    let _ = writeln!(t, "  decile of the rank (0 = lowest): mean excess, count");
    for (k, (m, n)) in decile_means(&sel).iter().enumerate() {
        let _ = writeln!(t, "    {k}: {} {n}", pct(*m));
    }
    let _ = write!(t, "  {}", boot_line(&format!("d_w over {} weeks, block {}", dw.len(), p.block_weeks), primary));
    for b in CHECK_BLOCKS.iter().filter(|b| **b != p.block_weeks) {
        let _ = write!(t, "  check {}", boot_line(&format!("block {b}"), block_bootstrap(&dw_series, *b, p.reps, p.seed, 0.0)));
    }
    let ph = phase_means(&dw);
    let _ = writeln!(t, "  13 phases (every 13th week): mean of the phase means {}; phases above 0: {} of {}", pct(mean(&ph)), ph.iter().filter(|x| **x > 0.0).count(), ph.len());
    match dw.iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
        Some((d, x)) => {
            let _ = writeln!(t, "  worst 13-week d_w: {} on {}", pct(*x), mapcheck::dates::format(*d));
        }
        None => t.push_str("  worst 13-week d_w: none\n"),
    }
    let _ = writeln!(t, "  T2 {}", verdict(t2));

    // ---- T3 ----
    let diffs = base_rate_differences(rows, entries);
    let diff_series: Vec<(f64, f64)> = diffs.iter().map(|x| (x.1, 1.0)).collect();
    let t3a = block_bootstrap(&diff_series, p.block_weeks, p.reps, p.seed, 0.0);
    let t3a_pass = t3a.is_some_and(|b| b.stat > 0.0 && b.p < 0.05);
    let all: Vec<f64> = ent.iter().filter_map(|e| e.row.excess).collect();
    let _ = writeln!(t, "\nT3. THE ENTRIES OF THE RULE. Rule A: mean over the weeks of (hit rate of the entries less the share of all scored names with an excess above 0) > 0, one-sided p < 0.05.");
    let _ = writeln!(t, "  {}", dist_line("all entries", &all));
    let _ = writeln!(t, "  {}", dist_line("new tickers", &ent.iter().filter(|e| !e.reentry).filter_map(|e| e.row.excess).collect::<Vec<_>>()));
    let _ = writeln!(t, "  {}", dist_line("re-entries", &ent.iter().filter(|e| e.reentry).filter_map(|e| e.row.excess).collect::<Vec<_>>()));
    let _ = write!(t, "  {}", boot_line(&format!("hit rate less base rate over {} weeks", diffs.len()), t3a));
    let _ = writeln!(t, "  Rule A {}", verdict(t3a_pass));
    let from = mapcheck::dates::parse(TAIL_FROM).unwrap_or(0);
    let tw = tail_weeks(entries, from);
    let refs: Vec<&TailWeek> = tw.iter().collect();
    let (c10, c5, n_tail) = coverage(&refs);
    let s10: Vec<(f64, f64)> = tw.iter().map(|w| (w.below10 as f64, w.n as f64)).collect();
    let s5: Vec<(f64, f64)> = tw.iter().map(|w| (w.below5 as f64, w.n as f64)).collect();
    let t3b_pass = n_tail > 0 && (0.05..=0.15).contains(&c10) && (0.02..=0.08).contains(&c5);
    let _ = writeln!(t, "  Rule B (priced in): from {TAIL_FROM}, the stated P10 and P5 are those of all entries that closed before the week (expanding window, at least {MIN_TAIL}). The later entries below the stated P10 must be 5% to 15%, below the stated P5 2% to 8%.");
    let ival = |s: &[(f64, f64)]| share(s, p).map_or("no interval".to_string(), |b| format!("95% interval {:.1}% to {:.1}%", 100.0 * b.lo, 100.0 * b.hi));
    let _ = writeln!(t, "  {} entries in {} weeks: below the stated P10 {:.1}% ({}); below the stated P5 {:.1}% ({})", n_tail, tw.len(), 100.0 * c10, ival(&s10), 100.0 * c5, ival(&s5));
    let _ = writeln!(t, "  Rule B {}", verdict(t3b_pass));
    let t3 = t3a_pass && t3b_pass;
    let _ = writeln!(t, "  T3 {}", verdict(t3));

    // ---- T4 ----
    let _ = writeln!(t, "\nT4. AT ANY TIME. Rule: the mean entry excess and the mean d_w are above 0 in at least 7 of the calendar years, in both halves (ticker_half), and in at least 2 of the 3 periods 2018-2020, 2021-2023, 2024-2026.");
    let years: BTreeSet<i64> = sel.iter().map(|r| year_of(r.date)).chain(ent.iter().map(|e| year_of(e.row.date))).collect();
    let (mut ye, mut yd) = (0, 0);
    let _ = writeln!(t, "  by calendar year: entry mean (n), d_w mean (weeks)");
    for y in &years {
        let es: Vec<&EntryRow> = ent.iter().filter(|e| year_of(e.row.date) == *y).copied().collect();
        let ds: Vec<(i64, f64)> = dw.iter().filter(|x| year_of(x.0) == *y).copied().collect();
        let (em, en, dm, dn) = group_means(&es, &ds);
        ye += usize::from(em > 0.0);
        yd += usize::from(dm > 0.0);
        let _ = writeln!(t, "    {y}: {} ({en}), {} ({dn})", pct(em), pct(dm));
    }
    let _ = writeln!(t, "  years with entry mean above 0: {ye} of {}; years with d_w above 0: {yd} of {}", years.len(), years.len());
    let (mut he, mut hd) = (0, 0);
    for h in 0..2u64 {
        let es: Vec<&EntryRow> = ent.iter().filter(|e| ticker_half(&e.row.ticker) == h).copied().collect();
        let part: Vec<&RankRow> = sel.iter().filter(|r| ticker_half(&r.ticker) == h).copied().collect();
        let ds = weekly_spreads(&part);
        let (em, en, dm, dn) = group_means(&es, &ds);
        he += usize::from(em > 0.0);
        hd += usize::from(dm > 0.0);
        let _ = writeln!(t, "    half {h}: entry mean {} ({en}), d_w mean {} ({dn})", pct(em), pct(dm));
    }
    let (mut pe, mut pd) = (0, 0);
    for (a, b) in PERIODS {
        let es: Vec<&EntryRow> = ent.iter().filter(|e| (a..=b).contains(&year_of(e.row.date))).copied().collect();
        let ds: Vec<(i64, f64)> = dw.iter().filter(|x| (a..=b).contains(&year_of(x.0))).copied().collect();
        let (em, en, dm, dn) = group_means(&es, &ds);
        pe += usize::from(em > 0.0);
        pd += usize::from(dm > 0.0);
        let _ = writeln!(t, "    {a}-{b}: entry mean {} ({en}), d_w mean {} ({dn})", pct(em), pct(dm));
    }
    let t4 = ye >= 7 && yd >= 7 && he == 2 && hd == 2 && pe >= 2 && pd >= 2;
    let _ = writeln!(t, "  years {ye}/{yd} (need 7 and 7), halves {he}/{hd} (need 2 and 2), periods {pe}/{pd} (need 2 and 2)");
    let _ = writeln!(t, "  T4 {}", verdict(t4));
    if !windows.is_empty() {
        let _ = writeln!(t, "  Stress windows (descriptive only, no pass rule): d_w mean (weeks), entry mean (n), below stated P10 / P5 (entries)");
        for w in windows {
            let ds: Vec<f64> = dw.iter().filter(|x| x.0 >= w.start && x.0 <= w.end).map(|x| x.1).collect();
            let es: Vec<f64> = ent.iter().filter(|e| e.row.date >= w.start && e.row.date <= w.end).filter_map(|e| e.row.excess).collect();
            let tws: Vec<&TailWeek> = tw.iter().filter(|x| x.date >= w.start && x.date <= w.end).collect();
            let (a, b, n) = coverage(&tws);
            let _ = writeln!(
                t,
                "    {} {} to {}: d_w {} ({}), entries {} ({}), tail {:.1}% / {:.1}% ({n})",
                w.name,
                mapcheck::dates::format(w.start),
                mapcheck::dates::format(w.end),
                pct(mean(&ds)),
                ds.len(),
                pct(mean(&es)),
                es.len(),
                100.0 * a,
                100.0 * b
            );
        }
    }

    let _ = writeln!(t, "\nHEADLINE (T2 to T4; T1 is `fa dcf pit --cut 2015`): T2 {}, T3 {}, T4 {}: {}", verdict(t2), verdict(t3), verdict(t4), if t2 && t3 && t4 { "ALL PASS" } else { "NOT ALL PASS: the weekly trades do not start on this basis" });
    t
}

fn dist_line(label: &str, xs: &[f64]) -> String {
    let d = dist(xs);
    format!("{label}: n {}, hit rate {:.1}%, mean {}, P10 {}, P5 {}", d.n, 100.0 * d.hit, pct(d.mean), pct(d.p10), pct(d.p5))
}

#[cfg(test)]
#[path = "calibrate_tests.rs"]
mod tests;
