//! `fa dcf float-proxy`: the commands of the SEC cover price proxy (`float_proxy.rs`) and the check against real prices.
//!
//! `show`: one row for each company-year of the tickers. `check`: one page with the coverage, the level against the close, the
//! returns, the scale filter test and the level bias. The real price is a close of the store: it is used to MEASURE the proxy and
//! the filter, never inside the filter. A measurement, not an input of a model.

use super::auto_cli::{cache_dir, jobs_of, Opts};
use super::auto_returns::spearman;
use super::float_proxy::*;
use super::stats::{percentile, sorted_copy};
use super::DcfError;
use rayon::prelude::*;
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

pub const USAGE: &str = "\
fa dcf float-proxy show [TICKER ...] [--tickers-file F] [--cache DIR]
  One line for each company-year with a cover float: float date, filing date, float, and for each of the three share counts the
  proxy price (split-adjusted) and the scale flags. No network.
fa dcf float-proxy check --tickers-file F [--tickers-file F2] [--cache DIR] [--jobs N] [--out FILE]
  The check page: coverage of the float fact by year, the level of the proxy against the close (all, by float size), the 1-year and
  3-year returns, the filter test (errors removed and kept, good rows removed), the level bias of 2017 to 2023, and the days from
  the float date to the filing. The scale filter uses SEC facts only. A real error is |log(P / close)| > log 5.
fa dcf float-proxy level-rank --tickers-file F [--tickers-file F2] [--cache DIR] [--out FILE]
  Level-bias test: the Spearman inside each float-date year 2017 to 2023 between P50 / proxy and P50 / close (P50 of the last 10-K
  before the float date, walkforward cuts 2016 to 2022, seen cuts only), and the share of companies whose rank moves. No return.
fa dcf float-proxy persistence [--cache STORE] [--years 2017..2023] [--jobs N] [--out FILE]
  The 1-year rank persistence of the proxy excess returns (and of the close, as a control) on the seen start years, from the
  float rows of every company of the store (ticker folders, then `_cik` folders; one for each CIK). Returns only; a start year
  before 2017 is refused. Month groups below 30 points take their calendar quarter. See `float_persist.rs`.
  --out FILE   (check) one CSV line for each company-year (float date, float, proxies, flags, close)";

/// A real error: the proxy is more than this factor from the close.
pub const ERROR_FACTOR: f64 = 5.0;
/// The close of the float date: at most this many days before.
pub const CLOSE_GAP_DAYS: i64 = 7;
/// The distance of the later float date for a return: 1 or 3 years, plus or minus this many days.
pub const RETURN_WINDOW_DAYS: i64 = 45;
/// A year with fewer pairs is not used for the Spearman mean.
pub const MIN_YEAR_PAIRS: usize = 20;
pub const BIAS_FROM: i32 = 2017;
pub const BIAS_TO: i32 = 2023;

/// A row with the close of its float date.
pub struct Checked {
    pub row: FloatRow,
    pub real: Option<f64>,
}

impl Checked {
    pub fn year(&self) -> i32 {
        self.row.end[..4].parse().unwrap_or(0)
    }
    /// log(proxy / close) for the count `k`.
    pub fn lr(&self, k: usize) -> Option<f64> {
        Some((self.row.proxy[k].as_ref()?.price / self.real?).ln())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LevelStats {
    pub n: usize,
    /// Median, 10th and 90th percentile of log(P / close).
    pub med: f64,
    pub p10: f64,
    pub p90: f64,
    /// Share of the rows with |P / close - 1| <= 10% and <= 25%.
    pub in10: f64,
    pub in25: f64,
}

fn pct(v: &[f64], q: f64) -> f64 {
    percentile(&sorted_copy(v), q)
}

/// `stats::median`; an empty list panics, as before RF stage 2.
pub fn median(v: &[f64]) -> f64 {
    super::stats::median(v).expect("median of an empty list")
}

/// The statistics of a list of log ratios (`None` when empty).
pub fn level_stats(lr: &[f64]) -> Option<LevelStats> {
    if lr.is_empty() {
        return None;
    }
    let share = |t: f64| lr.iter().filter(|x| (x.exp() - 1.0).abs() <= t).count() as f64 / lr.len() as f64;
    Some(LevelStats { n: lr.len(), med: median(lr), p10: pct(lr, 10.0), p90: pct(lr, 90.0), in10: share(0.10), in25: share(0.25) })
}

pub fn pearson(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() || a.len() < 3 {
        return None;
    }
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
    (va > 0.0 && vb > 0.0).then(|| cov / (va * vb).sqrt())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReturnStats {
    pub n: usize,
    pub pearson: Option<f64>,
    /// Median of |proxy return - real return|.
    pub mae: f64,
    /// Mean, smallest and largest Spearman of the years with at least `MIN_YEAR_PAIRS` pairs, and the number of those years.
    pub sp_mean: Option<f64>,
    pub sp_min: Option<f64>,
    pub sp_max: Option<f64>,
    pub years: usize,
}

/// `pairs`: (year of the start date, proxy return, real return).
pub fn return_stats(pairs: &[(i32, f64, f64)]) -> Option<ReturnStats> {
    if pairs.is_empty() {
        return None;
    }
    let p: Vec<f64> = pairs.iter().map(|x| x.1).collect();
    let r: Vec<f64> = pairs.iter().map(|x| x.2).collect();
    let err: Vec<f64> = pairs.iter().map(|x| (x.1 - x.2).abs()).collect();
    let mut sp = vec![];
    let years: std::collections::BTreeSet<i32> = pairs.iter().map(|x| x.0).collect();
    for y in years {
        let (a, b): (Vec<f64>, Vec<f64>) = pairs.iter().filter(|x| x.0 == y).map(|x| (x.1, x.2)).unzip();
        if a.len() >= MIN_YEAR_PAIRS {
            sp.extend(spearman(&a, &b));
        }
    }
    let mean = (!sp.is_empty()).then(|| sp.iter().sum::<f64>() / sp.len() as f64);
    Some(ReturnStats {
        n: pairs.len(),
        pearson: pearson(&p, &r),
        mae: median(&err),
        sp_mean: mean,
        sp_min: sp.iter().copied().reduce(f64::min),
        sp_max: sp.iter().copied().reduce(f64::max),
        years: sp.len(),
    })
}

/// The index of the row of the same company about `years` later (float date within the window, the nearest to the target).
pub fn later_index(days: &[i64], i: usize, years: i64) -> Option<usize> {
    let target = days[i] + 365 * years;
    (i + 1..days.len()).filter(|j| (days[*j] - target).abs() <= RETURN_WINDOW_DAYS).min_by_key(|j| (days[*j] - target).abs())
}

/// The pairs of float dates `years` apart for the count `k`, with a real close at both ends and a proxy at both ends.
/// `keep` decides for each of the two rows. Output: (year, proxy return, real return).
pub fn return_pairs(by_ticker: &[Vec<Checked>], k: usize, years: i64, keep: &dyn Fn(&Checked) -> bool) -> Vec<(i32, f64, f64)> {
    let mut out = vec![];
    for rows in by_ticker {
        let days: Vec<i64> = rows.iter().map(|c| c.row.day()).collect();
        for i in 0..rows.len() {
            let Some(j) = later_index(&days, i, years) else { continue };
            let (a, b) = (&rows[i], &rows[j]);
            let (Some(pa), Some(pb), Some(ra), Some(rb)) = (a.row.proxy[k].as_ref(), b.row.proxy[k].as_ref(), a.real, b.real) else { continue };
            if keep(a) && keep(b) {
                out.push((a.year(), pb.price / pa.price - 1.0, rb / ra - 1.0));
            }
        }
    }
    out
}

/// The change of log(P / close) from one float date to the next one year later (same company), both ends in `from..=to`.
/// `keep` decides for each of the two rows.
pub fn yoy_changes(by_ticker: &[Vec<Checked>], k: usize, from: i32, to: i32, keep: &dyn Fn(&Checked) -> bool) -> Vec<f64> {
    let mut out = vec![];
    for rows in by_ticker {
        let days: Vec<i64> = rows.iter().map(|c| c.row.day()).collect();
        for i in 0..rows.len() {
            let Some(j) = later_index(&days, i, 1) else { continue };
            let (a, b) = (&rows[i], &rows[j]);
            if !(from..=to).contains(&a.year()) || !(from..=to).contains(&b.year()) || !keep(a) || !keep(b) {
                continue;
            }
            if let (Some(x), Some(y)) = (a.lr(k), b.lr(k)) {
                out.push(y - x);
            }
        }
    }
    out
}

/// The share of changes with |exp(change) - 1| <= `t`.
fn share_within(v: &[f64], t: f64) -> f64 {
    v.iter().filter(|x| (x.exp() - 1.0).abs() <= t).count() as f64 / v.len() as f64
}

/// The filter test of one count: (errors, errors removed, good rows, good rows removed).
pub fn filter_counts(rows: &[&Checked], k: usize) -> (usize, usize, usize, usize) {
    let (mut err, mut tp, mut good, mut fp) = (0, 0, 0, 0);
    let lim = ERROR_FACTOR.ln();
    for c in rows {
        let Some(l) = c.lr(k) else { continue };
        let flagged = c.row.flagged(k);
        if l.abs() > lim {
            err += 1;
            tp += flagged as usize;
        } else {
            good += 1;
            fp += flagged as usize;
        }
    }
    (err, tp, good, fp)
}

fn f2(x: f64) -> String {
    format!("{x:7.3}")
}
fn pc(x: f64) -> String {
    format!("{:5.1}%", 100.0 * x)
}
fn opt(x: Option<f64>) -> String {
    x.map_or("    n/a".to_string(), f2)
}

fn level_line(label: &str, s: Option<LevelStats>) -> String {
    match s {
        Some(s) => format!("  {label:<22} n={:>6}  log med {}  p10 {}  p90 {}  ratio med {:5.3}  within10 {}  within25 {}\n", s.n, f2(s.med), f2(s.p10), f2(s.p90), s.med.exp(), pc(s.in10), pc(s.in25)),
        None => format!("  {label:<22} n=     0\n"),
    }
}

fn return_line(label: &str, s: Option<ReturnStats>) -> String {
    match s {
        Some(s) => format!(
            "  {label:<22} n={:>6}  Pearson {}  median |err| {:6.3}  Spearman/year mean {} (min {}, max {}, {} years)\n",
            s.n, opt(s.pearson), s.mae, opt(s.sp_mean), opt(s.sp_min), opt(s.sp_max), s.years
        ),
        None => format!("  {label:<22} n=     0\n"),
    }
}

/// The check page.
pub fn page(by_ticker: &[Vec<Checked>], n_requested: usize) -> String {
    let all: Vec<&Checked> = by_ticker.iter().flatten().collect();
    let mut s = String::new();
    let _ = writeln!(s, "SEC cover price proxy: check against the closes of the store\n");
    let _ = writeln!(s, "Tickers asked {n_requested}, with a float fact in a 10-K {}; company-years {}.", by_ticker.len(), all.len());
    let _ = writeln!(s, "Proxy P = float / (share count x splits after the date of the count); real = close on or before the float date (at most {CLOSE_GAP_DAYS} days).");
    let _ = writeln!(s, "A real error: |log(P / real)| > log {ERROR_FACTOR}. The scale filter uses SEC facts only.");
    let _ = writeln!(s, "The filter thresholds were set by the author before the measurement. They are not pre-registered.");
    let _ = writeln!(s, "Limit 1: the check covers the names of today (survivors). The error for companies that left is not measured.");
    let _ = writeln!(s, "Limit 2: the closes in the store exist for 2017 to 2025 only. The proxy is NOT validated for the float years 2008 to 2016.");
    let _ = writeln!(s, "Use: {}\n", "The proxy of a float date t becomes public only when the 10-K that prints it is filed (about 237 days after t). It may be used from that filing date on: as an outcome (for example the last return of a company that left), or as old public information at a later decision date (version 6: the signal at the filing date f uses the last proxy printed by f). It is never the price at its own float date t, and never a price before its filing.");

    // coverage
    let _ = writeln!(s, "1. Coverage of the float fact, by float year");
    let _ = writeln!(s, "   year  float  (i)cover (ii-a)out (ii-b)wgt  any  real-close");
    let years: std::collections::BTreeSet<i32> = all.iter().map(|c| c.year()).collect();
    for y in years {
        let r: Vec<&&Checked> = all.iter().filter(|c| c.year() == y).collect();
        let cnt = |k: usize| r.iter().filter(|c| c.row.proxy[k].is_some()).count();
        let any = r.iter().filter(|c| (0..3).any(|k| c.row.proxy[k].is_some())).count();
        let real = r.iter().filter(|c| c.real.is_some()).count();
        let _ = writeln!(s, "   {y}  {:>5}  {:>8} {:>9} {:>9} {:>4}  {:>5}", r.len(), cnt(0), cnt(1), cnt(2), any, real);
    }

    // timing
    let gaps: Vec<f64> = all.iter().filter_map(|c| Some((mapcheck::dates::parse(&c.row.filed)? - c.row.day()) as f64)).collect();
    if !gaps.is_empty() {
        let _ = writeln!(s, "\n   Days from the float date to the 10-K filing: median {:.0}, p10 {:.0}, p90 {:.0} (n {})", median(&gaps), pct(&gaps, 10.0), pct(&gaps, 90.0), gaps.len());
    }

    // level
    let with_real: Vec<&Checked> = all.iter().copied().filter(|c| c.real.is_some()).collect();
    let _ = writeln!(s, "\n2. Level of the proxy against the close (rows with a close: {}; no filter)", with_real.len());
    type Bucket = (&'static str, fn(f64) -> bool);
    let buckets: [Bucket; 4] = [("all", |_| true), ("float < 2 bn", |f| f < 2e9), ("float 2 bn - 10 bn", |f| (2e9..1e10).contains(&f)), ("float >= 10 bn", |f| f >= 1e10)];
    for k in 0..3 {
        let _ = writeln!(s, " Count {}", COUNT_NAMES[k]);
        for (label, test) in buckets {
            let lr: Vec<f64> = with_real.iter().filter(|c| test(c.row.float)).filter_map(|c| c.lr(k)).collect();
            s.push_str(&level_line(label, level_stats(&lr)));
        }
    }

    // returns
    let _ = writeln!(s, "\n3. Returns between float dates 1 and 3 years apart (+/- {RETURN_WINDOW_DAYS} days); rows with a close and a proxy at both ends");
    let within5 = |c: &Checked, k: usize| c.lr(k).is_some_and(|l| l.abs() <= ERROR_FACTOR.ln());
    for k in 0..3 {
        let _ = writeln!(s, " Count {}", COUNT_NAMES[k]);
        for years in [1, 3] {
            s.push_str(&return_line(&format!("{years}y all rows"), return_stats(&return_pairs(by_ticker, k, years, &|_| true))));
            s.push_str(&return_line(&format!("{years}y within 5x (uses close)"), return_stats(&return_pairs(by_ticker, k, years, &|c| within5(c, k)))));
            s.push_str(&return_line(&format!("{years}y after the filter"), return_stats(&return_pairs(by_ticker, k, years, &|c| !c.row.flagged(k)))));
        }
    }

    // filter
    let _ = writeln!(s, "\n4. The scale filter against real errors (rows with a close)");
    for k in 0..3 {
        let (err, tp, good, fp) = filter_counts(&with_real, k);
        let _ = writeln!(s, " Count {}: rows {}  real errors {}  removed (true positives) {}  kept {}  good rows {}  good rows removed (false positives) {}", COUNT_NAMES[k], err + good, err, tp, err - tp, good, fp);
        for rule in ["float_huge", "float_units", "price_range", "price_jump"] {
            let hit = |c: &&&Checked| if rule == "float_huge" { c.row.float_flags.contains(&rule) } else { c.row.proxy[k].as_ref().is_some_and(|p| p.flags.contains(&rule)) };
            let (mut e_hit, mut g_hit) = (0, 0);
            for c in with_real.iter().filter(|c| c.lr(k).is_some()).filter(|c| hit(&c)) {
                if c.lr(k).unwrap().abs() > ERROR_FACTOR.ln() {
                    e_hit += 1;
                } else {
                    g_hit += 1;
                }
            }
            let _ = writeln!(s, "     rule {rule:<12} flags {e_hit} errors and {g_hit} good rows");
        }
        let unflagged: Vec<f64> = with_real.iter().filter(|c| !c.row.flagged(k)).filter_map(|c| c.lr(k)).collect();
        s.push_str(&level_line("level after the filter", level_stats(&unflagged)));
        for years in [1, 3] {
            s.push_str(&return_line(&format!("{years}y after the filter"), return_stats(&return_pairs(by_ticker, k, years, &|c| !c.row.flagged(k)))));
        }
    }
    let nocount = all.iter().filter(|c| !c.row.float_flags.is_empty()).count();
    let _ = writeln!(s, " Rows with float_huge (all rows, with or without a close): {nocount}");

    // level bias
    let _ = writeln!(s, "\n5. Level bias, float dates {BIAS_FROM} to {BIAS_TO} (rows with a close; data check, no signal)");
    for k in 0..3 {
        let _ = writeln!(s, " Count {}", COUNT_NAMES[k]);
        for (label, after) in [("before the filter", false), ("after the filter", true)] {
            let keep = |c: &Checked| !after || !c.row.flagged(k);
            let lr: Vec<f64> = all.iter().filter(|c| (BIAS_FROM..=BIAS_TO).contains(&c.year()) && keep(c)).filter_map(|c| c.lr(k)).collect();
            let ratio: Vec<f64> = lr.iter().map(|x| x.exp()).collect();
            if ratio.is_empty() {
                let _ = writeln!(s, "  {label:<18} no rows");
                continue;
            }
            let _ = writeln!(s, "  {label:<18} P/close: n={:>6} median {:5.3}  p10 {:6.3}  p90 {:6.3}", ratio.len(), median(&ratio), pct(&ratio, 10.0), pct(&ratio, 90.0));
            let ch = yoy_changes(by_ticker, k, BIAS_FROM, BIAS_TO, &keep);
            if ch.is_empty() {
                continue;
            }
            let _ = writeln!(
                s,
                "  {:<18} change of log(P/close) in one year: n={:>6} median {}  p10 {}  p90 {}  within 5% {}  within 10% {}",
                "", ch.len(), f2(median(&ch)), f2(pct(&ch, 10.0)), f2(pct(&ch, 90.0)), pc(share_within(&ch, 0.05)), pc(share_within(&ch, 0.10))
            );
        }
    }
    s
}

/// The tickers of all `--tickers-file` options (more than one is allowed) and the positional names.
fn tickers_from(args: &[String]) -> R<(Vec<String>, Vec<String>)> {
    let mut rest = vec![];
    let mut tickers: Vec<String> = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--tickers-file" {
            let f = it.next().ok_or_else(|| DcfError("--tickers-file needs a value".into()))?;
            tickers.extend(mapcheck::cli::read_ticker_file(f).map_err(DcfError)?);
        } else {
            rest.push(a.clone());
        }
    }
    Ok((tickers, rest))
}

fn load_all(cache: &Path, tickers: &[String], jobs: Option<usize>) -> R<Vec<Vec<Checked>>> {
    let splits = crate::market::splits::load_splits(cache).map_err(DcfError)?;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(jobs.unwrap_or(3)).build().map_err(|x| DcfError(x.to_string()))?;
    let out: Vec<Vec<Checked>> = pool.install(|| {
        tickers
            .par_iter()
            .filter_map(|t| {
                let (rows, prices) = load_rows(cache, t, &splits)?;
                if rows.is_empty() {
                    return None;
                }
                Some(rows.into_iter().map(|row| Checked { real: close_on_or_before(&prices, row.day(), CLOSE_GAP_DAYS), row }).collect())
            })
            .collect()
    });
    Ok(out)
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

fn command_inner(repo: &Path, args: &[String]) -> R<()> {
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let sub = args[0].as_str();
    if sub == "persistence" {
        let o = Opts::parse(&args[1..], &["--cache", "--jobs", "--out", "--years"], &[])?;
        let cache = cache_dir(repo, &o);
        let store_commit = super::walkforward::git(&cache, &["rev-parse", "HEAD"]).unwrap_or_else(|| "not a git repository".into());
        let header = format!("store {} commit {store_commit}; prices only where a ticker folder has prices.json", cache.display());
        return super::float_persist::run(&cache, o.get("--years").unwrap_or("2017..2023"), jobs_of(&o)?.unwrap_or(2), &header, o.get("--out"));
    }
    let (mut tickers, rest) = tickers_from(&args[1..])?;
    let o = Opts::parse(&rest, &["--cache", "--jobs", "--out"], &[])?;
    let cache = cache_dir(repo, &o);
    tickers.extend(o.positional.iter().map(|t| t.to_uppercase()));
    let mut seen = std::collections::HashSet::new();
    tickers.retain(|t| seen.insert(t.clone()));
    if tickers.is_empty() {
        return Err(DcfError("no tickers: give names or --tickers-file".into()));
    }
    if sub == "level-rank" {
        return super::float_level_rank::command_args(repo, &o, &tickers);
    }
    let data = load_all(&cache, &tickers, jobs_of(&o)?)?;
    match sub {
        "show" => {
            for rows in &data {
                for c in rows {
                    let r = &c.row;
                    let mut line = format!("{:<6} float {} filed {} {:>16.0}", r.ticker, r.end, r.filed, r.float);
                    for k in 0..3 {
                        match &r.proxy[k] {
                            Some(p) => {
                                let _ = write!(line, " | {} {:>10.2} {}", COUNT_NAMES[k].split(' ').next().unwrap(), p.price, p.flags.join("+"));
                            }
                            None => {
                                let _ = write!(line, " | {} {:>10}", COUNT_NAMES[k].split(' ').next().unwrap(), "-");
                            }
                        }
                    }
                    if !r.float_flags.is_empty() {
                        let _ = write!(line, " | {}", r.float_flags.join("+"));
                    }
                    println!("{line}");
                }
            }
            Ok(())
        }
        "check" => {
            print!("{}", page(&data, tickers.len()));
            if let Some(f) = o.get("--out") {
                let mut csv = String::from("ticker,float_date,filed,form,float,close,p_cover,p_outstanding,p_weighted,flags_cover,flags_outstanding,flags_weighted,float_flags\n");
                for c in data.iter().flatten() {
                    let r = &c.row;
                    let p = |k: usize| r.proxy[k].as_ref().map_or(String::new(), |p| format!("{:.6}", p.price));
                    let fl = |k: usize| r.proxy[k].as_ref().map_or(String::new(), |p| p.flags.join("+"));
                    let _ = writeln!(csv, "{},{},{},{},{},{},{},{},{},{},{},{},{}", r.ticker, r.end, r.filed, r.form, r.float, c.real.map_or(String::new(), |x| x.to_string()), p(0), p(1), p(2), fl(0), fl(1), fl(2), r.float_flags.join("+"));
                }
                std::fs::write(f, csv).map_err(|x| DcfError(format!("{f}: {x}")))?;
            }
            Ok(())
        }
        other => Err(DcfError(format!("unknown float-proxy command '{other}'\n\n{USAGE}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_stats_of_a_tiny_set() {
        // ratios 1.0, 1.05, 1.2, 0.7, 5.0 -> sorted logs; median is the ratio 1.05
        let lr: Vec<f64> = [1.0f64, 1.05, 1.2, 0.7, 5.0].iter().map(|x| x.ln()).collect();
        let s = level_stats(&lr).unwrap();
        assert_eq!(s.n, 5);
        assert!((s.med.exp() - 1.05).abs() < 1e-12);
        assert!((s.in10 - 0.4).abs() < 1e-12); // 1.0 and 1.05
        assert!((s.in25 - 0.6).abs() < 1e-12); // plus 1.2
        assert!((s.p90 - (1.2f64.ln() + 0.6 * (5.0f64.ln() - 1.2f64.ln()))).abs() < 1e-12);
        assert!(level_stats(&[]).is_none());
    }

    #[test]
    fn pearson_and_return_stats_of_a_tiny_set() {
        assert!((pearson(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).unwrap() - 1.0).abs() < 1e-12);
        assert!((pearson(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]).unwrap() + 1.0).abs() < 1e-12);
        assert!(pearson(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]).is_none());
        // one year of 25 pairs with the same order: Spearman 1; errors 0.1 each
        let pairs: Vec<(i32, f64, f64)> = (0..25).map(|i| (2020, i as f64 * 0.1, i as f64 * 0.1 + 0.1)).collect();
        let s = return_stats(&pairs).unwrap();
        assert_eq!(s.n, 25);
        assert!((s.mae - 0.1).abs() < 1e-12);
        assert!((s.sp_mean.unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(s.years, 1);
        // a year with fewer than 20 pairs gives no Spearman
        assert!(return_stats(&pairs[..10]).unwrap().sp_mean.is_none());
    }

    #[test]
    fn later_index_takes_the_nearest_date_inside_the_window() {
        let days = [0, 300, 360, 400, 730, 1100];
        assert_eq!(later_index(&days, 0, 1), Some(2)); // 360 is nearest to 365
        assert_eq!(later_index(&days, 0, 3), Some(5)); // 1100 is within 45 of 1095
        assert_eq!(later_index(&days, 2, 1), Some(4)); // 730 is 5 days from 725
        assert_eq!(later_index(&days, 4, 1), Some(5)); // 1100 is 370 days later: inside 365 +- 45
        assert_eq!(later_index(&days, 5, 1), None);
        assert_eq!(later_index(&[0, 500], 0, 1), None);
    }

    fn chk(ticker: &str, end: &str, price: f64, real: f64, flagged: bool) -> Checked {
        let p = Proxy { shares: 1.0, date: end.into(), filed: end.into(), raw: price, price, flags: if flagged { vec!["price_jump"] } else { vec![] } };
        Checked { row: FloatRow { ticker: ticker.into(), end: end.into(), filed: end.into(), form: "10-K".into(), float: 1e9, float_flags: vec![], proxy: [Some(p), None, None] }, real: Some(real) }
    }

    #[test]
    fn filter_counts_and_changes_on_a_tiny_set() {
        let rows = [
            chk("T", "2020-06-30", 100.0, 100.0, false),  // good
            chk("T", "2021-06-30", 100000.0, 100.0, true), // error, removed
            chk("T", "2022-06-30", 900.0, 100.0, false),  // error (9x), kept
            chk("U", "2020-06-30", 50.0, 100.0, true),     // good (2x), removed
            chk("U", "2021-06-30", 100.0, 100.0, false),   // good
        ];
        let refs: Vec<&Checked> = rows.iter().collect();
        assert_eq!(filter_counts(&refs, 0), (2, 1, 3, 1));
        // the one-year change of log(P/real): T 2020 -> 2021: ln(1000) - 0; U 2020 -> 2021: 0 - ln(0.5)
        let by = vec![vec![chk("T", "2020-06-30", 100.0, 100.0, false), chk("T", "2021-06-30", 110.0, 100.0, false)], vec![chk("U", "2020-06-30", 50.0, 100.0, false), chk("U", "2021-06-30", 100.0, 100.0, true)]];
        let all = yoy_changes(&by, 0, 2017, 2023, &|_| true);
        assert_eq!(all.len(), 2);
        assert!((all[0] - 1.1f64.ln()).abs() < 1e-12 && (all[1] - 2.0f64.ln()).abs() < 1e-12);
        let kept = yoy_changes(&by, 0, 2017, 2023, &|c| !c.row.flagged(0));
        assert_eq!(kept.len(), 1);
        assert_eq!(yoy_changes(&by, 0, 2021, 2023, &|_| true).len(), 0);
        // return pairs: proxy 110/100 - 1 = 0.1 against the real 0
        let p = return_pairs(&by, 0, 1, &|_| true);
        assert_eq!((p[0].0, p[0].2), (2020, 0.0));
        assert!((p[0].1 - 0.1).abs() < 1e-12);
    }
}
