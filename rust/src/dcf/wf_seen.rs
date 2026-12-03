//! The version 6 harness on the SEEN start years 2017 to 2023 (ticket `T-20261202-v6-harness`; findings F2 and F5a of Quality and Risk).
//!
//! The seen years are not blind (design, section 3b item 3: the years 2017 to 2026 were seen), so their returns may be read. This module
//! holds the parts that only a seen list may use:
//! * the page text of a seen counts page (no "blind" sentence, no size-floor line: the floor is a rule of the blind table);
//! * the share of equity-weight refusals among the candidates, for each start year (F5a);
//! * the 1-year rank persistence of the proxy excess returns on the HARNESS POINTS (F2): the points that pass the universe rule
//!   (listing, standard template, a model at f, a clean proxy at t0) and lie in the two upper float thirds of their cut (design 3b
//!   item 6, step 2). The statistic is the one of `float_persist` (`fa dcf float-proxy persistence`): the return t1 to t2 of the
//!   proxy, the month group with the quarter rule, the Spearman of the same companies in adjacent start years, the mean of the pairs.
//!
//! A start year before 2017 is refused here before any return is computed (`check_seen_list`), and again in `float_persist::point_at_t1`.
//! The command: `fa dcf walkforward --version6 --counts-only --seen-persistence --cuts-file <seen list> --cache <store>`.

use super::float_persist::{self, family, One, Pt, MIN_MONTH_POINTS, SEEN_FROM};
use super::float_proxy::FloatRow;
use super::wf_float::{upper_two_thirds, CutCounts, Point, PointResult};
use super::DcfError;
use std::collections::BTreeMap;
use std::fmt::Write;

type R<T> = Result<T, DcfError>;

/// The mean of the 6 adjacent pairs of `fa dcf float-proxy persistence` (all companies of the store, 2017 to 2023), for the comparison row.
pub const OLD_ALL_COMPANIES_MEAN: f64 = 0.152;

/// A page is a seen page when every start year of it is a seen year.
pub fn is_seen(counts: &[CutCounts]) -> bool {
    !counts.is_empty() && counts.iter().all(|c| c.year >= SEEN_FROM)
}

/// The persistence needs seen start years only: a list with an earlier start year is refused before any read.
pub fn check_seen_list(points: &[Point]) -> R<()> {
    match points.iter().map(|p| p.start_year).min() {
        Some(y) if y < SEEN_FROM => Err(DcfError(format!("--seen-persistence: start year {y} is before {SEEN_FROM}: a blind year, refused (counts only)"))),
        Some(_) => Ok(()),
        None => Err(DcfError("--seen-persistence: the candidate list is empty".into())),
    }
}

/// The sentence of a seen page in place of the blind sentence.
pub const SEEN_INTRO: &str = "The start years are SEEN years (design 3b item 3: the years 2017 to 2026 were seen), not blind. The size floor is a rule of the blind table and is not applied here.";
pub const SEEN_FLOOR_LINE: &str = "Floor line: not applied (seen start years; the size floor is a rule of the blind table).";

/// The share of the equity-weight refusals among the candidates, for each start year: (year, refusals, candidates).
pub fn ew_shares(counts: &[CutCounts]) -> Vec<(i32, usize, usize)> {
    counts.iter().map(|c| (c.year, c.ew_by_third.iter().sum::<usize>(), c.candidates)).collect()
}

/// The harness points: for each cut (start year), the points that stay (no rule left them), as indices into `points`, and among them the
/// two upper float thirds by the float at t0 (the first n / 3 dropped). Both lists sorted by (year, CIK) as `points` is.
pub fn harness_indices(points: &[Point], results: &[(i32, PointResult)]) -> (Vec<usize>, Vec<usize>) {
    let mut by_year: BTreeMap<i32, Vec<(f64, usize)>> = BTreeMap::new();
    for (i, (p, (_, r))) in points.iter().zip(results).enumerate() {
        if r.left.is_none() {
            by_year.entry(p.start_year).or_default().push((p.float_t0, i));
        }
    }
    let (mut all, mut sel) = (Vec::new(), Vec::new());
    for v in by_year.values() {
        all.extend(v.iter().map(|x| x.1));
        sel.extend(upper_two_thirds(v).into_iter().map(|x| x.1));
    }
    all.sort_unstable();
    sel.sort_unstable();
    (all, sel)
}

/// The proxy return points of a set of harness points: one `Pt` for each point with a return t1 to t2 (a later float date within 365 +- 45
/// days, a clean count at both ends, no split flag). The start year of the point is the start year of the list. Returns the points and
/// the number of points left out for a split.
pub fn return_points<'m>(points: &[Point], idx: &[usize], rows_of: &impl Fn(u64) -> Option<&'m [FloatRow]>) -> R<(Vec<Pt>, usize)> {
    let (mut out, mut splits) = (Vec::new(), 0);
    for &i in idx {
        let p = &points[i];
        let Some(rows) = rows_of(p.cik) else { continue };
        match float_persist::point_at_t1(&p.cik.to_string(), rows, &p.t1)? {
            One::None | One::NoLater => {}
            One::Split => splits += 1,
            One::Point(mut pt) => {
                pt.year = p.start_year;
                out.push(pt);
            }
        }
    }
    Ok((out, splits))
}

/// The mean and the sample standard deviation (n - 1) of values.
pub fn mean_sd(v: &[f64]) -> Option<(f64, f64)> {
    if v.is_empty() {
        return None;
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let sd = if v.len() > 1 { (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt() } else { f64::NAN };
    Some((m, sd))
}

/// The persistence on two populations of one list.
pub struct Persistence {
    pub first: i32,
    pub last: i32,
    /// The two upper float thirds of each cut (the decision population).
    pub selected: float_persist::Family,
    /// All points that stay after the universe rule, before the selection (a description).
    pub all_stay: float_persist::Family,
    /// Diagnostics of the difference between the two populations (they decide nothing): the selected companies with the excess of the
    /// groups of all that stay, and the selected points of the month groups with at least `MIN_MONTH_POINTS` points only (no quarter).
    pub sel_in_all_groups: Vec<(i32, usize, Option<f64>)>,
    pub sel_months_only: Vec<(i32, usize, Option<f64>)>,
    /// For each start year: points that stay, points selected, selected points with a return.
    pub by_year: BTreeMap<i32, (usize, usize, usize)>,
    pub split_flagged: usize,
    /// For each start year: the classes of the floor points (the selected points) by the 1-year return of the read (`wf_v6::return_of`).
    pub usable: BTreeMap<i32, UsableCounts>,
}

/// The classes of the selected points of one start year by the return of the read (1-year window): counts only, no return value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UsableCounts {
    pub selected: usize,
    /// A 1-year proxy return.
    pub value: usize,
    /// No later float row: the read gives the point an exit return (an amendment 3 bound).
    pub exit: usize,
    /// A split flag: left out.
    pub split: usize,
    /// No row, no clean count or a gap: left out.
    pub missing: usize,
}

impl UsableCounts {
    /// Usable for the read: a return or an exit return, no split.
    pub fn usable(&self) -> usize {
        self.value + self.exit
    }
}

/// The classes of the selected points `idx`, for each start year, by `wf_v6::return_of` (the one return function of the read, 1 year). A
/// seen list only: the caller has run `check_seen_list`.
pub fn usable_counts<'m>(points: &[Point], idx: &[usize], rows_of: &impl Fn(u64) -> Option<&'m [FloatRow]>) -> BTreeMap<i32, UsableCounts> {
    use super::wf_v6::{return_of, Ret};
    let mut out: BTreeMap<i32, UsableCounts> = BTreeMap::new();
    for &i in idx {
        let p = &points[i];
        let c = out.entry(p.start_year).or_default();
        c.selected += 1;
        match rows_of(p.cik).map_or(Ret::Missing, |rows| return_of(rows, &p.t1, 1)) {
            Ret::Value(_) => c.value += 1,
            Ret::Exit { .. } => c.exit += 1,
            Ret::Split => c.split += 1,
            Ret::Missing => c.missing += 1,
        }
    }
    out
}

/// The lowest share usable / selected over the seen start years (years with a selected point). The n of the power cell is not computed
/// here: amendment 4 and the recount rule take the base from the smallest blind count (the blind counts page), not from `FLOOR_NAMES`.
pub fn lowest_usable_share(usable: &BTreeMap<i32, UsableCounts>) -> Option<(i32, f64)> {
    usable
        .iter()
        .filter(|(_, c)| c.selected > 0)
        .map(|(y, c)| (*y, c.usable() as f64 / c.selected as f64))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn persistence<'m>(points: &[Point], results: &[(i32, PointResult)], rows_of: impl Fn(u64) -> Option<&'m [FloatRow]>) -> R<Persistence> {
    check_seen_list(points)?;
    let (all, sel) = harness_indices(points, results);
    let (pts_sel, split_flagged) = return_points(points, &sel, &rows_of)?;
    let (pts_all, _) = return_points(points, &all, &rows_of)?;
    let first = points.iter().map(|p| p.start_year).min().unwrap_or(SEEN_FROM);
    let last = points.iter().map(|p| p.start_year).max().unwrap_or(SEEN_FROM);
    let mut by_year: BTreeMap<i32, (usize, usize, usize)> = BTreeMap::new();
    for &i in &all {
        by_year.entry(points[i].start_year).or_default().0 += 1;
    }
    for &i in &sel {
        by_year.entry(points[i].start_year).or_default().1 += 1;
    }
    for p in &pts_sel {
        by_year.entry(p.year).or_default().2 += 1;
    }
    let (sel_in_all_groups, sel_months_only) = diagnostics(&pts_sel, &pts_all, first, last);
    let usable = usable_counts(points, &sel, &rows_of);
    Ok(Persistence { first, last, selected: family(&pts_sel, first, last), all_stay: family(&pts_all, first, last), sel_in_all_groups, sel_months_only, by_year, split_flagged, usable })
}

/// The two diagnostics of `Persistence`. Each gives (start year, n, Spearman) for the pairs `first..last`.
#[allow(clippy::type_complexity)]
pub fn diagnostics(sel: &[Pt], all: &[Pt], first: i32, last: i32) -> (Vec<(i32, usize, Option<f64>)>, Vec<(i32, usize, Option<f64>)>) {
    let keys: std::collections::BTreeSet<(&str, i32)> = sel.iter().map(|p| (p.company.as_str(), p.year)).collect();
    let (ex_all, _) = float_persist::excess(all, MIN_MONTH_POINTS);
    let (pa, ea): (Vec<Pt>, Vec<f64>) = all.iter().zip(&ex_all).filter(|(p, _)| keys.contains(&(p.company.as_str(), p.year))).map(|(p, x)| (p.clone(), *x)).unzip();
    let mut count: BTreeMap<(i32, u32), usize> = BTreeMap::new();
    for p in sel {
        *count.entry((p.year, p.month)).or_default() += 1;
    }
    let big: Vec<Pt> = sel.iter().filter(|p| count[&(p.year, p.month)] >= MIN_MONTH_POINTS).cloned().collect();
    let (eb, _) = float_persist::excess(&big, MIN_MONTH_POINTS);
    let pairs = |pts: &[Pt], ex: &[f64]| (first..last).map(|y| { let (n, s) = float_persist::pair_spearman(pts, ex, y); (y, n, s) }).collect::<Vec<_>>();
    (pairs(&pa, &ea), pairs(&big, &eb))
}

fn f3(x: Option<f64>) -> String {
    x.map_or("-".into(), |v| format!("{v:.3}"))
}

/// The section of a seen page: the share of the equity-weight refusals (F5a) and the persistence (F2).
pub fn render_section(counts: &[CutCounts], pers: Option<&Persistence>) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "\n## Equity-weight refusals among the candidates, for each seen start year\n");
    let _ = writeln!(o, "| start year | candidates | equity-weight refusals (lower / middle / upper float third) | share of the candidates |");
    let _ = writeln!(o, "|---|---|---|---|");
    for (c, (y, ew, n)) in counts.iter().zip(ew_shares(counts)) {
        let _ = writeln!(o, "| {y} | {n} | {ew} ({} / {} / {}) | {:.1}% |", c.ew_by_third[0], c.ew_by_third[1], c.ew_by_third[2], 100.0 * ew as f64 / n.max(1) as f64);
    }
    let _ = writeln!(o, "\nThe blind years 2011 to 2015 (`analysis/priors/v6_counts_2026-12-03.md`): 2.3% in 2012 up to 13.1% in 2015.");
    let Some(p) = pers else { return o };
    let _ = writeln!(o, "\n## Rank persistence on the harness points (seen start years {} to {}; returns of seen years)\n", p.first, p.last);
    let _ = writeln!(o, "Population: the points that pass the universe rule (listing, standard template, a model at f, a clean proxy at t0) and lie in the two upper float thirds of their cut (design 3b item 6, step 2). Statistic as `fa dcf float-proxy persistence`: the 1-year proxy return t1 to t2 (a later float date within 365 +- 45 days; a split-flagged point is left out), the excess over the equal weight of the start month (a month with fewer than {MIN_MONTH_POINTS} points takes its calendar quarter; the groups are made inside the points of the list), the Spearman between adjacent start years for the same companies, the mean over the pairs.\n");
    let _ = writeln!(o, "points by start year (stay after the universe rule / in the two upper thirds / of them with a return t1 to t2): {}", p.by_year.iter().map(|(y, (a, s, r))| format!("{y}: {a} / {s} / {r}")).collect::<Vec<_>>().join(", "));
    let _ = writeln!(o, "split-flagged points left out (selected points): {}\n", p.split_flagged);
    let _ = writeln!(o, "Floor points (the selected points) by the 1-year return of the read (`wf_v6::return_of`; counts only, no return value is printed):\n");
    let _ = writeln!(o, "| start year | floor points | 1-year proxy return | exit return (no later float row: the read gives it an amendment 3 bound) | split flagged | missing | usable for the read (return or exit, no split) | share usable / floor points |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|");
    for (y, c) in &p.usable {
        let share = if c.selected == 0 { "-".to_string() } else { format!("{:.4}", c.usable() as f64 / c.selected as f64) };
        let _ = writeln!(o, "| {y} | {} | {} | {} | {} | {} | {} | {share} |", c.selected, c.value, c.exit, c.split, c.missing, c.usable());
    }
    match lowest_usable_share(&p.usable) {
        Some((y, sh)) => {
            let _ = writeln!(o, "\nThe lowest share over the seen start years: {sh:.4} (start year {y}). The n of the power cell is floor(the smallest blind count of the two upper float thirds x this share) (amendment 4 and the recount rule); the blind count is on the blind counts page, not here.\n");
        }
        None => {
            let _ = writeln!(o, "\nThe lowest share over the seen start years: none (no floor point).\n");
        }
    }
    let _ = writeln!(o, "| pair | n (two upper thirds) | Spearman (two upper thirds) | n (all that stay) | Spearman (all that stay) |");
    let _ = writeln!(o, "|---|---|---|---|---|");
    for (a, b) in p.selected.pairs.iter().zip(&p.all_stay.pairs) {
        let _ = writeln!(o, "| {}-{} | {} | {} | {} | {} |", a.0, a.0 + 1, a.1, f3(a.2), b.1, f3(b.2));
    }
    let stat = |f: &float_persist::Family| {
        let v: Vec<f64> = f.pairs.iter().filter_map(|x| x.2).collect();
        mean_sd(&v).map_or(("-".to_string(), "-".to_string(), 0), |(m, sd)| (format!("{m:.3}"), if sd.is_nan() { "-".into() } else { format!("{sd:.3}") }, v.len()))
    };
    let (sm, ss, sn) = stat(&p.selected);
    let (am, asd, an) = stat(&p.all_stay);
    let _ = writeln!(o, "| mean of the pairs | ({sn} pairs) | {sm} | ({an} pairs) | {am} |");
    let _ = writeln!(o, "| standard deviation of the pairs (n - 1) | | {ss} | | {asd} |");
    let _ = writeln!(o, "| comparison: all companies of the store (`fa dcf float-proxy persistence`, 2017 to 2023) | | {OLD_ALL_COMPANIES_MEAN:.3} | | |");
    let neg = |f: &float_persist::Family| {
        let v: Vec<String> = f.pairs.iter().filter(|x| x.2.is_some_and(|s| s < 0.0)).map(|x| format!("{}-{} ({})", x.0, x.0 + 1, f3(x.2))).collect();
        if v.is_empty() { "none".to_string() } else { v.join(", ") }
    };
    let _ = writeln!(o, "\nNegative pairs, two upper thirds: {}. Negative pairs, all that stay: {}.", neg(&p.selected), neg(&p.all_stay));
    let g = |f: &float_persist::Family| format!("{} month groups kept ({} points), {} small month groups ({} points) in {} quarter groups", f.groups.kept_groups, f.groups.kept_points, f.groups.small_groups, f.groups.small_points, f.groups.quarter_groups);
    let _ = writeln!(o, "\nGroups: two upper thirds: {}. All that stay: {}.", g(&p.selected), g(&p.all_stay));
    let _ = writeln!(o, "\nDiagnostics of the difference between the two populations (they decide nothing). A: the companies of the two upper thirds with the excess of the groups of all that stay (the same population, the other groups). B: the points of the two upper thirds in the month groups with at least {MIN_MONTH_POINTS} points only (no quarter group).\n");
    let _ = writeln!(o, "| pair | n (A) | Spearman (A) | n (B) | Spearman (B) |");
    let _ = writeln!(o, "|---|---|---|---|---|");
    for (a, b) in p.sel_in_all_groups.iter().zip(&p.sel_months_only) {
        let _ = writeln!(o, "| {}-{} | {} | {} | {} | {} |", a.0, a.0 + 1, a.1, f3(a.2), b.1, f3(b.2));
    }
    let m = |v: &[(i32, usize, Option<f64>)]| { let x: Vec<f64> = v.iter().filter_map(|t| t.2).collect(); mean_sd(&x).map_or("-".to_string(), |(m, sd)| format!("{m:.3} (sd {sd:.3})")) };
    let _ = writeln!(o, "| mean of the pairs | | {} | | {} |", m(&p.sel_in_all_groups), m(&p.sel_months_only));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::float_proxy::Proxy;
    use crate::dcf::wf_float::{render_counts, tally, Left};
    use std::path::Path;

    fn pr(left: Option<Left>, float: f64) -> PointResult {
        PointResult { left, float, why: None, cured_by_price: false, table_check: None, listing: Default::default() }
    }

    fn point(year: i32, cik: u64, t1: &str, float: f64) -> Point {
        Point { start_year: year, cik, f: format!("{}-03-01", year - 1), t0: format!("{}-06-30", year - 1), t1: t1.into(), t1_rule: "next_float".into(), float_t0: float }
    }

    fn row(end: &str, shares: f64, price: f64) -> FloatRow {
        let p = Proxy { shares, date: end.into(), filed: end.into(), raw: price, price, flags: vec![] };
        FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float: shares * price, float_flags: vec![], proxy: [Some(p.clone()), None, Some(p)] }
    }

    /// The blind counts page is the same bytes (re-recorded on 2026-12-03 for the dated listing rule: the listing rows, the old-rule rows and the limits lines are new). The page of the fixture was recorded with the code before the change
    /// (version 6 counts, `render_counts` of commit 303b905: b7ebe89 and the four check lines of the 2012 table), for the years 2011 to 2015.
    #[test]
    fn the_blind_counts_page_is_byte_identical_to_the_recorded_page() {
        let r = |left: Option<Left>, float: f64, why: Option<&str>| PointResult { left, float, why: why.map(str::to_string), cured_by_price: false, table_check: None, listing: Default::default() };
        let ew = Some("no fixed point of the equity weight: the model equity is not positive");
        let counts: Vec<CutCounts> = (2011..=2015)
            .map(|y| {
                let k = (y - 2010) as usize;
                let mut v = vec![r(Some(Left::Class("bank")), 1.0, None), r(Some(Left::NotListed), 2.0, None), r(Some(Left::ModelRefused), 3.0, ew), r(Some(Left::ModelRefused), 4.0, Some("history too short")), r(Some(Left::NoCount), 5.0, None)];
                v.extend((0..k * 3).map(|i| r(None, 10.0 + i as f64, None)));
                tally(y, &v)
            })
            .collect();
        let page = render_counts(&counts, "Run time: 1 s.\n");
        // G-A4 (2026-12-03): one row is new, the tie of dates of an 8-A12B and an end form (a count; the fixture has no filing list, so 0 in each cut). Without it the page is the recorded page.
        let tie = page.lines().filter(|l| l.starts_with("| points where an 8-A12B and a 25, 25-NSE or 15-12B have the same filing date")).collect::<Vec<_>>();
        assert_eq!(tie.len(), 1);
        assert!(tie[0].ends_with("| 0 | 0 | 0 | 0 | 0 |"), "{}", tie[0]);
        let without: String = page.lines().filter(|l| !l.starts_with("| points where an 8-A12B and a 25, 25-NSE or 15-12B have the same filing date")).map(|l| format!("{l}\n")).collect();
        assert_eq!(without, include_str!("wf_seen_blind_golden.txt"), "the blind counts page changed");
        assert!(!page.contains("SEEN"));
    }

    #[test]
    fn a_seen_page_is_a_list_of_seen_years_only() {
        let c = |y: i32| tally(y, &[pr(None, 1.0)]);
        assert!(is_seen(&[c(2017), c(2023)]));
        assert!(!is_seen(&[c(2016), c(2017)]));
        assert!(!is_seen(&[c(2011), c(2015)]));
        assert!(!is_seen(&[]));
        let p = |y: i32| point(y, 1, "2017-06-30", 1.0);
        assert!(check_seen_list(&[p(2017), p(2023)]).is_ok());
        assert!(check_seen_list(&[p(2017), p(2015)]).unwrap_err().to_string().contains("blind year"));
        assert!(check_seen_list(&[]).is_err());
    }

    #[test]
    fn the_ew_share_is_the_refusals_over_the_candidates() {
        let ew = Some("no fixed point of the equity weight: x");
        let mut v: Vec<PointResult> = (0..8).map(|i| pr(None, i as f64)).collect();
        v.push(PointResult { left: Some(Left::ModelRefused), float: 0.5, why: ew.map(str::to_string), cured_by_price: false, table_check: None, listing: Default::default() });
        v.push(PointResult { left: Some(Left::ModelRefused), float: 20.0, why: Some("history too short".into()), cured_by_price: false, table_check: None, listing: Default::default() });
        let c = tally(2018, &v);
        // 10 candidates, one equity-weight refusal: 10.0%; the other refusal is not counted
        assert_eq!(ew_shares(std::slice::from_ref(&c)), vec![(2018, 1, 10)]);
        let page = render_section(&[c], None);
        assert!(page.contains("| 2018 | 10 | 1 (1 / 0 / 0) | 10.0% |"), "{page}");
    }

    #[test]
    fn the_harness_points_are_the_two_upper_thirds_of_the_points_that_stay() {
        // cut 2018: 9 points; the one with float 0.5 left (rule c); the 8 that stay have floats 1..8 and the first 8 / 3 = 2 are dropped
        let pts: Vec<Point> = (1..=9).map(|i| point(2018, i as u64, "2018-06-30", if i == 9 { 0.5 } else { i as f64 })).collect();
        let res: Vec<(i32, PointResult)> = pts.iter().map(|p| (p.start_year, pr(if p.cik == 9 { Some(Left::ModelRefused) } else { None }, p.float_t0))).collect();
        let (all, sel) = harness_indices(&pts, &res);
        assert_eq!(all, (0..8).collect::<Vec<_>>());
        assert_eq!(sel, (2..8).collect::<Vec<_>>());
        // a second cut is selected on its own floats
        let mut pts2 = pts.clone();
        pts2.extend((1..=3).map(|i| point(2019, i as u64, "2019-06-30", 100.0 - i as f64)));
        let mut res2 = res.clone();
        res2.extend((1..=3).map(|i| (2019, pr(None, 100.0 - i as f64))));
        let (_, sel2) = harness_indices(&pts2, &res2);
        // 3 points: 3 / 3 = 1 dropped (the lowest float: cik 3, index 11)
        assert_eq!(sel2, vec![2, 3, 4, 5, 6, 7, 9, 10]);
    }

    #[test]
    fn the_return_of_a_point_is_t1_to_t2_and_a_blind_start_year_is_refused() {
        let rows = [row("2017-06-30", 1e7, 10.0), row("2018-06-29", 1e7, 12.0), row("2019-06-28", 2e7, 6.0)];
        let by = |c: u64| if c == 1 { Some(&rows[..]) } else { None };
        let pts = vec![point(2017, 1, "2017-06-30", 1.0), point(2018, 1, "2018-06-29", 1.0), point(2017, 2, "2017-06-30", 1.0)];
        let (v, splits) = return_points(&pts, &[0, 1, 2], &by).unwrap();
        // 2017: +20%; 2018: the share count doubles with a float that halves: a split, flagged; CIK 2 has no rows
        assert_eq!(splits, 1);
        assert_eq!(v.len(), 1);
        assert!((v[0].r - 0.2).abs() < 1e-12 && v[0].year == 2017 && v[0].month == 6);
        // a point with a float date before 2017 is refused, and no return is computed
        let rows_old = [row("2015-06-30", 1e7, 10.0), row("2016-06-30", 1e7, 12.0)];
        let by_old = |_: u64| Some(&rows_old[..]);
        let old = vec![point(2015, 1, "2015-06-30", 1.0)];
        assert!(return_points(&old, &[0], &by_old).is_err());
        assert!(persistence(&old, &[(2015, pr(None, 1.0))], by_old).is_err());
    }

    #[test]
    fn the_diagnostics_have_fixed_answers() {
        let pt = |c: usize, y: i32, r: f64| Pt { company: format!("c{c:02}"), year: y, month: 6, r };
        let all: Vec<Pt> = (0..30).flat_map(|i| [pt(i, 2017, i as f64), pt(i, 2018, i as f64)]).collect();
        let (a, b) = diagnostics(&all, &all, 2017, 2018);
        assert_eq!((a[0].1, b[0].1), (30, 30));
        assert!((a[0].2.unwrap() - 1.0).abs() < 1e-12 && (b[0].2.unwrap() - 1.0).abs() < 1e-12);
        let sel: Vec<Pt> = all.iter().filter(|p| p.company.as_str() < "c10").cloned().collect();
        let (a, b) = diagnostics(&sel, &all, 2017, 2018);
        assert_eq!(a[0].1, 10, "A keeps the 10 selected companies");
        assert!((a[0].2.unwrap() - 1.0).abs() < 1e-12);
        assert_eq!((b[0].1, b[0].2), (0, None), "B drops a month group with 10 points");
    }

    #[test]
    fn mean_and_sd_have_fixed_answers() {
        let (m, sd) = mean_sd(&[0.1, 0.3, 0.2, 0.4]).unwrap();
        assert!((m - 0.25).abs() < 1e-12);
        // squares of the deviations: 0.0225 + 0.0025 + 0.0025 + 0.0225 = 0.05; / 3 -> sqrt = 0.129099...
        assert!((sd - (0.05f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!(mean_sd(&[0.5]).unwrap().1.is_nan());
        assert!(mean_sd(&[]).is_none());
    }

    /// Six companies in the two upper thirds of 9 in each of the years 2017, 2018 and 2019. The same order of the returns in 2017 and 2018
    /// (Spearman 1) and the reverse order in 2019 (Spearman -1): the mean is 0, and the negative pair is named.
    #[test]
    fn the_persistence_on_a_fixture_has_the_fixed_answers() {
        // one month group for each year (June), min group size 30 is not reached, so the group is the calendar quarter of the year:
        // the excess is the return less the mean of the points of the year; the ranks do not change by that.
        let n = 9usize;
        let ret = |y: i32, c: usize| match y {
            2017 | 2018 => 0.01 * c as f64,
            _ => -0.01 * c as f64,
        };
        let mut store: BTreeMap<u64, Vec<FloatRow>> = BTreeMap::new();
        for c in 1..=n {
            let mut rows = vec![];
            let mut price = 10.0;
            for y in 2017..=2020 {
                rows.push(row(&format!("{y}-06-30"), 1e7, price));
                price *= 1.0 + ret(y, c) + 0.5;
            }
            store.insert(c as u64, rows);
        }
        let mut pts = vec![];
        let mut res = vec![];
        for y in 2017..=2019 {
            for c in 1..=n {
                // float = c: the companies 1, 2, 3 are the lower third and drop out
                pts.push(point(y, c as u64, &format!("{y}-06-30"), c as f64));
                res.push((y, pr(None, c as f64)));
            }
        }
        let p = persistence(&pts, &res, |c| store.get(&c).map(|v| &v[..])).unwrap();
        assert_eq!(p.by_year[&2017], (9, 6, 6));
        assert_eq!((p.selected.pairs[0].0, p.selected.pairs[0].1), (2017, 6));
        assert!((p.selected.pairs[0].2.unwrap() - 1.0).abs() < 1e-12);
        assert!((p.selected.pairs[1].2.unwrap() + 1.0).abs() < 1e-12);
        let (m, n_pairs) = p.selected.mean().unwrap();
        assert!(m.abs() < 1e-12 && n_pairs == 2);
        let page = render_section(&[tally(2017, &[pr(None, 1.0)]), tally(2018, &[pr(None, 1.0)]), tally(2019, &[pr(None, 1.0)])], Some(&p));
        assert!(page.contains("| 2017-2018 | 6 | 1.000 |"), "{page}");
        assert!(page.contains("| 2018-2019 | 6 | -1.000 |"), "{page}");
        assert!(page.contains("Negative pairs, two upper thirds: 2018-2019 (-1.000)."), "{page}");
        assert!(page.contains("| mean of the pairs | (2 pairs) | 0.000 |"), "{page}");
        // the standard deviation of {1, -1} with n - 1 is sqrt(2) = 1.414
        assert!(page.contains("| standard deviation of the pairs (n - 1) | | 1.414 |"), "{page}");
        assert!(page.contains("0.152"), "{page}");
    }

    /// Item K: the table of the floor points by the return of the read, with one fixture point of each kind.
    #[test]
    fn the_usable_table_classes_a_fixed_point_of_each_kind_and_prints_counts_only() {
        let mut store: BTreeMap<u64, Vec<FloatRow>> = BTreeMap::new();
        // CIK 2: a return (a float date one year later); CIK 3: an exit (no later float row); CIK 4: a split (the share count doubles with the
        // same float); CIK 5: no row at all (missing); CIK 1: the lowest float, dropped by the selection (5 points: the first 5 / 3 = 1)
        store.insert(2, vec![row("2017-06-30", 1e7, 10.0), row("2018-06-29", 1e7, 12.0)]);
        store.insert(3, vec![row("2017-06-30", 1e7, 10.0)]);
        store.insert(4, vec![row("2017-06-30", 1e7, 10.0), row("2018-06-29", 2e7, 5.0)]);
        let pts: Vec<Point> = (1..=5).map(|c| point(2017, c, "2017-06-30", c as f64)).collect();
        let res: Vec<(i32, PointResult)> = pts.iter().map(|p| (2017, pr(None, p.float_t0))).collect();
        let (_, sel) = harness_indices(&pts, &res);
        assert_eq!(sel, vec![1, 2, 3, 4]);
        let rows_of = |c: u64| store.get(&c).map(|v| &v[..]);
        let u = usable_counts(&pts, &sel, &rows_of);
        assert_eq!(u[&2017], UsableCounts { selected: 4, value: 1, exit: 1, split: 1, missing: 1 });
        assert_eq!(u[&2017].usable(), 2);
        // the lowest share: 2 / 4 = 0.5; a second year with 3 usable of 4 does not lower it
        let mut two = u.clone();
        two.insert(2018, UsableCounts { selected: 4, value: 3, exit: 0, split: 0, missing: 1 });
        assert_eq!(lowest_usable_share(&two), Some((2017, 0.5)));
        // 1 of 3: 0.3333...
        assert_eq!(lowest_usable_share(&BTreeMap::from([(2017, UsableCounts { selected: 3, value: 1, exit: 0, split: 1, missing: 1 })])), Some((2017, 1.0 / 3.0)));
        // the page of the persistence has the table, with 4 decimals, and no return value
        let p = persistence(&pts, &res, rows_of).unwrap();
        let page = render_section(&[tally(2017, &[pr(None, 1.0)])], Some(&p));
        assert!(page.contains("| 2017 | 4 | 1 | 1 | 1 | 1 | 2 | 0.5000 |"), "{page}");
        assert!(page.contains("The lowest share over the seen start years: 0.5000 (start year 2017). The n of the power cell is floor(the smallest blind count"), "{page}");
        // no n from the size floor (the stale base of 1282) is printed
        assert!(!page.contains("x 1282") && !page.contains("floor(lowest share"), "{page}");
        // the counts page of a blind list never has it (the table is in the seen section only)
        let blind = render_counts(&[tally(2015, &[pr(None, 1.0)])], "");
        assert!(!blind.contains("usable for the read"), "{blind}");
    }

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_command_refuses_a_blind_list_with_the_persistence_before_any_store_read() {
        let dir = std::env::temp_dir().join(format!("fa-wf-seen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = dir.join("blind.csv");
        std::fs::write(&list, "start_year,cik,f,t0,t1,t1_rule,float_t0\n2015,1,2014-03-01,2013-06-30,2014-06-30,next_float,100\n2018,1,2018-03-01,2017-06-30,2018-06-30,next_float,100\n").unwrap();
        let args = a(&["--version6", "--counts-only", "--seen-persistence", "--cache", "/nonexistent", "--cuts-file", &list.to_string_lossy()]);
        let e = crate::dcf::wf_float::run_v6(Path::new("/nonexistent"), &args).unwrap_err().to_string();
        assert!(e.contains("blind year"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_seen_list_gives_a_seen_page_with_the_section_and_a_blind_list_gives_the_blind_sentence() {
        let c = |y: i32| tally(y, &[pr(None, 1.0)]);
        let seen = render_counts(&[c(2017), c(2018)], "");
        assert!(seen.contains(SEEN_INTRO) && seen.contains(SEEN_FLOOR_LINE), "{seen}");
        assert!(!seen.contains("The start years are blind") && !seen.contains("size floor ("), "{seen}");
        let blind = render_counts(&[c(2015), c(2016)], "");
        assert!(blind.contains("The start years are blind") && blind.contains("size floor ("), "{blind}");
    }
}
