//! Cross-check of the futures data against a second file.
//!
//! VIX futures: the settlement file of one date against the history file of each contract
//! (two files of Cboe).
//!
//! The second check (the 30-day fed funds future of the current month against the average EFFR)
//! stopped on 2026-12-23: its price came from Yahoo (`mapcheck::http::YAHOO_STOP`). There is no
//! price source for the CME contracts.

use super::facts::{self, Contract};
use super::{cboe, last_weekday_before_today, Result};
use crate::CheckResult;
use mapcheck::dates;
use std::path::Path;

/// Settlement prices in the two Cboe files are given to 4 digits.
const VX_TOLERANCE: f64 = 0.005;

/// Mismatches as `CheckResult` keeps them: (label, ours, theirs).
type Mismatches = Vec<(String, f64, f64)>;

/// One date of the VX check, without file access. Each monthly contract of the daily file is
/// compared with the settle of the same date in its history file. `history` gives the rows of
/// a contract for the expiry of the daily file; a "not found" error leaves the contract out
/// (it is not counted in `compared`). Gives (compared, mismatches).
fn compare_vx(
    day: i64,
    settles: &[cboe::Settle],
    history: &dyn Fn(&Contract, i64) -> Result<Vec<cboe::HistoryRow>>,
) -> Result<(u32, Mismatches)> {
    let vx = facts::root_or_error("VX")?;
    let mut compared = 0;
    let mut mismatches = Vec::new();
    for s in settles.iter().filter(|s| s.is_monthly()) {
        let expiry = dates::parse(&s.expiry).ok_or("bad expiry")?;
        let civil = dates::format(expiry);
        let contract = Contract { root: vx, month: civil[5..7].parse().map_err(|_| "bad expiry")?, year: civil[..4].parse().map_err(|_| "bad expiry")? };
        let rows = match history(&contract, expiry) {
            Ok(rows) => rows,
            Err(e) if super::is_not_found(&e) => continue,
            Err(e) => return Err(e),
        };
        if let Some(row) = rows.iter().find(|r| r.day == day) {
            compared += 1;
            if (row.settle - s.price).abs() > VX_TOLERANCE {
                mismatches.push((format!("{} {}", dates::format(day), s.symbol), s.price, row.settle));
            }
        }
    }
    Ok((compared, mismatches))
}

pub fn check_vx(repo: &Path, days: &[i64]) -> Result<CheckResult> {
    for &day in days {
        let settles = cboe::settlement(repo, day)?;
        let (compared, mismatches) =
            compare_vx(day, &settles, &|contract, expiry| cboe::history(repo, contract, Some(expiry), Some(day)).map(|(_, rows)| rows))?;
        if compared > 0 {
            return Ok(CheckResult {
                check: format!("VX settlement of {}: Cboe daily file against Cboe contract history files (tolerance {VX_TOLERANCE} points)", dates::format(day)),
                fred_series: "Cboe history file of each monthly VX contract".into(),
                compared,
                mismatches,
            });
        }
    }
    Err("VX check: no date had a row in both Cboe files".into())
}

/// Run the checks. `date`: one day; without it the checks use the last weekdays before today.
pub fn run(repo: &Path, date: Option<&str>) -> Result<Vec<CheckResult>> {
    let days: Vec<i64> = match date {
        Some(d) => vec![crate::forwards::parse_date_arg(d)?.1],
        None => {
            let mut days = vec![last_weekday_before_today()];
            while days.len() < 5 {
                let mut d = days[days.len() - 1] - 1;
                while super::weekday(d) >= 5 {
                    d -= 1;
                }
                days.push(d);
            }
            days
        }
    };
    Ok(vec![check_vx(repo, &days)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- check_vx: the comparison of one date (compare_vx), with fixture files and no network ---

    const SETTLE_FILE: &str = "Product,Symbol,Expiration Date,Price\n\
        VX,VX/Z6,2026-12-16,22.6881\n\
        VX47/Z6,VX47/Z6,2026-12-02,22.0000\n\
        VX,VX/F7,2027-01-20,22.0000\n\
        VX,VX/G7,2027-02-17,21.5000\n\
        VX,VX/H7,2027-03-17,21.0040\n";
    const HISTORY_HEADER: &str = "Trade Date,Futures,Open,High,Low,Close,Settle,Change,Total Volume,EFP,Open Interest\n";

    /// A history file with one row, the trade date 2026-11-17.
    fn history_file(cell: &str, settle: f64) -> Vec<cboe::HistoryRow> {
        let text = format!("{HISTORY_HEADER}2026-11-17,{cell},0,0,0,0,{settle},0,0,0,0\n");
        cboe::parse_history(text.as_bytes()).unwrap()
    }

    /// The history of each contract by expiry. February 2027 has no file (as the store answers 404).
    fn fixture_history(contract: &Contract, expiry: i64) -> Result<Vec<cboe::HistoryRow>> {
        match dates::format(expiry).as_str() {
            "2026-12-16" => Ok(history_file("Z (Dec 2026)", 22.6881)), // agrees
            "2027-01-20" => Ok(history_file("F (Jan 2027)", 22.0060)), // 0.006 away: fails
            "2027-03-17" => Ok(history_file("H (Mar 2027)", 21.0000)), // 0.004 away: passes
            _ => Err(format!("HTTP 404 Not Found for {}", contract.code())),
        }
    }

    #[test]
    fn vx_compare_agrees_fails_and_skips() {
        let day = dates::parse("2026-11-17").unwrap();
        let settles = cboe::parse_settlement(SETTLE_FILE.as_bytes()).unwrap();
        let (compared, mismatches) = compare_vx(day, &settles, &fixture_history).unwrap();
        // Dec (agrees), Jan (0.006), Mar (0.004) are compared. The weekly contract is not a monthly one.
        // Feb has no history file: it is left out and is not in `compared`.
        assert_eq!(compared, 3);
        assert_eq!(mismatches.len(), 1);
        let (label, ours, theirs) = &mismatches[0];
        assert_eq!(label, "2026-11-17 VX/F7");
        assert_eq!((*ours, *theirs), (22.0, 22.006));
    }

    #[test]
    fn vx_compare_other_cases() {
        let day = dates::parse("2026-11-17").unwrap();
        let only_dec = cboe::parse_settlement("Product,Symbol,Expiration Date,Price\nVX,VX/Z6,2026-12-16,22.6881\n".as_bytes()).unwrap();
        // A history file with no row of the date: nothing to compare.
        let other_day = dates::parse("2026-11-16").unwrap();
        assert_eq!(compare_vx(other_day, &only_dec, &fixture_history).unwrap(), (0, vec![]));
        // An agreeing contract gives no mismatch.
        assert_eq!(compare_vx(day, &only_dec, &fixture_history).unwrap(), (1, vec![]));
        // An error that is not "not found" stops the check.
        let broken = |_: &Contract, _: i64| -> Result<Vec<cboe::HistoryRow>> { Err("HTTP 500 Server Error".into()) };
        assert!(compare_vx(day, &only_dec, &broken).unwrap_err().contains("500"));
        // A daily file with no monthly contract compares nothing.
        assert_eq!(compare_vx(day, &[], &fixture_history).unwrap(), (0, vec![]));
    }
}
