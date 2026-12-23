//! Earnings dates: the past dates, the next date, the calendar cache and the check against the SEC filing list.
//!
//! Files (all under `data/raw`, not committed):
//!
//! | File | Content |
//! |---|---|
//! | `<T>/earnings_dates.json` | `past`: the report dates of the Nasdaq surprise table (the dates add up over the runs; the source shows the last 4 quarters). `next`: the next date from the calendar scan, with time of day, EPS forecast and number of estimates. |
//! | `<T>/sec_8k_earnings.json` | the forms 8-K with item 2.02 of the SEC filing list (made by `mapcheck fetch --submissions`) |
//! | `_calendar/earnings-<date>.json` | the Nasdaq earnings calendar of one date, all companies |
//!
//! Calendar cache rule: the file of a date is final when it was fetched after the date (the list of a past date does
//! not change). Else it is current when it was fetched today; a future date is asked again on a later day.
//! The calendar answers the date of a company only a few weeks ahead, so the scan covers a window of days.

use super::nasdaq_est::{self, calendar_url, CalendarRow, Client, SourceError};
use super::{parse_date, ticker_dir, write_atomic};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PastDate {
    pub date: String,
    pub fiscal_qtr_end: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextDate {
    pub date: String,
    pub time: String,
    pub fiscal_quarter: String,
    pub eps_forecast: Option<f64>,
    pub estimates: Option<f64>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DatesFile {
    pub ticker: String,
    pub updated: String,
    #[serde(default)]
    pub past: Vec<PastDate>,
    #[serde(default)]
    pub next: Option<NextDate>,
    /// The last calendar date that the scan covered when it set `next` (`None`: no scan yet).
    #[serde(default)]
    pub scanned_through: Option<String>,
}

pub fn dates_path(cache: &Path, ticker: &str) -> PathBuf {
    ticker_dir(cache, ticker).join("earnings_dates.json")
}

pub fn load_dates(cache: &Path, ticker: &str) -> Option<DatesFile> {
    let text = std::fs::read_to_string(dates_path(cache, ticker)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_dates(cache: &Path, f: &DatesFile) -> Result<(), String> {
    write_atomic(&dates_path(cache, &f.ticker), &serde_json::to_string_pretty(f).map_err(|e| e.to_string())?)
}

/// Add past report dates (a date that exists is replaced by the new row). Newest first.
pub fn add_past(cache: &Path, ticker: &str, today: &str, rows: &[PastDate]) -> Result<(), String> {
    let mut f = load_dates(cache, ticker).unwrap_or_else(|| DatesFile { ticker: ticker.to_uppercase(), ..Default::default() });
    for r in rows {
        f.past.retain(|p| p.date != r.date);
        f.past.push(r.clone());
    }
    f.past.sort_by(|a, b| b.date.cmp(&a.date));
    f.updated = today.to_string();
    save_dates(cache, &f)
}

/// Set the next date (or `None`: the scan found none) of a ticker.
pub fn set_next(cache: &Path, ticker: &str, today: &str, next: Option<NextDate>, scanned_through: &str) -> Result<(), String> {
    let mut f = load_dates(cache, ticker).unwrap_or_else(|| DatesFile { ticker: ticker.to_uppercase(), ..Default::default() });
    f.next = next;
    f.scanned_through = Some(scanned_through.to_string());
    f.updated = today.to_string();
    save_dates(cache, &f)
}

// ---------------------------------------------------------------- calendar cache

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalendarDay {
    pub date: String,
    pub fetched: String,
    pub source: String,
    pub rows: Vec<CalendarRow>,
}

pub fn calendar_path(cache: &Path, date: &str) -> PathBuf {
    cache.join("_calendar").join(format!("earnings-{date}.json"))
}

pub fn load_calendar_day(cache: &Path, date: &str) -> Option<CalendarDay> {
    let text = std::fs::read_to_string(calendar_path(cache, date)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Do we need no new request for this file? (ISO dates compare as text.)
pub fn calendar_is_current(date: &str, fetched: &str, today: &str) -> bool {
    fetched > date || fetched == today
}

/// A Saturday or a Sunday (the calendar has no rows on these days; the scan makes no request for them).
pub fn is_weekend(date: &str) -> bool {
    parse_date(date).is_none_or(|d| (d + 3).rem_euclid(7) >= 5)
}

fn date_plus(date: &str, n: i64) -> Option<String> {
    Some(mapcheck::dates::format(parse_date(date)? + n))
}

/// The dates of the scan: `days` calendar days from `from`, with no Saturday and no Sunday.
pub fn scan_dates(from: &str, days: i64) -> Vec<String> {
    (0..days).filter_map(|i| date_plus(from, i)).filter(|d| !is_weekend(d)).collect()
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ScanStats {
    pub days: usize,
    pub requests: usize,
    pub cached: usize,
    pub failed: Vec<(String, String)>,
    /// The date at which the scan stopped on a block (the dates after it are not scanned).
    pub stopped_at: Option<String>,
    pub rows: usize,
}

/// Get the calendar of each date that the cache does not have (or that it has no more current), and cache it.
/// A block stops the scan; the days before stay in the cache.
pub fn scan(cache: &Path, dates: &[String], today: &str, refresh: bool, client: &mut Client, progress: &dyn Fn(usize, &str, &str)) -> ScanStats {
    let mut st = ScanStats { days: dates.len(), ..Default::default() };
    for (i, date) in dates.iter().enumerate() {
        if let Some(day) = load_calendar_day(cache, date) {
            if !refresh && calendar_is_current(date, &day.fetched, today) {
                st.cached += 1;
                st.rows += day.rows.len();
                progress(i, date, "cached");
                continue;
            }
        }
        match nasdaq_est::fetch(client, &calendar_url(date), nasdaq_est::parse_calendar) {
            Ok(rows) => {
                st.rows += rows.len();
                progress(i, date, &format!("{} companies", rows.len()));
                let day = CalendarDay { date: date.clone(), fetched: today.to_string(), source: "nasdaq calendar/earnings".into(), rows };
                match serde_json::to_string_pretty(&day).map_err(|e| e.to_string()).and_then(|t| write_atomic(&calendar_path(cache, date), &t)) {
                    Ok(()) => {}
                    Err(e) => st.failed.push((date.clone(), e)),
                }
            }
            Err(SourceError::Blocked(why)) => {
                progress(i, date, &format!("BLOCKED {why}"));
                st.stopped_at = Some(date.clone());
                break;
            }
            Err(SourceError::Failed(why)) => {
                progress(i, date, &format!("FAILED {why}"));
                st.failed.push((date.clone(), why));
            }
        }
    }
    st.requests = client.requests;
    st
}

/// The next report of each symbol from the cached calendar days of `dates` (the first date of a symbol wins).
/// The key is the symbol of the site (`BRK.B`).
pub fn next_from_cache(cache: &Path, dates: &[String]) -> std::collections::HashMap<String, (String, CalendarRow)> {
    let mut out = std::collections::HashMap::new();
    for date in dates {
        let Some(day) = load_calendar_day(cache, date) else { continue };
        for r in day.rows {
            out.entry(nasdaq_est::symbol(&r.symbol)).or_insert_with(|| (date.clone(), r));
        }
    }
    out
}

/// The next report date of one ticker after a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct TickerNext {
    pub ticker: String,
    /// The calendar day and row, when the calendar has the ticker.
    pub calendar: Option<(String, CalendarRow)>,
    /// The date that was written: the calendar date, else the estimate from the past dates, else `None`.
    pub value: Option<NextDate>,
    /// `value` is an estimate (the calendar has no date).
    pub estimated: bool,
}

/// After a scan: find the next date of each ticker in the cached calendar days of `covered`, else estimate it from the
/// past dates, and write it into the file of the ticker (`earnings_dates.json`) when the scan covered at least one day.
/// `fa earnings calendar` and `fa sync` both call this function.
pub fn apply_calendar(cache: &Path, tickers: &[String], covered: &[String], from: &str, today: &str) -> Vec<TickerNext> {
    let next = next_from_cache(cache, covered);
    let through = covered.last().cloned().unwrap_or_else(|| from.to_string());
    let mut out = Vec::new();
    for t in tickers {
        let hit = next.get(&nasdaq_est::symbol(t)).cloned();
        let (value, estimated) = match &hit {
            Some((d, r)) => (Some(next_date_of(d, r)), false),
            None => {
                let e = estimate_next(&known_past_dates(cache, t), today);
                let estimated = e.is_some();
                (e, estimated)
            }
        };
        if !covered.is_empty() {
            let _ = set_next(cache, t, today, value.clone(), &through);
        }
        out.push(TickerNext { ticker: t.clone(), calendar: hit, value, estimated });
    }
    out
}

pub fn next_date_of(date: &str, r: &CalendarRow) -> NextDate {
    NextDate { date: date.to_string(), time: r.time.clone(), fiscal_quarter: r.fiscal_quarter.clone(), eps_forecast: r.eps_forecast, estimates: r.estimates, source: "nasdaq calendar".into() }
}

/// Half a fiscal quarter of 91 days. Two reports of two quarters are farther apart than this.
pub const HALF_QUARTER_DAYS: i64 = 45;

/// The calendar of the vendor reaches about 8 weeks ahead, so most companies have no date there yet. The estimate of
/// the next report date uses the past report dates, one report for each fiscal quarter:
/// 1. A release with a later release at most `HALF_QUARTER_DAYS` after it is not the report of the quarter.
/// 2. Each report gives an expected date: its date plus 364 days (the same weekday one year later).
/// 3. The report of an expected date is out when a release is at most `SAME_EVENT_DAYS` before it, or later.
/// 4. The result is the first expected date whose report is not out. A date before `today` is overdue: the result is
///    `today`, for at most `HALF_QUARTER_DAYS`; after that the next expected date counts.
///
/// It is `None` when the date is more than 100 days away (the past dates then miss the quarter). The estimate is a
/// guess: its `source` says so.
pub fn estimate_next(past: &[String], today: &str) -> Option<NextDate> {
    let now = parse_date(today)?;
    let days: Vec<i64> = past.iter().filter_map(|d| parse_date(d)).filter(|d| *d <= now).collect();
    let last = *days.iter().max()?;
    let expected = days
        .iter()
        .filter(|r| !days.iter().any(|later| later > *r && later - **r <= HALF_QUARTER_DAYS))
        .map(|r| r + 364)
        .filter(|e| *e > last + SAME_EVENT_DAYS && *e >= now - HALF_QUARTER_DAYS)
        .min()?;
    let date = expected.max(now);
    if date - now > 100 {
        return None;
    }
    Some(NextDate { date: mapcheck::dates::format(date), time: "-".into(), fiscal_quarter: String::new(), eps_forecast: None, estimates: None, source: ESTIMATE_SOURCE.into() })
}

pub const ESTIMATE_SOURCE: &str = "estimate: report date of a year ago + 364 days";

/// (days ahead, from, to): the 5% and 95% points of (real date - date of `estimate_next`), in days. Measured with
/// `fa earnings date-error` on the S&P 500 events before 2024, date kind `event`
/// (docs/research/earnings-date-error-2026-12-23.md). One report in ten falls outside.
pub const ESTIMATE_RANGE: [(i64, i64, i64); 4] = [(7, -8, 7), (14, -5, 7), (30, -5, 10), (60, -4, 12)];

/// The words for a date of `estimate_next`: it is calculated, and its 90% range. The range is that of the lead time
/// in `ESTIMATE_RANGE` that is nearest to the days from `today` to `date`; it does not start before `today`. A date
/// that is not after `today` is due or overdue: no range.
pub fn calculated_note(date: &str, today: &str) -> String {
    let range = parse_date(date).zip(parse_date(today)).and_then(|(d, now)| {
        if d <= now {
            return None;
        }
        let (_, lo, hi) = ESTIMATE_RANGE.iter().min_by_key(|(lead, _, _)| (lead - (d - now)).abs())?;
        Some(format!("{} to {}", mapcheck::dates::format((d + lo).max(now)), mapcheck::dates::format((d + hi).max(now))))
    });
    match range {
        Some(r) => format!("calculated, not announced; 90% range {r}"),
        None if parse_date(date).zip(parse_date(today)).is_some_and(|(d, now)| d <= now) => "calculated, not announced; due now or overdue".to_string(),
        None => "calculated, not announced".to_string(),
    }
}

/// The past report dates that the cache knows: the Nasdaq surprise dates and the SEC 8-K filing dates.
pub fn known_past_dates(cache: &Path, ticker: &str) -> Vec<String> {
    let mut out: Vec<String> = load_dates(cache, ticker).map(|f| f.past.into_iter().map(|p| p.date).collect()).unwrap_or_default();
    out.extend(load_sec(cache, ticker).unwrap_or_default().into_iter().map(|f| f.filed));
    out.sort();
    out.dedup();
    out
}

/// The next report date of a ticker: the file `earnings_dates.json` (a date of the calendar), else the cached
/// calendar days from `today` for 120 days, else the estimate of `estimate_next`.
pub fn resolve_next(cache: &Path, ticker: &str, today: &str) -> Option<NextDate> {
    let from_file = load_dates(cache, ticker).and_then(|d| d.next).filter(|n| n.date.as_str() >= today && n.source != ESTIMATE_SOURCE);
    from_file
        .or_else(|| next_from_cache(cache, &scan_dates(today, 120)).remove(&nasdaq_est::symbol(ticker)).map(|(d, r)| next_date_of(&d, &r)))
        .or_else(|| estimate_next(&known_past_dates(cache, ticker), today))
}

// ---------------------------------------------------------------- SEC check

#[derive(Debug, Clone, PartialEq)]
pub struct SecFiling {
    pub filed: String,
    pub report_date: String,
}

/// `<T>/sec_8k_earnings.json` (made by `mapcheck fetch --submissions T`), newest first. `None` when there is no file.
pub fn load_sec(cache: &Path, ticker: &str) -> Option<Vec<SecFiling>> {
    let text = std::fs::read_to_string(ticker_dir(cache, ticker).join("sec_8k_earnings.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let s = |r: &serde_json::Value, k: &str| r[k].as_str().unwrap_or("").to_string();
    let mut out: Vec<SecFiling> = v["filings"].as_array()?.iter().map(|r| SecFiling { filed: s(r, "filed"), report_date: s(r, "report_date") }).filter(|f| parse_date(&f.filed).is_some()).collect();
    out.sort_by(|a, b| b.filed.cmp(&a.filed));
    Some(out)
}

/// A row of the comparison of the two sources of past dates.
#[derive(Debug, Clone, PartialEq)]
pub struct DateRow {
    pub nasdaq: Option<String>,
    pub sec: Option<String>,
    /// Days between the two dates (the SEC date that is nearest to the Nasdaq date).
    pub days: Option<i64>,
    pub flag: Flag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Same,
    /// The two dates are more than the tolerance apart.
    Differs,
    /// Nasdaq has the date and the SEC list has no 8-K with item 2.02 near it.
    NasdaqOnly,
    /// The SEC list has a filing in the period of the Nasdaq dates and Nasdaq has no date near it.
    SecOnly,
}

/// Two dates that are this many days apart or less are the same event with two dates (a difference to report).
/// Dates that are farther apart are two different events.
pub const SAME_EVENT_DAYS: i64 = 10;

/// Compare the Nasdaq report dates with the SEC filings. For each Nasdaq date the nearest SEC date is the nearest of
/// `filed` and `reportDate` of any filing. A SEC filing from the first Nasdaq date on that no Nasdaq date is near
/// (within `SAME_EVENT_DAYS`) is `SecOnly` (an 8-K with item 2.02 can also be a pre-announcement).
/// `tolerance` is in days (1: a difference of 2 days or more is a difference).
pub fn compare_dates(nasdaq: &[String], sec: &[SecFiling], tolerance: i64) -> Vec<DateRow> {
    let day = |d: &str| parse_date(d);
    let sec_days: Vec<(i64, &SecFiling)> = sec.iter().filter_map(|f| day(&f.filed).map(|d| (d, f))).collect();
    let mut rows = Vec::new();
    let mut matched = vec![false; sec_days.len()];
    let mut nasdaq: Vec<&String> = nasdaq.iter().collect();
    nasdaq.sort();
    nasdaq.reverse();
    for n in &nasdaq {
        let Some(nd) = day(n) else { continue };
        let mut best: Option<(i64, usize, String)> = None;
        for (i, (fd, f)) in sec_days.iter().enumerate() {
            for (cand_day, cand_text) in [(Some(*fd), f.filed.clone()), (day(&f.report_date), f.report_date.clone())] {
                let Some(cd) = cand_day else { continue };
                let diff = (cd - nd).abs();
                if best.as_ref().is_none_or(|b| diff < b.0) {
                    best = Some((diff, i, cand_text));
                }
            }
        }
        match best {
            Some((diff, i, text)) if diff <= SAME_EVENT_DAYS => {
                matched[i] = true;
                rows.push(DateRow { nasdaq: Some((*n).clone()), sec: Some(text), days: Some(diff), flag: if diff <= tolerance { Flag::Same } else { Flag::Differs } });
            }
            _ => rows.push(DateRow { nasdaq: Some((*n).clone()), sec: None, days: None, flag: Flag::NasdaqOnly }),
        }
    }
    if let Some(first) = nasdaq.iter().filter_map(|n| day(n)).min() {
        for (i, (fd, f)) in sec_days.iter().enumerate() {
            if !matched[i] && *fd >= first - SAME_EVENT_DAYS {
                rows.push(DateRow { nasdaq: None, sec: Some(f.filed.clone()), days: None, flag: Flag::SecOnly });
            }
        }
    }
    rows.sort_by(|a, b| b.nasdaq.as_ref().or(b.sec.as_ref()).cmp(&a.nasdaq.as_ref().or(a.sec.as_ref())));
    rows
}

// ---------------------------------------------------------------- error of the calculated date (`fa earnings date-error`)

pub mod date_error {
    //! How wrong is the next earnings date that we calculate from the SEC 8-K item 2.02 dates?
    //! The command reads `sec_8k_earnings.json` and `company_facts.json[.gz]` of a cache. It makes no request.
    //!
    //! All the rules below were written before the first run of the command on the store.
    //!
    //! **The date of a report.** Two kinds. `event` (primary): the `report_date` of the 8-K when it is from 4 days
    //! before the filing date to the filing date, else the filing date. `filed`: the filing date (the input of
    //! `estimate_next` now). The method and the answer use the same kind. "Before today" is always the FILING date.
    //!
    //! **The quarter ends.** From the company facts: for each filing of form 10-Q, 10-K, 10-QT or 10-KT (no
    //! amendment), the latest end date of `Assets` (else `LiabilitiesAndStockholdersEquity`). Ends that are 14 days
    //! apart or less are one quarter (the first filing stays). The calendar is a period calendar, not an input of a
    //! model. A missing quarter between two ends is filled with the end + 91 days.
    //!
    //! **Cleaning (which 8-K is the report of a quarter).**
    //! 1. A report belongs to the latest quarter end before its date, when the date is at most 100 days after that
    //!    end and at most 1 day after the 10-Q or 10-K of that quarter (when one is known). Else it is an extra 8-K
    //!    ("outside a quarter window") and it is not an event.
    //! 2. Two or more 8-K in one window (a pre-announcement, a second release): the LAST one is the event.
    //! 3. An 8-K before the first known quarter end has no quarter: not an event.
    //! 4. A company (CIK) counts one time: the first of its tickers in the file.
    //!
    //! **Events that are not scored.** (a) No year of history: the event is less than 330 days after the first event
    //! of the company. (b) A broken history: no event in the 200 days before. (c) For one lead time only: the report
    //! of the quarter before is not filed before today (the "next report" of that day is a different one). A history
    //! with one missing quarter stays in (the count is shown).
    //!
    //! **Walk forward.** For each event E and each lead L of 60, 30, 14, 7 days, today = E - L, and a method gets
    //! only the 8-K (and the 10-Q and 10-K) with a filing date before today.
    //!
    //! **Methods.** `plus364`: `estimate_next` on all the filing dates (or event dates) before today, not cleaned by
    //! this module: as the program runs (`estimate_next` has its own rules; the first run had none). `year-lag`: end of the quarter to report + the lag (report - quarter end) of the same
    //! fiscal quarter one year before. `last-lag`: the same with the lag of the latest reported quarter. For the two
    //! lag methods: the end of a quarter that is not known yet is the end one year before + 1 year (the same month
    //! end when the last 4 ends are month ends, else + 364 days); a weekend goes to the nearest weekday; a date up to
    //! 30 days before today becomes today (overdue); an older one goes to the quarter after; a date more than 100
    //! days ahead is no result.
    //!
    //! **Error** = real date - calculated date, in days. Negative: the real date is EARLIER (the dangerous side).
    //! Quantiles are nearest-rank: the value at position ceil(p x n) of the sorted list.
    //!
    //! **Choice rule** (on events before 2024-01-01, lead 30, date kind `event`): among the methods with no result in
    //! 5% of the events or less, the smallest 90th percentile of the absolute error; then the smallest share with the
    //! real date more than 3 days earlier; on a full tie `plus364` stays. A different method replaces `plus364` only
    //! when it is better on the events before 2024 and on the events from 2024: a smaller 90th percentile at 30 days
    //! and a share "more than 3 days earlier" that is not larger.
    //!
    //! **The 90% range** of the output: the 5% and 95% points of the error of `plus364` on the events before 2024,
    //! date kind `event`, at the lead that is nearest to the days from today to the calculated date.

    use super::{estimate_next, is_weekend, load_sec};
    use crate::market::parse_date;
    use mapcheck::dates::format;
    use std::collections::{BTreeMap, HashSet};
    use std::path::Path;

    pub const LEADS: [i64; 4] = [60, 30, 14, 7];
    pub const METHODS: [&str; 3] = ["plus364", "year-lag", "last-lag"];
    pub const SPLIT_DATE: &str = "2024-01-01";

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind {
        Event,
        Filed,
    }

    impl Kind {
        pub fn name(self) -> &'static str {
            match self {
                Kind::Event => "event",
                Kind::Filed => "filed",
            }
        }
    }

    /// One 10-Q or 10-K: the period end, the filing date (day numbers), and if it is an annual report.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Periodic {
        pub end: i64,
        pub filed: i64,
        pub annual: bool,
    }

    /// One 8-K with item 2.02: the filing date and the date of the event.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Release {
        pub filed: i64,
        pub event: i64,
    }

    impl Release {
        pub fn new(filed: i64, report_date: Option<i64>) -> Release {
            let event = report_date.filter(|r| *r <= filed && filed - *r <= 4).unwrap_or(filed);
            Release { filed, event }
        }
        fn date(&self, kind: Kind) -> i64 {
            match kind {
                Kind::Event => self.event,
                Kind::Filed => self.filed,
            }
        }
    }

    #[derive(Debug, Clone, Default)]
    pub struct Company {
        pub ticker: String,
        pub periodic: Vec<Periodic>,
        pub releases: Vec<Release>,
    }

    /// The quarter ends from the rows (accession, form, end, filed) of the balance sheet totals.
    pub fn periodic_from_rows(rows: &[(String, String, i64, i64)]) -> Vec<Periodic> {
        // one row for each filing: the latest end date of the filing
        let mut by_filing: BTreeMap<&str, Periodic> = BTreeMap::new();
        for (accn, form, end, filed) in rows {
            if !matches!(form.as_str(), "10-Q" | "10-K" | "10-QT" | "10-KT") || end > filed {
                continue;
            }
            let p = Periodic { end: *end, filed: *filed, annual: form.starts_with("10-K") };
            let slot = by_filing.entry(accn.as_str()).or_insert(p);
            if p.end > slot.end {
                *slot = p;
            }
        }
        let mut all: Vec<Periodic> = by_filing.into_values().collect();
        all.sort_by_key(|p| (p.filed, p.end));
        let mut out: Vec<Periodic> = Vec::new();
        for p in all {
            if !out.iter().any(|q| (q.end - p.end).abs() <= 14) {
                out.push(p);
            }
        }
        out.sort_by_key(|p| p.end);
        out
    }

    /// One company from the cache. `Err`: why it has no data for the test.
    pub fn load_company(cache: &Path, ticker: &str) -> Result<Company, &'static str> {
        let sec = load_sec(cache, ticker).ok_or("no sec_8k_earnings.json")?;
        let releases: Vec<Release> = sec.iter().filter_map(|f| parse_date(&f.filed).map(|d| Release::new(d, parse_date(&f.report_date)))).collect();
        let path = mapcheck::run::facts_path(cache, ticker).ok_or("no company facts")?;
        let facts = mapcheck::run::read_facts(&path).map_err(|_| "company facts not readable")?;
        let mut rows = Vec::new();
        for tag in ["Assets", "LiabilitiesAndStockholdersEquity"] {
            if let Some(c) = facts.facts.get("us-gaap").and_then(|m| m.get(tag)) {
                for f in c.units.values().flatten() {
                    if let (Some(a), Some(form), Some(end), Some(filed)) = (&f.accn, &f.form, parse_date(&f.end), f.filed.as_deref().and_then(parse_date)) {
                        rows.push((a.clone(), form.clone(), end, filed));
                    }
                }
            }
            if !rows.is_empty() {
                break;
            }
        }
        let periodic = periodic_from_rows(&rows);
        if periodic.is_empty() {
            return Err("no 10-Q or 10-K period in the company facts");
        }
        Ok(Company { ticker: ticker.to_string(), periodic, releases })
    }

    /// One quarter of the calendar.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Quarter {
        pub end: i64,
        /// The filing date of the 10-Q or 10-K (`None`: not known at that day).
        pub filed: Option<i64>,
        pub annual: bool,
    }

    fn is_month_end(d: i64) -> bool {
        format(d + 1).ends_with("-01")
    }

    /// The last day of the month of `d`, one year later.
    fn month_end_next_year(d: i64) -> i64 {
        let text = format(d);
        let (y, m) = (text[..4].parse::<i64>().unwrap_or(0), text[5..7].parse::<i64>().unwrap_or(1));
        let (y, m) = if m == 12 { (y + 2, 1) } else { (y + 1, m + 1) };
        parse_date(&format!("{y:04}-{m:02}-01")).map_or(d + 365, |first| first - 1)
    }

    /// The calendar as known at `today` (`None`: all filings), in date order, with the quarters that are not known yet
    /// up to `until`.
    pub fn calendar(periodic: &[Periodic], today: Option<i64>, until: i64) -> Vec<Quarter> {
        let mut out: Vec<Quarter> = Vec::with_capacity(periodic.len() + 8);
        for p in periodic.iter().filter(|p| today.is_none_or(|t| p.filed < t)) {
            while out.last().is_some_and(|q| p.end - q.end > 135) {
                let end = out[out.len() - 1].end + 91;
                out.push(Quarter { end, filed: None, annual: false });
            }
            out.push(Quarter { end: p.end, filed: Some(p.filed), annual: p.annual });
        }
        if out.is_empty() {
            return out;
        }
        let month_ends = out.iter().rev().take(4).all(|q| is_month_end(q.end));
        while out[out.len() - 1].end < until {
            let rough = out[out.len() - 1].end + 91;
            let year_ago = out.iter().filter(|q| (q.end - (rough - 364)).abs() <= 25).min_by_key(|q| (q.end - (rough - 364)).abs()).copied();
            let (end, annual) = match year_ago {
                Some(q) => (if month_ends { month_end_next_year(q.end) } else { q.end + 364 }, q.annual),
                None => (rough, false),
            };
            out.push(Quarter { end, filed: None, annual });
        }
        out
    }

    /// The fiscal quarter (1 to 4) of the quarter `i`; 0 when no annual report before it is known.
    pub fn fiscal_quarter(cal: &[Quarter], i: usize) -> u8 {
        if cal[i].annual {
            return 4;
        }
        match cal[..i].iter().rev().find(|q| q.annual) {
            Some(a) => {
                let n = ((cal[i].end - a.end) as f64 / 91.3).round() as i64;
                if n % 4 == 0 { 4 } else { (n % 4) as u8 }
            }
            None => 0,
        }
    }

    #[derive(Debug, Default, Clone, PartialEq)]
    pub struct Cleaning {
        pub releases: usize,
        pub before_calendar: usize,
        pub outside_window: usize,
        pub second_of_quarter: usize,
        pub events: usize,
        /// Quarters between the first and the last event that have no event.
        pub quarters_without_event: usize,
    }

    /// The report of each quarter: (index of the quarter in `cal`, date), in date order; and the counts.
    pub fn assign(cal: &[Quarter], dates: &[i64]) -> (Vec<(usize, i64)>, Cleaning) {
        let mut c = Cleaning { releases: dates.len(), ..Default::default() };
        let mut by_quarter: BTreeMap<usize, i64> = BTreeMap::new();
        for &d in dates {
            let Some(i) = cal.partition_point(|q| q.end < d).checked_sub(1) else {
                c.before_calendar += 1;
                continue;
            };
            if d - cal[i].end > 100 || cal[i].filed.is_some_and(|f| d > f + 1) {
                c.outside_window += 1;
                continue;
            }
            if let Some(slot) = by_quarter.get_mut(&i) {
                c.second_of_quarter += 1;
                *slot = (*slot).max(d);
            } else {
                by_quarter.insert(i, d);
            }
        }
        c.events = by_quarter.len();
        if let (Some(a), Some(b)) = (by_quarter.keys().next(), by_quarter.keys().next_back()) {
            c.quarters_without_event = b - a + 1 - c.events;
        }
        (by_quarter.into_iter().collect(), c)
    }

    /// A Saturday goes to the Friday before, a Sunday to the Monday after.
    fn weekday(d: i64) -> i64 {
        if !is_weekend(&format(d)) {
            return d;
        }
        if is_weekend(&format(d + 1)) { d - 1 } else { d + 1 }
    }

    /// The date of `method` (index into `METHODS`) at `today`, from the filings before `today` only.
    pub fn calculate(co: &Company, kind: Kind, today: i64, method: usize) -> Option<i64> {
        let seen: Vec<i64> = co.releases.iter().filter(|r| r.filed < today).map(|r| r.date(kind)).collect();
        if method == 0 {
            let texts: Vec<String> = seen.iter().map(|d| format(*d)).collect();
            return estimate_next(&texts, &format(today)).and_then(|n| parse_date(&n.date));
        }
        let cal = calendar(&co.periodic, Some(today), today + 200);
        let (events, _) = assign(&cal, &seen);
        let &(last, last_date) = events.last()?;
        for i in last + 1..cal.len().min(last + 4) {
            let lag = if method == 1 {
                let year_ago = cal[i].end - 364;
                events.iter().filter(|(j, _)| (cal[*j].end - year_ago).abs() <= 25).min_by_key(|(j, _)| (cal[*j].end - year_ago).abs()).map(|(j, d)| d - cal[*j].end)?
            } else {
                last_date - cal[last].end
            };
            let c = weekday(cal[i].end + lag);
            if c < today - 30 {
                continue;
            }
            let c = c.max(today);
            return (c - today <= 100).then_some(c);
        }
        None
    }

    /// One result: an event, a lead, a method.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Obs {
        pub date: i64,
        pub fiscal_quarter: u8,
        pub lead: usize,
        pub method: usize,
        /// real - calculated, days; `None`: the method gave no date.
        pub error: Option<i64>,
    }

    #[derive(Debug, Default, Clone, PartialEq)]
    pub struct Skips {
        pub no_year_of_history: usize,
        pub broken_history: usize,
        /// For each lead: the report of the quarter before is not filed before today.
        pub previous_not_out: [usize; 4],
        pub scored: usize,
        /// Scored events that have one missing quarter just before (kept).
        pub after_a_missing_quarter: usize,
    }

    /// All observations of one company.
    pub fn walk(co: &Company, kind: Kind) -> (Vec<Obs>, Cleaning, Skips) {
        let dates: Vec<i64> = co.releases.iter().map(|r| r.date(kind)).collect();
        let until = dates.iter().max().copied().unwrap_or(0) + 100;
        let cal = calendar(&co.periodic, None, until);
        let (events, cleaning) = assign(&cal, &dates);
        let (mut out, mut skips) = (Vec::new(), Skips::default());
        for (n, &(q, date)) in events.iter().enumerate() {
            if date - events[0].1 < 330 {
                skips.no_year_of_history += 1;
                continue;
            }
            let (prev_q, prev) = events[n - 1];
            if date - prev > 200 {
                skips.broken_history += 1;
                continue;
            }
            skips.scored += 1;
            if q - prev_q > 1 {
                skips.after_a_missing_quarter += 1;
            }
            // the filing date of the report before
            let prev_filed = co.releases.iter().filter(|r| r.date(kind) == prev).map(|r| r.filed).min().unwrap_or(prev);
            let fq = fiscal_quarter(&cal, q);
            for (l, lead) in LEADS.iter().enumerate() {
                let today = date - lead;
                if prev_filed >= today {
                    skips.previous_not_out[l] += 1;
                    continue;
                }
                for m in 0..METHODS.len() {
                    out.push(Obs { date, fiscal_quarter: fq, lead: l, method: m, error: calculate(co, kind, today, m).map(|c| date - c) });
                }
            }
        }
        (out, cleaning, skips)
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Stats {
        pub events: usize,
        pub no_result: f64,
        pub median_abs: i64,
        pub p90_abs: i64,
        pub exact: f64,
        pub within1: f64,
        pub within3: f64,
        pub within7: f64,
        pub earlier1: f64,
        pub earlier3: f64,
        pub p5: i64,
        pub p95: i64,
    }

    /// The nearest-rank quantile of a sorted list: position ceil(percent x n / 100).
    pub fn quantile(sorted: &[i64], percent: usize) -> i64 {
        sorted.get((percent * sorted.len()).div_ceil(100).saturating_sub(1)).copied().unwrap_or(0)
    }

    /// The shares are in percent: `no_result` of all events, the others of the events with a result.
    pub fn stats(errors: &[Option<i64>]) -> Stats {
        let mut signed: Vec<i64> = errors.iter().flatten().copied().collect();
        signed.sort_unstable();
        let mut abs: Vec<i64> = signed.iter().map(|e| e.abs()).collect();
        abs.sort_unstable();
        let share = |k: usize, n: usize| if n == 0 { 0.0 } else { 100.0 * k as f64 / n as f64 };
        let of = |f: &dyn Fn(i64) -> bool| share(signed.iter().filter(|e| f(**e)).count(), signed.len());
        Stats {
            events: errors.len(),
            no_result: share(errors.len() - signed.len(), errors.len()),
            median_abs: quantile(&abs, 50),
            p90_abs: quantile(&abs, 90),
            exact: of(&|e| e == 0),
            within1: of(&|e| e.abs() <= 1),
            within3: of(&|e| e.abs() <= 3),
            within7: of(&|e| e.abs() <= 7),
            earlier1: of(&|e| e < -1),
            earlier3: of(&|e| e < -3),
            p5: quantile(&signed, 5),
            p95: quantile(&signed, 95),
        }
    }

    /// The method of the choice rule (index into `METHODS`) from the statistics at 30 days.
    pub fn choose(at30: &[Stats]) -> usize {
        let mut best: Option<usize> = None;
        for (i, s) in at30.iter().enumerate() {
            if s.no_result > 5.0 {
                continue;
            }
            if best.is_none_or(|b| s.p90_abs < at30[b].p90_abs || (s.p90_abs == at30[b].p90_abs && s.earlier3 < at30[b].earlier3)) {
                best = Some(i);
            }
        }
        best.unwrap_or(0)
    }

    const HEAD: &str = "| lead | method | events | no result % | median abs | p90 abs | exact % | <=1 % | <=3 % | <=7 % | earlier >1 % | earlier >3 % | p5 | p95 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n";

    fn row(lead: &str, method: &str, s: &Stats) -> String {
        format!("| {lead} | {method} | {} | {:.1} | {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {} | {} |\n", s.events, s.no_result, s.median_abs, s.p90_abs, s.exact, s.within1, s.within3, s.within7, s.earlier1, s.earlier3, s.p5, s.p95)
    }

    fn errors(obs: &[(usize, &Obs)], lead: usize, method: usize, fq: Option<u8>) -> Vec<Option<i64>> {
        obs.iter().filter(|(_, o)| o.lead == lead && o.method == method && fq.is_none_or(|q| q == o.fiscal_quarter)).map(|(_, o)| o.error).collect()
    }

    /// The whole measurement of the tickers (`(ticker, CIK)`), for the events with a date from `from` to `to`.
    pub fn run(cache: &Path, tickers: &[(String, String)], from: i64, to: i64) -> String {
        let split = parse_date(SPLIT_DATE).unwrap_or(0);
        let mut seen = HashSet::new();
        let (mut companies, mut same_company) = (Vec::new(), Vec::new());
        let mut no_data: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (t, cik) in tickers {
            if !cik.is_empty() && !seen.insert(cik.clone()) {
                same_company.push(t.clone());
                continue;
            }
            match load_company(cache, t) {
                Ok(c) => companies.push(c),
                Err(why) => no_data.entry(why).or_default().push(t.clone()),
            }
        }
        let mut text = format!("events with a report date from {} to {}\n", format(from), format(to));
        text += &format!("universe: {} tickers (the members of today: a SURVIVOR list); {} second tickers of one company ({}); {} companies with data\n", tickers.len(), same_company.len(), same_company.join(" "), companies.len());
        for (why, list) in &no_data {
            text += &format!("  no data, {why}: {} ({})\n", list.len(), list.join(" "));
        }
        for kind in [Kind::Event, Kind::Filed] {
            let walked: Vec<(Vec<Obs>, Cleaning, Skips)> = companies.iter().map(|c| walk(c, kind)).collect();
            let mut total = Cleaning::default();
            let mut skips = Skips::default();
            for (_, c, s) in &walked {
                total.releases += c.releases;
                total.before_calendar += c.before_calendar;
                total.outside_window += c.outside_window;
                total.second_of_quarter += c.second_of_quarter;
                total.events += c.events;
                total.quarters_without_event += c.quarters_without_event;
                skips.no_year_of_history += s.no_year_of_history;
                skips.broken_history += s.broken_history;
                skips.scored += s.scored;
                skips.after_a_missing_quarter += s.after_a_missing_quarter;
                for l in 0..LEADS.len() {
                    skips.previous_not_out[l] += s.previous_not_out[l];
                }
            }
            let none_scored: Vec<&str> = companies.iter().zip(&walked).filter(|(_, w)| w.2.scored == 0).map(|(c, _)| c.ticker.as_str()).collect();
            let all: Vec<(usize, &Obs)> = walked.iter().enumerate().flat_map(|(i, w)| w.0.iter().map(move |o| (i, o))).collect();
            let obs: Vec<(usize, &Obs)> = all.iter().filter(|(_, o)| o.date >= from && o.date <= to).copied().collect();
            text += &format!("\n## Date kind `{}`\n\ncleaning (all years): {} 8-K item 2.02; removed: {} before the first quarter end, {} outside a quarter window, {} second of a quarter; {} report events; {} quarters with no event\n", kind.name(), total.releases, total.before_calendar, total.outside_window, total.second_of_quarter, total.events, total.quarters_without_event);
            text += &format!("not scored (all years): {} with no year of history, {} with a broken history; scored: {} ({} of them after one missing quarter); previous report not out at 60/30/14/7 days: {:?}\n", skips.no_year_of_history, skips.broken_history, skips.scored, skips.after_a_missing_quarter, skips.previous_not_out);
            text += &format!("companies with no scored event: {} ({})\n\n", none_scored.len(), none_scored.join(" "));
            text += HEAD;
            let mut at30 = Vec::new();
            for (l, lead) in LEADS.iter().enumerate() {
                for (m, name) in METHODS.iter().enumerate() {
                    let s = stats(&errors(&obs, l, m, None));
                    text += &row(&lead.to_string(), name, &s);
                    if *lead == 30 {
                        at30.push(s);
                    }
                }
            }
            if kind == Kind::Event {
                text += &format!("\nchoice rule on these events (30 days): {}{}\n", METHODS[choose(&at30)], if to < split { "" } else { " (not the selection set: for information)" });
            }
            text += "\nBy fiscal quarter, 30 days (fq 0: not known):\n\n";
            text += &HEAD.replace("| lead |", "| fq |");
            for fq in [1u8, 2, 3, 4, 0] {
                for (m, name) in METHODS.iter().enumerate() {
                    let e = errors(&obs, 1, m, Some(fq));
                    if !e.is_empty() {
                        text += &row(&fq.to_string(), name, &stats(&e));
                    }
                }
            }
            // the range of the output comes from the events before the split, the coverage from the events that are printed
            let before: Vec<(usize, &Obs)> = all.iter().filter(|(_, o)| o.date < split).copied().collect();
            text += &format!("\nThe 90% range of `plus364` from the events before {SPLIT_DATE}, on the events of this run:\n\n| lead | from (days) | to (days) | inside % | earlier than the range % | later % |\n|---|---|---|---|---|---|\n");
            for (l, lead) in LEADS.iter().enumerate() {
                let r = stats(&errors(&before, l, 0, None));
                let here: Vec<i64> = errors(&obs, l, 0, None).into_iter().flatten().collect();
                let n = here.len().max(1) as f64;
                let early = here.iter().filter(|e| **e < r.p5).count() as f64;
                let late = here.iter().filter(|e| **e > r.p95).count() as f64;
                text += &format!("| {lead} | {} | {} | {:.1} | {:.1} | {:.1} |\n", r.p5, r.p95, 100.0 * (n - early - late) / n, 100.0 * early / n, 100.0 * late / n);
            }
            // the companies with the largest errors: mean absolute error at 30 days, method `plus364`, 4 events or more
            let mut by_company: BTreeMap<usize, Vec<(i64, i64)>> = BTreeMap::new();
            let mut none: BTreeMap<usize, usize> = BTreeMap::new();
            for (i, o) in obs.iter().filter(|(_, o)| o.lead == 1 && o.method == 0) {
                match o.error {
                    Some(e) => by_company.entry(*i).or_default().push((e, o.date)),
                    None => *none.entry(*i).or_default() += 1,
                }
            }
            let mut worst: Vec<(f64, usize)> = by_company.iter().filter(|(_, v)| v.len() >= 4).map(|(i, v)| (v.iter().map(|(e, _)| e.abs() as f64).sum::<f64>() / v.len() as f64, *i)).collect();
            worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            text += "\nThe 10 companies with the largest mean absolute error (`plus364`, 30 days, 4 events or more):\n\n| ticker | events | no result | mean abs | the 3 largest errors (real - calculated @ report date) |\n|---|---|---|---|---|\n";
            for (mean, i) in worst.into_iter().take(10) {
                let mut v = by_company[&i].clone();
                v.sort_by_key(|(e, d)| (-e.abs(), *d));
                let top: Vec<String> = v.iter().take(3).map(|(e, d)| format!("{e:+} @ {}", format(*d))).collect();
                text += &format!("| {} | {} | {} | {mean:.1} | {} |\n", companies[i].ticker, v.len(), none.get(&i).copied().unwrap_or(0), top.join(", "));
            }
        }
        text
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn day(s: &str) -> i64 {
            parse_date(s).unwrap()
        }

        fn p(end: &str, filed: &str, annual: bool) -> Periodic {
            Periodic { end: day(end), filed: day(filed), annual }
        }

        fn r(filed: &str) -> Release {
            Release::new(day(filed), None)
        }

        /// A company with the fiscal year = the calendar year.
        fn company() -> Company {
            Company {
                ticker: "X".into(),
                periodic: vec![
                    p("2022-12-31", "2023-02-10", true),
                    p("2023-03-31", "2023-05-03", false),
                    p("2023-06-30", "2023-08-02", false),
                    p("2023-09-30", "2023-11-01", false),
                    p("2023-12-31", "2024-02-09", true),
                    p("2024-03-31", "2024-05-03", false),
                ],
                releases: vec![r("2023-02-01"), r("2023-04-25"), r("2023-07-26"), r("2023-10-25"), r("2024-02-07"), r("2024-04-30")],
            }
        }

        #[test]
        fn the_event_date_is_the_report_date_when_it_is_near_the_filing() {
            assert_eq!(Release::new(100, Some(96)).event, 96);
            assert_eq!(Release::new(100, Some(95)).event, 100);
            assert_eq!(Release::new(100, Some(101)).event, 100);
            assert_eq!(Release::new(100, None).event, 100);
        }

        #[test]
        fn a_quarter_end_is_the_latest_end_of_a_periodic_filing() {
            let row = |a: &str, form: &str, end: &str, filed: &str| (a.to_string(), form.to_string(), day(end), day(filed));
            let got = periodic_from_rows(&[
                row("a", "10-K", "2021-12-31", "2023-02-10"),
                row("a", "10-K", "2022-12-31", "2023-02-10"),
                row("b", "10-Q", "2022-12-31", "2023-05-03"),
                row("b", "10-Q", "2023-03-31", "2023-05-03"),
                row("c", "10-Q/A", "2023-06-30", "2023-09-01"),
                row("d", "10-Q", "2023-04-02", "2023-08-01"),
                row("e", "8-K", "2023-09-30", "2023-10-01"),
            ]);
            assert_eq!(got, vec![p("2022-12-31", "2023-02-10", true), p("2023-03-31", "2023-05-03", false)]);
        }

        #[test]
        fn the_calendar_fills_a_gap_and_projects_month_ends_or_52_weeks() {
            let c = company();
            // at 2024-01-15 the 10-K of 2023 is not filed: the end of 2023 is projected (month end, annual as 2022)
            let cal = calendar(&c.periodic, Some(day("2024-01-15")), day("2024-04-01"));
            let ends: Vec<String> = cal.iter().map(|q| format(q.end)).collect();
            assert_eq!(ends, ["2022-12-31", "2023-03-31", "2023-06-30", "2023-09-30", "2023-12-31", "2024-03-31", "2024-06-30"]);
            assert_eq!((cal[4].filed, cal[4].annual, cal[5].annual), (None, true, false));
            assert_eq!((0..cal.len()).map(|i| fiscal_quarter(&cal, i)).collect::<Vec<_>>(), [4, 1, 2, 3, 4, 1, 2]);
            // 52-week filer: + 364 days
            let w = [p("2023-01-28", "2023-03-01", true), p("2023-04-29", "2023-06-01", false), p("2023-07-29", "2023-09-01", false), p("2023-10-28", "2023-12-01", false)];
            let cal = calendar(&w, None, day("2024-01-01"));
            assert_eq!(format(cal[4].end), "2024-01-27");
            // a missing quarter is filled with + 91 days
            let g = [p("2023-03-31", "2023-05-01", false), p("2023-09-30", "2023-11-01", false)];
            let cal = calendar(&g, None, day("2023-09-30"));
            assert_eq!(cal.iter().map(|q| format(q.end)).collect::<Vec<_>>(), ["2023-03-31", "2023-06-30", "2023-09-30"]);
        }

        #[test]
        fn cleaning_keeps_the_last_report_of_a_window_and_counts_the_rest() {
            let cal = calendar(&company().periodic, None, day("2024-07-01"));
            let dates: Vec<i64> = [
                "2022-12-01", // before the first quarter end
                "2023-01-09", // pre-announcement
                "2023-02-01", // the report of that quarter
                "2023-03-15", // after the 10-K, before the quarter end: outside
                "2023-04-25",
                "2023-10-25", // the quarter before has no report
            ]
            .iter()
            .map(|s| day(s))
            .collect();
            let (events, c) = assign(&cal, &dates);
            assert_eq!(events, vec![(0, day("2023-02-01")), (1, day("2023-04-25")), (3, day("2023-10-25"))]);
            assert_eq!(c, Cleaning { releases: 6, before_calendar: 1, outside_window: 1, second_of_quarter: 1, events: 3, quarters_without_event: 1 });
        }

        #[test]
        fn three_methods_at_one_day() {
            let c = company();
            let today = day("2024-06-24");
            let at = |today: i64, m: usize| calculate(&c, Kind::Filed, today, m).map(format);
            // plus364: 2023-07-26 + 364 = 2024-07-24.
            assert_eq!(at(today, 0).as_deref(), Some("2024-07-24"));
            // year-lag: end 2024-06-30 + 26 days (2023-07-26 - 2023-06-30) = 2024-07-26, a Friday.
            assert_eq!(at(today, 1).as_deref(), Some("2024-07-26"));
            // last-lag: + 30 days (2024-04-30 - 2024-03-31) = 2024-07-30.
            assert_eq!(at(today, 2).as_deref(), Some("2024-07-30"));
            // overdue by less than 30 days: all methods give today.
            let late = day("2024-08-05");
            assert_eq!(calculate(&c, Kind::Filed, late, 0), Some(late));
            assert_eq!(calculate(&c, Kind::Filed, late, 1), Some(late));
            assert_eq!(calculate(&c, Kind::Filed, late, 2), Some(late));
        }

        #[test]
        fn a_weekend_goes_to_the_nearest_weekday() {
            assert_eq!(format(weekday(day("2026-11-21"))), "2026-11-20");
            assert_eq!(format(weekday(day("2026-11-22"))), "2026-11-23");
            assert_eq!(format(weekday(day("2026-11-23"))), "2026-11-23");
        }

        #[test]
        fn a_filing_of_today_or_later_changes_no_result() {
            let c = company();
            let today = day("2024-04-30");
            let base: Vec<Option<i64>> = (0..3).map(|m| calculate(&c, Kind::Event, today, m)).collect();
            assert!(base.iter().all(|d| d.is_some()));
            // truncation: the facts before today only
            let mut cut = c.clone();
            cut.releases.retain(|r| r.filed < today);
            cut.periodic.retain(|p| p.filed < today);
            assert_eq!((0..3).map(|m| calculate(&cut, Kind::Event, today, m)).collect::<Vec<_>>(), base, "truncation");
            // poison: absurd facts that are filed on or after today
            cut.releases.push(Release { filed: today, event: today - 3 });
            cut.releases.push(Release { filed: today + 40, event: today + 40 });
            cut.periodic.push(p("2024-04-15", "2024-05-01", true));
            cut.periodic.sort_by_key(|q| q.end);
            assert_eq!((0..3).map(|m| calculate(&cut, Kind::Event, today, m)).collect::<Vec<_>>(), base, "poison");
        }

        #[test]
        fn the_walk_scores_events_after_a_year() {
            let (obs, cleaning, skips) = walk(&company(), Kind::Filed);
            assert_eq!(cleaning.events, 6);
            // 2023-02-01 is the first event: 4 events are less than 330 days after it (2023-10-25: 266 days).
            assert_eq!((skips.no_year_of_history, skips.broken_history, skips.scored), (4, 0, 2));
            // 2024-02-07 (previous 2023-10-25, 105 days before) and 2024-04-30 (previous 2024-02-07, 83 days before):
            // at 60 days and less the previous report of both is out.
            assert_eq!(obs.len(), 2 * 4 * 3);
            // 2024-04-30, 30 days before: plus364 = 2023-04-25 + 364 = 2024-04-23, error +7.
            let o = obs.iter().find(|o| o.date == day("2024-04-30") && o.lead == 1 && o.method == 0).unwrap();
            assert_eq!((o.error, o.fiscal_quarter), (Some(7), 1));
        }

        #[test]
        fn statistics_and_choice_by_hand() {
            let s = stats(&[Some(-10), Some(-2), Some(0), Some(0), Some(1), Some(3), Some(4), Some(7), Some(8), Some(20), None]);
            assert_eq!(s.events, 11);
            assert!((s.no_result - 100.0 / 11.0).abs() < 1e-9);
            // abs sorted: 0 0 1 2 3 4 7 8 10 20: median = 5th = 3, p90 = 9th = 10
            assert_eq!((s.median_abs, s.p90_abs), (3, 10));
            assert_eq!((s.exact, s.within1, s.within3, s.within7), (20.0, 30.0, 50.0, 70.0));
            assert_eq!((s.earlier1, s.earlier3, s.p5, s.p95), (20.0, 10.0, -10, 20));
            let mk = |none: f64, p90: i64, early: f64| Stats { no_result: none, p90_abs: p90, earlier3: early, ..stats(&[Some(0)]) };
            assert_eq!(choose(&[mk(1.0, 10, 9.0), mk(2.0, 8, 9.0), mk(9.0, 1, 0.0)]), 1);
            assert_eq!(choose(&[mk(1.0, 8, 9.0), mk(2.0, 8, 7.0), mk(2.0, 9, 0.0)]), 1);
            assert_eq!(choose(&[mk(1.0, 8, 9.0), mk(1.0, 8, 9.0), mk(1.0, 8, 9.0)]), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fa-dates-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn calendar_cache_rule() {
        // A past date fetched after the date is final.
        assert!(calendar_is_current("2026-11-10", "2026-11-11", "2026-11-19"));
        // A past date fetched on the same day was not complete: ask again.
        assert!(!calendar_is_current("2026-11-10", "2026-11-10", "2026-11-19"));
        // A future date: current only on the day of the fetch.
        assert!(calendar_is_current("2026-12-01", "2026-11-19", "2026-11-19"));
        assert!(!calendar_is_current("2026-12-01", "2026-11-18", "2026-11-19"));
        // Today, fetched today: current.
        assert!(calendar_is_current("2026-11-19", "2026-11-19", "2026-11-19"));
    }

    #[test]
    fn scan_has_no_weekend() {
        let d = scan_dates("2026-11-19", 7);
        assert_eq!(d, ["2026-11-19", "2026-11-20", "2026-11-23", "2026-11-24", "2026-11-25"]);
        assert!(is_weekend("2026-11-21") && is_weekend("2026-11-22") && !is_weekend("2026-11-20"));
    }

    const DAY: &str = include_str!("../../tests/fixtures/market/nasdaq/calendar_2026-11-20.json");

    #[test]
    fn scan_asks_only_for_the_days_that_the_cache_does_not_have() {
        use std::cell::RefCell;
        let cache = dir("scan");
        let urls = RefCell::new(Vec::<String>::new());
        let get = |u: &str| -> Result<Vec<u8>, String> {
            urls.borrow_mut().push(u.to_string());
            Ok(DAY.as_bytes().to_vec())
        };
        let dates = scan_dates("2026-11-19", 3);
        let mut client = Client::new(&get, Duration::ZERO);
        let st = scan(&cache, &dates, "2026-11-19", false, &mut client, &|_, _, _| {});
        assert_eq!((st.days, st.requests, st.cached, st.rows), (2, 2, 0, 8));
        // The second run the same day: no request.
        let mut client = Client::new(&get, Duration::ZERO);
        let st = scan(&cache, &dates, "2026-11-19", false, &mut client, &|_, _, _| {});
        assert_eq!((st.requests, st.cached), (0, 2));
        // A day later the dates in the future are asked again; today's date has become the past (not final yet).
        let mut client = Client::new(&get, Duration::ZERO);
        let st = scan(&cache, &dates, "2026-11-20", false, &mut client, &|_, _, _| {});
        assert_eq!(st.requests, 2);
        // A day after the date, the file is final.
        let mut client = Client::new(&get, Duration::ZERO);
        let st = scan(&cache, &dates, "2026-11-21", false, &mut client, &|_, _, _| {});
        assert_eq!(st.requests, 1, "only 2026-11-20 was fetched on that date; the file of 2026-11-19 is final");
        let next = next_from_cache(&cache, &dates);
        // The first date of a symbol wins; `MOG.B` keeps its dot.
        assert_eq!(next["BJ"].0, "2026-11-19");
        assert_eq!(next["MOG.B"].1.estimates, Some(1.0));
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn a_block_stops_the_scan_and_keeps_the_cache() {
        let cache = dir("block");
        let calls = std::cell::Cell::new(0);
        let get = |_: &str| -> Result<Vec<u8>, String> {
            calls.set(calls.get() + 1);
            if calls.get() == 1 { Ok(DAY.as_bytes().to_vec()) } else { Err("HTTP 429 for x".into()) }
        };
        let dates = scan_dates("2026-11-19", 5);
        let mut client = Client::new(&get, Duration::ZERO);
        let st = scan(&cache, &dates, "2026-11-19", false, &mut client, &|_, _, _| {});
        assert_eq!(st.stopped_at.as_deref(), Some("2026-11-20"));
        assert!(load_calendar_day(&cache, "2026-11-19").is_some(), "the day before the block stays");
        assert!(load_calendar_day(&cache, "2026-11-20").is_none());
        let _ = std::fs::remove_dir_all(&cache);
    }

    fn f(filed: &str, report: &str) -> SecFiling {
        SecFiling { filed: filed.into(), report_date: report.into() }
    }

    #[test]
    fn nasdaq_and_sec_dates_are_compared_with_a_tolerance_of_one_day() {
        let nasdaq: Vec<String> = ["2026-10-28", "2026-07-29", "2026-04-29", "2026-01-28"].iter().map(|s| s.to_string()).collect();
        let sec = vec![f("2026-10-28", "2026-10-28"), f("2026-07-30", "2026-07-29"), f("2026-04-27", "2026-04-27"), f("2026-03-02", "2026-03-02")];
        let rows = compare_dates(&nasdaq, &sec, 1);
        let by = |d: &str| rows.iter().find(|r| r.nasdaq.as_deref() == Some(d)).unwrap();
        assert_eq!(by("2026-10-28").flag, Flag::Same);
        // The filing date is one day later, the report date is the same day: same.
        assert_eq!((by("2026-07-29").flag, by("2026-07-29").days), (Flag::Same, Some(0)));
        // Two days apart: a difference.
        assert_eq!((by("2026-04-29").flag, by("2026-04-29").days), (Flag::Differs, Some(2)));
        // The SEC filing of 2026-03-02 is 33 days from 2026-01-28: not the same event. Nasdaq has a date that the SEC list has not.
        assert_eq!(by("2026-01-28").flag, Flag::NasdaqOnly);
        // A SEC filing in the period with no Nasdaq date near it is listed.
        assert!(rows.iter().any(|r| r.flag == Flag::SecOnly && r.sec.as_deref() == Some("2026-03-02")));
        // No SEC data at all: Nasdaq only.
        assert!(compare_dates(&nasdaq, &[], 1).iter().all(|r| r.flag == Flag::NasdaqOnly));
        // Newest first.
        assert_eq!(rows[0].nasdaq.as_deref(), Some("2026-10-28"));
    }

    #[test]
    fn next_date_is_a_calendar_date_else_an_estimate_from_last_year() {
        let past: Vec<String> = ["2026-10-28", "2026-07-29", "2026-04-29", "2026-01-28"].iter().map(|s| s.to_string()).collect();
        // 2026-01-28 + 364 days is 2027-01-27 (a Wednesday, as the date a year before).
        let e = estimate_next(&past, "2026-11-19").unwrap();
        assert_eq!(e.date, "2027-01-27");
        assert!(e.source.starts_with("estimate"));
        // A date that is more than 100 days away is not given (the past misses the quarter), nor is a date in the past.
        assert!(estimate_next(&past[..1], "2026-11-19").is_none());
        assert!(estimate_next(&past, "2027-03-20").is_some_and(|n| n.date == "2027-04-28"));
        assert!(estimate_next(&[], "2026-11-19").is_none());
        // resolve_next: a calendar date wins over the estimate.
        let cache = dir("resolve");
        add_past(&cache, "MSFT", "2026-11-19", &past.iter().map(|d| PastDate { date: d.clone(), fiscal_qtr_end: String::new(), source: "nasdaq".into() }).collect::<Vec<_>>()).unwrap();
        assert_eq!(resolve_next(&cache, "MSFT", "2026-11-19").unwrap().date, "2027-01-27");
        let day = CalendarDay { date: "2026-12-02".into(), fetched: "2026-11-19".into(), source: "x".into(), rows: nasdaq_est::parse_calendar(DAY.as_bytes()).unwrap().into_iter().take(1).map(|mut r| { r.symbol = "MSFT".into(); r }).collect() };
        write_atomic(&calendar_path(&cache, "2026-12-02"), &serde_json::to_string(&day).unwrap()).unwrap();
        let n = resolve_next(&cache, "MSFT", "2026-11-19").unwrap();
        assert_eq!((n.date.as_str(), n.source.as_str()), ("2026-12-02", "nasdaq calendar"));
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn a_second_release_of_a_quarter_and_an_overdue_report() {
        // A company with a second release early in each quarter (the dates of ABBV, 2022 and 2023).
        let mut past: Vec<String> = ["2022-10-05", "2022-10-28", "2023-01-06", "2023-02-09", "2023-04-05", "2023-04-27", "2023-07-06", "2023-07-27", "2023-10-04", "2023-10-27"].iter().map(|s| s.to_string()).collect();
        let at = |past: &[String], today: &str| estimate_next(past, today).map(|n| n.date);
        // Not 2024-01-05 (the second release of a year ago + 364 days).
        assert_eq!(at(&past, "2023-11-15").as_deref(), Some("2024-02-08"));
        // The second release of this quarter is out: the report is not.
        past.push("2024-01-05".into());
        assert_eq!(at(&past, "2024-01-10").as_deref(), Some("2024-02-08"));
        // Overdue: today, for at most 45 days; then the next quarter.
        assert_eq!(at(&past, "2024-02-12").as_deref(), Some("2024-02-12"));
        assert_eq!(at(&past, "2024-03-24").as_deref(), Some("2024-03-24"));
        assert_eq!(at(&past, "2024-03-25").as_deref(), Some("2024-04-25"));
        // A release 10 days before the expected date is its report.
        past.push("2024-01-29".into());
        assert_eq!(at(&past, "2024-01-30").as_deref(), Some("2024-04-25"));
        assert_eq!(calculated_note("2024-02-12", "2024-02-12"), "calculated, not announced; due now or overdue");
    }

    #[test]
    fn a_calculated_date_has_its_words_and_its_range() {
        // 35 days ahead: the range of 30 days (-5, +10).
        assert_eq!(calculated_note("2027-01-27", "2026-12-23"), "calculated, not announced; 90% range 2027-01-22 to 2027-02-06");
        // 3 days ahead: the range of 7 days (-8, +7); it does not start before today.
        assert_eq!(calculated_note("2026-12-26", "2026-12-23"), "calculated, not announced; 90% range 2026-12-23 to 2027-01-02");
        // 45 days ahead is as near to 30 as to 60: the first (30). 46 days: 60 (-4, +12).
        assert_eq!(calculated_note("2027-02-06", "2026-12-23"), "calculated, not announced; 90% range 2027-02-01 to 2027-02-16");
        assert_eq!(calculated_note("2027-02-07", "2026-12-23"), "calculated, not announced; 90% range 2027-02-03 to 2027-02-19");
        assert_eq!(calculated_note("bad", "2026-12-23"), "calculated, not announced");
    }

    #[test]
    fn dates_file_adds_up_the_past_and_keeps_the_next() {
        let cache = dir("file");
        let row = |d: &str| PastDate { date: d.into(), fiscal_qtr_end: "2026-09".into(), source: "nasdaq".into() };
        add_past(&cache, "msft", "2026-11-19", &[row("2026-10-28"), row("2026-07-29")]).unwrap();
        let next = NextDate { date: "2027-01-27".into(), time: "after-hours".into(), fiscal_quarter: "2026-12".into(), eps_forecast: Some(4.86), estimates: Some(14.0), source: "nasdaq calendar".into() };
        set_next(&cache, "MSFT", "2026-11-19", Some(next.clone()), "2027-01-31").unwrap();
        // A later run adds a date and does not delete the old ones or the next date.
        add_past(&cache, "MSFT", "2027-02-01", &[row("2027-01-27"), row("2026-10-28")]).unwrap();
        let f = load_dates(&cache, "MSFT").unwrap();
        assert_eq!(f.past.iter().map(|p| p.date.as_str()).collect::<Vec<_>>(), ["2027-01-27", "2026-10-28", "2026-07-29"]);
        assert_eq!(f.next, Some(next));
        assert_eq!(f.scanned_through.as_deref(), Some("2027-01-31"));
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn sec_file_of_the_bridge_is_read() {
        let cache = dir("sec");
        std::fs::create_dir_all(cache.join("IBM")).unwrap();
        std::fs::write(cache.join("IBM/sec_8k_earnings.json"), r#"{"ticker":"IBM","filings":[{"filed":"2026-07-22","report_date":"2026-07-22"},{"filed":"2026-10-21","report_date":""},{"filed":"bad","report_date":""}]}"#).unwrap();
        let s = load_sec(&cache, "IBM").unwrap();
        assert_eq!(s.iter().map(|x| x.filed.as_str()).collect::<Vec<_>>(), ["2026-10-21", "2026-07-22"]);
        assert!(load_sec(&cache, "NONE").is_none());
        let _ = std::fs::remove_dir_all(&cache);
    }
}
