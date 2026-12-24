//! The price cache: `data/raw/<T>/prices.json` and the record `prices.meta.json` beside it.
//!
//! `prices.json` keeps the form that the older readers use (a list of `date, open, high, low,
//! close, volume`). The record says where the rows came from:
//!
//! - `source`: tiingo, yahoo or nasdaq.
//! - `adjusted`: `splits+dividends` (Tiingo, Yahoo) or `splits` (Nasdaq). The closes of two sources
//!   with a different `adjusted` are not one series: the cache never mixes them. A new source
//!   replaces the whole file or does not touch it.
//! - `updated`: the date of the last successful update.
//!
//! A cache file with no record (written by the older loader, `yfinance` rules) is Yahoo with
//! `splits+dividends`. A record that does not agree with the file (another program changed the
//! file) is ignored for the same reason.
//!
//! Update rules (`update_ticker`):
//! 1. A ticker that was updated today is current.
//! 2. The source of the cache comes first. It gives the days from 10 calendar days before the last
//!    row. Its rows replace the cached rows of these days (a source can correct its last days).
//! 3. If the rows of the overlap do not agree with the cache (largest relative difference of the
//!    close above 0.02%), a split or a dividend changed the adjusted history: the program gets the
//!    full history again.
//! 4. A full history replaces the file only if it has at least 90% of the cached rows. A source
//!    that fails never changes or shortens the file.
//! 5. On HTTP 429 the program waits one time, tries again, and then stops that source for the run.

use super::price_source::{add_days, FetchError, PriceSource, Row};
use super::prices::{read_cache, PricePoint};
use super::{parse_date, ticker_dir, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A difference of the closes of the overlap above this is a change of the adjusted history.
pub const OVERLAP_TOLERANCE: f64 = 2e-4;
/// Calendar days before the last cached row where an update starts (more than 5 trading days).
pub const OVERLAP_DAYS: i64 = 10;
/// A last close older than this many weekdays gets a warning.
pub const STALE_WEEKDAYS: i64 = 5;
pub const ADJUSTED_ALL: &str = "splits+dividends";
pub const ADJUSTED_SPLITS: &str = "splits";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub source: String,
    pub adjusted: String,
    pub updated: String,
    pub first_date: String,
    pub last_date: String,
    pub rows: usize,
    /// What the source did besides its name, for example `feed=iex adjustment=split` (Alpaca).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub fn prices_path(cache: &Path, ticker: &str) -> PathBuf {
    ticker_dir(cache, ticker).join("prices.json")
}

pub fn meta_path(cache: &Path, ticker: &str) -> PathBuf {
    ticker_dir(cache, ticker).join("prices.meta.json")
}

fn meta_for(rows: &[PricePoint], source: &str, adjusted: &str, updated: &str) -> Meta {
    Meta {
        source: source.into(),
        adjusted: adjusted.into(),
        updated: updated.into(),
        first_date: rows.first().map(|r| r.date.clone()).unwrap_or_default(),
        last_date: rows.last().map(|r| r.date.clone()).unwrap_or_default(),
        rows: rows.len(),
        detail: None,
    }
}

/// The record, if it agrees with the rows of the file.
fn valid_meta(cache: &Path, ticker: &str, rows: &[PricePoint]) -> Option<Meta> {
    let m: Meta = serde_json::from_str(&std::fs::read_to_string(meta_path(cache, ticker)).ok()?).ok()?;
    let agrees = m.rows == rows.len() && rows.last().is_some_and(|r| r.date == m.last_date) && rows.first().is_some_and(|r| r.date == m.first_date);
    agrees.then_some(m)
}

/// The file and the source of the prices of a ticker, for the text of a command: `data/raw/<T>/prices.json, source tiingo`.
/// No source when no record agrees with the file.
pub fn file_text(cache: &Path, ticker: &str) -> String {
    let file = format!("data/raw/{}/prices.json", ticker.to_uppercase());
    match history(cache, ticker).and_then(|rows| valid_meta(cache, ticker, &rows)) {
        Some(m) => format!("{file}, source {}", m.source),
        None => file,
    }
}

/// The history of a ticker (as the older readers see it), if there is a cache file.
pub fn history(cache: &Path, ticker: &str) -> Option<Vec<PricePoint>> {
    let path = prices_path(cache, ticker);
    path.is_file().then(|| read_cache(&path).ok()).flatten()
}

#[derive(Debug, Clone, PartialEq)]
pub struct LastClose {
    pub date: String,
    pub close: f64,
    /// The source of the rows, or `cache (no source record)`.
    pub source: String,
}

/// The last close of the cache: date, close and source.
pub fn last_close(cache: &Path, ticker: &str) -> Option<LastClose> {
    let rows = history(cache, ticker)?;
    let last = rows.iter().rev().find(|r| r.close.is_finite() && r.close > 0.0)?;
    // a row of the run-time read (`--live-closes`) is not a row of the source of the file
    let live = super::prices::live(&prices_path(cache, ticker)).is_some_and(|l| l.rows.iter().any(|r| r.date == last.date));
    let source = match valid_meta(cache, ticker, &rows) {
        _ if live => super::live_closes::SOURCE_SHORT.to_string(),
        Some(m) => m.source,
        None => "cache (no source record)".to_string(),
    };
    Some(LastClose { date: last.date.clone(), close: last.close, source })
}

/// Weekdays after `from` up to and including `to` (holidays are not counted out: the age is an upper bound).
pub fn weekdays_between(from: &str, to: &str) -> Option<i64> {
    let (a, b) = (parse_date(from)?, parse_date(to)?);
    Some((a + 1..=b).filter(|d| (d + 3).rem_euclid(7) < 5).count() as i64)
}

/// The row as the cache keeps it. With `dividends` the prices are dividend adjusted (each of open, high and low is
/// multiplied by `adj_close / close`, as `yfinance` does); a source with no `adj_close` keeps its split adjusted prices.
pub fn to_point(r: &Row, dividends: bool) -> PricePoint {
    let ratio = match (dividends, r.adj_close) {
        (true, Some(a)) if r.close > 0.0 => a / r.close,
        _ => 1.0,
    };
    let scale = |x: f64| super::round6(x * ratio);
    PricePoint { date: r.date.clone(), open: scale(r.open), high: scale(r.high), low: scale(r.low), close: if ratio == 1.0 { r.close } else { super::round6(r.adj_close.unwrap_or(r.close)) }, volume: r.volume }
}

/// The largest relative difference of the closes on the dates that are in both lists from `from` on, and the number of such dates.
pub fn overlap_difference(old: &[PricePoint], new: &[PricePoint], from: &str) -> (usize, f64) {
    let map: std::collections::HashMap<&str, f64> = old.iter().filter(|p| p.date.as_str() >= from).map(|p| (p.date.as_str(), p.close)).collect();
    let (mut n, mut worst) = (0, 0.0f64);
    for p in new {
        if let Some(&c) = map.get(p.date.as_str()) {
            n += 1;
            worst = worst.max(((p.close - c) / c).abs());
        }
    }
    (n, worst)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Current,
    Updated { source: String, added: usize, full: bool, note: String },
    Failed(String),
}

pub struct Options {
    pub today: String,
    /// Get the full history again.
    pub full: bool,
    /// The person named the source: it is the only one that is asked, and it may replace a cache of another source.
    pub forced: bool,
    /// The wait after HTTP 429, before the one new try.
    pub retry_wait: Duration,
    /// Ask the source again, although the cache says that it was updated today (`fa sync --force`). The rules of the
    /// cache source and of no mixing stay.
    pub again: bool,
}

/// What the run knows: the sources that answered HTTP 429 twice.
#[derive(Default)]
pub struct Run {
    pub blocked: BTreeSet<String>,
}

enum Attempt {
    RateLimited(String),
    Failed(String),
}

fn fetch(src: &dyn PriceSource, ticker: &str, from: Option<&str>, opt: &Options, run: &mut Run) -> Result<Vec<Row>, Attempt> {
    if run.blocked.contains(src.name()) {
        return Err(Attempt::Failed(format!("{} was stopped for this run (HTTP 429)", src.name())));
    }
    let mut tries = 0;
    loop {
        match src.fetch(ticker, from, &opt.today) {
            Ok(rows) => return Ok(rows),
            Err(FetchError::RateLimited(m)) => {
                tries += 1;
                if tries >= 2 {
                    run.blocked.insert(src.name().to_string());
                    return Err(Attempt::RateLimited(format!("{m} (waited once, then stopped {} for this run; the cache is unchanged)", src.name())));
                }
                eprintln!("fa: {} answered {}; waiting {} s before one new try", src.name(), m.split(" for ").next().unwrap_or("HTTP 429"), opt.retry_wait.as_secs());
                std::thread::sleep(opt.retry_wait);
            }
            Err(FetchError::Forbidden(m) | FetchError::Failed(m)) => return Err(Attempt::Failed(m)),
        }
    }
}

type Existing = Option<(Vec<PricePoint>, Meta)>;

fn load_existing(cache: &Path, ticker: &str) -> Existing {
    let rows = history(cache, ticker).filter(|r| !r.is_empty())?;
    let meta = valid_meta(cache, ticker, &rows).unwrap_or_else(|| Meta { source: "yahoo".into(), adjusted: ADJUSTED_ALL.into(), updated: String::new(), ..meta_for(&rows, "yahoo", ADJUSTED_ALL, "") });
    Some((rows, meta))
}

fn save(cache: &Path, ticker: &str, rows: &[PricePoint], meta: &Meta) -> Result<(), String> {
    super::prices::refuse_write_of_live(&prices_path(cache, ticker))?;
    write_atomic(&prices_path(cache, ticker), &serde_json::to_string(rows).map_err(|e| e.to_string())?)?;
    write_atomic(&meta_path(cache, ticker), &serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?)
}

fn attempt(src: &dyn PriceSource, ticker: &str, existing: &Existing, opt: &Options, run: &mut Run) -> Result<(Vec<PricePoint>, usize, bool, String), Attempt> {
    let dividends = src.adjusts_dividends();
    let adjusted = if dividends { ADJUSTED_ALL } else { ADJUSTED_SPLITS };
    let mut reason = String::from("no cache");
    if let Some((old, meta)) = existing {
        if !opt.full && meta.source == src.name() && meta.adjusted == adjusted {
            let last = old.last().map(|p| p.date.clone()).unwrap_or_default();
            if let Some(from) = add_days(&last, -OVERLAP_DAYS) {
                let new: Vec<PricePoint> = fetch(src, ticker, Some(&from), opt, run)?.iter().map(|r| to_point(r, dividends)).collect();
                if new.is_empty() {
                    return Ok((old.clone(), 0, false, "the source gave no new rows".into()));
                }
                let (n, worst) = overlap_difference(old, &new, &from);
                if n > 0 && worst <= OVERLAP_TOLERANCE {
                    let mut merged: Vec<PricePoint> = old.iter().filter(|p| p.date.as_str() < from.as_str()).cloned().collect();
                    merged.extend(new);
                    merged.dedup_by(|b, a| a.date == b.date);
                    let added = merged.len().saturating_sub(old.len());
                    return Ok((merged, added, false, format!("{n} overlap days agree (largest difference {:.4}%)", worst * 100.0)));
                }
                reason = if n == 0 { "no common day in the overlap".into() } else { format!("the overlap differs by {:.3}% (a split or a dividend)", worst * 100.0) };
            }
        } else if meta.source != src.name() || meta.adjusted != adjusted {
            reason = format!("the cache is from {} ({}); the series are not mixed", meta.source, meta.adjusted);
        } else {
            reason = "full history asked".into();
        }
    }
    let new: Vec<PricePoint> = fetch(src, ticker, None, opt, run)?.iter().map(|r| to_point(r, dividends)).collect();
    if new.is_empty() {
        return Err(Attempt::Failed("the source gave no rows".into()));
    }
    if let Some((old, _)) = existing {
        if new.len() * 10 < old.len() * 9 {
            return Err(Attempt::Failed(format!("the full history has {} rows; the cache has {}: the cache stays", new.len(), old.len())));
        }
    }
    let added = new.len().saturating_sub(existing.as_ref().map_or(0, |(o, _)| o.len()));
    Ok((new, added, true, reason))
}

/// Update the cache of one ticker from the sources (in the order of use). The cache source goes first
/// unless the person forced a source or asked for the full history.
pub fn update_ticker(cache: &Path, ticker: &str, sources: &[Box<dyn PriceSource>], opt: &Options, run: &mut Run) -> Status {
    update_with(cache, ticker, sources.iter().map(|s| s.as_ref()).collect(), opt, run)
}

/// `update_ticker` for sources that are not boxed (the same rules).
pub fn update_with(cache: &Path, ticker: &str, mut order: Vec<&dyn PriceSource>, opt: &Options, run: &mut Run) -> Status {
    let existing = load_existing(cache, ticker);
    if !opt.full && !opt.forced && !opt.again {
        if let Some((_, m)) = &existing {
            if m.updated == opt.today {
                return Status::Current;
            }
        }
    }
    if !opt.forced {
        if let Some((_, m)) = &existing {
            // A stored file of Yahoo (2026-12-23) or Nasdaq (2026-12-24) is frozen: no new rows, and no replacement (also with `--full`) that
            // nobody asked for.
            if let Some(why) = super::price_source::frozen_source(&m.source).filter(|_| !order.iter().any(|s| s.name() == m.source)) {
                return Status::Failed(format!("the stored prices end at {} and came from {}: {why}. To replace the file, name a source with --source", m.last_date, m.source));
            }
            if !opt.full {
                order.sort_by_key(|s| s.name() != m.source);
            }
        }
    }
    let mut reasons = Vec::new();
    for src in order {
        if src.name() == "alpaca" {
            if let Err(e) = super::live_closes::refuse_price_file(&super::prices::cache_path(cache, ticker)) {
                reasons.push(format!("alpaca: {e}"));
                continue;
            }
        }
        match attempt(src, ticker, &existing, opt, run) {
            Ok((rows, added, full, note)) => {
                let mut meta = meta_for(&rows, src.name(), if src.adjusts_dividends() { ADJUSTED_ALL } else { ADJUSTED_SPLITS }, &opt.today);
                meta.detail = src.detail();
                return match save(cache, ticker, &rows, &meta) {
                    Ok(()) => Status::Updated { source: src.name().into(), added, full, note },
                    Err(e) => Status::Failed(e),
                };
            }
            Err(Attempt::RateLimited(m)) | Err(Attempt::Failed(m)) => reasons.push(format!("{}: {m}", src.name())),
        }
    }
    Status::Failed(reasons.join("; "))
}

/// Rows that one batch request already got. A request from a day that the batch covers is answered from
/// the rows; any other request goes to the source (a full history after a split, for example).
struct Prefetched<'a> {
    source: &'a dyn PriceSource,
    rows: Vec<Row>,
    /// The first day of the batch request (`None`: the full history).
    covers_from: Option<String>,
}

impl PriceSource for Prefetched<'_> {
    fn name(&self) -> &'static str {
        self.source.name()
    }
    fn adjusts_dividends(&self) -> bool {
        self.source.adjusts_dividends()
    }
    fn detail(&self) -> Option<String> {
        self.source.detail()
    }
    fn fetch(&self, ticker: &str, from: Option<&str>, to: &str) -> Result<Vec<Row>, FetchError> {
        let covered = match (&self.covers_from, from) {
            (None, _) => true,
            (Some(c), Some(f)) => f >= c.as_str(),
            (Some(_), None) => false,
        };
        if covered {
            Ok(self.rows.iter().filter(|r| from.is_none_or(|f| r.date.as_str() >= f)).cloned().collect())
        } else {
            self.source.fetch(ticker, from, to)
        }
    }
}

/// One batch request with the 429 rule of `fetch`: wait one time, try again, then stop the source for the run.
fn fetch_group(src: &dyn PriceSource, tickers: &[String], from: Option<&str>, opt: &Options, run: &mut Run) -> Result<std::collections::HashMap<String, Vec<Row>>, Attempt> {
    if run.blocked.contains(src.name()) {
        return Err(Attempt::Failed(format!("{} was stopped for this run (HTTP 429)", src.name())));
    }
    let mut tries = 0;
    loop {
        match src.fetch_many(tickers, from, &opt.today) {
            Ok(m) => return Ok(m),
            Err(FetchError::RateLimited(m)) => {
                tries += 1;
                if tries >= 2 {
                    run.blocked.insert(src.name().to_string());
                    return Err(Attempt::RateLimited(format!("{m} (waited once, then stopped {} for this run; the cache is unchanged)", src.name())));
                }
                eprintln!("fa: {} answered {}; waiting {} s before one new try", src.name(), m.split(" for ").next().unwrap_or("HTTP 429"), opt.retry_wait.as_secs());
                std::thread::sleep(opt.retry_wait);
            }
            Err(FetchError::Forbidden(m) | FetchError::Failed(m)) => return Err(Attempt::Failed(m)),
        }
    }
}

/// Update many tickers from one source that has multi-symbol requests. The tickers go in groups of
/// `batch_size`: the tickers with a cache of this source get one request from the earliest overlap day of the
/// group, and the other tickers get one request for the full history. Then each ticker passes the rules of
/// `update_with` (overlap check, no mixing, the 90% rule). `on_status` gets the index in `tickers` and the status.
pub fn update_many(cache: &Path, tickers: &[String], src: &dyn PriceSource, opt: &Options, run: &mut Run, mut on_status: impl FnMut(usize, &Status)) {
    let adjusted = if src.adjusts_dividends() { ADJUSTED_ALL } else { ADJUSTED_SPLITS };
    let mut todo: Vec<(usize, Option<String>)> = Vec::new(); // (index, overlap start; None = full history)
    for (i, t) in tickers.iter().enumerate() {
        let existing = load_existing(cache, t);
        if existing.as_ref().is_some_and(|(_, m)| !opt.full && !opt.forced && !opt.again && m.updated == opt.today) {
            on_status(i, &Status::Current);
            continue;
        }
        // before the request of the group (`update_with` refuses the write too)
        if src.name() == "alpaca" {
            if let Err(e) = super::live_closes::refuse_price_file(&super::prices::cache_path(cache, t)) {
                on_status(i, &Status::Failed(format!("alpaca: {e}")));
                continue;
            }
        }
        let from = existing.filter(|(_, m)| !opt.full && m.source == src.name() && m.adjusted == adjusted).and_then(|(rows, _)| rows.last().and_then(|p| add_days(&p.date, -OVERLAP_DAYS)));
        todo.push((i, from));
    }
    for full in [false, true] {
        let group: Vec<&(usize, Option<String>)> = todo.iter().filter(|(_, f)| f.is_none() == full).collect();
        for chunk in group.chunks(src.batch_size().max(1)) {
            let names: Vec<String> = chunk.iter().map(|(i, _)| tickers[*i].clone()).collect();
            let from: Option<String> = if full { None } else { chunk.iter().filter_map(|(_, f)| f.clone()).min() };
            match fetch_group(src, &names, from.as_deref(), opt, run) {
                Ok(mut map) => {
                    for ((i, _), name) in chunk.iter().zip(&names) {
                        let pre = Prefetched { source: src, rows: map.remove(name).unwrap_or_default(), covers_from: from.clone() };
                        on_status(*i, &update_with(cache, name, vec![&pre], opt, run));
                    }
                }
                Err(Attempt::RateLimited(m)) | Err(Attempt::Failed(m)) => {
                    for (i, _) in chunk {
                        on_status(*i, &Status::Failed(format!("{}: {m}", src.name())));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "price_cache_tests.rs"]
mod tests;
