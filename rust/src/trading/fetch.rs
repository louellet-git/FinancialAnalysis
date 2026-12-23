//! The format of the CSV cache files of the bars, and the merge of new rows into them.
//!
//! `fa trade fetch` gets no bars since 2026-12-23: its only source was Yahoo (`mapcheck::http::YAHOO_STOP`). The stored
//! files stay as they are and `data.rs` reads them. The Alpaca intraday bars (`market/intraday.rs`) use this format.
//!
//! - One file for each symbol and interval: `SPY_1d.csv`, `_VIX_1h.csv`. A `^` in the symbol is `_`.
//! - Header `Date,open,high,low,close,volume` (daily) or `Datetime,...` (intraday). The time is
//!   New York wall time with the offset of that day: `2026-11-18 15:30:00-05:00`. A daily bar is at
//!   00:00.
//! - Merge: the fresh rows and the cached rows go together. At the same time, the fresh row
//!   replaces the cached row. The file never loses a row.

use super::calendar::{iso, ny_offset, offset_text};
use super::data::{parse_stamp, Interval};
use mapcheck::http::YAHOO_STOP;
use std::collections::BTreeMap;

/// One cache row: the UTC second (the key) and the text of the CSV line.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub utc: i64,
    pub line: String,
}

/// A price as Python writes a float: `3.0`, `730.2000122070312`.
///
/// Python and Rust both print the shortest text that reads back as the same number. When two texts
/// of 16 or 17 digits are equally short, Python takes the one that is nearest to the exact value, and
/// on a tie the even digit (`136.60000610351562`); Rust can take the other one. So for 16 digits or
/// more the digits come from the correctly rounded exponent form.
fn price(x: f64) -> String {
    let short = format!("{x:?}");
    let a = x.abs();
    if !(1e-4..1e16).contains(&a) {
        return short;
    }
    let digits = short.trim_start_matches('-').chars().filter(|c| c.is_ascii_digit()).collect::<String>();
    let n = digits.trim_start_matches('0').trim_end_matches('0').len();
    if n < 16 {
        return short;
    }
    let sci = format!("{:.*e}", n - 1, x.abs()); // d.ddddde[-]x
    let (mant, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent number");
    if sci.parse::<f64>().ok() != Some(a) {
        return short;
    }
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let body = if exp >= 0 {
        let int_len = exp as usize + 1;
        if digits.len() <= int_len {
            format!("{digits}{}.0", "0".repeat(int_len - digits.len()))
        } else {
            format!("{}.{}", &digits[..int_len], &digits[int_len..])
        }
    } else {
        format!("0.{}{digits}", "0".repeat((-exp - 1) as usize))
    };
    if x < 0.0 {
        format!("-{body}")
    } else {
        body
    }
}

/// A volume as pandas writes an integer column: `1003200`.
fn volume(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x:?}")
    }
}

/// The cache line of one intraday bar that starts at the UTC second `utc`: the New York time with its offset,
/// then open, high, low, close, volume (the text of the stored files). The Alpaca intraday bars use it.
pub(crate) fn cache_line(utc: i64, o: f64, h: f64, l: f64, c: f64, v: f64) -> String {
    let off = ny_offset(utc);
    let local = utc + off;
    let (day, secs) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    format!("{} {:02}:{:02}:{:02}{},{},{},{},{},{}", iso(day as i32), secs / 3600, secs % 3600 / 60, secs % 60, offset_text(off), price(o), price(h), price(l), price(c), volume(v))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MergeStats {
    pub before: usize,
    pub after: usize,
    /// Rows that the cache did not have.
    pub added: usize,
    /// Rows that the cache had with other numbers (the fresh row replaced them).
    pub changed: usize,
}

fn header(interval: Interval) -> &'static str {
    if interval == Interval::Daily {
        "Date,open,high,low,close,volume"
    } else {
        "Datetime,open,high,low,close,volume"
    }
}

/// Merge the fresh rows into the text of a cache file. Returns the new text.
pub fn merge(existing: Option<&str>, fresh: &[Row], interval: Interval) -> Result<(String, MergeStats), String> {
    let mut head = header(interval).to_string();
    let mut rows: BTreeMap<i64, String> = BTreeMap::new();
    if let Some(text) = existing {
        let mut lines = text.lines();
        if let Some(h) = lines.next() {
            head = h.to_string();
        }
        for (n, line) in lines.enumerate() {
            if line.is_empty() {
                continue;
            }
            let utc = parse_stamp(line.split(',').next().unwrap_or("")).map_err(|e| format!("cache line {}: {e}", n + 2))?.2;
            rows.insert(utc, line.to_string());
        }
    }
    let mut stats = MergeStats { before: rows.len(), ..Default::default() };
    for r in fresh {
        match rows.insert(r.utc, r.line.clone()) {
            None => stats.added += 1,
            Some(old) if old != r.line => stats.changed += 1,
            Some(_) => {}
        }
    }
    stats.after = rows.len();
    let mut out = head;
    out.push('\n');
    for line in rows.values() {
        out.push_str(line);
        out.push('\n');
    }
    Ok((out, stats))
}

/// What `fa trade fetch` says.
pub fn stop_message() -> String {
    format!("fa trade fetch gets no data: {YAHOO_STOP}. No new SPY or QQQ bars (daily, hourly, 5-minute) and no new ^VIX, ^VXN, ^VIX1D or ^IRX. The backtests read the stored bars")
}

/// `fa trade fetch`: it stops with one message and exit code 1. The options of earlier versions have no effect.
pub fn command(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{}", stop_message());
        return 0;
    }
    eprintln!("fa: {}", stop_message());
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::calendar::days_from_civil;

    #[test]
    fn the_command_stops_with_one_message() {
        let e = stop_message();
        assert!(e.contains("the terms of Yahoo") && e.contains("^VIX1D") && e.contains("stored bars"), "{e}");
        assert_eq!((command(&["--symbol".into(), "SPY".into()]), command(&["--help".into()])), (1, 0));
    }

    #[test]
    fn hourly_rows_follow_the_cache_format() {
        // The Friday before the end of daylight saving time (2026-10-30, EDT) and the Monday after (2026-11-02, EST).
        let t = |d: (i32, u32, u32), h: i64, m: i64, off: i64| days_from_civil(d.0, d.1, d.2) as i64 * 86_400 + h * 3600 + m * 60 - off;
        let (friday, monday) = (t((2026, 10, 30), 15, 30, -14_400), t((2026, 11, 2), 9, 30, -18_000));
        let lines = [cache_line(friday, 3.0, 3.0, 3.0, 3.125, 200.0), cache_line(monday, 5.0, 5.0, 5.0, 5.0, 300.0)];
        assert_eq!(lines, ["2026-10-30 15:30:00-04:00,3.0,3.0,3.0,3.125,200", "2026-11-02 09:30:00-05:00,5.0,5.0,5.0,5.0,300"]);
        // The line parses with the reader of the backtester and gives the same instant.
        assert_eq!(parse_stamp(lines[1].split(',').next().unwrap()).unwrap().2, monday);
    }

    #[test]
    fn merge_replaces_the_same_time_and_never_loses_a_row() {
        let old = "Datetime,open,high,low,close,volume\n\
                   2026-11-16 09:30:00-05:00,1.0,1.0,1.0,1.0,1\n\
                   2026-11-17 09:30:00-05:00,2.0,2.0,2.0,2.0,2\n";
        let mk = |t: &str, x: &str| {
            let line = format!("{t},{x},{x},{x},{x},5");
            Row { utc: parse_stamp(t).unwrap().2, line }
        };
        let fresh = [mk("2026-11-17 09:30:00-05:00", "2.5"), mk("2026-11-18 09:30:00-05:00", "3.0"), mk("2026-11-16 09:30:00-05:00", "1.0")];
        let (text, st) = merge(Some(old), &fresh, Interval::Hourly).unwrap();
        // One row is new, one changed. The third has other volume text, so it counts as changed too.
        assert_eq!((st.before, st.after, st.added, st.changed), (2, 3, 1, 2));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Datetime,open,high,low,close,volume");
        assert_eq!(lines[2], "2026-11-17 09:30:00-05:00,2.5,2.5,2.5,2.5,5");
        assert_eq!(lines[3], "2026-11-18 09:30:00-05:00,3.0,3.0,3.0,3.0,5");
        // Fresh rows alone (no file yet): header by interval. An empty reply keeps the old rows.
        let (t2, _) = merge(None, &fresh, Interval::Daily).unwrap();
        assert!(t2.starts_with("Date,open"));
        let (t3, s3) = merge(Some(old), &[], Interval::Hourly).unwrap();
        assert_eq!((t3.as_str(), s3.after), (old, 2));
        // The rows in the order of time, also across the change of the offset.
        let w = "Date,open,high,low,close,volume\n2026-10-30 00:00:00-04:00,1.0,1.0,1.0,1.0,1\n";
        let f = Row { utc: parse_stamp("2026-11-02 00:00:00-05:00").unwrap().2, line: "2026-11-02 00:00:00-05:00,2.0,2.0,2.0,2.0,2".into() };
        let (t4, _) = merge(Some(w), &[f], Interval::Daily).unwrap();
        assert_eq!(t4.lines().count(), 3);
        assert!(t4.lines().nth(2).unwrap().starts_with("2026-11-02"));
    }

    #[test]
    fn prices_are_written_like_python_floats() {
        // Both texts read back as the same number; Python writes the first one (the even digit on a tie).
        for (x, want) in [
            (136.60000610351563, "136.60000610351562"),
            (730.2000122070313, "730.2000122070312"),
            (135.22000122070313, "135.22000122070312"),
            (4.138000011444092, "4.138000011444092"),
            (43.96875, "43.96875"),
            (3.0, "3.0"),
            (0.0, "0.0"),
            (0.05, "0.05"),
            (-1.5, "-1.5"),
            (471.3299865722656, "471.3299865722656"),
        ] {
            assert_eq!(price(x), want);
            assert_eq!(price(x).parse::<f64>().unwrap(), x);
        }
    }
}
