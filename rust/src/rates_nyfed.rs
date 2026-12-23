//! `fa rates nyfed --from D --out FILE`: the history of the New York Fed reference rates (default EFFR and SOFR) in one
//! file, so that a reader of past values (for example "3 months ago") makes no request. ONE request for each rate for the
//! whole range. A day that the New York Fed did not publish has no row. The source note beside the file holds the address,
//! the read time, the SHA-256 of the bytes and the notices of the terms of use.

use crate::portfolio::harness::{now_secs, sha256_hex};
use crate::rates::{iso, save_cache, NyfedRow, Rates, Res};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const DEFAULT_RATES: [&str; 2] = ["EFFR", "SOFR"];

/// What one run wrote for one rate.
#[derive(Debug, serde::Serialize)]
pub struct NyfedSeries {
    pub rate: String,
    pub rows: usize,
    pub first: String,
    pub last: String,
}

/// The source note is `<FILE>.source.txt`.
pub fn note_path(out: &Path) -> PathBuf {
    let mut name = out.as_os_str().to_os_string();
    name.push(".source.txt");
    PathBuf::from(name)
}

/// `date,rate,type`: the date, the rate in percent as published, the name of the rate. Sorted by date, then name.
pub fn nyfed_csv(rows: &[(i64, String, f64)]) -> String {
    let mut sorted: Vec<&(i64, String, f64)> = rows.iter().collect();
    sorted.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut s = String::from("date,rate,type\n");
    for (day, kind, value) in sorted {
        // `value` is a decimal with 6 places, so the percent has at most 4 places.
        let _ = writeln!(s, "{},{},{kind}", iso(*day), (value * 1e6).round() / 1e4);
    }
    s
}

/// The notices that the terms of use ask for (newyorkfed.org/privacy/termsofuse, read 2026-12-23).
fn notices(names: &str, year: &str) -> String {
    format!(
        "(c) {year} Federal Reserve Bank of New York. Content from the New York Fed subject to the Terms of Use at newyorkfed.org.\n\
         The {names} data is subject to the Terms of Use posted at newyorkfed.org. The New York Fed is not responsible for publication of the {names} data by FinancialAnalysis, does not sanction or endorse any particular republication, and has no liability for your use.\n\
         SOFR data: calculated using data provided under a license granted to the New York Fed by DTCC Solutions LLC, an affiliate of The Depository Trust & Clearing Corporation. Solutions, its affiliates, and third parties from which they obtained data have no liability for the content of this material.\n"
    )
}

impl Rates {
    /// Read `rates` from `from` to `to` (both included) and write `out` and its source note. A failure of one rate writes
    /// no file.
    pub fn write_nyfed(&mut self, rates: &[&str], from: i64, to: i64, out: &Path) -> Res<Vec<NyfedSeries>> {
        if to < from {
            return Err(format!("--to {} is before --from {}", iso(to), iso(from)));
        }
        let mut all = Vec::new();
        let mut counts = Vec::new();
        let mut note = String::from("Federal Reserve Bank of New York, Markets Data API, reference rates. Columns: date, rate (percent), type.\nA day with no published rate has no row.\n\n");
        let mut read_time = String::new();
        for name in rates {
            let name = name.to_uppercase();
            let (url, text) = self.nyfed_text(&name, from, to)?;
            read_time = crate::market::options::utc_stamp(now_secs()).0;
            let rows: Vec<NyfedRow> = crate::rates::parse_nyfed_json(&text)?.into_iter().filter(|r| r.day >= from && r.day <= to).collect();
            let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
                return Err(format!("the New York Fed gave no {name} row from {} to {}; no file is written", iso(from), iso(to)));
            };
            let _ = writeln!(note, "{name}: {url}\n  read {read_time}; {} bytes; SHA-256 {}; {} rows, {} to {}", text.len(), sha256_hex(text.as_bytes()), rows.len(), iso(first.day), iso(last.day));
            counts.push(NyfedSeries { rate: name.clone(), rows: rows.len(), first: iso(first.day), last: iso(last.day) });
            all.extend(rows.into_iter().map(|r| (r.day, name.clone(), r.value)));
        }
        let names: Vec<&str> = counts.iter().map(|c| c.rate.as_str()).collect();
        note.push('\n');
        note.push_str(&notices(&names.join(" and "), read_time.get(..4).unwrap_or("")));
        // The note first: a stored data file is never without its source note. If the data write fails, the note goes.
        save_cache(&note_path(out), &note)?;
        if let Err(e) = save_cache(out, &nyfed_csv(&all)) {
            let _ = std::fs::remove_file(note_path(out));
            return Err(e);
        }
        Ok(counts)
    }
}
