//! The driver values of Table 2 of the frozen page `analysis/macro/2026-12-06-e7-macro-model-design.md` (ticket
//! `T-20261223-e7-s3-driver-values`): the value of each driver that the driver test uses at the end of month t. It is the
//! one implementation: `fa macro state --drivers` prints these values, and the driver test Q1 can call [`Inputs::at`] for
//! each month of its window.
//!
//! The module reads files of the cache only (no code path here can send a request). Six drivers have a value. The dollar
//! driver has none: it waits for record R1.
//!
//! The rules (the reading choices of the ticket):
//! - Month t of a date D is the last month that ended on or before D ([`month_of`]).
//! - Lag 1 month: the change ends at month t-1. DFII10 has lag 0: it ends at month t.
//! - Payrolls and oil: ln(P(m) / P(m-3)). CPI: P(m) / P(m-12) - 1. TB3MS, DFII10 and the HQM spread: the 3-month
//!   difference in percentage points.
//! - PAYEMS, CPIAUCNS, TB3MS: `macro/official/<ID>.csv` when it exists, else `macro/fred/<ID>.csv`.
//! - DFII10 of a month is its last daily value: from the Treasury real curve files, and from `macro/fred/DFII10.csv` for a
//!   day that they do not have. A month whose daily values stop before its end has no value (the rule of the HQM spread:
//!   one weekday of slack for a holiday).
//! - A month with no value gives no driver value, and no other month replaces it.
//!
//! Point in time: no row dated after the end of month t is used. The files hold the latest values, so a later revision of a
//! past row (payrolls, oil) is not visible.

use super::hqm_spread::{covers, month_text, monthly};
use super::state::{load_hqm, year_file, HqmMonths};
use crate::market::commodity;
use crate::rates::{parse_treasury_csv, treasury_first_year, CurveByDay};
use mapcheck::dates;
use std::collections::BTreeMap;
use std::path::Path;

pub const DOLLAR_SOURCE: &str = "waits for record R1 of the design (the H.10 page as the source)";
const DECIMAL: &str = "decimal";
const POINTS: &str = "percentage points";

/// One row of Table 2 at the end of month t.
#[derive(Debug, Clone, PartialEq)]
pub struct Driver {
    pub measure: &'static str,
    /// In `unit`: a decimal (0.01 = 1%) or percentage points.
    pub value: Option<f64>,
    pub unit: &'static str,
    /// The last day of the data month that the value ends at; for DFII10 the day of its last daily value.
    pub data_date: Option<i64>,
    pub source: String,
    /// One text for each month with no value: the series, the month and the reason.
    pub missing: Vec<String>,
}

/// A monthly series: `{first day of the month: value}`, and the file it is from.
struct Monthly {
    id: &'static str,
    file: String,
    values: BTreeMap<i64, f64>,
}

/// The series of the cache, read once.
pub struct Inputs {
    payems: Monthly,
    cpi: Monthly,
    tb3ms: Monthly,
    oil: Monthly,
    /// DFII10, `{day: (percent, file)}`.
    real: BTreeMap<i64, (f64, String)>,
    hqm: HqmMonths,
    /// UST 10Y par yield, `{day: decimal}`.
    ust: BTreeMap<i64, f64>,
}

/// The first day of the month `k` months after the month of `day`.
fn add_months(day: i64, k: i64) -> i64 {
    let (y, m, _) = dates::civil_from_days(day);
    let i = y * 12 + m - 1 + k;
    dates::days_from_civil(i.div_euclid(12), i.rem_euclid(12) + 1, 1)
}

/// Month t of a date: the first day of the last month that ended on or before it.
pub fn month_of(day: i64) -> i64 {
    // The day after a month end is in the next month.
    add_months(day + 1, -1)
}

/// The text of a file, `None` when it does not exist.
fn read(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(path).map(Some).map_err(|e| format!("{}: {e}", path.display()))
}

fn fred_form(cache: &Path, id: &'static str, folders: &[&str]) -> Result<(String, BTreeMap<i64, f64>), String> {
    for folder in folders {
        let file = format!("macro/{folder}/{id}.csv");
        if let Some(text) = read(&cache.join(&file))? {
            return Ok((file, super::data::parse_fred(&text, id)?.pts.into_iter().collect()));
        }
    }
    Ok((format!("no file macro/{}/{id}.csv", folders.join("|")), BTreeMap::new()))
}

fn monthly_series(cache: &Path, id: &'static str) -> Result<Monthly, String> {
    let (file, days) = fred_form(cache, id, &["official", "fred"])?;
    Ok(Monthly { id, file, values: days.into_iter().map(|(d, v)| (add_months(d, 0), v)).collect() })
}

fn oil(cache: &Path) -> Result<Monthly, String> {
    let (id, dir) = ("World Bank crude oil average", commodity::series_dir(cache));
    let Some(path) = commodity::newest(&dir) else { return Ok(Monthly { id, file: format!("no file in {}", dir.display()), values: BTreeMap::new() }) };
    let series = commodity::SERIES.iter().find(|s| s.name == "oil").ok_or("no oil series")?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let months = commodity::read_series(&bytes, series).map_err(|e| format!("{}: {e}", path.display()))?.months;
    let values = months.iter().map(|(m, v)| Ok((dates::parse(&format!("{m}-01")).ok_or(format!("bad month {m}"))?, *v))).collect::<Result<_, String>>()?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Monthly { id, file: format!("commodity/worldbank/{name}"), values })
}

/// The curves of each Treasury year file that the cache has.
fn curves(cache: &Path, real: bool) -> Result<Vec<(i64, CurveByDay)>, String> {
    let mut out = Vec::new();
    for year in treasury_first_year(real)..=dates::civil_from_days(dates::today()).0 {
        let path = year_file(cache, year, real);
        if let Some(text) = read(&path)? {
            out.push((year, parse_treasury_csv(&text).map_err(|e| format!("{}: {e}", path.display()))?));
        }
    }
    Ok(out)
}

impl Inputs {
    /// An absent file is an absent series. A file that exists and does not parse is an error.
    pub fn load(cache: &Path) -> Result<Inputs, String> {
        let (file, days) = fred_form(cache, "DFII10", &["fred"])?;
        let mut real: BTreeMap<i64, (f64, String)> = days.into_iter().map(|(d, v)| (d, (v, file.clone()))).collect();
        for (year, c) in curves(cache, true)? {
            let derived = crate::rates_derived::derived_series(&CurveByDay::new(), &c);
            real.extend(derived["DFII10"].iter().map(|(d, v)| (*d, (*v, format!("rates/treasury_real_{year}.csv")))));
        }
        Ok(Inputs {
            payems: monthly_series(cache, "PAYEMS")?,
            cpi: monthly_series(cache, "CPIAUCNS")?,
            tb3ms: monthly_series(cache, "TB3MS")?,
            oil: oil(cache)?,
            real,
            hqm: load_hqm(cache)?,
            ust: curves(cache, false)?.into_iter().flat_map(|(_, c)| c).filter_map(|(d, c)| Some((d, *c.get("10Y")?))).collect(),
        })
    }

    /// The last daily DFII10 of a month: the day, percent, the file.
    fn real_yield(&self, month: i64) -> Result<(i64, f64, &str), String> {
        let next = add_months(month, 1);
        let last = self.real.range(month..next).next_back();
        match last {
            None => Err("no daily value".into()),
            Some((d, _)) if !covers(Some(*d), next) => Err(format!("the daily values stop at {}", dates::format(*d))),
            Some((d, (v, file))) => Ok((*d, *v, file)),
        }
    }

    /// The HQM 10Y spread of a month in percentage points, from the UST days up to `end`.
    fn spread(&self, month: i64, end: i64) -> Result<Result<f64, String>, String> {
        let months = match &self.hqm {
            Err(e) => return Ok(Err(e.clone())),
            Ok(m) => m,
        };
        let Some(rates) = months.get(&month) else { return Ok(Err("no HQM month".into())) };
        let ust = self.ust.range(..=end).map(|(d, v)| (*d, *v)).collect();
        let (rows, missing) = monthly(&BTreeMap::from([(month, rates.clone())]), &ust)?;
        Ok(rows.first().map(|r| 100.0 * r.spread).ok_or_else(|| missing.first().map_or("before the Treasury files".into(), |m| m.1.clone())))
    }

    /// The 7 drivers at the end of the month of `month`, in the order of Table 2.
    pub fn at(&self, month: i64) -> Result<Vec<Driver>, String> {
        let t = add_months(month, 0);
        let m = add_months(t, -1);
        let log = |p: f64, p0: f64| (p / p0).ln();
        let less = |p: f64, p0: f64| p - p0;

        let price = |s: &Monthly, measure, back: i64, name: &str, note: &str, f: &dyn Fn(f64, f64) -> f64| {
            let get = |k: i64| match s.values.get(&k) {
                None => Err(s.file.clone()),
                Some(v) if *v <= 0.0 => Err(format!("{}: {v} is not above zero", s.file)),
                Some(v) => Ok(*v),
            };
            let m0 = add_months(m, -back);
            let source = format!("{} ({}) - {name} {} to {}{note}", s.id, s.file, month_text(m0), month_text(m));
            driver(measure, DECIMAL, s.id, (m0, get(m0)), (m, get(m)), add_months(m, 1) - 1, source, f)
        };
        let m3 = add_months(m, -3);
        let span = format!("3-month change {} to {}", month_text(m3), month_text(m));

        let bill = |k: i64| self.tb3ms.values.get(&k).copied().ok_or_else(|| self.tb3ms.file.clone());
        let t3 = add_months(t, -3);
        let (y0, y) = (self.real_yield(t3), self.real_yield(t));
        let mut files: Vec<&str> = [&y0, &y].into_iter().flatten().map(|v| v.2).collect();
        files.dedup();
        let real_source = format!("DFII10 ({}) - 3-month change of the last daily value {} to {}", files.join(" and "), month_text(t3), month_text(t));
        let real_day = y.as_ref().map_or(0, |v| v.0);
        let end = add_months(t, 1) - 1;
        let hqm_id = "HQM 10Y less UST 10Y";

        Ok(vec![
            price(&self.payems, "driver_growth", 3, "3-month log change", " - latest values not real-time values", &log),
            price(&self.cpi, "driver_inflation", 12, "12-month change", "", &|p, p0| p / p0 - 1.0),
            driver("driver_policy_rate", POINTS, "TB3MS", (m3, bill(m3)), (m, bill(m)), t - 1, format!("TB3MS ({}) - {span}", self.tb3ms.file), &less),
            driver("driver_real_yield", POINTS, "DFII10", (t3, y0.map(|v| v.1)), (t, y.map(|v| v.1)), real_day, real_source, &less),
            Driver { measure: "driver_dollar", value: None, unit: "", data_date: None, source: DOLLAR_SOURCE.into(), missing: Vec::new() },
            driver(
                "driver_credit_spread",
                POINTS,
                hqm_id,
                (m3, self.spread(m3, end)?),
                (m, self.spread(m, end)?),
                t - 1,
                format!("{hqm_id} (bonds/treasury_hqm/*.xls less the month mean of rates/treasury_nominal_<year>.csv) - {span}"),
                &less,
            ),
            price(&self.oil, "driver_energy", 3, "3-month log change", "", &log),
        ])
    }
}

/// One driver from the values of its two months. With a month missing: no value, no data date, and the source names it.
#[allow(clippy::too_many_arguments)]
fn driver(measure: &'static str, unit: &'static str, id: &str, from: (i64, Result<f64, String>), to: (i64, Result<f64, String>), data_day: i64, source: String, f: &dyn Fn(f64, f64) -> f64) -> Driver {
    if let (Ok(p0), Ok(p)) = (&from.1, &to.1) {
        return Driver { measure, value: Some(f(*p, *p0)), unit, data_date: Some(data_day), source, missing: Vec::new() };
    }
    let gaps: Vec<(String, String)> = [from, to].into_iter().filter_map(|(m, v)| Some((format!("series {id}: no value for the month {}", month_text(m)), v.err()?))).collect();
    let source = gaps.iter().map(|g| g.0.as_str()).collect::<Vec<_>>().join("; ");
    Driver { measure, value: None, unit, data_date: None, source, missing: gaps.iter().map(|(g, why)| format!("{g} ({why})")).collect() }
}

/// The 7 drivers of month t (`month`: any day of it) from the files of a cache folder. For many months, load the
/// [`Inputs`] once.
pub fn drivers(cache: &Path, month: i64) -> Result<Vec<Driver>, String> {
    Inputs::load(cache)?.at(month)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn day(s: &str) -> i64 {
        dates::parse(s).unwrap()
    }

    fn write(cache: &Path, file: &str, text: &[u8]) {
        let path = cache.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The World Bank workbook with the cells that the reader uses; the month in column A, oil in column B.
    fn workbook(months: &[(&str, f64)]) -> Vec<u8> {
        let text = |c: &str, t: &str| format!("<c r=\"{c}\" t=\"s\"><v>{t}</v></c>");
        let mut strings = String::from("<si><t>Crude oil, average</t></si><si><t>($/bbl)</t></si>");
        let mut rows = format!("<row r=\"1\">{}</row><row r=\"2\">{}</row>", text("B1", "0"), text("B2", "1"));
        for (i, (m, v)) in months.iter().enumerate() {
            strings += &format!("<si><t>{}</t></si>", m.replace('-', "M"));
            let (r, k) = (i + 3, (i + 2).to_string());
            rows += &format!("<row r=\"{r}\">{}<c r=\"B{r}\"><v>{v}</v></c></row>", text(&format!("A{r}"), &k));
        }
        commodity::tests::zip(&[
            ("xl/sharedStrings.xml", format!("<sst>{strings}</sst>")),
            ("xl/worksheets/sheet1.xml", format!("<worksheet><sheetData>{rows}</sheetData></worksheet>")),
            ("xl/workbook.xml", "<workbook><sheets><sheet name=\"Monthly Prices\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>".into()),
            ("xl/_rels/workbook.xml.rels", "<Relationships><Relationship Id=\"rId1\" Type=\"x\" Target=\"worksheets/sheet1.xml\"/></Relationships>".into()),
        ])
    }

    /// Made-up files for the month t = 2026-01 (lag months 2025-12 and 2025-09; 2024-12 for the CPI). The Treasury and HQM
    /// files are from the caller.
    pub fn write_files(cache: &Path) {
        write(cache, "macro/fred/PAYEMS.csv", b"observation_date,PAYEMS\n2025-09-01,100\n2025-10-01,250\n2025-11-01,260\n2025-12-01,110\n");
        write(cache, "macro/fred/CPIAUCNS.csv", b"observation_date,CPIAUCNS\n2024-12-01,100\n2025-09-01,250\n2025-12-01,103\n");
        // The official file is used, not the file of the other folder.
        write(cache, "macro/official/TB3MS.csv", b"observation_date,TB3MS\n2025-09-01,4.00\n2025-12-01,3.75\n");
        write(cache, "macro/fred/TB3MS.csv", b"observation_date,TB3MS\n2025-09-01,9.00\n2025-12-01,1.00\n");
        write(cache, "commodity/worldbank/CMO-Historical-Data-Monthly_2026-01-05.xlsx", &workbook(&[("2025-09", 80.0), ("2025-10", 500.0), ("2025-12", 60.0)]));
    }

    /// Each weekday of a month with one value.
    fn weekdays(month: &str) -> impl Iterator<Item = i64> {
        let first = day(&format!("{month}-01"));
        (first..add_months(first, 1)).filter(|d| !matches!((d + 4).rem_euclid(7), 0 | 6))
    }

    /// The made-up series in memory, with the same months as `write_files` and with values for month t and after it.
    fn inputs() -> Inputs {
        let series = |id, v: &[(&str, f64)]| Monthly { id, file: format!("{id}.csv"), values: v.iter().map(|(m, v)| (day(&format!("{m}-01")), *v)).collect() };
        let mut real = BTreeMap::new();
        for (month, last) in [("2025-10", 1.80), ("2026-01", 1.95), ("2026-02", 7.0)] {
            // 1.00 on each day but the last one: a mean of the month gives a different answer.
            let days: Vec<i64> = weekdays(month).collect();
            for d in &days {
                real.insert(*d, (if Some(d) == days.last() { last } else { 1.0 }, "real.csv".to_string()));
            }
        }
        let mut ust = BTreeMap::new();
        for (month, v) in [("2025-09", 0.0400), ("2025-12", 0.0420), ("2026-01", 0.0500), ("2026-02", 0.0600)] {
            ust.extend(weekdays(month).map(|d| (d, v)));
        }
        let hqm = [("2025-09", 5.00), ("2025-12", 5.45), ("2026-01", 9.0), ("2026-02", 12.0)];
        Inputs {
            payems: series("PAYEMS", &[("2025-09", 100.0), ("2025-10", 250.0), ("2025-12", 110.0), ("2026-01", 500.0), ("2026-02", 900.0)]),
            cpi: series("CPIAUCNS", &[("2024-12", 100.0), ("2025-01", 170.0), ("2025-09", 250.0), ("2025-12", 103.0), ("2026-01", 500.0), ("2026-02", 900.0)]),
            tb3ms: series("TB3MS", &[("2025-09", 4.00), ("2025-10", 6.0), ("2025-12", 3.75), ("2026-01", 8.0), ("2026-02", 9.0)]),
            oil: series("oil", &[("2025-09", 80.0), ("2025-10", 500.0), ("2025-12", 60.0), ("2026-01", 300.0), ("2026-02", 900.0)]),
            real,
            hqm: Ok(hqm.iter().map(|(m, v)| (day(&format!("{m}-01")), BTreeMap::from([(10, *v)]))).collect()),
            ust,
        }
    }

    const T: &str = "2026-01-01";

    /// The answers for month t = 2026-01, by hand:
    /// growth ln(110/100); inflation 103/100 - 1; bill 3.75 - 4.00; real yield 1.95 - 1.80;
    /// credit (5.45 - 4.20) - (5.00 - 4.00) = 0.25; oil ln(60/80) = -ln(4/3).
    const WANT: [(&str, Option<f64>, &str); 7] = [
        ("driver_growth", Some(0.0953101798), "2025-12-31"),
        ("driver_inflation", Some(0.03), "2025-12-31"),
        ("driver_policy_rate", Some(-0.25), "2025-12-31"),
        ("driver_real_yield", Some(0.15), "2026-01-30"),
        ("driver_dollar", None, ""),
        ("driver_credit_spread", Some(0.25), "2025-12-31"),
        ("driver_energy", Some(-0.2876820724), "2025-12-31"),
    ];

    fn check_want(got: &[Driver]) {
        assert_eq!(got.len(), 7);
        for (d, (measure, value, data_date)) in got.iter().zip(WANT) {
            assert_eq!((d.measure, d.data_date.map(dates::format).unwrap_or_default().as_str()), (measure, data_date));
            match (d.value, value) {
                (Some(a), Some(b)) => assert!((a - b).abs() < 1e-9, "{measure}: {a} against {b}"),
                (a, b) => assert_eq!(a, b, "{measure}"),
            }
        }
    }

    fn values(x: &Inputs) -> Vec<Option<f64>> {
        x.at(day(T)).unwrap().iter().map(|d| d.value).collect()
    }

    /// Test 1. Each transform with values that a person can compute by hand.
    #[test]
    fn each_transform_has_its_hand_answer() {
        let got = inputs().at(day(T)).unwrap();
        check_want(&got);
        let units: Vec<&str> = got.iter().map(|d| d.unit).collect();
        assert_eq!(units, ["decimal", "decimal", "percentage points", "percentage points", "", "percentage points", "decimal"]);
        assert!(got[0].source.contains("latest values not real-time"));
    }

    /// Test 2. Month t changes no driver with a lag of 1 month; month t-1 changes it. DFII10 has lag 0.
    #[test]
    fn the_lag_of_each_driver() {
        let base = values(&inputs());
        // Change one month of each lagged series, and give the places of the drivers that moved.
        let moved = |month: &str| {
            let (mut x, m) = (inputs(), day(&format!("{month}-01")));
            for s in [&mut x.payems, &mut x.cpi, &mut x.tb3ms, &mut x.oil] {
                *s.values.get_mut(&m).unwrap() += 1.0;
            }
            *x.hqm.as_mut().unwrap().get_mut(&m).unwrap().get_mut(&10).unwrap() += 1.0;
            for d in weekdays(month) {
                *x.ust.get_mut(&d).unwrap() += 0.002;
            }
            let v = values(&x);
            (0..7).filter(|i| v[*i] != base[*i]).collect::<Vec<_>>()
        };
        assert_eq!(moved("2026-01"), [0usize; 0]);
        assert_eq!(moved("2025-12"), [0, 1, 2, 5, 6]);
        // DFII10: the last daily value of month t (Friday 30 January) changes it; an earlier day of the month does not.
        for (on, want) in [("2026-01-30", Some(0.65)), ("2026-01-29", Some(0.15))] {
            let mut x = inputs();
            x.real.get_mut(&day(on)).unwrap().0 += 0.5;
            assert!((values(&x)[3].unwrap() - want.unwrap()).abs() < 1e-9, "{on}");
        }
    }

    /// Test 3. Absurd rows after the end of month t change nothing (poison), and no rows after it give the same output.
    #[test]
    fn a_row_after_the_end_of_the_month_is_not_used() {
        let base = inputs().at(day(T)).unwrap();
        let end = day("2026-01-31");
        let (mut poisoned, mut cut) = (inputs(), inputs());
        for d in end + 1..=end + 90 {
            poisoned.real.insert(d, (99.0, "poison".into()));
            poisoned.ust.insert(d, 0.99);
        }
        for m in ["2026-02", "2026-03", "2026-04"] {
            let m = day(&format!("{m}-01"));
            for s in [&mut poisoned.payems, &mut poisoned.cpi, &mut poisoned.tb3ms, &mut poisoned.oil] {
                s.values.insert(m, 1e9);
            }
            poisoned.hqm.as_mut().unwrap().insert(m, BTreeMap::from([(10, 99.0)]));
        }
        for s in [&mut cut.payems, &mut cut.cpi, &mut cut.tb3ms, &mut cut.oil] {
            s.values.retain(|m, _| *m <= end);
        }
        cut.real.retain(|d, _| *d <= end);
        cut.ust.retain(|d, _| *d <= end);
        cut.hqm.as_mut().unwrap().retain(|m, _| *m <= end);
        for x in [poisoned, cut] {
            assert_eq!(x.at(day(T)).unwrap(), base);
        }
    }

    /// Test 4. The month of a date.
    #[test]
    fn the_month_of_a_date_is_the_last_month_that_ended() {
        for (date, month) in [
            ("2026-01-31", "2026-01-01"),
            ("2026-01-30", "2025-12-01"),
            ("2026-02-01", "2026-01-01"),
            ("2024-02-29", "2024-02-01"),
            ("2024-02-28", "2024-01-01"),
            ("2025-12-31", "2025-12-01"),
            ("2026-01-01", "2025-12-01"),
        ] {
            assert_eq!(dates::format(month_of(day(date))), month, "{date}");
        }
    }

    /// Test 5. A month with no value: an empty value, and the row names the series and the month.
    #[test]
    fn a_missing_month_gives_no_value_and_is_named() {
        let (m, t) = (day("2025-12-01"), day(T));
        let mut x = inputs();
        for s in [&mut x.payems, &mut x.cpi, &mut x.tb3ms, &mut x.oil] {
            s.values.remove(&m);
        }
        x.hqm.as_mut().unwrap().remove(&m);
        // The last two weekdays of January 2026 are 29 and 30: without them the month is not complete.
        x.real.retain(|d, _| !(day("2026-01-29")..=day("2026-01-31")).contains(d));
        let got = x.at(t).unwrap();
        for (i, id, month) in [(0, "PAYEMS", "2025-12"), (1, "CPIAUCNS", "2025-12"), (2, "TB3MS", "2025-12"), (3, "DFII10", "2026-01"), (5, "HQM 10Y less UST 10Y", "2025-12"), (6, "oil", "2025-12")] {
            let text = format!("series {id}: no value for the month {month}");
            assert_eq!((got[i].value, got[i].data_date, got[i].source.as_str()), (None, None, text.as_str()));
            assert!(got[i].missing.len() == 1 && got[i].missing[0].starts_with(&text), "{:?}", got[i].missing);
        }
        assert!(got[3].missing[0].contains("the daily values stop at 2026-01-28"), "{:?}", got[3].missing);
        // One weekday of slack, as for a holiday on the last weekday.
        let mut x = inputs();
        x.real.remove(&day("2026-01-30"));
        assert_eq!(x.at(t).unwrap()[3].data_date, Some(day("2026-01-29")));
    }

    /// Test 6. The dollar row is empty, says why, and is not a late input.
    #[test]
    fn the_dollar_driver_waits_for_r1() {
        let d = &inputs().at(day(T)).unwrap()[4];
        assert_eq!((d.measure, d.value, d.data_date), ("driver_dollar", None, None));
        assert_eq!(d.source, "waits for record R1 of the design (the H.10 page as the source)");
        assert!(d.missing.is_empty());
    }

    /// The files: the official file comes first, and a DFII10 day that the Treasury files do not have is from the FRED file.
    #[test]
    fn the_files_of_the_cache_and_an_empty_cache() {
        let cache = std::env::temp_dir().join(format!("fa-drivers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        std::fs::create_dir_all(&cache).unwrap();
        let empty = drivers(&cache, day(T)).unwrap();
        assert!(empty.iter().all(|d| d.value.is_none()));
        assert!(empty[0].missing[0].contains("no file macro/official|fred/PAYEMS.csv"), "{:?}", empty[0].missing);

        write_files(&cache);
        // The Treasury file has 30 January and not 31 October; the FRED file has another value for 30 January.
        write(&cache, "rates/treasury_real_2026.csv", b"Date,\"10 YR\"\n01/30/2026,1.95\n");
        write(&cache, "macro/fred/DFII10.csv", b"observation_date,DFII10\n2025-10-31,1.80\n2026-01-30,5.00\n");
        let got = drivers(&cache, day(T)).unwrap();
        for i in [0, 1, 2, 3, 6] {
            assert!((got[i].value.unwrap() - WANT[i].1.unwrap()).abs() < 1e-9, "{}: {:?}", WANT[i].0, got[i].value);
        }
        assert!(got[2].source.contains("(macro/official/TB3MS.csv)"), "{}", got[2].source);
        assert!(got[3].source.contains("(macro/fred/DFII10.csv and rates/treasury_real_2026.csv)"), "{}", got[3].source);
        // A file that does not parse is an error, not an absent series.
        write(&cache, "macro/official/TB3MS.csv", b"not a table\n");
        assert!(drivers(&cache, day(T)).is_err());
        let _ = std::fs::remove_dir_all(&cache);
    }
}
