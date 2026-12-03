//! `fa dcf float-proxy persistence`: the 1-year RANK PERSISTENCE of the proxy excess returns on the SEEN start years 2017 to 2023
//! (version 6 design, section 3b, items 2 and 8). RETURNS ONLY: no model, no P50, no signal. A start year before 2017 is refused
//! (the blind years): no return of such a year is read or computed. The float rows of a company are loaded as filed (the scale filter
//! of A-205 looks at the neighbour rows, SEC facts only); only the returns of start years in range are computed.
//!
//! Definition. A point is a float date t1 with a later float date t2 within 365 +- 45 days. Return r = proxy(t2) / proxy(t1) - 1.
//! The proxy is the weighted-average basic count (ii-b), else the cover count (i), kept when the A-205 filter has no flag.
//! Split-safe: when the share count jumps by 1.5x or more (up or down) between t1 and t2 while the float does not, the point is
//! flagged and left out. Excess return: r less the equal-weight mean of r of the points that start in the same calendar month;
//! a month with fewer than 30 points takes the mean of its calendar quarter. Persistence of a pair of adjacent start years: the
//! Spearman between the excess of year Y and of year Y + 1 for the same companies. Control: the same with the close of the store.

use super::auto_returns::spearman;
use super::float_proxy::{close_on_or_before, load_rows, rows_from_facts, FloatRow};
use super::float_proxy_check::{later_index, CLOSE_GAP_DAYS};
use super::DcfError;
use crate::market::splits::Split;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The first start year that may be read: the seen years. Earlier start years are blind and are refused.
pub const SEEN_FROM: i32 = 2017;
/// A month group needs at least this many points; a smaller one takes its calendar quarter.
pub const MIN_MONTH_POINTS: usize = 30;
/// A share count that changes by this factor or more (and a float that does not) marks a split.
pub const SPLIT_JUMP: f64 = 1.5;
/// The count used: (ii-b) weighted basic, else (i) cover.
pub const COUNT_ORDER: [usize; 2] = [2, 0];

/// A point with its return, by calendar month of the start date.
#[derive(Debug, Clone, PartialEq)]
pub struct Pt {
    pub company: String,
    pub year: i32,
    pub month: u32,
    pub r: f64,
}

/// What one company gives.
#[derive(Debug, Default, Clone)]
pub struct CompanyPoints {
    pub proxy: Vec<Pt>,
    pub close: Vec<Pt>,
    pub split_flagged: usize,
}

/// `A..B` to the first and last start year. A first year before `SEEN_FROM` is refused.
pub fn parse_years(s: &str) -> Result<(i32, i32), DcfError> {
    let (a, b) = s.split_once("..").ok_or_else(|| DcfError(format!("--years needs A..B, got '{s}'")))?;
    let (a, b): (i32, i32) = (a.parse().map_err(|_| DcfError(format!("bad year '{a}'")))?, b.parse().map_err(|_| DcfError(format!("bad year '{b}'")))?);
    check_years(a, b)?;
    Ok((a, b))
}

pub fn check_years(from: i32, to: i32) -> Result<(), DcfError> {
    if from < SEEN_FROM {
        return Err(DcfError(format!("start year {from} is before {SEEN_FROM}: a blind year, refused")));
    }
    if to < from {
        return Err(DcfError(format!("the last year {to} is before the first year {from}")));
    }
    Ok(())
}

fn year_month(end: &str) -> Option<(i32, u32)> {
    Some((end.get(..4)?.parse().ok()?, end.get(5..7)?.parse().ok()?))
}

/// The count of the row: (ii-b), else (i). `None` when neither exists or the A-205 filter flags it.
fn pick(r: &FloatRow) -> Option<usize> {
    let k = COUNT_ORDER.iter().copied().find(|k| r.proxy[*k].is_some())?;
    (!r.flagged(k)).then_some(k)
}

/// The share count jumps by `SPLIT_JUMP` or more between t1 and t2 while the float does not.
pub fn split_jump(shares1: f64, shares2: f64, float1: f64, float2: f64) -> bool {
    let moved = |a: f64, b: f64| b / a >= SPLIT_JUMP || a / b >= SPLIT_JUMP;
    moved(shares1, shares2) && !moved(float1, float2)
}

/// What one float row gives as a proxy point.
#[derive(Debug, Clone, PartialEq)]
pub enum One {
    /// No row at the start, or no clean count at one end of the window.
    None,
    /// No later float date within 365 x years +- 45 days: the company may have stopped filing (an exit), or the row is missing.
    NoLater,
    /// The share count jumps while the float does not: a split, left out and counted.
    Split,
    Point(Pt),
}

/// The proxy point that starts at row `i` (`days`: the float days of the rows), for a window of `years` years. No range check: the
/// callers check the start years.
fn point_of_row(company: &str, rows: &[FloatRow], days: &[i64], i: usize, years: i64) -> One {
    let Some((year, month)) = year_month(&rows[i].end) else { return One::None };
    let Some(j) = later_index(days, i, years) else { return One::NoLater };
    let (Some(ka), Some(kb)) = (pick(&rows[i]), pick(&rows[j])) else { return One::None };
    let (pa, pb) = (rows[i].proxy[ka].as_ref().unwrap(), rows[j].proxy[kb].as_ref().unwrap());
    if split_jump(pa.shares, pb.shares, rows[i].float, rows[j].float) {
        return One::Split;
    }
    One::Point(Pt { company: company.to_string(), year, month, r: pb.price / pa.price - 1.0 })
}

/// The proxy points of one company with start years in `from..=to`. Rows sorted by float date. Returns the points and the number of
/// points left out for a split. A start year before `SEEN_FROM` is refused.
pub fn proxy_points(company: &str, rows: &[FloatRow], from: i32, to: i32) -> Result<(Vec<Pt>, usize), DcfError> {
    check_years(from, to)?;
    let days: Vec<i64> = rows.iter().map(|r| r.day()).collect();
    let (mut out, mut flagged) = (vec![], 0);
    for i in 0..rows.len() {
        let Some((year, _)) = year_month(&rows[i].end) else { continue };
        if !(from..=to).contains(&year) {
            continue;
        }
        match point_of_row(company, rows, &days, i, 1) {
            One::None | One::NoLater => {}
            One::Split => flagged += 1,
            One::Point(p) => out.push(p),
        }
    }
    Ok((out, flagged))
}

/// The proxy point that starts at the float date `t1` (the start of a harness point). The same rule as `proxy_points`. A float date
/// before `SEEN_FROM` is refused (a blind start year: no return is computed). No row with that float date: `One::None`.
pub fn point_at_t1(company: &str, rows: &[FloatRow], t1: &str) -> Result<One, DcfError> {
    let year = year_month(t1).map(|x| x.0).ok_or_else(|| DcfError(format!("bad float date '{t1}'")))?;
    check_years(year, year)?;
    Ok(proxy_return(company, rows, t1, 1))
}

/// The ONE proxy return of the version 6 harness: from the float date `t1` to the float date `years` later (365 x years +- 45 days),
/// split-safe, from the proxy and nothing else (the close is the control row only). It has NO guard on the start year: the guard of the
/// blind years sits at the command level (`point_at_t1` for the seen years; the logged blind read for the blind years).
pub fn proxy_return(company: &str, rows: &[FloatRow], t1: &str, years: i64) -> One {
    let days: Vec<i64> = rows.iter().map(|r| r.day()).collect();
    rows.iter().position(|r| r.end == t1).map_or(One::None, |i| point_of_row(company, rows, &days, i, years))
}

/// Why `last_proxy_return` gave 0 instead of a return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastFallback {
    /// A return was computed, or there is no float row after t1 (the last price is the price at t1: 0 is the return, not a fallback).
    None,
    /// No row at t1, or no clean count at t1 or at the last row: 0 is set for lack of a number.
    NoCleanCount,
    /// The share count jumps while the float does not between t1 and the last row (a split flag): 0 is set for lack of a number.
    Split,
}

/// The return from the float date `t1` to the last float row after it (the last price of a company that stopped filing), with a clean
/// count at both ends and no split flag, and the reason when the return is set to 0 for lack of a number. 0 with `LastFallback::None` when
/// there is no such row (the last price is the price at t1).
pub fn last_proxy_return(rows: &[FloatRow], t1: &str) -> (f64, LastFallback) {
    let Some(i) = rows.iter().position(|r| r.end == t1) else { return (0.0, LastFallback::NoCleanCount) };
    let Some(j) = (i + 1..rows.len()).max_by_key(|j| rows[*j].day()) else { return (0.0, LastFallback::None) };
    let (Some(ka), Some(kb)) = (pick(&rows[i]), pick(&rows[j])) else { return (0.0, LastFallback::NoCleanCount) };
    let (pa, pb) = (rows[i].proxy[ka].as_ref().unwrap(), rows[j].proxy[kb].as_ref().unwrap());
    if split_jump(pa.shares, pb.shares, rows[i].float, rows[j].float) {
        return (0.0, LastFallback::Split);
    }
    (pb.price / pa.price - 1.0, LastFallback::None)
}

/// The close points: the same dates, the closes on or before t1 and t2 (at most `CLOSE_GAP_DAYS` before).
pub fn close_points(company: &str, rows: &[FloatRow], prices: &[(i64, f64)], from: i32, to: i32) -> Result<Vec<Pt>, DcfError> {
    check_years(from, to)?;
    let days: Vec<i64> = rows.iter().map(|r| r.day()).collect();
    let mut out = vec![];
    for i in 0..rows.len() {
        let Some((year, month)) = year_month(&rows[i].end) else { continue };
        if !(from..=to).contains(&year) {
            continue;
        }
        let Some(j) = later_index(&days, i, 1) else { continue };
        if let (Some(a), Some(b)) = (close_on_or_before(prices, days[i], CLOSE_GAP_DAYS), close_on_or_before(prices, days[j], CLOSE_GAP_DAYS)) {
            out.push(Pt { company: company.to_string(), year, month, r: b / a - 1.0 });
        }
    }
    Ok(out)
}

/// The group sizes of the month rule.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GroupStats {
    /// Month groups that stay (at least `MIN_MONTH_POINTS` points) and their points.
    pub kept_groups: usize,
    pub kept_points: usize,
    /// Month groups below the minimum, their points, and the quarter groups they use.
    pub small_groups: usize,
    pub small_points: usize,
    pub quarter_groups: usize,
}

/// The calendar quarter (0 to 3) of a month (1 to 12). A month 0 (not possible from a date) falls in quarter 0: no underflow.
fn quarter_of(month: u32) -> u32 {
    month.saturating_sub(1) / 3
}

/// The excess return of each point (same order as `pts`): r less the mean r of its group. The group is the calendar month of its
/// year (year-month); a month with fewer than `min` points uses its calendar quarter of the same year (all points of the quarter).
pub fn excess(pts: &[Pt], min: usize) -> (Vec<f64>, GroupStats) {
    let mut month: BTreeMap<(i32, u32), (f64, usize)> = BTreeMap::new();
    let mut quarter: BTreeMap<(i32, u32), (f64, usize)> = BTreeMap::new();
    for p in pts {
        let m = month.entry((p.year, p.month)).or_default();
        m.0 += p.r;
        m.1 += 1;
        let q = quarter.entry((p.year, quarter_of(p.month))).or_default();
        q.0 += p.r;
        q.1 += 1;
    }
    let mut g = GroupStats::default();
    let mut q_used = std::collections::BTreeSet::new();
    for (k, (_, n)) in &month {
        if *n >= min {
            g.kept_groups += 1;
            g.kept_points += n;
        } else {
            g.small_groups += 1;
            g.small_points += n;
            q_used.insert((k.0, quarter_of(k.1)));
        }
    }
    g.quarter_groups = q_used.len();
    let ex = pts
        .iter()
        .map(|p| {
            let (s, n) = month[&(p.year, p.month)];
            let (s, n) = if n >= min { (s, n) } else { quarter[&(p.year, quarter_of(p.month))] };
            p.r - s / n as f64
        })
        .collect();
    (ex, g)
}

/// The Spearman between the excess of year `y` and of year `y + 1` for the companies in both. Returns (n, Spearman).
/// A company with two points in a year uses the first one (the earliest start date: the order of `pts` per company).
pub fn pair_spearman(pts: &[Pt], ex: &[f64], y: i32) -> (usize, Option<f64>) {
    let mut a: BTreeMap<&str, f64> = BTreeMap::new();
    let mut b: BTreeMap<&str, f64> = BTreeMap::new();
    for (p, x) in pts.iter().zip(ex) {
        if p.year == y {
            a.entry(p.company.as_str()).or_insert(*x);
        } else if p.year == y + 1 {
            b.entry(p.company.as_str()).or_insert(*x);
        }
    }
    let (mut xa, mut xb) = (vec![], vec![]);
    for (c, x) in &a {
        if let Some(z) = b.get(c) {
            xa.push(*x);
            xb.push(*z);
        }
    }
    (xa.len(), spearman(&xa, &xb))
}

/// One family: n and Spearman of each pair of adjacent years, and the mean of the defined Spearman values.
#[derive(Debug, Clone)]
pub struct Family {
    pub points: usize,
    pub groups: GroupStats,
    pub pairs: Vec<(i32, usize, Option<f64>)>,
}

impl Family {
    pub fn mean(&self) -> Option<(f64, usize)> {
        let v: Vec<f64> = self.pairs.iter().filter_map(|p| p.2).collect();
        (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64, v.len()))
    }
}

pub fn family(pts: &[Pt], from: i32, to: i32) -> Family {
    let (ex, groups) = excess(pts, MIN_MONTH_POINTS);
    let pairs = (from..to).map(|y| {
        let (n, s) = pair_spearman(pts, &ex, y);
        (y, n, s)
    });
    Family { points: pts.len(), groups, pairs: pairs.collect() }
}

fn read_gz(path: &Path) -> Option<serde_json::Value> {
    use std::io::Read;
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).ok()?).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

/// The companies of the store: a ticker folder with facts (one for each CIK, the first name in order) and the `_cik` folders whose
/// CIK has no ticker folder. Each is (label, path of the facts, is a ticker folder).
pub fn companies(store: &Path) -> Vec<(String, PathBuf, bool)> {
    let by_cik = crate::market::universe_facts::store_cik_map(store);
    let mut out: Vec<(String, PathBuf, bool)> = by_cik
        .values()
        .map(|p| (p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), p.clone(), true))
        .collect();
    if let Ok(rd) = std::fs::read_dir(store.join("_cik")) {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for d in dirs {
            let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let f = d.join("company_facts.json.gz");
            if let Ok(cik) = name.parse::<u64>() {
                if !by_cik.contains_key(&cik) && f.is_file() {
                    out.push((format!("CIK{name}"), f, false));
                }
            }
        }
    }
    out
}

fn one_company(store: &Path, splits: &[Split], label: &str, facts: &Path, ticker_folder: bool, from: i32, to: i32) -> Option<Result<CompanyPoints, DcfError>> {
    let (rows, prices) = if ticker_folder {
        load_rows(store, label, splits)?
    } else {
        let v = read_gz(facts)?;
        (rows_from_facts("", &v, splits, "9999-12-31"), vec![])
    };
    if rows.is_empty() {
        return None;
    }
    Some(proxy_points(label, &rows, from, to).and_then(|(proxy, split_flagged)| Ok(CompanyPoints { proxy, close: close_points(label, &rows, &prices, from, to)?, split_flagged })))
}

pub struct Result_ {
    pub companies: usize,
    pub ticker_companies: usize,
    pub with_points: usize,
    pub split_flagged: usize,
    pub proxy: Family,
    pub close: Family,
    pub by_year: BTreeMap<i32, (usize, usize)>,
}

pub fn measure(store: &Path, from: i32, to: i32, jobs: usize) -> Result<Result_, DcfError> {
    check_years(from, to)?;
    let splits = crate::market::splits::load_splits(store).map_err(DcfError)?;
    let list = companies(store);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(jobs).build().map_err(|x| DcfError(x.to_string()))?;
    let got: Vec<Result<CompanyPoints, DcfError>> = pool.install(|| list.par_iter().filter_map(|(l, f, t)| one_company(store, &splits, l, f, *t, from, to)).collect());
    let (mut proxy, mut close, mut split_flagged, mut with_points) = (vec![], vec![], 0, 0);
    for g in got {
        let g = g?;
        with_points += usize::from(!g.proxy.is_empty());
        split_flagged += g.split_flagged;
        proxy.extend(g.proxy);
        close.extend(g.close);
    }
    let mut by_year: BTreeMap<i32, (usize, usize)> = BTreeMap::new();
    for p in &proxy {
        by_year.entry(p.year).or_default().0 += 1;
    }
    for p in &close {
        by_year.entry(p.year).or_default().1 += 1;
    }
    Ok(Result_ { companies: list.len(), ticker_companies: list.iter().filter(|x| x.2).count(), with_points, split_flagged, proxy: family(&proxy, from, to), close: family(&close, from, to), by_year })
}

fn f3(x: Option<f64>) -> String {
    x.map_or("-".into(), |v| format!("{v:.3}"))
}

pub fn page(r: &Result_, from: i32, to: i32, header: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "FLOAT PROXY: 1-year rank persistence of the excess returns, start years {from} to {to} (seen years; returns only)\n{header}");
    let _ = writeln!(s, "companies {} ({} ticker folders, the rest by CIK), with a proxy point {}; split-flagged points left out {}", r.companies, r.ticker_companies, r.with_points, r.split_flagged);
    let _ = writeln!(s, "points: proxy {}, close control {} (survivors with a price file)", r.proxy.points, r.close.points);
    for (name, f) in [("proxy", &r.proxy), ("close", &r.close)] {
        let g = &f.groups;
        let _ = writeln!(s, "month groups {name}: {} kept ({} points), {} below {} ({} points) using {} quarter groups", g.kept_groups, g.kept_points, g.small_groups, MIN_MONTH_POINTS, g.small_points, g.quarter_groups);
    }
    let _ = writeln!(s, "\npoints by start year: {}", r.by_year.iter().map(|(y, (p, c))| format!("{y}: {p} / {c}")).collect::<Vec<_>>().join(", "));
    let _ = writeln!(s, "\n{:<11} {:>8} {:>10} {:>8} {:>10}", "pair", "n proxy", "Spearman", "n close", "Spearman");
    for (a, b) in r.proxy.pairs.iter().zip(&r.close.pairs) {
        let _ = writeln!(s, "{:<11} {:>8} {:>10} {:>8} {:>10}", format!("{}-{}", a.0, a.0 + 1), a.1, f3(a.2), b.1, f3(b.2));
    }
    let m = |f: &Family| f.mean().map_or(("-".to_string(), 0), |(v, n)| (format!("{v:.3}"), n));
    let (pm, pn) = m(&r.proxy);
    let (cm, cn) = m(&r.close);
    let _ = writeln!(s, "{:<11} {:>8} {:>10} {:>8} {:>10}", "mean", format!("({pn})"), pm, format!("({cn})"), cm);
    s
}

pub fn run(store: &Path, years: &str, jobs: usize, header: &str, out: Option<&str>) -> Result<(), DcfError> {
    let (from, to) = parse_years(years)?;
    let t0 = std::time::Instant::now();
    let r = measure(store, from, to, jobs)?;
    let text = page(&r, from, to, &format!("{header}\nrun time {:.0} s", t0.elapsed().as_secs_f64()));
    print!("{text}");
    if let Some(f) = out {
        std::fs::write(f, &text).map_err(|x| DcfError(format!("{f}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::float_proxy::Proxy;

    fn pt(c: &str, y: i32, m: u32, r: f64) -> Pt {
        Pt { company: c.into(), year: y, month: m, r }
    }

    fn row(end: &str, float: f64, shares: f64, price: f64) -> FloatRow {
        let p = Proxy { shares, date: end.into(), filed: end.into(), raw: price, price, flags: vec![] };
        FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float, float_flags: vec![], proxy: [Some(p.clone()), None, Some(p)] }
    }

    #[test]
    fn a_year_before_2017_is_refused() {
        assert!(parse_years("2016..2023").is_err());
        assert!(parse_years("2017..2023").is_ok());
        assert!(parse_years("2017..2016").is_err());
        assert!(parse_years("2017-2023").is_err());
        let rows = vec![row("2015-06-30", 1e9, 1e7, 100.0), row("2016-06-30", 1e9, 1e7, 100.0)];
        assert!(proxy_points("T", &rows, 2015, 2023).is_err());
        assert!(close_points("T", &rows, &[], 2016, 2023).is_err());
        assert!(measure(Path::new("/nonexistent"), 2010, 2023, 1).is_err());
    }

    #[test]
    fn no_return_is_computed_for_a_start_year_before_the_range() {
        // 2016-06-30 -> 2017-06-30 is a 2016 start: not in the points of 2017..2023
        let rows = vec![row("2016-06-30", 1e9, 1e7, 100.0), row("2017-06-30", 1e9, 1e7, 110.0), row("2018-06-30", 1e9, 1e7, 121.0)];
        let (p, f) = proxy_points("T", &rows, 2017, 2023).unwrap();
        assert_eq!((p.len(), f), (1, 0));
        assert_eq!(p[0].year, 2017);
        assert!((p[0].r - 0.1).abs() < 1e-12);
    }

    /// QA part 2, item 5: a month group of exactly `MIN_MONTH_POINTS` - 1 = 29 points joins its quarter; one of exactly 30 stays.
    #[test]
    fn a_month_group_of_29_points_joins_the_quarter_and_one_of_30_stays() {
        assert_eq!(MIN_MONTH_POINTS, 30);
        // February has 31 points (r = 0, stays); March has `n` points (r = 2)
        let build = |n: usize| -> Vec<Pt> {
            let mut v: Vec<Pt> = (0..31).map(|i| pt(&format!("F{i}"), 2020, 2, 0.0)).collect();
            v.extend((0..n).map(|i| pt(&format!("M{i}"), 2020, 3, 2.0)));
            v
        };
        let (ex, g) = excess(&build(29), MIN_MONTH_POINTS);
        assert_eq!((g.kept_groups, g.small_groups, g.small_points, g.quarter_groups), (1, 1, 29, 1));
        let q = 58.0 / 60.0; // the quarter: 31 points of 0 and 29 of 2
        assert!(ex[0].abs() < 1e-12, "the February points keep their own month: {ex:?}");
        assert!((ex[31] - (2.0 - q)).abs() < 1e-12, "{ex:?}");
        let (ex, g) = excess(&build(30), MIN_MONTH_POINTS);
        assert_eq!((g.kept_groups, g.small_groups, g.small_points, g.quarter_groups), (2, 0, 0, 0));
        assert!(ex.iter().all(|x| x.abs() < 1e-12), "{ex:?}");
        // a month 0 does not underflow
        assert_eq!(excess(&[pt("z", 2020, 0, 1.0)], MIN_MONTH_POINTS).0, vec![0.0]);
    }

    #[test]
    fn the_month_group_rule() {
        // 31 points in June stay (own mean 0.10); 5 in Feb and 6 in Mar join Q1 (mean of the 11 points)
        let mut pts: Vec<Pt> = (0..31).map(|i| pt(&format!("J{i}"), 2018, 6, if i < 1 { 0.40 } else { 0.07 })).collect();
        // June mean: (0.40 + 30 * 0.07) / 31 = 2.5 / 31
        pts.extend((0..5).map(|i| pt(&format!("F{i}"), 2018, 2, 0.20)));
        pts.extend((0..6).map(|i| pt(&format!("M{i}"), 2018, 3, 0.50)));
        let (ex, g) = excess(&pts, 30);
        assert_eq!((g.kept_groups, g.kept_points, g.small_groups, g.small_points, g.quarter_groups), (1, 31, 2, 11, 1));
        let june = 2.5 / 31.0;
        assert!((ex[0] - (0.40 - june)).abs() < 1e-12);
        assert!((ex[1] - (0.07 - june)).abs() < 1e-12);
        let q1 = (5.0 * 0.20 + 6.0 * 0.50) / 11.0;
        assert!((ex[31] - (0.20 - q1)).abs() < 1e-12);
        assert!((ex[36] - (0.50 - q1)).abs() < 1e-12);
        // 30 points is enough
        let thirty: Vec<Pt> = (0..30).map(|i| pt("x", 2018, 6, i as f64)).collect();
        assert_eq!(excess(&thirty, 30).1.kept_groups, 1);
        // the same month of another year is another group
        let two = vec![pt("a", 2018, 6, 1.0), pt("b", 2019, 6, 3.0)];
        assert_eq!(excess(&two, 1).0, vec![0.0, 0.0]);
    }

    #[test]
    fn the_excess_inside_a_group_sums_to_zero() {
        let pts = vec![pt("a", 2018, 6, 0.1), pt("b", 2018, 6, 0.3), pt("c", 2018, 6, -0.2)];
        let (ex, _) = excess(&pts, 3);
        let mean = 0.2 / 3.0;
        assert!((ex[0] - (0.1 - mean)).abs() < 1e-12 && (ex[1] - (0.3 - mean)).abs() < 1e-12 && (ex[2] - (-0.2 - mean)).abs() < 1e-12);
        assert!(ex.iter().sum::<f64>().abs() < 1e-12);
    }

    #[test]
    fn the_spearman_of_adjacent_years_on_a_tiny_set() {
        // groups of one month with min 1: excess = r - mean. Year Y returns of A..F; year Y+1 in the same order (rho 1), reversed (rho -1)
        let names = ["A", "B", "C", "D", "E", "F"];
        let mut pts = vec![];
        for (i, c) in names.iter().enumerate() {
            pts.push(pt(c, 2018, 6, i as f64 * 0.1));
        }
        for (i, c) in names.iter().enumerate() {
            pts.push(pt(c, 2019, 6, i as f64 * 0.1 + 0.5));
        }
        // G is only in 2019, H only in 2018: not in the pair
        pts.push(pt("G", 2019, 6, 9.0));
        pts.push(pt("H", 2018, 6, -9.0));
        let (ex, _) = excess(&pts, 1);
        let (n, s) = pair_spearman(&pts, &ex, 2018);
        assert_eq!(n, 6);
        assert!((s.unwrap() - 1.0).abs() < 1e-12);
        let mut rev = pts.clone();
        for (i, p) in rev.iter_mut().filter(|p| p.year == 2019 && p.company != "G").enumerate() {
            p.r = (5 - i) as f64 * 0.1;
        }
        let (ex, _) = excess(&rev, 1);
        assert!((pair_spearman(&rev, &ex, 2018).1.unwrap() + 1.0).abs() < 1e-12);
        // fewer than 5 common companies: no value
        assert_eq!(pair_spearman(&pts[..4], &[0.0; 4], 2018), (0, None));
        // a fixed value: ranks (1,2,3,4,5) against (2,1,4,3,5): rho = 1 - 6 * 4 / (5 * 24) = 0.8
        let mut p5 = vec![];
        for (i, v) in [1.0, 2.0, 3.0, 4.0, 5.0].iter().enumerate() {
            p5.push(pt(&format!("c{i}"), 2020, 6, 0.0));
            p5.push(pt(&format!("c{i}"), 2021, 6, 0.0));
            let _ = v;
        }
        let ex: Vec<f64> = (0..5).flat_map(|i| [i as f64 + 1.0, [2.0, 1.0, 4.0, 3.0, 5.0][i]]).collect();
        assert!((pair_spearman(&p5, &ex, 2020).1.unwrap() - 0.8).abs() < 1e-12);
    }

    #[test]
    fn the_split_flag() {
        assert!(split_jump(10e6, 20e6, 1e9, 1.1e9)); // shares x2, float not: split
        assert!(split_jump(10e6, 6.6e6, 1e9, 1e9)); // a reverse split (1/1.5 or less)
        assert!(!split_jump(10e6, 14.9e6, 1e9, 1e9)); // below 1.5x
        assert!(!split_jump(10e6, 20e6, 1e9, 2e9)); // the float also doubles: a real issue, kept
        assert!(split_jump(10e6, 15e6, 1e9, 1e9)); // exactly 1.5x counts
        // in a company: shares double at t2, float equal: flagged and left out, counted
        let rows = vec![row("2018-06-30", 1e9, 1e7, 100.0), row("2019-06-30", 1e9, 2e7, 50.0), row("2020-06-30", 1.1e9, 2e7, 55.0)];
        let (p, f) = proxy_points("T", &rows, 2017, 2023).unwrap();
        assert_eq!(f, 1);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].year, 2019);
        assert!((p[0].r - 0.1).abs() < 1e-12);
    }

    #[test]
    fn the_count_order_and_the_filter() {
        // (ii-b) is used when it exists; else the cover count; a flag on the chosen count drops the row
        let mut a = row("2018-06-30", 1e9, 1e7, 100.0);
        let mut b = row("2019-06-30", 1e9, 1e7, 120.0);
        a.proxy[2].as_mut().unwrap().price = 200.0; // (ii-b) differs from (i)
        b.proxy[2].as_mut().unwrap().price = 300.0;
        let (p, _) = proxy_points("T", &[a.clone(), b.clone()], 2017, 2023).unwrap();
        assert!((p[0].r - 0.5).abs() < 1e-12);
        a.proxy[2] = None;
        b.proxy[2] = None;
        assert!((proxy_points("T", &[a.clone(), b.clone()], 2017, 2023).unwrap().0[0].r - 0.2).abs() < 1e-12);
        b.proxy[0].as_mut().unwrap().flags.push("price_jump");
        assert!(proxy_points("T", &[a, b], 2017, 2023).unwrap().0.is_empty());
    }

    #[test]
    fn the_close_control_uses_the_closes_at_both_dates() {
        let rows = vec![row("2018-06-29", 1e9, 1e7, 100.0), row("2019-06-28", 1e9, 1e7, 100.0)];
        let d = |s: &str| mapcheck::dates::parse(s).unwrap();
        let prices = vec![(d("2018-06-29"), 10.0), (d("2019-06-27"), 12.0)];
        let p = close_points("T", &rows, &prices, 2017, 2023).unwrap();
        assert_eq!(p.len(), 1);
        assert!((p[0].r - 0.2).abs() < 1e-12);
        assert!(close_points("T", &rows, &[], 2017, 2023).unwrap().is_empty());
    }

    #[test]
    fn the_mean_uses_the_defined_pairs() {
        let f = Family { points: 0, groups: GroupStats::default(), pairs: vec![(2017, 10, Some(0.2)), (2018, 3, None), (2019, 9, Some(0.4))] };
        let (m, n) = f.mean().unwrap();
        assert!((m - 0.3).abs() < 1e-12 && n == 2);
    }
}
