//! Futures data from free public sources.
//!
//! Sources: Cboe (VIX futures settlement files), CFTC (Commitments of Traders) and the
//! Atlanta Fed Market Probability Tracker. Each value has a date, a source, a URL and a
//! price type. Rates are decimals (0.0507 = 5.07%). Prices stay in the units of the exchange.
//!
//! CME and CBOT contracts have no price source since 2026-12-23 (`mapcheck::http::YAHOO_STOP`):
//! `quote`, `history` and `curve` stop for their roots.

pub mod cboe;
pub mod cftc;
pub mod check;
pub mod cli;
pub mod facts;
pub mod mpt;

use mapcheck::dates;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub type Result<T> = std::result::Result<T, String>;

pub const USER_AGENT: &str = "FinancialAnalysis fa (personal research)";
/// Seconds between two requests to one host.
const DELAY_SECONDS: f64 = 0.5;

/// One value of one date.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Observation {
    pub date: String,
    pub price: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_interest: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Series {
    pub symbol: String,
    pub name: String,
    pub source: String,
    pub url: String,
    pub price_type: String,
    pub time_zone: String,
    /// The caveats that the caller must see.
    pub note: String,
    pub observations: Vec<Observation>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CurvePoint {
    pub contract: String,
    /// The date of a daily value, or the time (UTC) of a last trade.
    pub as_of: String,
    pub price_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiry: Option<String>,
    pub price: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Curve {
    pub root: String,
    pub name: String,
    pub date: String,
    pub requested_date: String,
    pub source: String,
    pub url: String,
    pub price_type: String,
    pub note: String,
    pub points: Vec<CurvePoint>,
}

/// The weekday of a day number: 0 = Monday ... 6 = Sunday. (1970-01-01 was a Thursday.)
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// The last weekday before today. A holiday is not known here.
pub fn last_weekday_before_today() -> i64 {
    let mut day = dates::today() - 1;
    while weekday(day) >= 5 {
        day -= 1;
    }
    day
}

pub fn cache_dir(repo: &Path) -> PathBuf {
    repo.join("data").join("raw").join("futures")
}

/// One GET request. It goes through the queue of its host (`hostnet`) with a pause of 0.5 seconds.
pub fn download(url: &str) -> Result<Vec<u8>> {
    crate::hostnet::get(url, &[], DELAY_SECONDS)
}

/// Ignore the age of the cache files for one run: a file that parses is still used when `enough` says that it holds
/// what the caller needs, but an old-by-the-clock file is asked again (`fa sync` has decided that the data is old).
pub fn ignore_cache_age(on: bool) {
    IGNORE_AGE.store(on, std::sync::atomic::Ordering::SeqCst);
}

static IGNORE_AGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn age(path: &Path) -> Option<Duration> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok())
}

/// The value of `url`, from the cache file or from the network.
/// - A cache file is used when it parses and it is younger than `max_age`, or when
///   `enough` says that it holds what the caller needs (old days do not change).
/// - A new file goes to the cache only after it parses.
/// - If the download or the parse fails and an old file parses, the old file is used and a
///   warning goes to stderr.
pub fn load<T>(
    repo: &Path,
    file: &str,
    url: &str,
    max_age: Duration,
    parse: impl Fn(&[u8]) -> Result<T>,
    enough: impl Fn(&T) -> bool,
) -> Result<T> {
    let path = cache_dir(repo).join(file);
    let old = std::fs::read(&path).ok().and_then(|bytes| parse(&bytes).ok());
    if crate::cache_only() {
        return old.ok_or_else(|| crate::cache_only::missing(&path, "fa sync --only futures"));
    }
    if let Some(value) = old.as_ref() {
        if (age(&path).is_some_and(|a| a < max_age) && !IGNORE_AGE.load(std::sync::atomic::Ordering::SeqCst)) || enough(value) {
            return Ok(old.unwrap());
        }
    }
    let fetched = download(url).and_then(|bytes| parse(&bytes).map(|v| (bytes, v)));
    match fetched {
        Ok((bytes, value)) => {
            let dir = path.parent().expect("cache path has a parent");
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
            std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(value)
        }
        Err(e) => match old {
            Some(value) => {
                eprintln!("fa: download failed ({e}); using the old file {}", path.display());
                Ok(value)
            }
            None => Err(e),
        },
    }
}

pub fn text(bytes: &[u8], what: &str) -> Result<String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| format!("{what} is not UTF-8 text"))
}

/// Read a number from text. Rejects NaN and infinity.
pub fn number(field: &str, what: &str) -> Result<f64> {
    let v: f64 = field.trim().parse().map_err(|_| format!("{what}: bad number '{field}'"))?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what}: '{field}' is not finite"))
    }
}

/// A short HTTP-status check for the callers that skip a missing contract.
pub fn is_not_found(error: &str) -> bool {
    error.starts_with("HTTP 404 ")
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

use crate::forwards::parse_date_arg;
use facts::Symbol;

/// What `quote`, `history` and `curve` say for a CME or CBOT root.
fn no_source(root: &str) -> String {
    format!("no price source for {root}: {}. Only VX (Cboe) has futures prices; `fa futures positions` and `policy-path` work", mapcheck::http::YAHOO_STOP)
}

fn series_for(repo: &Path, symbol: &Symbol, start: i64, end: i64, latest: bool) -> Result<Series> {
    match symbol {
        Symbol::Continuous(r) if r.root == "VX" => Err("VX needs a contract, for example VXZ26 (the curve of one date: fa futures curve VX)".into()),
        Symbol::Contract(c) if c.root.root == "VX" => cboe::series(repo, c, start, end, latest),
        Symbol::Continuous(r) => Err(no_source(r.root)),
        Symbol::Contract(c) => Err(no_source(c.root.root)),
    }
}

/// The last daily value on or before `date` (default: today).
pub fn quote(repo: &Path, symbol: &str, date: Option<&str>) -> Result<Series> {
    let (_, day) = parse_date_arg(date.unwrap_or("today"))?;
    series_for(repo, &facts::parse_symbol(symbol)?, 0, day, true)
}

pub fn history(repo: &Path, symbol: &str, start: &str, end: Option<&str>) -> Result<Series> {
    let (_, from) = parse_date_arg(start)?;
    let (_, to) = parse_date_arg(end.unwrap_or("today"))?;
    if to < from {
        return Err("--end is before --start".into());
    }
    series_for(repo, &facts::parse_symbol(symbol)?, from, to, false)
}

/// All listed contracts of one root on one date (VX only). Without a date: the last day that Cboe has.
pub fn curve(repo: &Path, root: &str, date: Option<&str>) -> Result<Curve> {
    let root = facts::root_or_error(root)?;
    if root.root != "VX" {
        return Err(no_source(root.root));
    }
    if let Some(d) = date {
        let (text, day) = parse_date_arg(d)?;
        return cboe::curve(repo, &text, day);
    }
    let mut last = String::new();
    for back in 0..7 {
        match cboe::curve(repo, "latest", dates::today() - 1 - back) {
            Ok(c) => return Ok(c),
            Err(e) if e.starts_with("Cboe has no VX settlement") => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_with_the_switch_on_uses_the_file_or_names_it() {
        let repo = std::env::temp_dir().join(format!("fa-futures-cache-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        mapcheck::http::set_cache_only_for_thread(Some(true));
        let parse = |b: &[u8]| text(b, "t");
        let miss = load(&repo, "x.json", "https://example.invalid/x", Duration::from_secs(1), parse, |_| false);
        assert!(!cache_dir(&repo).exists(), "no file and no folder is written");
        std::fs::create_dir_all(cache_dir(&repo)).unwrap();
        std::fs::write(cache_dir(&repo).join("x.json"), "old text").unwrap();
        // The file is older than max_age and `enough` is false: with the switch off this would be a request.
        let hit = load(&repo, "x.json", "https://example.invalid/x", Duration::ZERO, parse, |_| false);
        mapcheck::http::set_cache_only_for_thread(None);
        let _ = std::fs::remove_dir_all(&repo);
        let e = miss.unwrap_err();
        assert!(e.contains("x.json") && e.contains("`fa sync --only futures`"), "{e}");
        assert_eq!(hit.unwrap(), "old text");
    }

    #[test]
    fn a_cme_root_stops_with_one_message() {
        let none = Path::new("/nonexistent");
        for e in [quote(none, "ESZ26", None).unwrap_err(), history(none, "ZQ", "2026-11-01", None).unwrap_err(), curve(none, "SR3", None).unwrap_err()] {
            assert!(e.contains("no price source for") && e.contains("the terms of Yahoo"), "{e}");
        }
        assert!(quote(none, "VX", None).unwrap_err().contains("needs a contract"));
    }

    #[test]
    fn weekdays() {
        assert_eq!(weekday(dates::parse("2026-11-19").unwrap()), 3); // Thursday
        assert_eq!(weekday(dates::parse("2026-11-21").unwrap()), 5);
    }

    #[test]
    fn number_rejects_bad_input() {
        assert_eq!(number(" 4.5 ", "x").unwrap(), 4.5);
        assert!(number("abc", "x").is_err());
        assert!(number("NaN", "x").is_err());
        assert!(number("inf", "x").is_err());
    }
}
