//! Cash distributions of a fund (ex-date, amount per share), for the price total return of `fa fund attribution`.
//!
//! No source gives new rows since 2026-12-23: the only one was Yahoo (`mapcheck::http::YAHOO_STOP`). The stored file
//! `DIR/TICKER/distributions.json` stays as it is, with its record (source, date of the request, address). Its rows have
//! the ex-date and the amount, not the pay date. `fa fund distributions TICKER` says that it stops.

use mapcheck::http::YAHOO_STOP;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Distribution {
    pub ex_date: String,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub source: String,
    pub fetched: String,
    pub address: String,
    pub note: String,
    pub distributions: Vec<Distribution>,
}

pub fn path(cache: &Path, ticker: &str) -> PathBuf {
    cache.join(ticker).join("distributions.json")
}

pub fn read(cache: &Path, ticker: &str) -> Option<Record> {
    serde_json::from_str(&std::fs::read_to_string(path(cache, ticker)).ok()?).ok()
}

/// The sum of the distributions with an ex-date in (d0, d1] (after d0, up to and with d1).
/// The end of the last fiscal year that an N-CSR covers, by hand (the N-CSR is not read by the program). The distributions with an
/// ex-date after it cannot be checked against an N-CSR. URA: fiscal year end 2025-10-31 (set 2026-11-26).
pub fn ncsr_covered_to(ticker: &str) -> Option<&'static str> {
    match ticker {
        "URA" => Some("2025-10-31"),
        _ => None,
    }
}

/// The distributions with an ex-date after `covered_to`: these are "not cross-checked".
pub fn not_cross_checked<'a>(d: &'a [Distribution], covered_to: &str) -> Vec<&'a Distribution> {
    d.iter().filter(|x| x.ex_date.as_str() > covered_to).collect()
}

pub fn sum_between(d: &[Distribution], d0: &str, d1: &str) -> f64 {
    // `0.0 +` keeps an empty sum at +0.0 (the sum of nothing is -0.0 in Rust).
    0.0 + d.iter().filter(|x| x.ex_date.as_str() > d0 && x.ex_date.as_str() <= d1).map(|x| x.amount).sum::<f64>()
}

/// The price total return of a quarter: (close_end + distributions with an ex-date in (d0, d1]) / close_start - 1.
/// The distributions are not reinvested inside the quarter (a small second-order effect: the cash earns the fund return
/// from the ex-date to d1, about 0.1 pp or less for a yearly distribution of 1% to 2% and a move of 10% in the rest of the quarter).
pub fn total_return(close0: f64, close1: f64, dist: &[Distribution], d0: &str, d1: &str) -> f64 {
    (close1 + sum_between(dist, d0, d1)) / close0 - 1.0
}

pub const USAGE: &str = "fa fund distributions TICKER   stopped: no source; the stored data/raw/TICKER/distributions.json stays";

/// `fa fund distributions`: it stops with one message. No file is written.
pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return 0;
    }
    eprintln!("fa: {}", stop_message());
    1
}

/// What `fa fund distributions` says.
fn stop_message() -> String {
    format!("fa fund distributions gets no data: {YAHOO_STOP}. No new ex-date or amount of any fund; `fa fund attribution` reads the stored distributions.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(date: &str, amount: f64) -> Distribution {
        Distribution { ex_date: date.into(), amount }
    }

    #[test]
    fn the_command_stops_with_one_message() {
        let e = stop_message();
        assert!(e.contains("the terms of Yahoo") && e.contains("stored distributions.json"), "{e}");
        assert_eq!((run(&["URA".into()]), run(&["--help".into()])), (1, 0));
    }

    #[test]
    fn total_return_counts_a_distribution_inside_the_quarter_only() {
        let dist = vec![d("2024-12-19", 0.5)];
        // Quarter 2024-09-30 to 2024-12-31 holds the ex-date: (30 + 0.5) / 31 - 1.
        let inside = total_return(31.0, 30.0, &dist, "2024-09-30", "2024-12-31");
        assert!((inside - (30.5 / 31.0 - 1.0)).abs() < 1e-12);
        // Quarter 2024-12-31 to 2025-03-31 does not: price return.
        let outside = total_return(30.0, 33.0, &dist, "2024-12-31", "2025-03-31");
        assert!((outside - 0.1).abs() < 1e-12);
        // The start date is out and the end date is in: (d0, d1].
        assert_eq!(sum_between(&dist, "2024-12-19", "2025-03-31"), 0.0);
        assert_eq!(sum_between(&dist, "2024-09-30", "2024-12-19"), 0.5);
    }

    #[test]
    fn a_distribution_after_the_last_ncsr_year_is_not_cross_checked() {
        let d = |e: &str| Distribution { ex_date: e.into(), amount: 1.0 };
        let v = vec![d("2024-12-20"), d("2025-10-31"), d("2025-12-19")];
        let late = not_cross_checked(&v, "2025-10-31");
        assert_eq!(late.len(), 1);
        assert_eq!(late[0].ex_date, "2025-12-19");
        assert_eq!(ncsr_covered_to("URA"), Some("2025-10-31"));
        assert_eq!(ncsr_covered_to("GLD"), None);
    }
}
