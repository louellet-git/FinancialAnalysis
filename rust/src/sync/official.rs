//! TB3MS and GS10 (monthly averages) from their original source, the H.15 release of the Federal Reserve Board
//! (`fa sync --only macro`, ticket T-20261121-fred-local). One request gives the whole history of the two series.
//!
//! Files in `<cache>/macro/official/`: `<ID>.csv` (`observation_date,<ID>`, percent), `h15.meta.json` (the last good
//! read: address, time, bytes, SHA-256) and `revisions.log` (each old value that the Board changed).
//!
//! The rules:
//!
//! - The answer must have each series: its column, the unit, each month from the first month of the series (in order, no
//!   hole), and each month that the file has. If one series fails, no file changes.
//! - A value that the Board changed goes into the file. The run names it and `revisions.log` keeps the old value.
//! - A month is asked from the first day of the next month. It is late after day 8. A late month is a failure.
//! - The age comes from these rules, not from the time of a file (a new clone gives each file a new time).
//!
//! The Board removes the package of `H15_URL` on 2027-03-31: change the reader before that date
//! (`docs/traps/2026-12-23-macro-series-sources.md`).

use super::exec::Status;
use super::fresh::State;
use crate::portfolio::harness::{now_secs, sha256_hex, utc_stamp};
use crate::rates;
use mapcheck::dates;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The preformatted package "Monthly Averages" of H.15, all observations.
pub const H15_URL: &str = "https://www.federalreserve.gov/datadownload/Output.aspx?rel=H15&series=d7e27b7b09a3a7feae95b9c61781fcd8&lastobs=&from=&to=&filetype=csv&label=include&layout=seriescolumn&type=package";

/// The series: the id of the file, the column of the package, the first month.
const SERIES: [(&str, &str, &str); 2] = [
    // The 3-month Treasury bill, secondary market, discount basis.
    ("TB3MS", "H15/H15/RIFSGFSM03_N.M", "1934-01"),
    // The 10-year Treasury constant maturity yield.
    ("GS10", "H15/H15/RIFLGFCY10_N.M", "1953-04"),
];

/// A month that is not there after this day of the next month is late.
const LATE_AFTER: u32 = 8;

/// The rows of a series: (month `YYYY-MM`, the value as the Board writes it).
type Rows = Vec<(String, String)>;

fn dir(cache: &Path) -> PathBuf {
    cache.join("macro").join("official")
}

fn csv_path(cache: &Path, id: &str) -> PathBuf {
    dir(cache).join(format!("{id}.csv"))
}

/// `YYYY-MM` as a count of months.
fn month_index(text: &str) -> Option<i64> {
    let (y, m) = text.split_once('-')?;
    let (y, m) = (y.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    (1..=12).contains(&m).then_some(y * 12 + m - 1)
}

fn month_text(index: i64) -> String {
    format!("{:04}-{:02}", index.div_euclid(12), index.rem_euclid(12) + 1)
}

/// The newest month that must be there on `today`, when a month must be there from day `from` of the next month.
fn newest_month(today: i64, from: u32) -> i64 {
    let text = dates::format(today);
    let day: u32 = text[8..].parse().unwrap_or(1);
    month_index(&text[..7]).unwrap_or(0) - if day >= from { 1 } else { 2 }
}

/// One column of an H.15 package in the series column layout.
fn parse_h15(text: &str, column: &str, first: &str) -> Result<Rows, String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(rates::split_csv_line);
    let (mut unit, mut at) = (Vec::new(), None);
    for cells in lines.by_ref() {
        match cells[0].trim() {
            "Unit:" => unit = cells,
            "Unique Identifier:" => at = cells.iter().position(|c| c.trim() == column),
            "Time Period" => break,
            _ => {}
        }
    }
    let at = at.ok_or_else(|| format!("H.15: no column {column}"))?;
    if unit.get(at).map(|u| u.trim()) != Some("Percent:_Per_Year") {
        return Err(format!("H.15: the unit of {column} is not percent a year"));
    }
    let start = month_index(first).unwrap_or(0);
    let mut out = Rows::new();
    for cells in lines {
        let head = cells[0].trim();
        let month = month_index(head).ok_or_else(|| format!("H.15: bad month '{head}'"))?;
        let value = cells.get(at).map_or("", |c| c.trim());
        // Before the first month of the series and after its newest month the column is empty.
        if value.is_empty() || value == "ND" {
            continue;
        }
        if !value.parse::<f64>().is_ok_and(f64::is_finite) {
            return Err(format!("H.15: '{value}' is not a number ({head})"));
        }
        // Each value is at the next month: this refuses a late start, a hole, a wrong order and a month two times.
        let next = start + out.len() as i64;
        if month != next {
            return Err(format!("H.15: {column} has {head} where {} must be", month_text(next)));
        }
        out.push((month_text(month), value.to_string()));
    }
    if out.is_empty() {
        return Err(format!("H.15: no value of {column}"));
    }
    Ok(out)
}

/// The rows of the file of a series; no rows when there is no file.
fn file_rows(cache: &Path, id: &str) -> Result<Rows, String> {
    let path = csv_path(cache, id);
    if !path.exists() {
        return Ok(Rows::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines();
    if lines.next() != Some(format!("observation_date,{id}").as_str()) {
        return Err(format!("{id}.csv: the header is not observation_date,{id}"));
    }
    lines
        .map(|l| l.split_once(',').and_then(|(d, v)| Some((d.get(..7)?.to_string(), v.to_string()))).ok_or_else(|| format!("{id}.csv: bad row '{l}'")))
        .collect()
}

/// The newest month that both files have (0 when a file is not there or not good).
fn last_month(cache: &Path) -> i64 {
    SERIES.iter().map(|(id, _, _)| file_rows(cache, id).ok().and_then(|r| month_index(&r.last()?.0)).unwrap_or(0)).min().unwrap_or(0)
}

/// Is the data set old? No request is made.
pub fn state(cache: &Path, today: i64) -> State {
    let record = std::fs::read_to_string(dir(cache).join("h15.meta.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let read = record.and_then(|v| v.get("day")?.as_str().map(str::to_string));
    let last = last_month(cache);
    let Some(read) = read.filter(|_| last > 0) else { return State::Missing };
    let due = newest_month(today, 1);
    // A month that is due and not late is asked one time a day.
    if last >= due || (read == dates::format(today) && last >= newest_month(today, LATE_AFTER + 1)) {
        State::Current(read)
    } else {
        State::Old { date: Some(read), why: format!("{} is due", month_text(due)) }
    }
}

/// Check the answer and write the files. Gives whether a series file changed, and the values that the Board changed.
fn store(cache: &Path, today: i64, text: &str) -> Result<(bool, Vec<String>), String> {
    let (mut files, mut revised, mut changed) = (Vec::new(), Vec::new(), false);
    // Check each series before the first write.
    for (id, column, first) in SERIES {
        let rows = parse_h15(text, column, first)?;
        let old = file_rows(cache, id)?;
        let new: BTreeMap<&str, &str> = rows.iter().map(|(m, v)| (m.as_str(), v.as_str())).collect();
        for (month, was) in &old {
            let now = new.get(month.as_str()).ok_or_else(|| format!("{id}: the file has {month} and the answer does not"))?;
            if was.parse::<f64>().ok() != now.parse::<f64>().ok() {
                revised.push(format!("{id} {month} {was} -> {now}"));
            }
        }
        if rows != old {
            changed = true;
            files.push((id, rows.iter().fold(format!("observation_date,{id}\n"), |s, (m, v)| s + m + "-01," + v + "\n")));
        }
    }
    let stamp = utc_stamp(now_secs());
    if !revised.is_empty() {
        // The old values first: they stay when a later write fails.
        let path = dir(cache).join("revisions.log");
        let log = if path.exists() { std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))? } else { String::new() };
        rates::save_cache(&path, &revised.iter().fold(log, |s, r| s + &stamp + " " + r + "\n"))?;
    }
    for (id, csv) in files {
        rates::save_cache(&csv_path(cache, id), &csv)?;
    }
    let record = json!({
        "source": "Board of Governors of the Federal Reserve System (H.15)", "address": H15_URL,
        "read_utc": stamp, "day": dates::format(today), "bytes": text.len(), "sha256": sha256_hex(text.as_bytes()),
    });
    rates::save_cache(&dir(cache).join("h15.meta.json"), &format!("{record:#}\n"))?;
    Ok((changed, revised))
}

/// One run: one request (`get`), the checks, the files. The status and the note of the run; an error when the request or a
/// check fails, or when a month is late.
pub fn run(cache: &Path, today: i64, get: impl FnOnce(&str) -> Result<String, String>) -> Result<(Status, String), String> {
    let (changed, revised) = store(cache, today, &get(H15_URL)?)?;
    let last = last_month(cache);
    let mut note = format!("TB3MS, GS10 to {}", month_text(last));
    if let Some(first) = revised.first() {
        note += &format!("; {} revised (revisions.log), first: {first}", revised.len());
    }
    let must = newest_month(today, LATE_AFTER + 1);
    if last < must {
        return Err(format!("late: no {} in {note}", month_text(must)));
    }
    let status = if changed {
        Status::Updated
    } else if last < newest_month(today, 1) {
        Status::NotYet
    } else {
        Status::Current
    };
    Ok((status, note))
}

#[cfg(test)]
#[path = "official_tests.rs"]
mod tests;
