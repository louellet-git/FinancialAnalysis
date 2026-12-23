//! Daily prices: the reader of the price file `data/raw/<T>/prices.json`. This module sends no request.
//!
//! The file is a list of `date, open, high, low, close, volume`. `fa prices get` writes it (`price_cache`, with the record
//! `prices.meta.json` that names the source). A stored file from Yahoo stays readable and gets no new row
//! (`mapcheck::http::YAHOO_STOP`).

use super::{ticker_dir, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PricePoint {
    pub date: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: i64,
}

#[derive(Deserialize)]
struct CachedPrice {
    date: String,
    open: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    close: Option<f64>,
    volume: Option<f64>,
}

pub fn cache_path(cache: &Path, ticker: &str) -> std::path::PathBuf {
    ticker_dir(cache, ticker).join("prices.json")
}

/// The rows of a run-time read (`--live-closes`, `live_closes.rs`) that `read_cache` adds to one price file in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Live {
    /// The factor for the prices of the store rows (1.0, or the ratio of a split after the store download). The volume is divided by it.
    pub ratio: f64,
    /// The rows of the run-time read. `read_cache` adds only those after the last store row.
    pub rows: Vec<PricePoint>,
}

/// The run-time rows by price file. Empty without `--live-closes`: then `read_cache` gives the file as it is. No file is written.
static LIVE: RwLock<BTreeMap<PathBuf, Live>> = RwLock::new(BTreeMap::new());

/// Keep the run-time rows of the price file `path` in memory.
pub fn set_live(path: PathBuf, live: Live) {
    LIVE.write().unwrap_or_else(|e| e.into_inner()).insert(path, live);
}

/// The run-time rows of the price file `path`, if the run has them.
pub fn live(path: &Path) -> Option<Live> {
    LIVE.read().unwrap_or_else(|e| e.into_inner()).get(path).cloned()
}

/// A price file with run-time rows in memory is never written: a write would store the rows.
pub fn refuse_write_of_live(path: &Path) -> Result<(), String> {
    match live(path) {
        Some(_) => Err(format!("{}: not written: the run has Alpaca rows of this file in memory, and an Alpaca bar is never stored", path.display())),
        None => Ok(()),
    }
}

fn add_live(mut store: Vec<PricePoint>, live: &Live) -> Vec<PricePoint> {
    let Some(last) = store.iter().map(|p| p.date.clone()).max() else { return store };
    if live.ratio != 1.0 {
        for p in &mut store {
            for x in [&mut p.open, &mut p.high, &mut p.low, &mut p.close] {
                *x = super::round6(*x * live.ratio);
            }
            p.volume = (p.volume as f64 / live.ratio).round() as i64;
        }
    }
    store.extend(live.rows.iter().filter(|p| p.date > last).cloned());
    store
}

/// The cache file as it is in `data/raw/<T>/prices.json`. With `--live-closes` the run-time rows of the file come after it, in memory.
pub fn read_cache(path: &Path) -> Result<Vec<PricePoint>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: Vec<CachedPrice> = serde_json::from_str(&super::lenient_json(&text)).map_err(|e| format!("{}: {e}", path.display()))?;
    let nan = f64::NAN;
    let rows = raw
        .into_iter()
        .map(|r| PricePoint {
            date: r.date,
            open: r.open.unwrap_or(nan),
            high: r.high.unwrap_or(nan),
            low: r.low.unwrap_or(nan),
            close: r.close.unwrap_or(nan),
            volume: r.volume.unwrap_or(0.0) as i64,
        })
        .collect();
    Ok(match live(path) {
        Some(l) => add_live(rows, &l),
        None => rows,
    })
}

pub fn write_cache(path: &Path, prices: &[PricePoint]) -> Result<(), String> {
    refuse_write_of_live(path)?;
    write_atomic(path, &serde_json::to_string_pretty(prices).map_err(|e| e.to_string())?)
}

/// The stored prices of a ticker for `fa analyze` and `fa report`. No request: without a file the text says what to do.
pub fn load_prices(cache: &Path, ticker: &str) -> Result<Vec<PricePoint>, String> {
    let path = cache_path(cache, ticker);
    if path.is_file() {
        return read_cache(&path);
    }
    Err(format!("no price file {} and this command gets none; `fa prices get {}` makes it (Tiingo key: TIINGO_API_KEY)", path.display(), ticker.to_uppercase()))
}

/// The last close (the price of the verdict), if there is one.
pub fn last_close(prices: &[PricePoint]) -> Option<f64> {
    prices.last().map(|p| p.close).filter(|c| c.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fixture() -> Value {
        let path = format!("{}/tests/fixtures/market/yahoo_prices.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn points(v: &Value) -> Vec<PricePoint> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|r| PricePoint {
                date: r["date"].as_str().unwrap().to_string(),
                open: r["open"].as_f64().unwrap(),
                high: r["high"].as_f64().unwrap(),
                low: r["low"].as_f64().unwrap(),
                close: r["close"].as_f64().unwrap(),
                volume: r["volume"].as_i64().unwrap(),
            })
            .collect()
    }

    #[test]
    fn cache_round_trip_keeps_the_python_format() {
        let dir = std::env::temp_dir().join(format!("fa-prices-{}", std::process::id()));
        let path = dir.join("TEST").join("prices.json");
        let prices = points(&fixture()["expected"]);
        write_cache(&path, &prices).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("[\n  {\n    \"date\": \"2024-03-07\",\n    \"open\": 98.362929,"), "{text}");
        assert_eq!(read_cache(&path).unwrap(), prices);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stored_file_is_read_and_no_file_gives_a_message() {
        let dir = std::env::temp_dir().join(format!("fa-prices-load-{}", std::process::id()));
        let prices = points(&fixture()["expected"]);
        write_cache(&cache_path(&dir, "test"), &prices).unwrap();
        assert_eq!(load_prices(&dir, "TEST").unwrap(), prices);
        let e = load_prices(&dir, "NONE").unwrap_err();
        assert!(e.contains("no price file") && e.contains("fa prices get NONE"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nan_in_a_cache_file_is_read() {
        let dir = std::env::temp_dir().join(format!("fa-prices-nan-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("T")).unwrap();
        std::fs::write(dir.join("T/prices.json"), r#"[{"date":"2020-01-02","open":NaN,"high":2.0,"low":1.0,"close":1.5,"volume":10}]"#).unwrap();
        let p = read_cache(&dir.join("T/prices.json")).unwrap();
        assert!(p[0].open.is_nan() && p[0].high == 2.0 && p[0].volume == 10);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn last_close_ignores_nan() {
        assert_eq!(last_close(&[]), None);
        let mut p = points(&fixture()["expected"]);
        assert_eq!(last_close(&p), Some(108.0));
        p.last_mut().unwrap().close = f64::NAN;
        assert_eq!(last_close(&p), None);
    }
}
