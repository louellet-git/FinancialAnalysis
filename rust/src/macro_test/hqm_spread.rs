//! `fa macro hqm-spread`: the monthly credit spread of the E7 design page (R1, section 4, item 3): the Treasury HQM 10Y
//! monthly spot rate less the mean of the daily UST 10Y par yield of the same month, as `bonds::Rates::hqm_basis` forms it
//! (same rounding, at least 10 days in the month). Ticket `T-20261214-e7-loaders`.
//!
//! The HQM files start in 1984-01. The Treasury daily par yield files start in 1990. So the spread starts in 1990-01: the
//! months before have no UST 10Y of this definition, and no other source replaces it.
//!
//! Files: `<cache>/bonds/treasury_hqm/*.xls` (`fa bonds hqm get`) and `<cache>/rates/treasury_nominal_<year>.csv`. A year
//! file that the cache does not have is downloaded from home.treasury.gov (one request for each archive file, not for each
//! year) and kept, in the form that `fa rates` writes.

use super::CmdError;
use crate::rates::{parse_treasury_csv, treasury_csv_url, treasury_rows_of_year, TREASURY_NOMINAL};
use mapcheck::dates;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa macro hqm-spread [--cache DIR] [--from YYYY-MM]
  The monthly spread HQM 10Y less UST 10Y (percentage points): HQM monthly spot rate less the mean daily UST 10Y par yield
  of the month. Reads <cache>/bonds/treasury_hqm/*.xls (fa bonds hqm get) and <cache>/rates/treasury_nominal_<year>.csv; a
  missing year file is downloaded from home.treasury.gov. A month with no HQM rate or fewer than 10 UST days is named and
  not filled. Default --cache: <repo>/data/raw.";

/// The first year of the Treasury daily par yield files.
pub const UST_FIRST_YEAR: i64 = 1990;
/// The rule of `hqm_basis`: fewer days of a month give no mean.
pub const MIN_DAYS: usize = 10;

/// One month. The three rates are decimals (0.01 = 1 percentage point).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub month: String,
    pub hqm: f64,
    pub ust: f64,
    pub spread: f64,
    pub days: usize,
}

fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

pub(super) fn month_text(day: i64) -> String {
    dates::format(day)[..7].to_string()
}

fn next_month(first: i64) -> i64 {
    let text = dates::format(first);
    let (y, m) = (text[..4].parse::<i64>().unwrap_or(0), text[5..7].parse::<i64>().unwrap_or(1));
    if m == 12 {
        dates::days_from_civil(y + 1, 1, 1)
    } else {
        dates::days_from_civil(y, m + 1, 1)
    }
}

/// The last weekday (Monday to Friday) before `next` (the first day of the next month).
pub fn last_weekday_before(next: i64) -> i64 {
    let mut d = next - 1;
    // Day 0 (1970-01-01) is a Thursday: (d + 4) mod 7 gives Sunday 0, Saturday 6.
    while matches!((d + 4).rem_euclid(7), 0 | 6) {
        d -= 1;
    }
    d
}

/// Does a daily series with the last day `last` cover the whole month that ends before `next`? A holiday on the last weekday
/// gives no row, so one weekday of slack is allowed.
pub(super) fn covers(last: Option<i64>, next: i64) -> bool {
    last.is_some_and(|l| l >= last_weekday_before(last_weekday_before(next)))
}

/// The rows of the spread, and each missing month with its reason.
pub type Spread = (Vec<Row>, Vec<(String, String)>);

/// The monthly spread from the HQM months (`{first day: {maturity: percent}}`) and the daily UST 10Y (`{day: decimal}`).
/// The second value names each month, from the first month that both sources can have, that has no row, with the reason.
pub fn monthly(hqm: &BTreeMap<i64, BTreeMap<i64, f64>>, ust: &BTreeMap<i64, f64>) -> Result<Spread, String> {
    let first_ust = dates::days_from_civil(UST_FIRST_YEAR, 1, 1);
    let (Some(&first), Some(&last)) = (hqm.keys().next(), hqm.keys().next_back()) else { return Err("no HQM month".into()) };
    let (mut rows, mut missing) = (Vec::new(), Vec::new());
    let mut m = first.max(first_ust);
    while m <= last {
        let next = next_month(m);
        let name = month_text(m);
        let days: Vec<f64> = ust.range(m..next).map(|(_, v)| *v).collect();
        match hqm.get(&m).and_then(|x| x.get(&crate::bonds::DEFAULT_MATURITY)) {
            None => missing.push((name, "no HQM 10Y".into())),
            Some(_) if days.len() < MIN_DAYS => missing.push((name, format!("{} UST 10Y days, fewer than {MIN_DAYS}", days.len()))),
            Some(_) if !covers(ust.keys().next_back().copied(), next) => missing.push((name, "the UST 10Y series ends before the month end".into())),
            Some(&percent) => {
                // Units: the HQM files are in percent, the Treasury reader gives decimals.
                if !(percent > 0.0 && percent < 30.0) {
                    return Err(format!("{name}: HQM 10Y {percent} is not a rate in percent"));
                }
                if let Some(v) = days.iter().find(|v| !(**v > -0.02 && **v < 0.30)) {
                    return Err(format!("{name}: UST 10Y {v} is not a rate as a decimal"));
                }
                let h = round6(percent / 100.0);
                let u = round6(days.iter().sum::<f64>() / days.len() as f64);
                rows.push(Row { month: name, hqm: h, ust: u, spread: round6(h - u), days: days.len() });
            }
        }
        m = next;
    }
    Ok((rows, missing))
}

/// The daily UST 10Y of the years `from..=to`. A year file of the cache is read; else the archive file of the year is asked
/// (once for all its years) and the rows of the year are kept in the cache. `need_until` is the first day after the last
/// month wanted: a cache file of the last year that ends before it is asked again. Returns the series and the request count.
pub fn ust10(cache: &Path, from: i64, to: i64, need_until: i64, fetch: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<(BTreeMap<i64, f64>, usize), String> {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for year in from..=to {
        let path = cache.join("rates").join(format!("treasury_nominal_{year}.csv"));
        let cached = match std::fs::read_to_string(&path) {
            Ok(t) => Some(parse_treasury_csv(&t).map_err(|e| format!("{}: {e}", path.display()))?),
            Err(_) => None,
        };
        let short = |c: &BTreeMap<i64, BTreeMap<String, f64>>| year == to && !covers(c.keys().next_back().copied(), need_until);
        let curves = match cached {
            Some(c) if !short(&c) => c,
            _ => {
                let url = treasury_csv_url(TREASURY_NOMINAL, year);
                if !files.contains_key(&url) {
                    files.insert(url.clone(), fetch(&url)?);
                }
                let text = treasury_rows_of_year(&files[&url], year);
                let curves = parse_treasury_csv(&text).map_err(|e| format!("{url}: {e}"))?;
                if curves.is_empty() {
                    return Err(format!("no row of {year} in {url}"));
                }
                crate::market::write_atomic(&path, &text)?;
                curves
            }
        };
        out.extend(curves.into_iter().filter_map(|(d, c)| c.get("10Y").map(|v| (d, *v))));
    }
    Ok((out, files.len()))
}

pub fn format_rows(rows: &[Row], from: Option<&str>) -> String {
    let mut s = String::from("month    HQM10_pct UST10_pct  spread_pp days\n");
    for r in rows.iter().filter(|r| from.is_none_or(|f| r.month.as_str() >= f)) {
        let _ = writeln!(s, "{:<8} {:>9.4} {:>9.4} {:>10.4} {:>4}", r.month, 100.0 * r.hqm, 100.0 * r.ust, 100.0 * r.spread, r.days);
    }
    s
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    if args.iter().any(|x| x == "-h" || x == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let (mut cache, mut from) = (repo.join("data").join("raw"), None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().filter(|v| !v.starts_with("--"));
        match (a.as_str(), v) {
            ("--cache", Some(v)) => cache = if PathBuf::from(v).is_absolute() { PathBuf::from(v) } else { repo.join(v) },
            ("--from", Some(v)) => from = Some(v.clone()),
            ("--cache" | "--from", None) => return Err(Usage(format!("{a} needs a value"))),
            _ => return Err(Usage(format!("unknown argument '{a}'"))),
        }
    }
    let hqm = crate::hqm::load_monthly(&cache).map_err(Data)?;
    let (Some(&hqm_first), Some(&hqm_last)) = (hqm.keys().next(), hqm.keys().next_back()) else { return Err(Data("no HQM month".into())) };
    let year = |d: i64| dates::format(d)[..4].parse::<i64>().unwrap_or(0);
    let mut fetch = |url: &str| crate::hostnet::get(url, &[], crate::rates::DELAY_SECONDS).map(|b| String::from_utf8_lossy(&b).into_owned());
    let (ust, requests) = ust10(&cache, UST_FIRST_YEAR.max(year(hqm_first)), year(hqm_last), next_month(hqm_last), &mut fetch).map_err(Data)?;
    let (rows, missing) = monthly(&hqm, &ust).map_err(Data)?;
    let (first, last) = (rows.first().map_or("-", |r| r.month.as_str()), rows.last().map_or("-", |r| r.month.as_str()));
    eprintln!("fa: HQM files: {} months, {} to {}. Treasury requests made: {requests}.", hqm.len(), month_text(hqm_first), month_text(hqm_last));
    eprintln!("fa: spread: first {first}, last {last}, {} months, {} missing (the UST 10Y daily files start in {UST_FIRST_YEAR})", rows.len(), missing.len());
    for (m, why) in &missing {
        eprintln!("fa: missing {m}: {why}");
    }
    eprintln!("fa: source: U.S. Department of the Treasury (HQM corporate spot curve; daily par yield curve).");
    print!("{}", format_rows(&rows, from.as_deref()));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> i64 {
        dates::parse(s).unwrap()
    }

    fn hqm(months: &[(&str, f64)]) -> BTreeMap<i64, BTreeMap<i64, f64>> {
        months.iter().map(|(m, v)| (day(&format!("{m}-01")), BTreeMap::from([(10, *v)]))).collect()
    }

    /// `n` business days of the month from its first day, all with the same yield.
    fn ust_month(out: &mut BTreeMap<i64, f64>, month: &str, n: usize, v: f64) {
        let mut d = day(&format!("{month}-01"));
        let mut k = 0;
        while k < n {
            if !matches!((d + 4).rem_euclid(7), 0 | 6) {
                out.insert(d, v);
                k += 1;
            }
            d += 1;
        }
    }

    #[test]
    fn spread_in_percentage_points_and_a_missing_month() {
        // Made-up rates. HQM in percent, UST as a decimal: 5.00% less 4.00% is 1.00 percentage point.
        let h = hqm(&[("1989-12", 9.0), ("1990-01", 5.0), ("1990-02", 5.5), ("1990-04", 6.0), ("1990-05", 6.0)]);
        let mut u = BTreeMap::new();
        ust_month(&mut u, "1990-01", 22, 0.04);
        ust_month(&mut u, "1990-02", 19, 0.045);
        ust_month(&mut u, "1990-03", 22, 0.045);
        ust_month(&mut u, "1990-04", 9, 0.05);
        ust_month(&mut u, "1990-05", 22, 0.05);
        let (rows, missing) = monthly(&h, &u).unwrap();
        // 1989-12 is before the Treasury files: not a row and not listed.
        assert_eq!(rows.iter().map(|r| r.month.as_str()).collect::<Vec<_>>(), ["1990-01", "1990-02", "1990-05"]);
        assert_eq!((rows[0].hqm, rows[0].ust, rows[0].spread, rows[0].days), (0.05, 0.04, 0.01, 22));
        assert_eq!(rows[1].spread, 0.01);
        assert_eq!(missing, [("1990-03".to_string(), "no HQM 10Y".to_string()), ("1990-04".to_string(), "9 UST 10Y days, fewer than 10".to_string())]);
        assert!(format_rows(&rows, Some("1990-05")).ends_with("1990-05     6.0000    5.0000     1.0000   22\n"));
        // A decimal in the place of a percent is refused, and a percent in the place of a decimal too.
        assert!(monthly(&hqm(&[("1990-01", 0.0)]), &u).unwrap_err().contains("percent"));
        let mut wrong = BTreeMap::new();
        ust_month(&mut wrong, "1990-01", 22, 4.0);
        assert!(monthly(&hqm(&[("1990-01", 5.0)]), &wrong).unwrap_err().contains("decimal"));
    }

    #[test]
    fn a_month_that_the_daily_file_does_not_cover_is_not_a_mean() {
        let mut u = BTreeMap::new();
        ust_month(&mut u, "1990-01", 15, 0.04);
        let (rows, missing) = monthly(&hqm(&[("1990-01", 5.0)]), &u).unwrap();
        assert!(rows.is_empty());
        assert_eq!(missing[0].1, "the UST 10Y series ends before the month end");
        // The weekday of 1990-03-31 (a Saturday) is Friday the 30th.
        assert_eq!(dates::format(last_weekday_before(day("1990-04-01"))), "1990-03-30");
    }

    #[test]
    fn one_request_for_one_archive_file_and_the_year_files_are_kept() {
        let cache = std::env::temp_dir().join(format!("fa-hqm-spread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        // The form of the old range files (M/D/YY), with made-up yields in percent.
        let text = "Date,\"1 Mo\",\"10 Yr\"\n12/31/91,3.00,7.00\n1/2/90,3.00,8.00\n";
        let mut asked = Vec::new();
        let mut fetch = |u: &str| {
            asked.push(u.to_string());
            Ok(text.to_string())
        };
        let until = day("1991-12-01");
        let (ust, n) = ust10(&cache, 1990, 1991, until, &mut fetch).unwrap();
        assert_eq!((n, asked.len()), (1, 1));
        assert!(asked[0].ends_with("par-yield-curve-rates-1990-1999.csv"), "{asked:?}");
        assert_eq!(ust.get(&day("1990-01-02")), Some(&0.08));
        assert_eq!(ust.get(&day("1991-12-31")), Some(&0.07));
        // The second run reads the two year files and asks nothing.
        let mut none = |_: &str| -> Result<String, String> { Err("no request".into()) };
        assert_eq!(ust10(&cache, 1990, 1991, until, &mut none).unwrap().1, 0);
        let _ = std::fs::remove_dir_all(&cache);
    }
}
