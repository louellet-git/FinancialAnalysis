//! `fa macro dollar`: the H.10 nominal broad dollar index (the dollar driver of the E7 design page, R1 sections 3 and 4;
//! FRED names the same series `DTWEXBGS`). Ticket `T-20261214-e7-loaders`.
//!
//! Source: the original publisher, the daily release page of the Board of Governors on federalreserve.gov. Not a Data Download
//! Program package (they retire on 2027-03-31) and not the FRED copy. Terms (read 2026-12-22,
//! https://www.federalreserve.gov/disclaimer.htm): "Unless otherwise indicated, information on Board's website is in the
//! public domain ... Please cite to the Board as the source of the information."
//!
//! ONE request for each run. No copy is kept: the run prints the read time and the SHA-256 of the bytes (R1, section 5,
//! item 10). The monthly value is the value of the last business day of the month with a number. The index can change in its
//! past values when the Board revises the currency weights, so a result names its read.

use super::CmdError;
use crate::market::commodity::span_line;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

pub const URL: &str = "https://www.federalreserve.gov/releases/h10/summary/jrxwtfb_nb.htm";
pub const PAUSE: f64 = 3.0;
pub const CREDIT: &str = "Source: Board of Governors of the Federal Reserve System (US), H.10 Foreign Exchange Rates, Nominal Broad Dollar Index";
const TITLE: &str = "Nominal Broad Dollar Index - Daily Index";
const HIGHER: &str = "U.S. dollar appreciation";
/// The month that the index sets to 100.
const BASE_MONTH: &str = "2006-01";

pub const USAGE: &str = "\
fa macro dollar [--from YYYY-MM]
  The H.10 nominal broad dollar index (Federal Reserve Board; FRED id DTWEXBGS), month-end values (index, January 2006 = 100;
  higher = a stronger dollar). ONE request at each run; no copy is kept. Prints the read time, the SHA-256 of the bytes and the
  first and last month. The running month is left out. A month with no value is named and not filled.";

#[derive(Debug, PartialEq)]
pub struct Parsed {
    /// "YYYY-MM-DD" to the index; `None` for a day with no number ("ND").
    pub days: BTreeMap<String, Option<f64>>,
    /// The `Release Date` text of the page.
    pub released: String,
}

/// "2-JAN-06" to "2006-01-02". The series starts in 2006, so the two-digit year is 20xx.
pub fn date_of(t: &str) -> Option<String> {
    const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    let mut p = t.trim().split('-');
    let (d, m, y) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() || y.len() != 2 {
        return None;
    }
    let (d, y) = (d.parse::<u32>().ok()?, y.parse::<u32>().ok()?);
    let m = MONTHS.iter().position(|x| x.eq_ignore_ascii_case(m))? + 1;
    (1..=31).contains(&d).then(|| format!("20{y:02}-{m:02}-{d:02}"))
}

/// The text of the first element `<tag ...>text</tag>` of `row`.
fn cell<'a>(row: &'a str, tag: &str) -> Option<&'a str> {
    let i = row.find(&format!("<{tag} "))?;
    let a = i + row[i..].find('>')? + 1;
    let b = a + row[a..].find(&format!("</{tag}>"))?;
    Some(row[a..b].trim())
}

/// Read the page. The function checks the form: the title, the sentence on the direction of the index, dates in order, and
/// the unit (an index with the mean of January 2006 at 100; another mean is a new base).
pub fn parse(html: &str) -> Result<Parsed, String> {
    let start = html.find(TITLE).ok_or_else(|| format!("the page has no table \"{TITLE}\": the form of the page changed"))?;
    let page = &html[start..];
    let table = &page[..page.find("</table>").ok_or("the table has no end: the answer is cut")?];
    let flat = table.split_whitespace().collect::<Vec<_>>().join(" ");
    if !flat.contains(HIGHER) {
        return Err("the page does not say that a higher level is a dollar appreciation: check the unit".into());
    }
    let mut days = BTreeMap::new();
    let mut last = String::new();
    for row in table.split("<tr").skip(1) {
        let Some(head) = cell(row, "th") else { continue };
        let Some(date) = date_of(head) else {
            if head == "Date" {
                continue;
            }
            return Err(format!("a row has the date '{head}': the form of the page changed"));
        };
        let text = cell(row, "td").ok_or_else(|| format!("{date}: no value cell"))?;
        let value = match text.parse::<f64>() {
            Ok(v) if v.is_finite() && v > 0.0 => Some(v),
            _ if text == "ND" => None,
            _ => return Err(format!("{date}: the value '{text}' is not a number and not ND")),
        };
        if date <= last {
            return Err(format!("{date}: the dates are not in order"));
        }
        last = date.clone();
        days.insert(date, value);
    }
    let base: Vec<f64> = days.iter().filter(|(d, _)| d.starts_with(BASE_MONTH)).filter_map(|(_, v)| *v).collect();
    if base.len() < 10 {
        return Err(format!("the page has {} values in {BASE_MONTH}: the history is not whole", base.len()));
    }
    let mean = base.iter().sum::<f64>() / base.len() as f64;
    if (mean - 100.0).abs() > 0.5 {
        return Err(format!("the mean of {BASE_MONTH} is {mean:.3}, not 100: the base of the index changed"));
    }
    let released = html.split("Release Date:").nth(1).and_then(|r| r.split('<').next()).map_or(String::new(), |r| r.split_whitespace().collect::<Vec<_>>().join(" "));
    Ok(Parsed { days, released })
}

/// Is the month of `date` complete, when `date` is the last row of the page? It is when `date` is the last weekday of its month.
fn ends_its_month(date: &str) -> bool {
    let Some(day) = mapcheck::dates::parse(date) else { return false };
    let mut next = day + 1;
    while matches!((next + 4).rem_euclid(7), 0 | 6) {
        next += 1;
    }
    mapcheck::dates::format(next)[..7] != date[..7]
}

/// The month-end values: for each complete month, the last day with a number. Returns ("YYYY-MM" to the value, the date of
/// each value, the running month that is left out).
pub fn month_end(p: &Parsed) -> (BTreeMap<String, f64>, BTreeMap<String, String>, Option<String>) {
    let (mut values, mut dates) = (BTreeMap::new(), BTreeMap::new());
    for (d, v) in &p.days {
        if let Some(v) = v {
            values.insert(d[..7].to_string(), *v);
            dates.insert(d[..7].to_string(), d.clone());
        }
    }
    let running = p.days.keys().next_back().filter(|d| !ends_its_month(d)).map(|d| d[..7].to_string());
    if let Some(m) = &running {
        values.remove(m);
        dates.remove(m);
    }
    (values, dates, running)
}

pub fn format_rows(values: &BTreeMap<String, f64>, dates: &BTreeMap<String, String>, from: Option<&str>) -> String {
    let mut s = String::from("month    day             index\n");
    for (m, v) in values.iter().filter(|(m, _)| from.is_none_or(|f| m.as_str() >= f)) {
        let _ = writeln!(s, "{m:<8} {:<10} {v:>10.4}", dates.get(m).map_or("", String::as_str));
    }
    s
}

pub fn command(_repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    let from = match args {
        [] => None,
        [a] if a == "-h" || a == "--help" => {
            println!("{USAGE}");
            return Ok(0);
        }
        [a, v] if a == "--from" && !v.starts_with("--") => Some(v.clone()),
        _ => return Err(Usage("fa macro dollar takes only --from YYYY-MM".into())),
    };
    let bytes = crate::hostnet::get(URL, &[], PAUSE).map_err(Data)?;
    let read_time = crate::market::options::utc_stamp(crate::portfolio::harness::now_secs()).0;
    let sha = crate::portfolio::harness::sha256_hex(&bytes);
    let parsed = parse(&String::from_utf8_lossy(&bytes)).map_err(Data)?;
    let (values, dates, running) = month_end(&parsed);
    let day = |d: Option<&String>| d.cloned().unwrap_or_default();
    eprintln!("fa: H.10 broad dollar, read now from {URL}: {} bytes, release date {}", bytes.len(), parsed.released);
    eprintln!("fa: read time {read_time}; SHA-256 of the bytes {sha}; no copy is kept");
    eprintln!("fa: daily: {} rows, {} with no number, {} to {}", parsed.days.len(), parsed.days.values().filter(|v| v.is_none()).count(), day(parsed.days.keys().next()), day(parsed.days.keys().next_back()));
    eprintln!("fa: month-end: {}{}", span_line(&values), running.map_or(String::new(), |m| format!("; the running month {m} is left out")));
    eprintln!("fa: {CREDIT}");
    print!("{}", format_rows(&values, &dates, from.as_deref()));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form of the page as read on 2026-12-22 (title, unit sentence, header, rows with `th` and `td`), with made-up values.
    fn page(rows: &[(&str, &str)]) -> String {
        let mut base: Vec<(String, String)> = (9..=20).map(|d| (format!("{d}-JAN-06"), "100.0000".to_string())).collect();
        base.extend(rows.iter().map(|(d, v)| (d.to_string(), v.to_string())));
        let body: String = base.iter().map(|(d, v)| format!("<tr>\n<th id=\"r1\" headers=\"a1\">{d} </th>\n<td headers=\"a2 a1 r1\">            {v}      </td>\n</tr>\n")).collect();
        format!("<div class=\"dates\">Release Date: Monday, December 21, 2026     </div>\n<h5 class=\"tablehead\">{TITLE}   </h5>\n<span class=\"tableunit\">(Higher levels indicate\nU.S. dollar appreciation)</span>\n<table class=\"pubtables\"><thead><th scope=col>Date</th><th scope=col>Rate</th></thead>\n{body}</table>")
    }

    #[test]
    fn month_end_takes_the_last_number_names_a_missing_month_and_leaves_out_the_running_month() {
        // February: the last day is ND, so the value is the one before. March has no row. April ends on Friday the 28th.
        let p = parse(&page(&[("31-JAN-06", "101.5000"), ("27-FEB-06", "102.2500"), ("28-FEB-06", "ND"), ("28-APR-06", "99.0000"), ("1-MAY-06", "98.0000")])).unwrap();
        assert_eq!(p.released, "Monday, December 21, 2026");
        let (values, dates, running) = month_end(&p);
        assert_eq!(values.keys().map(String::as_str).collect::<Vec<_>>(), ["2006-01", "2006-02", "2006-04"]);
        assert_eq!((values["2006-01"], values["2006-02"], dates["2006-02"].as_str()), (101.5, 102.25, "2006-02-27"));
        assert_eq!(running.as_deref(), Some("2006-05"));
        assert_eq!(crate::market::commodity::missing_months(&values), ["2006-03"]);
        assert!(format_rows(&values, &dates, Some("2006-04")).ends_with("2006-04  2006-04-28    99.0000\n"));
        // A page that ends on the last weekday of a month keeps that month.
        let p = parse(&page(&[("28-APR-06", "99.0000")])).unwrap();
        assert_eq!(month_end(&p).2, None);
    }

    #[test]
    fn a_changed_form_or_unit_is_an_error() {
        assert_eq!(date_of("2-JAN-06").as_deref(), Some("2006-01-02"));
        assert_eq!(date_of("18-DEC-26").as_deref(), Some("2026-12-18"));
        assert_eq!(date_of("18-XXX-26"), None);
        let ok = page(&[]);
        assert!(parse(&ok).is_ok());
        assert!(parse("<html>Access Denied</html>").unwrap_err().contains("form of the page changed"));
        assert!(parse(&ok.replace("appreciation", "depreciation")).unwrap_err().contains("unit"));
        // A rebased index (January 2006 = 120) is not the series of R1.
        assert!(parse(&ok.replace("100.0000", "120.0000")).unwrap_err().contains("base of the index changed"));
        assert!(parse(&page(&[("31-JAN-06", "n.a.")])).unwrap_err().contains("not a number"));
        assert!(parse(&page(&[("3-JAN-06", "1.0")])).unwrap_err().contains("not in order"));
    }

    #[test]
    fn the_address_is_the_board_host_and_the_help_makes_no_request() {
        assert_eq!(crate::hostnet::group_of_url(URL), "federalreserve");
        assert!(!URL.contains("datadownload"));
        assert!(matches!(command(Path::new("/nonexistent"), &["--help".to_string()]), Ok(0)));
        assert!(matches!(command(Path::new("/nonexistent"), &["--bogus".to_string()]), Err(CmdError::Usage(_))));
    }
}
