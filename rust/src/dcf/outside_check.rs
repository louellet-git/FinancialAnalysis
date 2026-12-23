//! `fa dcf outside-check`: test O1 of the design `analysis/priors/outside_owners_design_2026-12-23.md` (section 9 wins, then
//! section 8): does the outside part of the profit of the last 3 years forecast the part of the next three fiscal years. SEC
//! company facts only, no price, no model value. Three modes: `count` (counts only), `strength` (cut years 2016 and 2017: the
//! expected half-width only) and `proof` (2018 to 2022). There is no choice run: the method is fixed by reason.
//!
//! Point in time: the cut date of the cut year Y is 31 December of Y (the date of `fa dcf walkforward`). The past part and the
//! template come from the facts filed on or before that day (`CompanyFacts::filed_up_to`). The truth comes from all facts of the
//! store: the value that was filed last for a period end (trap 4).

use super::outside_owners::{band, cut_part, outside_profit, raw_part, Candidate, Profit, BAND_NAMES, METHOD, PART_MAX};
use super::stats::{median, percentile, sorted_copy};
use super::DcfError;
use mapcheck::checks::filer_template;
use mapcheck::facts::{period_ends, CompanyFacts, Forms};
use mapcheck::mapper::{resolve_period_with, PeriodData};
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

// ---- the numbers of the test (design, section 8), in one place ----

/// The cut years. `CHOICE_CUTS` are blind years of the repo: only the mode `count` uses them (no choice run).
pub const CHOICE_CUTS: [i32; 4] = [2012, 2013, 2014, 2015];
pub const STRENGTH_CUTS: [i32; 2] = [2016, 2017];
pub const PROOF_CUTS: [i32; 5] = [2018, 2019, 2020, 2021, 2022];
/// A company-year counts when the method or the last year is at or above this.
pub const COUNT_MIN: f64 = 0.05;
/// The fiscal years before the date and after it.
pub const PAST_YEARS: usize = 5;
pub const LATER_YEARS: usize = 3;
/// The last fiscal year that is known at the date ends at most this many days before it (a company that stopped filing is out).
pub const LAST_END_DAYS: i64 = 550;
/// Pass rule 1: the median of `|(1 - h) / (1 - truth) - 1|`.
pub const LISTED_ERROR_MAX: f64 = 0.10;
/// Pass rule 2: the mean of (h - truth) over the mean truth, and its 95% interval.
pub const BIAS_MAX: f64 = 0.25;
pub const INTERVAL_MAX: f64 = 0.50;
/// Pass rule 3: the mean absolute error is at most this share of the error of h = 0.
pub const ERROR_OF_ZERO_MAX: f64 = 0.60;
/// Strength: a larger expected half-width of the interval of rule 2 (over the mean truth) cannot pass.
pub const HALF_WIDTH_MAX: f64 = 0.25;
pub const Z95: f64 = 1.959964;
pub const BOOTSTRAP_REPS: usize = 10_000;
pub const BOOTSTRAP_SEED: u64 = 20261223;
/// The names of the note of 2026-12-23: their parts were seen before the test.
pub const SEEN_NAMES: [&str; 10] = ["RYAN", "VNOM", "KNTK", "MGM", "VIRT", "HESM", "DVA", "CF", "PR", "FNF"];

/// Why a company-year has no truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOut {
    /// No three later fiscal years with a profit.
    NoLaterYears,
    /// The sum of A of the later years is 0 or less.
    NoLaterProfit,
}

/// One company-year: the candidates at the date and the truth.
#[derive(Debug, Clone, PartialEq)]
pub struct Obs {
    pub cut: i32,
    /// The part of the last year and of the method (`Candidate::ALL`), cut and floored; 0 when not known.
    pub h: [f64; 2],
    pub truth: Result<f64, LeftOut>,
    /// The later years of the truth with a profit and no N: N is taken as 0.
    pub no_n_years: usize,
    /// For information (design, section 10, point 4): the truth from the later years that have N only.
    pub truth_with_n: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Company {
    pub ticker: String,
    pub cik: String,
    pub obs: Vec<Obs>,
}

fn profit_of(registry: &Registry, p: &PeriodData) -> Profit {
    Profit { outside: outside_profit(registry, p), listed: p.get(registry, "net_income") }
}

fn day(d: &str) -> Option<i64> {
    mapcheck::dates::parse(d.get(..10)?)
}

/// The company-years of one company. A company-year is in the list when the company has the standard template at the date, five
/// fiscal years with a profit are known at the date, the sum of A of those years is above 0 and the method or the last year
/// is at least `COUNT_MIN`.
pub fn observations(registry: &Registry, facts: &CompanyFacts, cuts: &[i32]) -> Vec<Obs> {
    let all_ends = period_ends(facts, &registry.anchors, Forms::Annual, None);
    let mut later_cache: HashMap<String, Profit> = HashMap::new();
    let mut out = Vec::new();
    for &cut in cuts {
        let cut_date = super::walkforward::cut_end(cut);
        let past_facts = facts.filed_up_to(&cut_date);
        let ends = period_ends(&past_facts, &registry.anchors, Forms::Annual, None);
        if ends.len() < PAST_YEARS {
            continue;
        }
        let ends = &ends[ends.len() - PAST_YEARS..];
        let (Some(first), Some(last), Some(cut_day)) = (day(&ends[0]), day(&ends[PAST_YEARS - 1]), day(&cut_date)) else { continue };
        // five years in sequence, the last one not old
        if cut_day - last > LAST_END_DAYS || last - first > (PAST_YEARS as i64 - 1) * 366 + 40 {
            continue;
        }
        let periods: Vec<PeriodData> = ends.iter().map(|end| resolve_period_with(registry, &past_facts, end, Forms::Annual, None)).collect();
        if filer_template(registry, &periods[PAST_YEARS - 1]) != "standard" {
            continue;
        }
        let past: Vec<Profit> = periods.iter().map(|p| profit_of(registry, p)).collect();
        if past.iter().any(|p| p.listed.is_none()) || past.iter().filter_map(Profit::pair).map(|p| p.1).sum::<f64>() <= 0.0 {
            continue;
        }
        let h = Candidate::ALL.map(|c| raw_part(&past, c).map_or(0.0, cut_part));
        if h.iter().all(|x| *x < COUNT_MIN) {
            continue;
        }
        let later: Vec<Profit> = all_ends
            .iter()
            .filter(|end| day(end).is_some_and(|d| d > last + 180 && d <= last + LATER_YEARS as i64 * 366 + 45))
            .take(LATER_YEARS)
            .map(|end| *later_cache.entry(end.clone()).or_insert_with(|| profit_of(registry, &resolve_period_with(registry, facts, end, Forms::Annual, None))))
            .collect();
        let (truth, no_n_years) = truth_of(&later);
        out.push(Obs { cut, h, truth_with_n: truth.is_ok().then(|| truth_with_n(&later)).flatten(), truth, no_n_years });
    }
    out
}

/// The truth: sum of N / sum of A of the three later years, cut to 0 and 0.95. A later year with a profit and no N has N = 0
/// (the number of those years is the second value).
pub fn truth_of(later: &[Profit]) -> (Result<f64, LeftOut>, usize) {
    if later.len() < LATER_YEARS || later.iter().any(|p| p.listed.is_none()) {
        return (Err(LeftOut::NoLaterYears), 0);
    }
    let (n, a) = later.iter().fold((0.0, 0.0), |s, p| {
        let n = p.outside.unwrap_or(0.0);
        (s.0 + n, s.1 + n + p.listed.unwrap_or(0.0))
    });
    let no_n = later.iter().filter(|p| p.outside.is_none()).count();
    let truth = if a > 0.0 { Ok((n / a).clamp(0.0, PART_MAX)) } else { Err(LeftOut::NoLaterProfit) };
    (truth, no_n)
}

/// The truth from the later years that have N only: a missing N can be a gap of the data and not a zero.
pub fn truth_with_n(later: &[Profit]) -> Option<f64> {
    let (n, a) = later.iter().filter_map(Profit::pair).fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    (a > 0.0).then(|| (n / a).clamp(0.0, PART_MAX))
}

/// The companies with the truth of `truth_with_n`; a company-year with no such year is left out.
pub fn without_gap_years(companies: &[Company]) -> Vec<Company> {
    let mut out = companies.to_vec();
    for o in out.iter_mut().flat_map(|c| c.obs.iter_mut()).filter(|o| o.truth.is_ok()) {
        o.truth = o.truth_with_n.ok_or(LeftOut::NoLaterYears);
    }
    out
}

/// One company-year of one candidate: the company, its part and the truth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub company: usize,
    pub h: f64,
    pub a: f64,
    pub truth: f64,
}

fn index(c: Candidate) -> usize {
    c as usize
}

/// The rows with a truth. `worst`: the left-out company-years are in too, with the truth 0 or 0.95, the one farther from h.
pub fn rows(companies: &[Company], cuts: &[i32], c: Candidate, worst: bool) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, co) in companies.iter().enumerate() {
        for o in co.obs.iter().filter(|o| cuts.contains(&o.cut)) {
            let h = o.h[index(c)];
            let truth = match o.truth {
                Ok(t) => t,
                Err(_) if worst => {
                    if h > PART_MAX / 2.0 {
                        0.0
                    } else {
                        PART_MAX
                    }
                }
                Err(_) => continue,
            };
            out.push(Row { company: i, h, a: o.h[index(Candidate::LastYear)], truth });
        }
    }
    out
}

fn in_band(rows: &[Row], b: usize) -> Vec<Row> {
    rows.iter().copied().filter(|r| band(r.h) == Some(b)).collect()
}

fn companies_in(rows: &[Row]) -> usize {
    rows.iter().map(|r| r.company).collect::<BTreeSet<_>>().len()
}

fn mean_of(rows: &[Row], f: impl Fn(&Row) -> f64) -> f64 {
    rows.iter().map(f).sum::<f64>() / rows.len() as f64
}

/// The mean absolute error of h against the truth.
pub fn mae(rows: &[Row]) -> f64 {
    mean_of(rows, |r| (r.h - r.truth).abs())
}

/// The 95% interval of mean(h - truth) / mean(truth), from samples of whole companies with replacement. `None`: fewer than
/// two companies, or a mean truth of 0.
pub fn bootstrap_interval(rows: &[Row], reps: usize, seed: u64) -> Option<(f64, f64)> {
    let mut by: std::collections::BTreeMap<usize, (f64, f64)> = Default::default();
    for r in rows {
        let s = by.entry(r.company).or_default();
        s.0 += r.h - r.truth;
        s.1 += r.truth;
    }
    let sums: Vec<(f64, f64)> = by.into_values().collect();
    if sums.len() < 2 {
        return None;
    }
    let mut rng = super::nprandom::Pcg64::new(seed);
    let top = sums.len() as u64 - 1;
    let mut values = Vec::with_capacity(reps);
    for _ in 0..reps {
        let (mut d, mut t) = (0.0, 0.0);
        for _ in 0..sums.len() {
            let x = sums[rng.bounded(top)? as usize];
            d += x.0;
            t += x.1;
        }
        if t > 0.0 {
            values.push(d / t);
        }
    }
    let s = sorted_copy(&values);
    (!s.is_empty()).then(|| (percentile(&s, 2.5), percentile(&s, 97.5)))
}

/// The expected half-width of the interval of rule 2 over the mean truth, from the spread of the rows of the strength years (a
/// standard error with companies as the clusters) and the number of companies of the proof:
/// `1.96 se sqrt(G strength / G proof) / mean truth`.
pub fn expected_half_width(spread: &[Row], proof_companies: usize) -> Option<f64> {
    let g = companies_in(spread);
    if g < 2 || proof_companies < 2 {
        return None;
    }
    let truth = mean_of(spread, |r| r.truth);
    let mean = mean_of(spread, |r| r.h - r.truth);
    let mut by: HashMap<usize, f64> = HashMap::new();
    for r in spread {
        *by.entry(r.company).or_default() += r.h - r.truth - mean;
    }
    let var = by.values().map(|x| x * x).sum::<f64>() * g as f64 / (g - 1) as f64 / (spread.len() as f64).powi(2);
    (truth > 0.0).then(|| Z95 * var.sqrt() * (g as f64 / proof_companies as f64).sqrt() / truth)
}

/// The three pass values of one band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandResult {
    pub company_years: usize,
    pub companies: usize,
    pub listed_error: f64,
    pub bias: f64,
    pub interval: Option<(f64, f64)>,
    pub mae: f64,
    pub mae_last_year: f64,
    pub mae_zero: f64,
    pub pass: [bool; 3],
}

pub fn band_result(rows: &[Row], reps: usize, seed: u64) -> Option<BandResult> {
    if rows.is_empty() {
        return None;
    }
    let listed: Vec<f64> = rows.iter().map(|r| ((1.0 - r.h) / (1.0 - r.truth) - 1.0).abs()).collect();
    let listed_error = median(&listed)?;
    let bias = mean_of(rows, |r| r.h - r.truth) / mean_of(rows, |r| r.truth);
    let interval = bootstrap_interval(rows, reps, seed);
    let (mae_h, mae_last_year, mae_zero) = (mae(rows), mean_of(rows, |r| (r.a - r.truth).abs()), mean_of(rows, |r| r.truth));
    let pass = [
        listed_error <= LISTED_ERROR_MAX + 1e-12,
        bias.abs() <= BIAS_MAX + 1e-12 && interval.is_some_and(|i| i.0 >= -INTERVAL_MAX && i.1 <= INTERVAL_MAX),
        mae_h <= mae_last_year + 1e-12 && mae_h <= ERROR_OF_ZERO_MAX * mae_zero + 1e-12,
    ];
    Some(BandResult { company_years: rows.len(), companies: companies_in(rows), listed_error, bias, interval, mae: mae_h, mae_last_year, mae_zero, pass })
}

const PERIODS: [(&str, &[i32]); 2] = [("choice (cut years 2012 to 2015)", &CHOICE_CUTS), ("proof (cut years 2018 to 2022)", &PROOF_CUTS)];

/// The companies without the ten names that were seen before the test.
pub fn without_seen(companies: &[Company]) -> Vec<Company> {
    companies.iter().filter(|x| !SEEN_NAMES.contains(&x.ticker.as_str())).cloned().collect()
}

/// The mode `count`: counts only, no error and no number made from a truth. Two tables: all companies, and without the ten
/// names that were seen.
pub fn count_text(companies: &[Company]) -> String {
    let mut s = String::from("TEST O1, COUNTS ONLY. No error is computed for the print.\n");
    let _ = writeln!(s, "\n=== ALL COMPANIES ===");
    count_tables(&mut s, companies);
    let _ = writeln!(s, "\n=== WITHOUT THE TEN NAMES THAT WERE SEEN ({}) ===", SEEN_NAMES.join(", "));
    count_tables(&mut s, &without_seen(companies));
    s
}

fn count_tables(s: &mut String, companies: &[Company]) {
    for (name, cuts) in PERIODS {
        let in_period: Vec<(usize, &Obs)> = companies.iter().enumerate().flat_map(|(i, c)| c.obs.iter().filter(|o| cuts.contains(&o.cut)).map(move |o| (i, o))).collect();
        let n_companies = |v: &[(usize, &Obs)]| v.iter().map(|x| x.0).collect::<BTreeSet<_>>().len();
        let _ = writeln!(s, "\n{name}: {} company-years with the method or the last year at or above {COUNT_MIN}, {} companies", in_period.len(), n_companies(&in_period));
        let _ = writeln!(s, "  later years with a profit and no N (N taken as 0): {}", in_period.iter().map(|x| x.1.no_n_years).sum::<usize>());
        let _ = writeln!(s, "  candidate | band | company-years with a truth | companies | left out: no 3 later years | left out: later sum of A 0 or less");
        for c in Candidate::ALL {
            for b in [None, Some(0), Some(1), Some(2)] {
                let v: Vec<(usize, &Obs)> = in_period.iter().copied().filter(|x| band(x.1.h[index(c)]) == b).collect();
                let with: Vec<(usize, &Obs)> = v.iter().copied().filter(|x| x.1.truth.is_ok()).collect();
                let left = |why: LeftOut| v.iter().filter(|x| x.1.truth == Err(why)).count();
                let _ = writeln!(s, "  {} | {} | {} | {} | {} | {}", c.name(), b.map_or("below the bands", |i| BAND_NAMES[i]), with.len(), n_companies(&with), left(LeftOut::NoLaterYears), left(LeftOut::NoLaterProfit));
            }
        }
    }
}

/// The expected half-width of a band (`METHOD`) and the number of proof companies (a count).
fn strength(companies: &[Company], b: usize) -> (Option<f64>, usize) {
    let proof = companies_in(&in_band(&rows(companies, &PROOF_CUTS, METHOD, false), b));
    (expected_half_width(&in_band(&rows(companies, &STRENGTH_CUTS, METHOD, false), b), proof), proof)
}

fn can_pass(w: Option<f64>) -> bool {
    w.is_some_and(|w| w <= HALF_WIDTH_MAX)
}

fn strength_text(w: Option<f64>) -> String {
    let can = if can_pass(w) { "can pass" } else { "CANNOT pass" };
    w.map_or(format!("not computable: {can}"), |w| format!("{w:.3}: {can}"))
}

/// The mode `strength`: for each band the expected half-width over the mean truth, the number of proof companies and whether the
/// band can pass. No mean error, no bias and no error of a candidate.
pub fn strength_report(companies: &[Company]) -> String {
    let mut s = format!("TEST O1, STRENGTH, cut years 2016 and 2017: expected half-width of the 95% interval of rule 2 over the mean truth (limit {HALF_WIDTH_MAX}).\nLimit: the later years of these cuts overlap the first later years of the proof.\n");
    for (title, list) in [("with the ten names", companies.to_vec()), ("without the ten names", without_seen(companies))] {
        let _ = writeln!(s, "\n{title}:");
        for (b, name) in BAND_NAMES.iter().enumerate() {
            let (w, proof) = strength(&list, b);
            let _ = writeln!(s, "  band {name}: {proof} proof companies; half-width {}", strength_text(w));
        }
    }
    s
}

fn band_lines(s: &mut String, name: &str, r: &BandResult) {
    let yn = |x: bool| if x { "pass" } else { "FAIL" };
    let interval = r.interval.map_or("none".into(), |i| format!("{:+.3} to {:+.3}", i.0, i.1));
    let _ = writeln!(s, "  {name}: {} company-years, {} companies", r.company_years, r.companies);
    let _ = writeln!(s, "    1. median of |(1 - h) / (1 - truth) - 1|: {:.4} (limit {LISTED_ERROR_MAX}): {}", r.listed_error, yn(r.pass[0]));
    let _ = writeln!(s, "    2. mean (h - truth) / mean truth: {:+.3} (limit {BIAS_MAX}); 95% interval {interval} (limit {INTERVAL_MAX}): {}", r.bias, yn(r.pass[1]));
    let _ = writeln!(s, "    3. mean absolute error {:.4}; candidate (a) {:.4}; h = 0 {:.4} (limit {:.4}): {}", r.mae, r.mae_last_year, r.mae_zero, ERROR_OF_ZERO_MAX * r.mae_zero, yn(r.pass[2]));
}

/// The mode `proof`: the pass values of each band for the method. The last year is only the comparison of rule 3.
pub fn proof_text(companies: &[Company], reps: usize) -> String {
    let all = rows(companies, &PROOF_CUTS, METHOD, false);
    let rest = without_seen(companies);
    let without = rows(&rest, &PROOF_CUTS, METHOD, false);
    let mut s = format!("TEST O1, PROOF, cut years 2018 to 2022, method {}: {} company-years, {} companies; bootstrap by company, {reps} samples, seed {BOOTSTRAP_SEED}\nEach band is printed two times, with and without the ten names that were seen. A band passes only when both pass.\n", METHOD.name(), all.len(), companies_in(&all));
    let mut on = [false; 3];
    for (b, name) in BAND_NAMES.iter().enumerate() {
        let note = if b == 0 { " (rule 1 passes almost by default in this band: the pass rests on rule 3)" } else { "" };
        let _ = writeln!(s, "\nBAND {name}{note}");
        let mut passes = [false; 2];
        for (i, (title, list, who)) in [("with the ten names", &all, companies), ("without the ten names", &without, rest.as_slice())].into_iter().enumerate() {
            let (w, _) = strength(who, b);
            match band_result(&in_band(list, b), reps, BOOTSTRAP_SEED) {
                Some(r) => {
                    band_lines(&mut s, title, &r);
                    passes[i] = r.pass.iter().all(|p| *p) && can_pass(w);
                }
                None => {
                    let _ = writeln!(s, "  {title}: no company-year");
                }
            }
            let _ = writeln!(s, "    strength (cut years 2016 and 2017): half-width {}", strength_text(w));
        }
        on[b] = passes[0] && passes[1];
        let _ = writeln!(s, "  BAND {name}: {}", if on[b] { "PASS" } else { "FAIL" });
    }
    let _ = writeln!(s, "\nRESULT: band switch BANDS_ON = {on:?}");
    let _ = writeln!(s, "\nFOR INFORMATION, rule 2 without the later years that have a profit and no N (a missing N can be a gap of the data; no effect on the pass):");
    let known = rows(&without_gap_years(companies), &PROOF_CUTS, METHOD, false);
    for (b, name) in BAND_NAMES.iter().enumerate() {
        if let Some(r) = band_result(&in_band(&known, b), reps, BOOTSTRAP_SEED) {
            let interval = r.interval.map_or("none".into(), |i| format!("{:+.3} to {:+.3}", i.0, i.1));
            let _ = writeln!(s, "  band {name}: {} company-years; mean (h - truth) / mean truth {:+.3}; 95% interval {interval}", r.company_years, r.bias);
        }
    }
    let _ = writeln!(s, "\nFOR INFORMATION, left-out company-years at the worst case:");
    let worst = rows(companies, &PROOF_CUTS, METHOD, true);
    for (b, name) in BAND_NAMES.iter().enumerate() {
        match band_result(&in_band(&worst, b), reps, BOOTSTRAP_SEED) {
            Some(r) => band_lines(&mut s, &format!("band {name}"), &r),
            None => {
                let _ = writeln!(s, "  band {name}: no company-year");
            }
        }
    }
    let _ = writeln!(s, "\nLimits: the store has the value that was filed last for a period end (trap 4); the companies of the store are mostly the ones that lived.");
    s
}

/// One company for each CIK (two share classes are one company), the first ticker.
pub fn one_for_each_cik(mut companies: Vec<Company>) -> Vec<Company> {
    companies.sort_by(|a, b| a.ticker.cmp(&b.ticker));
    let mut seen = BTreeSet::new();
    companies.retain(|c| c.cik.is_empty() || seen.insert(c.cik.clone()));
    companies
}

fn cik_text(v: &serde_json::Value) -> String {
    v.as_u64().map(|x| x.to_string()).or_else(|| v.as_str().map(|x| x.trim_start_matches('0').to_string())).unwrap_or_default()
}

/// The company-years of the tickers of the cache at the cut years.
pub fn gather(cache: &Path, tickers: &[String], cuts: &[i32]) -> R<Vec<Company>> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let list: Vec<Company> = tickers
        .par_iter()
        .filter_map(|t| {
            let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, t)?).ok()?;
            if !facts.has_us_gaap() {
                return None;
            }
            let obs = observations(&registry, &facts, cuts);
            (!obs.is_empty()).then(|| Company { ticker: t.clone(), cik: cik_text(&facts.cik), obs })
        })
        .collect();
    Ok(one_for_each_cik(list))
}

pub const USAGE: &str = "\
fa dcf outside-check count|strength|proof [OPTIONS]
  Test O1 of the outside owners (analysis/priors/outside_owners_design_2026-12-23.md, sections 8 and 9). The method is fixed:
  the sum of N / the sum of A of the last 3 fiscal years. SEC company facts of the cache only: no price, no model value, no
  network. Cut date of the cut year Y: 31 December of Y (only facts filed on or before it give the past part and the
  template). The truth comes from all facts.
  count        counts only: company-years, companies and left-out company-years for the cut years 2012 to 2015 and 2018 to 2022,
               for the method and the last year, by band
  strength     cut years 2016 and 2017: for each band the expected half-width of the interval of rule 2 over the mean truth,
               the number of proof companies, and can pass or CANNOT pass (limit 0.25). No error and no bias
  proof        cut years 2018 to 2022: the pass values of each band and the 95% interval by company (fixed seed)
  --cache DIR           default <repo>/data/raw
  --tickers-file FILE   default: all companies with company facts in the cache";

/// The guard of the blind years for a mode that computes errors (`strength`, `proof`): it runs before any read.
fn guard(mode: &str, cuts: &[i32]) -> R<()> {
    super::blind::guard_scored_years(&format!("fa dcf outside-check {mode}"), cuts.iter().min().copied(), cuts.iter().max().copied())
}

/// The tickers of `--tickers-file`, else all of the cache (`tickers_of` would read the mode as a ticker).
fn tickers(o: &super::auto_cli::Opts, cache: &Path) -> R<Vec<String>> {
    let list = match o.get("--tickers-file") {
        Some(f) => mapcheck::cli::read_ticker_file(f).map_err(DcfError)?,
        None => super::panel::cache_tickers(cache).map_err(DcfError)?,
    };
    if list.is_empty() {
        return e(format!("no company with company facts in {}", cache.display()));
    }
    Ok(list)
}

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

fn run(repo: &Path, args: &[String]) -> R<String> {
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(USAGE.to_string());
    }
    let o = super::auto_cli::Opts::parse(args, &["--cache", "--tickers-file"], &[])?;
    let mode = match o.positional.as_slice() {
        [m] if ["count", "strength", "proof"].contains(&m.as_str()) => m.as_str(),
        _ => return e("outside-check takes one mode: count, strength or proof"),
    };
    // the modes with an error: no blind year, and the guard runs before any read
    let cuts: Vec<i32> = match mode {
        "count" => CHOICE_CUTS.iter().chain(&PROOF_CUTS).copied().collect(),
        _ => STRENGTH_CUTS.iter().chain(&PROOF_CUTS).copied().collect(),
    };
    if mode != "count" {
        guard(mode, &cuts)?;
    }
    let cache = super::auto_cli::cache_dir(repo, &o);
    let tickers = tickers(&o, &cache)?;
    let companies = gather(&cache, &tickers, &cuts)?;
    if companies.is_empty() {
        return e(format!("no company-year in {} tickers of {}", tickers.len(), cache.display()));
    }
    Ok(match mode {
        "count" => count_text(&companies),
        "strength" => strength_report(&companies),
        _ => proof_text(&companies, BOOTSTRAP_REPS),
    })
}

#[cfg(test)]
#[path = "outside_check_tests.rs"]
mod tests;
