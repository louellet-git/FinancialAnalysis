//! `fa dcf debt-check`: the numbers of the tests D1 and D2 of the debt at market value, made again from the company facts of
//! the store (design `analysis/priors/debt_market_value_design_2026-12-23.md`, readings 1 to 7). It is a measurement of a
//! test, not a model: it reads XBRL tag names, because the readings name the tags and their sequence. `M`, the present value
//! and the ladder are the functions of the model (`debt_market.rs`). No price, no random part, no network.

use super::auto::curve_on;
use super::auto_cli::{cache_dir, tickers_of, Opts};
use super::debt_market::{full_ladder, market_ratio, COUPON_RANGE, F_RANGE};
use super::DcfError;
use crate::forwards::Dataset;
use mapcheck::facts::Fact;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

type R<T> = Result<T, DcfError>;

const FAIR: [&str; 3] = ["LongTermDebtFairValue", "DebtInstrumentFairValue", "DebtLongtermAndShorttermCombinedAmountFairValue"];
const BOOK: [&str; 7] = ["LongTermDebt", "DebtLongtermAndShorttermCombinedAmount", "DebtInstrumentCarryingAmount", "LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities", "DebtAndCapitalLeaseObligations", "LongTermDebtNoncurrent", "LongTermDebtAndCapitalLeaseObligations"];
const INTEREST: [&str; 6] = ["InterestExpense", "InterestExpenseNonoperating", "InterestExpenseDebt", "InterestAndDebtExpense", "InterestPaidNet", "InterestPaid"];
const LADDER: [&str; 6] = ["InNextTwelveMonths", "InYearTwo", "InYearThree", "InYearFour", "InYearFive", "AfterYearFive"];
/// The pairs of one scope: the tag of the fair value and the tag of the book value.
const SAME: [(&str, &str); 3] = [("LongTermDebtFairValue", "LongTermDebt"), ("DebtInstrumentFairValue", "DebtInstrumentCarryingAmount"), ("DebtLongtermAndShorttermCombinedAmountFairValue", "DebtLongtermAndShorttermCombinedAmount")];
/// The spread of the model (A-011), as in the test.
const SPREAD: f64 = 0.015;

const USAGE: &str = "fa dcf debt-check --tickers-file FILE [--cache DIR]
  The tests D1 and D2 of the debt at market value (A-048) against the fair values that the companies report: the tables by
  year, by coupon and by the scope of the two tags, and the counts. No price, no random part.";

/// (accession, end) -> (value, tag): the first tag of the list with a value counts.
type ByFiling<'a> = HashMap<(&'a str, &'a str), (f64, &'static str)>;

fn by_filing<'a>(gaap: &'a HashMap<String, mapcheck::facts::Concept>, tags: &[&'static str], flow: bool, seen: &mut Vec<&'a Fact>) -> ByFiling<'a> {
    let mut out = ByFiling::new();
    for &tag in tags {
        for f in gaap.get(tag).and_then(|c| c.units.get("USD")).into_iter().flatten() {
            let (Some(accn), Some(val)) = (f.accn.as_deref(), f.val) else { continue };
            if !f.form.as_deref().is_some_and(|x| x.starts_with("10-K")) {
                continue;
            }
            if flow && !matches!(days(f.start.as_deref().unwrap_or(""), &f.end), Some(350..=380)) {
                continue;
            }
            seen.push(f);
            out.entry((accn, f.end.as_str())).or_insert((val, tag));
        }
    }
    out
}

fn days(a: &str, b: &str) -> Option<i64> {
    Some(mapcheck::dates::parse(b)? - mapcheck::dates::parse(a)?)
}

/// One fiscal year of one company, from its first 10-K (reading 1).
#[derive(Debug, Clone)]
struct Year {
    end: String,
    f: Option<f64>,
    coupon: Option<f64>,
    ladder: Option<[f64; 6]>,
    m: Option<f64>,
    fair_tag: &'static str,
    book_tag: &'static str,
}

/// One row of the test: a fiscal year with `F` in the range.
#[derive(Debug, Clone)]
struct Row {
    ticker: String,
    year: Year,
    f: f64,
    /// `F` of the year before, when it is in the range.
    f_before: Option<f64>,
    /// The estimate of D2: `F(e-1) + M(e) - M(e-1)`.
    d2: Option<f64>,
}

#[derive(Debug, Default)]
struct Counts {
    with_fair: usize,
    outside: usize,
}

fn m_at(curves: &Dataset, end: &str, ladder: &[f64; 6], coupon: f64) -> Option<f64> {
    Some(market_ratio(&curve_on(curves, end).ok()?, ladder, coupon, SPREAD))
}

fn company_rows(ticker: &str, gaap: &HashMap<String, mapcheck::facts::Concept>, curves: &Dataset, counts: &mut Counts) -> Vec<Row> {
    let mut seen = Vec::new();
    let fair = by_filing(gaap, &FAIR, false, &mut seen);
    let book = by_filing(gaap, &BOOK, false, &mut seen);
    let interest = by_filing(gaap, &INTEREST, true, &mut seen);
    let ladder_tags: Vec<String> = LADDER.iter().map(|t| format!("LongTermDebtMaturitiesRepaymentsOfPrincipal{t}")).collect();
    // the ladder tags are not static text, so they have their own maps
    let ladder: Vec<HashMap<(&str, &str), f64>> = ladder_tags
        .iter()
        .map(|tag| {
            let mut out = HashMap::new();
            for f in gaap.get(tag).and_then(|c| c.units.get("USD")).into_iter().flatten() {
                let (Some(accn), Some(val)) = (f.accn.as_deref(), f.val) else { continue };
                if f.form.as_deref().is_some_and(|x| x.starts_with("10-K")) {
                    seen.push(f);
                    out.entry((accn, f.end.as_str())).or_insert(val);
                }
            }
            out
        })
        .collect();
    // accession -> filing date, in the sequence of the first fact of each accession
    let mut filings: Vec<(&str, &str)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for f in &seen {
        let (accn, filed) = (f.accn.as_deref().unwrap_or(""), f.filed.as_deref().unwrap_or(""));
        match at.get(accn) {
            Some(&i) => filings[i].1 = filed,
            None => {
                at.insert(accn, filings.len());
                filings.push((accn, filed));
            }
        }
    }
    let filed_of: HashMap<&str, &str> = filings.iter().copied().collect();
    // the ends of the book values of each filing, in a fixed sequence
    let mut book_ends: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for &(accn, end) in book.keys() {
        book_ends.entry(accn).or_default().insert(end);
    }
    // the first 10-K of each fiscal year end
    let mut first: BTreeMap<&str, &str> = BTreeMap::new();
    for &(accn, filed) in &filings {
        let Some(end) = book_ends.get(accn).into_iter().flatten().filter(|e| matches!(days(e, filed), Some(1..=199))).max() else { continue };
        if first.get(end).is_none_or(|a| filed_of[a] > filed) {
            first.insert(end, accn);
        }
    }
    let year_before = |a: &str, e: &str| matches!(days(a, e), Some(350..=380));
    let mut years: BTreeMap<&str, Year> = BTreeMap::new();
    for (&end, &accn) in &first {
        let Some(&(b, book_tag)) = book.get(&(accn, end)).filter(|v| v.0 > 0.0) else { continue };
        let fair = fair.get(&(accn, end)).filter(|v| v.0 != 0.0);
        // the book value at the start: the column of the same filing, else the 10-K of the year before
        let own = book_ends[accn].iter().find(|x| year_before(x, end)).map(|x| book[&(accn, *x)].0);
        let before = own.or_else(|| first.iter().filter(|(e, _)| year_before(e, end)).find_map(|(e, a)| book.get(&(*a, *e)).map(|v| v.0).filter(|v| *v != 0.0)));
        let coupon = interest.get(&(accn, end)).map(|v| v.0).filter(|i| *i > 0.0).and_then(|i| Some(i / ((b + before?) / 2.0)));
        let amounts: [Option<f64>; 6] = std::array::from_fn(|k| ladder[k].get(&(accn, end)).copied());
        let full = full_ladder(&amounts, b);
        let m = match (&full, coupon) {
            (Some(l), Some(c)) if (COUPON_RANGE.0..=COUPON_RANGE.1).contains(&c) => m_at(curves, end, l, c),
            _ => None,
        };
        years.insert(end, Year { end: end.to_string(), f: fair.map(|v| v.0 / b), coupon, ladder: full, m, fair_tag: fair.map_or("", |v| v.1), book_tag });
    }
    let in_range = |f: f64| (F_RANGE.0..=F_RANGE.1).contains(&f);
    let mut rows = Vec::new();
    for (&end, y) in &years {
        let Some(f) = y.f else { continue };
        counts.with_fair += 1;
        if !in_range(f) {
            counts.outside += 1;
            continue;
        }
        let before = years.iter().find(|(e, _)| year_before(e, end)).map(|(_, y)| y);
        let f_before = before.and_then(|q| q.f).filter(|f| in_range(*f));
        // the last 10-K that is known at e is that of e - 1: its ladder and coupon give M(e) and M(e - 1) (reading 5)
        let d2 = before.zip(f_before).and_then(|(q, pf)| Some(pf + m_at(curves, end, q.ladder.as_ref()?, q.coupon?)? - q.m?));
        rows.push(Row { ticker: ticker.to_string(), year: y.clone(), f, f_before, d2 });
    }
    rows
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    v.iter().sum::<f64>() / v.len() as f64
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
        out.entry(r.year.end[..4].to_string()).or_default().push(r);
    }
    out
}

/// The t value of the mean of the yearly gains of D2 over "no change", for the years with `min` rows or more.
fn t_of_years(rows: &[&Row], min: usize) -> (f64, usize) {
    let gains: Vec<f64> = by_year(rows).values().filter(|v| v.len() >= min).map(|v| mean(v.iter().map(|r| (r.f_before.unwrap_or(f64::NAN) - r.f).abs() - (r.d2.unwrap_or(f64::NAN) - r.f).abs()))).collect();
    let n = gains.len() as f64;
    let m = mean(gains.iter().copied());
    let sd = (gains.iter().map(|g| (g - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    (m / (sd / n.sqrt()), gains.len())
}

fn d2_line(name: &str, rows: &[&Row]) -> String {
    let est = |r: &Row| r.d2.unwrap_or(f64::NAN);
    let last = |r: &Row| r.f_before.unwrap_or(f64::NAN);
    let (e, l, b) = (mae(rows, est), mae(rows, last), mae(rows, |_| 1.0));
    format!("{name:<34} rows {:>4} companies {:>3} estimate {e:.4} no change {l:.4} book {b:.4} gain {:.1}% mean error {:+.4}", rows.len(), companies(rows), 100.0 * (1.0 - e / l.min(b)), mean(rows.iter().map(|r| est(r) - r.f)))
}

fn report(rows: &[Row], counts: &Counts) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let all: Vec<&Row> = rows.iter().collect();
    let _ = writeln!(s, "fiscal years with a fair value and a book value: {}; F outside 0.6 to 1.4: {}; rows: {} ({} companies)", counts.with_fair, counts.outside, rows.len(), companies(&all));
    let d1: Vec<&Row> = rows.iter().filter(|r| r.year.m.is_some()).collect();
    let d2: Vec<&Row> = rows.iter().filter(|r| r.d2.is_some()).collect();
    let m = |r: &Row| r.year.m.unwrap_or(f64::NAN);
    let _ = writeln!(s, "D1: rows {} companies {} estimate {:.4} book {:.4} mean error {:+.4}", d1.len(), companies(&d1), mae(&d1, m), mae(&d1, |_| 1.0), mean(d1.iter().map(|r| m(r) - r.f)));
    let _ = writeln!(s, "{}", d2_line("D2: all", &d2));
    let _ = writeln!(s, "companies with a row and no row in D2: {}", companies(&all) - companies(&d2));
    let _ = writeln!(s, "\nyear | D1 rows | D1 estimate | D1 book | D2 rows | D2 estimate | D2 no change | D2 book");
    let (y1, y2) = (by_year(&d1), by_year(&d2));
    let (mut better1, mut n1, mut better2, mut n2) = (0, 0, 0, 0);
    for (year, a) in &y1 {
        let (e1, b1) = (mae(a, m), mae(a, |_| 1.0));
        if a.len() >= 50 {
            n1 += 1;
            better1 += usize::from(e1 < b1);
        }
        let two = y2.get(year).map(|z| {
            let (e, l, b) = (mae(z, |r| r.d2.unwrap_or(f64::NAN)), mae(z, |r| r.f_before.unwrap_or(f64::NAN)), mae(z, |_| 1.0));
            if z.len() >= 50 {
                n2 += 1;
                better2 += usize::from(e < l.min(b));
            }
            format!("{} | {e:.4} | {l:.4} | {b:.4}", z.len())
        });
        let _ = writeln!(s, "{year} | {} | {e1:.4} | {b1:.4} | {}", a.len(), two.unwrap_or_else(|| "- | - | - | -".into()));
    }
    let _ = writeln!(s, "years with 50 rows or more: D1 better in {better1} of {n1}; D2 better in {better2} of {n2}");
    let (t50, k50) = t_of_years(&d2, 50);
    let (t1, k1) = t_of_years(&d2, 2);
    let _ = writeln!(s, "t of the yearly gains of D2: {t50:.2} ({k50} years with 50 rows or more); {t1:.2} ({k1} years)");
    let _ = writeln!(s, "\nD1 by the coupon\ncoupon | rows | estimate | book | mean error");
    for (lo, hi) in [(0.0, 0.03), (0.03, 0.045), (0.045, 0.06), (0.06, 0.2)] {
        let z: Vec<&Row> = d1.iter().copied().filter(|r| r.year.coupon.is_some_and(|c| c >= lo && c < hi)).collect();
        let _ = writeln!(s, "{lo} to {hi} | {} | {:.4} | {:.4} | {:+.4}", z.len(), mae(&z, m), mae(&z, |_| 1.0), mean(z.iter().map(|r| m(r) - r.f)));
    }
    let pair = |r: &Row| (r.year.fair_tag, r.year.book_tag);
    let same: Vec<&Row> = d2.iter().copied().filter(|r| SAME.contains(&pair(r))).collect();
    let mixed: Vec<&Row> = d2.iter().copied().filter(|r| !SAME.contains(&pair(r))).collect();
    let without = |v: &[&Row]| -> Vec<Row> { v.iter().filter(|r| !r.year.end.starts_with("2022")).map(|r| (*r).clone()).collect() };
    let _ = writeln!(s, "\nD2 by the scope of the two tags, with and without 2022");
    for (name, v) in [("all", &d2), ("same scope", &same), ("mixed pairs", &mixed)] {
        let less = without(v);
        let _ = writeln!(s, "{}\n{}", d2_line(name, v), d2_line(&format!("{name}, without 2022"), &less.iter().collect::<Vec<_>>()));
    }
    let years = by_year(&same);
    let better = years.values().filter(|v| v.len() >= 30).filter(|v| mae(v, |r| r.d2.unwrap_or(f64::NAN)) < mae(v, |r| r.f_before.unwrap_or(f64::NAN)).min(mae(v, |_| 1.0))).count();
    let _ = writeln!(s, "same scope: D2 better in {better} of {} years with 30 rows or more; t of these years {:.2}", years.values().filter(|v| v.len() >= 30).count(), t_of_years(&same, 30).0);
    // the level of F of each pair against the pairs of the same scope of the same year
    let base: BTreeMap<String, f64> = by_year(&same).into_iter().map(|(y, v)| (y, mean(v.iter().map(|r| r.f)))).collect();
    let mut levels: BTreeMap<(&str, &str), Vec<f64>> = BTreeMap::new();
    for r in rows {
        if let Some(b) = base.get(&r.year.end[..4]) {
            levels.entry(pair(r)).or_default().push(r.f - b);
        }
    }
    let _ = writeln!(s, "\nlevel of F against the same-scope pairs of the same year (pairs with 15 rows or more)");
    for ((fair, book), v) in levels.into_iter().filter(|(_, v)| v.len() >= 15) {
        let _ = writeln!(s, "{fair} / {book} | {} | {:+.3}", v.len(), mean(v.iter().copied()));
    }
    // the last 10-K of each company with a year end from 2025-09-30
    let mut last: BTreeMap<&str, &Row> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.year.end.as_str() >= "2025-09-30") {
        last.insert(&r.ticker, r);
    }
    let usable: Vec<&&Row> = last.values().filter(|r| r.year.m.is_some()).collect();
    let _ = writeln!(s, "\nlast 10-K from 2025-09-30, with F and M: {}; of these same scope: {}; with F and no ladder of 3 amounts: {}", usable.len(), usable.iter().filter(|r| SAME.contains(&pair(r))).count(), last.values().filter(|r| r.year.ladder.is_none()).count());
    s
}

fn run(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let o = Opts::parse(args, &["--cache", "--tickers-file"], &[])?;
    if o.get("--tickers-file").is_none() {
        return Err(DcfError("--tickers-file FILE is required".into()));
    }
    let cache = cache_dir(repo, &o);
    let path = cache.join("rates").join("gsw_feds200628.csv");
    let text = std::fs::read_to_string(&path).map_err(|x| DcfError(format!("{}: {x}", path.display())))?;
    let curves = crate::forwards::parse_gsw(&text).map_err(DcfError)?;
    let (mut rows, mut counts) = (Vec::new(), Counts::default());
    for t in tickers_of(&o, &cache)? {
        let Some(facts) = mapcheck::run::facts_path(&cache, &t).and_then(|p| mapcheck::run::read_facts(&p).ok()) else { continue };
        let Some(gaap) = facts.facts.get("us-gaap") else { continue };
        rows.extend(company_rows(&t, gaap, &curves, &mut counts));
    }
    print!("{}", report(&rows, &counts));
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
