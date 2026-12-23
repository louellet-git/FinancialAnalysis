//! `fa dcf debt-check`: the tests D1 and D2 of the debt at market value against the fair values that the companies report
//! (design `analysis/priors/debt_market_value_design_2026-12-23.md`, readings 1 to 7 and "Correction after the gate"). It
//! measures the rule of the model: the pairs of the registry, `DebtNote`, its book value rule and `evaluate`
//! (`debt_market.rs`). The first run, with a selection of tags of its own, is on the result page (commit a6d6a117). No price,
//! no random part, no network.

use super::auto::curve_on;
use super::auto_cli::{cache_dir, tickers_of, Opts};
use super::debt_market::{curve_of_end, evaluate, BookCase, DebtNote, Outcome};
use super::DcfError;
use crate::forwards::Dataset;
use mapcheck::facts::{period_ends, CompanyFacts, Forms};
use mapcheck::mapper::resolve_period;
use mapcheck::registry::Registry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The spread of the model (A-011), as in the test.
const SPREAD: f64 = 0.015;
/// A reported ratio of fair value to book value outside this range is not a row (the range of the model).
const F_RANGE: (f64, f64) = super::debt_market::F_RANGE;

const USAGE: &str = "fa dcf debt-check --tickers-file FILE [--cache DIR] [--as-of YYYY-MM-DD]
  The tests D1 and D2 of the debt at market value (A-048) against the fair values that the companies report, with the rule
  of the model: the tables by year and by coupon, and the counts of the book value cases. --as-of adds the case of each
  company on that date (its last fiscal year in the facts filed by then). No price, no random part.";

fn days(a: &str, b: &str) -> Option<i64> {
    Some(mapcheck::dates::parse(b)? - mapcheck::dates::parse(a)?)
}

fn year_before(a: &str, e: &str) -> bool {
    matches!(days(a, e), Some(350..=380))
}

/// The end of each fiscal year with a pair of the registry in a 10-K, and the filing date of the first such 10-K (reading 1).
fn first_filings(registry: &Registry, facts: &CompanyFacts) -> BTreeMap<String, String> {
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    for pair in registry.pairs.iter().filter(|p| registry.variables[p.value].name == "debt_fair_value") {
        for (value, book) in &pair.tags {
            let books: BTreeSet<(&str, &str, &str)> = facts.entries(book, "USD").iter().filter_map(|f| Some((f.accn.as_deref()?, f.end.as_str(), f.filed.as_deref()?))).collect();
            for f in facts.entries(value, "USD").iter().filter(|f| Forms::Annual.has(f.form.as_deref())) {
                let (Some(accn), Some(filed)) = (f.accn.as_deref(), f.filed.as_deref()) else { continue };
                if !matches!(days(&f.end, filed), Some(1..=199)) || !books.contains(&(accn, f.end.as_str(), filed)) {
                    continue;
                }
                let at = first.entry(f.end.clone()).or_insert_with(|| filed.to_string());
                if filed < at.as_str() {
                    *at = filed.to_string();
                }
            }
        }
    }
    first
}

/// The note of the fiscal year `end` (`None`: the last one) from the facts filed on or before `filed`: what the model reads.
fn note_on(registry: &Registry, facts: &CompanyFacts, filed: &str, end: Option<&str>) -> Option<DebtNote> {
    let known = facts.filed_up_to(filed);
    let ends = period_ends(&known, &registry.anchors, Forms::Annual, None);
    let i = match end {
        Some(end) => ends.iter().position(|e| e == end)?,
        None => ends.len().checked_sub(1)?,
    };
    let year = |i: usize| resolve_period(registry, &known, &ends[i], Forms::Annual);
    let before = i.checked_sub(1).map(year);
    Some(DebtNote::from_periods(registry, &year(i), before.as_ref()))
}

/// One fiscal year of one company with a fair value and a book value of one scope.
#[derive(Debug, Clone)]
struct Year {
    note: DebtNote,
    curve: Option<super::auto::CurveNumbers>,
    case: BookCase,
    /// The reported ratio (`None` in case 3).
    f: Option<f64>,
}

/// One row of the test: a fiscal year with `F` in the range.
#[derive(Debug, Clone)]
struct Row {
    ticker: String,
    end: String,
    f: f64,
    /// `M(e)` of D1 and the coupon, when the model gives a value on the date of the 10-K.
    m: Option<(f64, f64)>,
    /// `F` of the year before, when it is in the range.
    f_before: Option<f64>,
    /// The estimate of D2: `F(e-1) + M(e) - M(e-1)`.
    d2: Option<f64>,
}

#[derive(Debug, Default)]
struct Counts {
    with_pair: usize,
    cases: [usize; 3],
    outside: usize,
}

fn case_number(case: BookCase) -> usize {
    match case {
        BookCase::Note => 1,
        BookCase::Principal => 2,
        BookCase::TwoScopes => 3,
    }
}

/// The coupon of the note, as `evaluate` makes it (for the table by coupon only).
fn coupon(n: &DebtNote) -> Option<f64> {
    let book = n.book.or(n.pair_book)?;
    Some(n.interest? / ((book + n.book_before?) / 2.0))
}

fn company_rows(registry: &Registry, ticker: &str, facts: &CompanyFacts, curves: &Dataset, counts: &mut Counts) -> Vec<Row> {
    let mut years: BTreeMap<String, Year> = BTreeMap::new();
    for (end, filed) in first_filings(registry, facts) {
        let Some(note) = note_on(registry, facts, &filed, Some(&end)) else { continue };
        let Some((fair, (case, in_f))) = note.fair.filter(|v| *v != 0.0).zip(note.book_in_f()) else { continue };
        counts.with_pair += 1;
        counts.cases[case_number(case) - 1] += 1;
        let curve = curve_of_end(curves, &end);
        years.insert(end, Year { note, curve, case, f: in_f.map(|b| fair / b) });
    }
    let in_range = |f: f64| (F_RANGE.0..=F_RANGE.1).contains(&f);
    let mut rows = Vec::new();
    for (end, y) in &years {
        let Some(f) = y.f else { continue };
        if !in_range(f) {
            counts.outside += 1;
            continue;
        }
        let m = match evaluate(Some(&y.note), y.curve.as_ref(), y.curve.as_ref(), "", SPREAD) {
            Outcome::Market { md, .. } => coupon(&y.note).map(|c| (md, c)),
            Outcome::Book(_) => None,
        };
        let before = years.iter().find(|(e, _)| year_before(e, end)).map(|(_, y)| y);
        let f_before = before.and_then(|q| q.f).filter(|f| in_range(*f));
        // the last 10-K that is known at e is that of e - 1: the model on the date e with that note (reading 5)
        let d2 = before.and_then(|q| match evaluate(Some(&q.note), q.curve.as_ref(), curve_on(curves, end).ok().as_ref(), "", SPREAD) {
            Outcome::Market { r, .. } => Some(r),
            Outcome::Book(_) => None,
        });
        debug_assert!(y.case != BookCase::TwoScopes);
        rows.push(Row { ticker: ticker.to_string(), end: end.clone(), f, m, f_before, d2 });
    }
    rows
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    v.iter().sum::<f64>() / v.len() as f64
}

fn median(v: impl Iterator<Item = f64>) -> f64 {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => f64::NAN,
        n => (v[(n - 1) / 2] + v[n / 2]) / 2.0,
    }
}

/// The mean absolute error of an estimate of `F` over the rows.
fn mae(rows: &[&Row], est: impl Fn(&Row) -> f64) -> f64 {
    mean(rows.iter().map(|r| (est(r) - r.f).abs()))
}

fn companies(rows: &[&Row]) -> usize {
    rows.iter().map(|r| r.ticker.as_str()).collect::<BTreeSet<_>>().len()
}

fn by_year<'a>(rows: &[&'a Row]) -> BTreeMap<String, Vec<&'a Row>> {
    let mut out: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
    for r in rows {
        out.entry(r.end[..4].to_string()).or_default().push(r);
    }
    out
}

fn estimate(r: &Row) -> f64 {
    r.d2.unwrap_or(f64::NAN)
}

fn no_change(r: &Row) -> f64 {
    r.f_before.unwrap_or(f64::NAN)
}

/// The t value of the mean of the yearly gains of D2 over "no change", for the years with `min` rows or more.
fn t_of_years(rows: &[&Row], min: usize) -> (f64, usize) {
    let gains: Vec<f64> = by_year(rows).values().filter(|v| v.len() >= min).map(|v| mae(v, no_change) - mae(v, estimate)).collect();
    let n = gains.len() as f64;
    let m = mean(gains.iter().copied());
    let sd = (gains.iter().map(|g| (g - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    (m / (sd / n.sqrt()), gains.len())
}

fn d2_lines(name: &str, rows: &[&Row]) -> String {
    let (e, l, b) = (mae(rows, estimate), mae(rows, no_change), mae(rows, |_| 1.0));
    let md = |est: fn(&Row) -> f64| median(rows.iter().map(|r| (est(r) - r.f).abs()));
    let (me, ml, mb) = (md(estimate), md(no_change), md(|_| 1.0));
    format!(
        "{name:<22} rows {:>4} companies {:>3}\n  mean absolute error:   estimate {e:.4} no change {l:.4} book {b:.4} gain {:.1}% mean error {:+.4}\n  median absolute error: estimate {me:.4} no change {ml:.4} book {mb:.4} gain {:.1}%",
        rows.len(),
        companies(rows),
        100.0 * (1.0 - e / l.min(b)),
        mean(rows.iter().map(|r| estimate(r) - r.f)),
        100.0 * (1.0 - me / ml.min(mb)),
    )
}

fn report(rows: &[Row], counts: &Counts) -> String {
    let mut s = String::new();
    let all: Vec<&Row> = rows.iter().collect();
    let [c1, c2, c3] = counts.cases;
    let _ = writeln!(s, "fiscal years with a pair: {}; book value case 1: {c1}, case 2: {c2}, case 3 (no F): {c3}; F outside 0.6 to 1.4: {}; rows: {} ({} companies)", counts.with_pair, counts.outside, rows.len(), companies(&all));
    let d1: Vec<&Row> = rows.iter().filter(|r| r.m.is_some()).collect();
    let d2: Vec<&Row> = rows.iter().filter(|r| r.d2.is_some()).collect();
    let m = |r: &Row| r.m.map_or(f64::NAN, |v| v.0);
    let _ = writeln!(s, "D1: rows {} companies {} estimate {:.4} book {:.4} mean error {:+.4}", d1.len(), companies(&d1), mae(&d1, m), mae(&d1, |_| 1.0), mean(d1.iter().map(|r| m(r) - r.f)));
    let less: Vec<&Row> = d2.iter().copied().filter(|r| !r.end.starts_with("2022")).collect();
    let _ = writeln!(s, "{}\n{}", d2_lines("D2: all", &d2), d2_lines("D2: without 2022", &less));
    let _ = writeln!(s, "companies with a row and no row in D2: {}", companies(&all) - companies(&d2));
    let _ = writeln!(s, "\nyear | D1 rows | D1 estimate | D1 book | D2 rows | D2 estimate | D2 no change | D2 book");
    let (y1, y2) = (by_year(&d1), by_year(&d2));
    for year in y1.keys().chain(y2.keys()).collect::<BTreeSet<_>>() {
        let one = y1.get(year).map_or("- | - | -".into(), |a| format!("{} | {:.4} | {:.4}", a.len(), mae(a, m), mae(a, |_| 1.0)));
        let two = y2.get(year).map_or("- | - | - | -".into(), |z| format!("{} | {:.4} | {:.4} | {:.4}", z.len(), mae(z, estimate), mae(z, no_change), mae(z, |_| 1.0)));
        let _ = writeln!(s, "{year} | {one} | {two}");
    }
    for min in [50, 30] {
        let better = |years: &BTreeMap<String, Vec<&Row>>, est: &dyn Fn(&Row) -> f64, other: &dyn Fn(&[&Row]) -> f64| {
            let big: Vec<&Vec<&Row>> = years.values().filter(|v| v.len() >= min).collect();
            (big.iter().filter(|v| mae(v, est) < other(v)).count(), big.len())
        };
        let (b1, n1) = better(&y1, &m, &|v| mae(v, |_| 1.0));
        let (b2, n2) = better(&y2, &estimate, &|v| mae(v, no_change).min(mae(v, |_| 1.0)));
        let _ = writeln!(s, "years with {min} rows or more: D1 better in {b1} of {n1}; D2 better in {b2} of {n2}");
    }
    for min in [50, 30, 2] {
        let (t, k) = t_of_years(&d2, min);
        let _ = writeln!(s, "t of the yearly gains of D2, years with {min} rows or more: {t:.2} ({k} years)");
    }
    let _ = writeln!(s, "\nD1 by the coupon\ncoupon | rows | estimate | book | mean error");
    for (lo, hi) in [(0.0, 0.03), (0.03, 0.045), (0.045, 0.06), (0.06, 0.2)] {
        let z: Vec<&Row> = d1.iter().copied().filter(|r| r.m.is_some_and(|(_, c)| c >= lo && c < hi)).collect();
        let _ = writeln!(s, "{lo} to {hi} | {} | {:.4} | {:.4} | {:+.4}", z.len(), mae(&z, m), mae(&z, |_| 1.0), mean(z.iter().map(|r| m(r) - r.f)));
    }
    s
}

/// The case of each company on the date `as_of`: one line for each company with a pair, then the counts.
fn cases(notes: &[(String, DebtNote)], curves: &Dataset, as_of: &str) -> String {
    let mut s = String::new();
    let now = curve_on(curves, as_of).ok();
    let (mut n, mut market) = ([0usize; 3], [0usize; 3]);
    let (mut without_fair, mut mixed) = (0, 0);
    let b = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{:.3}", v / 1e9));
    let _ = writeln!(s, "\ncases on {as_of} (billions of US$)\ncase | ticker | year end | NB | B | long-term debt | gap NB/B-1 | D | case | book in F | F | outcome");
    for (ticker, note) in notes {
        let Some(fair) = note.fair else {
            without_fair += 1;
            continue;
        };
        let Some((case, in_f)) = note.book_in_f() else {
            mixed += 1;
            continue;
        };
        let k = case_number(case) - 1;
        n[k] += 1;
        let outcome = evaluate(Some(note), curve_of_end(curves, &note.end).as_ref(), now.as_ref(), as_of, SPREAD);
        let text = match outcome {
            Outcome::Market { r, .. } => {
                market[k] += 1;
                format!("market value, R {r:.4}")
            }
            Outcome::Book(why) => format!("book value: {why}"),
        };
        let gap = note.pair_book.zip(note.balance()).map_or("-".to_string(), |(nb, bal)| format!("{:+.2}%", 100.0 * (nb / bal - 1.0)));
        let f = in_f.map_or("-".to_string(), |x| format!("{:.4}", fair / x));
        let _ = writeln!(s, "case | {ticker} | {} | {} | {} | {} | {gap} | {} | {} | {} | {f} | {text}", note.end, b(note.pair_book), b(note.balance()), b(note.long_term), b(note.discount), k + 1, b(in_f));
    }
    let _ = writeln!(s, "companies with a pair by case: 1: {}, 2: {}, 3: {}; of these at market value: 1: {}, 2: {}, 3: {}", n[0], n[1], n[2], market[0], market[1], market[2]);
    let _ = writeln!(s, "no fair value: {without_fair}; fair value and no book value of its scope: {mixed}");
    s
}

fn run(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let o = Opts::parse(args, &["--as-of", "--cache", "--tickers-file"], &[])?;
    if o.get("--tickers-file").is_none() {
        return Err(DcfError("--tickers-file FILE is required".into()));
    }
    let as_of = o.get("--as-of");
    if as_of.as_ref().is_some_and(|d| mapcheck::dates::parse(d).is_none()) {
        return Err(DcfError("--as-of takes YYYY-MM-DD".into()));
    }
    let cache = cache_dir(repo, &o);
    let path = cache.join("rates").join("gsw_feds200628.csv");
    let text = std::fs::read_to_string(&path).map_err(|x| DcfError(format!("{}: {x}", path.display())))?;
    let curves = crate::forwards::parse_gsw(&text).map_err(DcfError)?;
    let registry = Registry::embedded().map_err(DcfError)?;
    let (mut rows, mut counts, mut notes) = (Vec::new(), Counts::default(), Vec::new());
    for t in tickers_of(&o, &cache)? {
        let Some(facts) = mapcheck::run::facts_path(&cache, &t).and_then(|p| mapcheck::run::read_facts(&p).ok()) else { continue };
        rows.extend(company_rows(&registry, &t, &facts, &curves, &mut counts));
        if let Some(note) = as_of.as_ref().and_then(|d| note_on(&registry, &facts, d, None)) {
            notes.push((t, note));
        }
    }
    print!("{}", report(&rows, &counts));
    if let Some(d) = as_of {
        print!("{}", cases(&notes, &curves, d));
    }
    Ok(())
}

/// `fa dcf debt-check`. Returns the exit code.
pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}
