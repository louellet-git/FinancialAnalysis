//! The inputs of the engine. `Replay` reads a recorded file or stored bars. `Live` polls a `QuoteFeed`.
//!
//! `QuoteFeed` has one read function. No type here has a function that sends an order.

use super::Input;
use crate::market::alpaca::{self, ny_day, Client, DATA_BASE};
use std::path::PathBuf;
use crate::trading::calendar::{parse_iso, weekday};
use crate::trading::data::{file_name, read_series};
use std::path::Path;

/// The spread that a stored bar gets (USD): a bar has no bid and ask. One cent is the usual SPY spread.
pub const BAR_SPREAD: f64 = 0.01;
/// A live quote older than this (seconds) is stale while the market is open: the engine does not use it.
pub const STALE_SECS: i64 = 10;
/// 09:30 New York, in seconds of the day.
pub const OPEN_SECS: i64 = 9 * 3600 + 30 * 60;

pub enum Next {
    Input(Input),
    End(String),
}

pub trait Source {
    fn next(&mut self) -> Next;
}

// ---------------------------------------------------------------- replay

pub struct Replay {
    inputs: std::vec::IntoIter<Input>,
}

impl Replay {
    pub fn new(inputs: Vec<Input>) -> Replay {
        Replay { inputs: inputs.into_iter() }
    }
}

impl Source for Replay {
    fn next(&mut self) -> Next {
        match self.inputs.next() {
            Some(i) => Next::Input(i),
            None => Next::End("end of input".into()),
        }
    }
}

/// The lines of a recorded input file (`<strategy>-inputs.jsonl`). It refuses an input with a data time after
/// its read time, a bad price, or a read time that goes back (a look-ahead guard).
pub fn read_recorded(path: &Path) -> Result<Vec<Input>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out: Vec<Input> = vec![];
    for (n, l) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let i: Input = serde_json::from_str(l).map_err(|e| format!("{} line {}: {e}", path.display(), n + 1))?;
        i.check().map_err(|e| format!("{} line {}: {e}", path.display(), n + 1))?;
        if out.last().is_some_and(|p| i.read_ms < p.read_ms) {
            return Err(format!("{} line {}: read_ms goes back (inputs out of order)", path.display(), n + 1));
        }
        out.push(i);
    }
    Ok(out)
}

/// The inputs of a list of bars `(open ms, bar minutes, open, close)`. A bar gives two inputs:
/// the CLOSE (kind `bar`, known at open + length) is what the strategy decides on, and the next bar's OPEN
/// (kind `bar_open`, at the open time) is where an order fills. Order: by time, a close before an open
/// of the same time.
pub fn bar_inputs(symbol: &str, bars: &[(i64, i64, f64, f64)]) -> Vec<Input> {
    let mk = |ms: i64, px: f64, kind: &str| Input { quote_ms: ms, read_ms: ms, symbol: symbol.into(), bid: px - BAR_SPREAD / 2.0, ask: px + BAR_SPREAD / 2.0, kind: kind.into() };
    let mut ev: Vec<(i64, u8, Input)> = vec![];
    for &(open_ms, minutes, o, c) in bars {
        ev.push((open_ms, 1, mk(open_ms, o, "bar_open")));
        let close_ms = open_ms + minutes * 60_000;
        ev.push((close_ms, 0, mk(close_ms, c, "bar")));
    }
    ev.sort_by_key(|(t, rank, _)| (*t, *rank));
    ev.into_iter().map(|(_, _, i)| i).collect()
}

/// The bars of one New York date from the store: `<SYMBOL>_1m.csv`, else `<SYMBOL>_5m.csv`.
/// Returns the inputs, the file name used and the bar length in minutes.
pub fn read_stored_bars(store_dir: &Path, symbol: &str, date: &str) -> Result<(Vec<Input>, String, i64), String> {
    let day = parse_iso(date).ok_or_else(|| format!("bad date '{date}' (use YYYY-MM-DD)"))?;
    let mut tried = vec![];
    for (interval, minutes) in [("1m", 1i64), ("5m", 5)] {
        let name = file_name(symbol, interval);
        let path = store_dir.join(&name);
        if !path.exists() {
            continue;
        }
        let s = read_series(&path)?;
        let bars: Vec<(i64, i64, f64, f64)> = (0..s.len()).filter(|&i| s.date[i] == day && s.px.close[i].is_finite() && s.px.open[i].is_finite()).map(|i| (s.utc[i] * 1000, minutes, s.px.open[i], s.px.close[i])).collect();
        if !bars.is_empty() {
            let out = bar_inputs(symbol, &bars);
            for i in &out {
                i.check()?;
            }
            return Ok((out, name, minutes));
        }
        let (a, b) = (s.date.first().map(|d| crate::trading::calendar::iso(*d)), s.date.last().map(|d| crate::trading::calendar::iso(*d)));
        tried.push(format!("{name} has no bars on {date} (it covers {} to {})", a.unwrap_or_default(), b.unwrap_or_default()));
    }
    if tried.is_empty() {
        tried.push(format!("no {} or {} in {}", file_name(symbol, "1m"), file_name(symbol, "5m"), store_dir.display()));
    }
    Err(tried.join("; "))
}

// ---------------------------------------------------------------- live

/// One read of the latest quote. It is a read function only.
pub trait QuoteFeed {
    /// `(quote time in ms, bid, ask)`.
    fn read(&mut self) -> Result<(i64, f64, f64), String>;
    /// Requests sent so far (for the request rate).
    fn requests(&self) -> usize;
}

/// A URL that this module can send: `GET` on the Alpaca DATA host, a stock-data path only. The field is private:
/// the only ways to make one are the functions below. A test asserts the host and the method.
pub struct DataUrl(String);

impl DataUrl {
    pub const HOST: &'static str = DATA_BASE;
    pub const METHOD: &'static str = "GET";
    fn new(path: &str) -> DataUrl {
        assert!(path.starts_with("/v2/stocks/"), "algo sends stock data paths only");
        DataUrl(format!("{}{path}", DataUrl::HOST))
    }
    pub fn latest_quote(symbol: &str, feed: &str) -> DataUrl {
        DataUrl::new(&format!("/v2/stocks/quotes/latest?symbols={symbol}&feed={feed}"))
    }
    /// The last minute bars of a symbol, newest first: `GET /v2/stocks/<symbol>/bars` (read only; `sort=desc` with `limit` gives the newest).
    /// `start` is an RFC 3339 time (the New York midnight): without it Alpaca starts at the beginning of the day.
    pub fn minute_bars(symbol: &str, feed: &str, start: &str, limit: usize) -> DataUrl {
        DataUrl::new(&format!("/v2/stocks/{symbol}/bars?timeframe=1Min&limit={limit}&feed={feed}&sort=desc&start={start}"))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The only client of the algo code. It has one function, a read (`GET`) of a `DataUrl`.
pub struct DataClient {
    client: Client,
}

impl DataClient {
    pub fn new(client: Client) -> DataClient {
        DataClient { client }
    }
    pub fn get(&self, url: &DataUrl, each: impl FnMut(&serde_json::Value) -> Result<(), String>) -> Result<(), String> {
        self.client.paged(url.as_str(), each).map_err(|e| format!("{e:?}"))
    }
    /// One page only (no paging): for a read that has a `limit`.
    pub fn get_one(&self, url: &DataUrl) -> Result<serde_json::Value, String> {
        self.client.get_one(url.as_str()).map_err(|e| format!("{e:?}"))
    }
    pub fn requests(&self) -> usize {
        self.client.requests()
    }
}

/// The Alpaca latest quote of one stock: `GET /v2/stocks/quotes/latest`.
pub struct AlpacaQuotes {
    client: DataClient,
    symbol: String,
    feed: String,
}

impl AlpacaQuotes {
    pub fn new(client: DataClient, symbol: &str, feed: &str) -> AlpacaQuotes {
        AlpacaQuotes { client, symbol: alpaca::api_symbol(symbol), feed: feed.to_string() }
    }
}

impl QuoteFeed for AlpacaQuotes {
    fn read(&mut self) -> Result<(i64, f64, f64), String> {
        let url = DataUrl::latest_quote(&self.symbol, &self.feed);
        let mut out = Err("no quote in the reply".to_string());
        self.client.get(&url, |page| {
            out = parse_latest_quote(page, &self.symbol);
            Ok(())
        })?;
        out
    }
    fn requests(&self) -> usize {
        self.client.requests()
    }
}

/// A bar older than this (seconds, after its end) makes the warm-up refuse: the data is not from this session.
pub const MAX_BAR_AGE_SECS: i64 = 300;

/// The closes of the last completed one-minute bars, oldest first, from the reply of `DataUrl::minute_bars` (`{"bars": [{"t": "...Z", "c": 1.0, ...}]}`).
/// A bar of the present minute is dropped (it is not complete). It takes at most `want` bars; the newest must end at most `MAX_BAR_AGE_SECS` ago.
pub fn parse_minute_bars(page: &serde_json::Value, now_secs: i64, want: usize) -> Result<Vec<f64>, String> {
    let list = page["bars"].as_array().ok_or_else(|| match page["message"].as_str() {
        Some(m) => format!("Alpaca error: {}", m.chars().take(200).collect::<String>()),
        None => "no bars in the reply".to_string(),
    })?;
    let mut bars: Vec<(i64, f64)> = vec![];
    for b in list {
        let (Some(t), Some(c)) = (b["t"].as_str().and_then(alpaca::parse_rfc3339), b["c"].as_f64()) else {
            return Err("a bar has no readable time or close".into());
        };
        if !(c.is_finite() && c > 0.0) {
            return Err(format!("a bar has a bad close {c}"));
        }
        if t + 60 <= now_secs {
            bars.push((t, c));
        }
    }
    bars.sort_by_key(|b| b.0);
    let skip = bars.len().saturating_sub(want);
    let bars = &bars[skip..];
    let Some(last) = bars.last() else { return Err("no completed minute bar".into()) };
    if now_secs - (last.0 + 60) > MAX_BAR_AGE_SECS {
        return Err(format!("the newest bar ended {} s ago: not from this session", now_secs - (last.0 + 60)));
    }
    Ok(bars.iter().map(|b| b.1).collect())
}

/// The warm-up of a strategy window: the closes of the last `want` completed minute bars of today (read only, the data host).
pub fn warm_up_closes(client: &DataClient, symbol: &str, feed: &str, now_secs: i64, want: usize) -> Result<Vec<f64>, String> {
    let (_, tod) = ny_day(now_secs);
    let start = crate::usage::format_utc(now_secs - tod);
    let page = client.get_one(&DataUrl::minute_bars(&alpaca::api_symbol(symbol), feed, &start, want + 1))?;
    parse_minute_bars(&page, now_secs, want)
}

/// `{"quotes": {"SPY": {"t": "...Z", "ap": 1.0, "bp": 1.0, ...}}}`. Documentation: `GET /v2/stocks/quotes/latest`.
pub fn parse_latest_quote(page: &serde_json::Value, symbol: &str) -> Result<(i64, f64, f64), String> {
    let q = &page["quotes"][symbol];
    let (Some(t), Some(ap), Some(bp)) = (q["t"].as_str(), q["ap"].as_f64(), q["bp"].as_f64()) else {
        return Err(match page["message"].as_str() {
            Some(m) => format!("Alpaca error: {}", m.chars().take(200).collect::<String>()),
            None => format!("no quote for {symbol} in the reply"),
        });
    };
    let secs = alpaca::parse_rfc3339(t).ok_or_else(|| format!("bad quote time '{t}'"))?;
    // The fraction of a second, in ms.
    let frac = t.split_once('.').map(|(_, r)| r.chars().take_while(|c| c.is_ascii_digit()).take(3).collect::<String>()).unwrap_or_default();
    let ms = if frac.is_empty() { 0 } else { format!("{frac:0<3}").parse::<i64>().unwrap_or(0) };
    if !(bp > 0.0 && ap >= bp) {
        return Err(format!("bad quote: bid {bp}, ask {ap}"));
    }
    Ok((secs * 1000 + ms, bp, ap))
}

pub struct Live<F: QuoteFeed> {
    feed: F,
    kill_file: Option<PathBuf>,
    symbol: String,
    poll_ms: u64,
    until_secs: i64,
    stale_secs: i64,
    stop_file: PathBuf,
    now_ms: Box<dyn FnMut() -> i64>,
    sleep_ms: Box<dyn FnMut(u64)>,
    started: bool,
    errors: usize,
}

impl<F: QuoteFeed> Live<F> {
    pub fn new(feed: F, symbol: &str, poll_ms: u64, until_secs: i64, stale_secs: i64, stop_file: PathBuf, now_ms: Box<dyn FnMut() -> i64>, sleep_ms: Box<dyn FnMut(u64)>) -> Live<F> {
        Live { feed, kill_file: None, symbol: symbol.into(), poll_ms, until_secs, stale_secs, stop_file, now_ms, sleep_ms, started: false, errors: 0 }
    }
    /// A second kill file (the committed `trading/algo/KILL` of the repo checkout): the loop ends when it exists.
    pub fn with_kill_file(mut self, path: PathBuf) -> Self {
        self.kill_file = Some(path);
        self
    }
    pub fn requests(&self) -> usize {
        self.feed.requests()
    }
}

impl<F: QuoteFeed> Source for Live<F> {
    fn next(&mut self) -> Next {
        loop {
            if self.started {
                (self.sleep_ms)(self.poll_ms);
            }
            self.started = true;
            if super::marker_present(&self.stop_file) || self.kill_file.as_ref().is_some_and(|k| super::marker_present(k)) {
                return Next::End("kill file".into());
            }
            let now = (self.now_ms)();
            let secs = now.div_euclid(1000);
            let (date, tod) = ny_day(secs);
            if parse_iso(&date).is_some_and(|d| weekday(d) >= 5) {
                return Next::End("market closed (weekend)".into());
            }
            if tod >= self.until_secs {
                return Next::End("end time".into());
            }
            if tod < OPEN_SECS {
                continue; // wait for the open
            }
            let open_ms = (secs - tod + OPEN_SECS) * 1000;
            match self.feed.read() {
                Err(e) => {
                    self.errors += 1;
                    if self.errors >= 5 {
                        return Next::End(format!("5 read errors in a row, the last: {e}"));
                    }
                }
                Ok((quote_ms, bid, ask)) => {
                    self.errors = 0;
                    let read_ms = (self.now_ms)();
                    // A stale quote (a holiday, a halt, or the quote of the close of the day before) is not used.
                    if read_ms - quote_ms > self.stale_secs * 1000 || quote_ms < open_ms {
                        continue;
                    }
                    return Next::Input(Input { quote_ms, read_ms, symbol: self.symbol.clone(), bid, ask, kind: "quote".into() });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn parses_a_documented_quote_reply() {
        let page = serde_json::json!({"quotes": {"SPY": {"t": "2026-09-21T14:13:20.123456789Z", "ap": 100.1, "as": 1, "bp": 99.9, "bs": 2}}});
        let (ms, bid, ask) = parse_latest_quote(&page, "SPY").unwrap();
        assert_eq!((ms, bid, ask), (1_790_000_000_123, 99.9, 100.1));
        assert!(parse_latest_quote(&serde_json::json!({"message": "forbidden"}), "SPY").unwrap_err().contains("forbidden"));
        let crossed = serde_json::json!({"quotes": {"SPY": {"t": "2026-09-21T14:13:20Z", "ap": 99.0, "bp": 99.9}}});
        assert!(parse_latest_quote(&crossed, "SPY").is_err());
    }

    struct Fake(Vec<Result<(i64, f64, f64), String>>, usize);
    impl QuoteFeed for Fake {
        fn read(&mut self) -> Result<(i64, f64, f64), String> {
            self.1 += 1;
            self.0.remove(0)
        }
        fn requests(&self) -> usize {
            self.1
        }
    }

    const T0: i64 = 1_790_000_000_000; // 2026-09-21 10:13:20 New York, a Monday

    fn no_stop() -> PathBuf {
        std::env::temp_dir().join("fa-algo-no-such-stop-file")
    }

    fn live_with(feed: Fake, clock: &Rc<RefCell<i64>>, until: i64, stale: i64, stop: PathBuf) -> Live<Fake> {
        let (c1, c2) = (clock.clone(), clock.clone());
        Live::new(feed, "SPY", 1000, until, stale, stop, Box::new(move || *c1.borrow()), Box::new(move |ms| *c2.borrow_mut() += ms as i64))
    }

    #[test]
    fn live_loop_with_a_fake_feed() {
        let clock = Rc::new(RefCell::new(T0));
        let feed = Fake(vec![Ok((T0 - 40, 99.9, 100.1)), Err("boom".into()), Ok((T0 + 1900, 100.0, 100.2))], 0);
        let mut live = live_with(feed, &clock, 10 * 3600 + 14 * 60, STALE_SECS, no_stop());
        let Next::Input(a) = live.next() else { panic!() };
        assert_eq!((a.quote_ms, a.read_ms, a.kind.as_str()), (T0 - 40, T0, "quote"));
        let Next::Input(b) = live.next() else { panic!() }; // the error is skipped
        assert_eq!(b.read_ms, T0 + 2000);
        assert!(a.check().is_ok() && b.check().is_ok());
        assert_eq!(live.requests(), 3);
        // The clock passes 10:14:00: the source ends.
        *clock.borrow_mut() = T0 + 41_000;
        assert!(matches!(live.next(), Next::End(_)));
    }

    #[test]
    fn live_ends_after_five_errors() {
        let clock = Rc::new(RefCell::new(T0));
        let feed = Fake((0..5).map(|_| Err("x".to_string())).collect(), 0);
        let mut live = live_with(feed, &clock, 16 * 3600, STALE_SECS, no_stop());
        assert!(matches!(live.next(), Next::End(m) if m.contains("5 read errors")));
    }

    #[test]
    fn live_skips_a_quote_older_than_10_seconds_and_a_quote_older_than_the_open() {
        let clock = Rc::new(RefCell::new(T0));
        // 15 s old: stale. The next is 0.5 s old.
        let feed = Fake(vec![Ok((T0 - 15_000, 99.9, 100.1)), Ok((T0 + 500, 99.9, 100.1))], 0);
        let mut live = live_with(feed, &clock, 16 * 3600, STALE_SECS, no_stop());
        let Next::Input(i) = live.next() else { panic!() };
        assert_eq!(i.quote_ms, T0 + 500);
        // With a stale limit of one day, the quote of 08:00 (before the 09:30 open) is still skipped.
        let before_open = T0 - 3 * 3600 * 1000;
        let feed = Fake(vec![Ok((before_open, 99.9, 100.1)), Ok((T0 + 5_500, 99.9, 100.1))], 0);
        let mut live = live_with(feed, &clock, 16 * 3600, 86_400, no_stop());
        let Next::Input(i) = live.next() else { panic!() };
        assert!(i.quote_ms >= T0);
    }

    /// A reply of the minute bars, newest first (`sort=desc`): the present minute and 21 minutes before it. The close of an older minute is lower.
    fn bars_page(now_secs: i64) -> serde_json::Value {
        let minute = now_secs - now_secs.rem_euclid(60);
        let bars: Vec<serde_json::Value> = (0..22).map(|k| serde_json::json!({"t": crate::usage::format_utc(minute - 60 * k), "o": 1.0, "h": 1.0, "l": 1.0, "c": 100.0 + (21 - k) as f64 * 0.01, "v": 10, "n": 2, "vw": 100.0})).collect();
        serde_json::json!({"bars": bars, "symbol": "SPY", "next_page_token": "more"})
    }

    #[test]
    fn minute_bars_give_the_last_20_completed_closes_oldest_first() {
        let now = 1_790_000_030; // 14:13:50 UTC: the bar of 14:13 is not complete
        let closes = parse_minute_bars(&bars_page(now), now, 20).unwrap();
        assert_eq!(closes.len(), 20);
        assert!((closes[0] - 100.01).abs() < 1e-9 && (closes[19] - 100.20).abs() < 1e-9, "{closes:?}");
        assert!(closes.windows(2).all(|w| w[0] < w[1]), "oldest first");
        // Fewer bars than wanted (the open of the session): what exists is used.
        let few = serde_json::json!({"bars": bars_page(now)["bars"].as_array().unwrap()[..4].to_vec()});
        assert_eq!(parse_minute_bars(&few, now, 20).unwrap().len(), 3, "the present minute is dropped");
        // Old data, no bars, a bad close and an error message are refused.
        assert!(parse_minute_bars(&bars_page(now), now + 3600, 20).unwrap_err().contains("not from this session"));
        assert!(parse_minute_bars(&serde_json::json!({"bars": []}), now, 20).is_err());
        assert!(parse_minute_bars(&serde_json::json!({"bars": null}), now, 20).is_err());
        assert!(parse_minute_bars(&serde_json::json!({"bars": [{"t": "2026-09-21T14:10:00Z", "c": -1.0}]}), now, 20).is_err());
        assert!(parse_minute_bars(&serde_json::json!({"message": "forbidden"}), now, 20).unwrap_err().contains("forbidden"));
    }

    #[test]
    fn the_warm_up_is_one_read_on_the_data_host_with_the_bars_path_and_never_pages() {
        let now = 1_790_000_030;
        let seen: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));
        let s2 = seen.clone();
        let get: crate::market::price_source::Get = Box::new(move |url| {
            s2.borrow_mut().push(url.to_string());
            Ok(bars_page(now).to_string().into_bytes())
        });
        let client = DataClient::new(Client::new(alpaca::Keys { id: "id".into(), secret: "secret".into() }, get));
        let closes = warm_up_closes(&client, "SPY", "iex", now, 20).unwrap();
        assert_eq!(closes.len(), 20);
        let urls = seen.borrow();
        assert_eq!(urls.len(), 1, "the next_page_token is not followed");
        // The New York midnight of 2026-09-21 (EDT) is 04:00 UTC.
        assert_eq!(urls[0], "https://data.alpaca.markets/v2/stocks/SPY/bars?timeframe=1Min&limit=21&feed=iex&sort=desc&start=2026-09-21T04:00:00Z");
        assert!(!urls[0].contains("paper") && !urls[0].contains("order"));
        assert_eq!(client.requests(), 1);
    }

    #[test]
    fn live_also_stops_at_the_second_kill_file_while_it_waits() {
        let path = std::env::temp_dir().join(format!("fa-algo-live-kill-{}", std::process::id()));
        std::fs::write(&path, "stop").unwrap();
        let clock = Rc::new(RefCell::new(T0 - 2 * 3600 * 1000)); // 08:13 New York: before the open
        let mut live = live_with(Fake(vec![], 0), &clock, 16 * 3600, STALE_SECS, no_stop()).with_kill_file(path.clone());
        let next = live.next();
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(next, Next::End(m) if m == "kill file"));
        assert_eq!(live.requests(), 0);
    }

    #[test]
    fn live_checks_the_kill_file_while_it_waits_for_the_open() {
        let path = std::env::temp_dir().join(format!("fa-algo-live-stop-{}", std::process::id()));
        std::fs::write(&path, "stop").unwrap();
        let clock = Rc::new(RefCell::new(T0 - 2 * 3600 * 1000)); // 08:13 New York: before the open
        let mut live = live_with(Fake(vec![], 0), &clock, 16 * 3600, STALE_SECS, path.clone());
        let next = live.next();
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(next, Next::End(m) if m == "kill file"));
        assert_eq!(live.requests(), 0);
    }

    #[test]
    fn the_data_client_sends_get_on_the_data_host_only() {
        assert_eq!(DataUrl::METHOD, "GET");
        let seen: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));
        let s2 = seen.clone();
        let get: crate::market::price_source::Get = Box::new(move |url| {
            s2.borrow_mut().push(url.to_string());
            Ok(br#"{"quotes": {"SPY": {"t": "2026-09-21T14:13:20.5Z", "ap": 100.1, "bp": 99.9}}}"#.to_vec())
        });
        let client = Client::new(alpaca::Keys { id: "id".into(), secret: "secret".into() }, get);
        let mut quotes = AlpacaQuotes::new(DataClient::new(client), "SPY", "iex");
        assert_eq!(quotes.read().unwrap(), (1_790_000_000_500, 99.9, 100.1));
        let urls = seen.borrow();
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://data.alpaca.markets/v2/stocks/"), "{}", urls[0]);
        assert!(!urls[0].contains("order") && !urls[0].contains("paper"));
        assert_eq!(quotes.requests(), 1);
        // A path outside the stock data paths panics at once.
        let r = std::panic::catch_unwind(|| DataUrl::new("/v2/account"));
        assert!(r.is_err());
    }

    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// The text without call noise (`.to_string()`, `.into()`, `String::from(`, `.to_owned()`), quotes, plus signs, commas,
    /// brackets and white space: `"a" + "b"`, `concat!("a", "b")` and `"a".to_string() + "b"` join.
    fn squeeze(text: &str) -> String {
        let mut t = text.to_string();
        for noise in [".to_string()", ".into()", "String::from(", ".to_owned()"] {
            t = t.replace(noise, "");
        }
        t.chars().filter(|c| !matches!(c, '"' | '+' | ',' | '(' | ')' | '[' | ']' | ' ' | '\t' | '\n' | '\r')).collect()
    }

    /// The words that the guard looks for. They are built from pieces that sit in different statements, so that this
    /// test file does not match itself.
    struct Words {
        order_path: String,
        slash_word: String,
        quoted_word: String,
        word: String,
        paper_host: String,
        tbase: String,
        api_host: String,
        post: String,
    }

    fn words() -> Words {
        let w1 = "/v2/";
        let h1 = "paper";
        let h2 = "-api";
        let t1 = "trading";
        let t2 = "_base";
        let m1 = "api.alpaca";
        let q1 = "post";
        let q2 = "_json";
        let e1 = "ord";
        let e2 = "ers";
        let w2 = format!("{e1}{e2}");
        Words {
            order_path: format!("{w1}{w2}"),
            slash_word: format!("/{w2}"),
            quoted_word: format!("\"{w2}\""),
            word: w2,
            paper_host: format!("{h1}{h2}"),
            tbase: format!("{t1}{t2}"),
            api_host: format!("{m1}.markets"),
            post: format!("{q1}{q2}"),
        }
    }

    /// The count of each needle that a file may have (the existing GET-only uses of the trading base in `market/alpaca.rs`
    /// and the host list of `hostnet.rs`; the BLS post of `rates.rs` with its test fakes). Anything else is 0.
    fn allowed(w: &Words, rel: &str, needle: &str) -> usize {
        let table: [(&str, &str, usize); 10] = [
            ("hostnet.rs", &w.paper_host, 1),
            // market/alpaca.rs: the contract list is pinned to the constant host (`contracts_url`) and its test names the lookalike hosts.
            ("market/alpaca.rs", &w.paper_host, 6),
            ("market/alpaca.rs", &w.tbase, 14),
            ("hostnet.rs", &w.api_host, 2),
            ("market/alpaca.rs", &w.api_host, 5),
            ("hostnet.rs", &w.post, 2),
            ("rates.rs", &w.post, 4),
            ("rates_tests.rs", &w.post, 2),
            ("market/fred_api.rs", &w.post, 1),
            ("never", "never", 0),
        ];
        table.iter().find(|(f, n, _)| *f == rel && *n == needle).map(|t| t.2).unwrap_or(0)
    }

    /// The folder of the paper broker. Each file of it has the rules of an order file.
    const PAPER_DIR: &str = "trading/algo/paper/";
    /// The order files: the files of the paper broker that hold order code, and the run of the sleeve dcf-stocks (S3, new
    /// order code: the gate "Order code (paper only)"). Each other file of `PAPER_DIR` also has the rules of each file of
    /// the repo, so order code in one more file is caught.
    const ORDER_FILES: [&str; 19] = [
        "trading/algo/paper/broker_read.rs",
        "trading/algo/paper/broker_state_tests.rs",
        "trading/algo/paper/envelope_tests.rs",
        "trading/algo/paper/helpers_tests.rs",
        "trading/algo/paper/history.rs",
        "trading/algo/paper/hook.rs",
        "trading/algo/paper/hook_close.rs",
        "trading/algo/paper/hook_option_tests.rs",
        "trading/algo/paper/hook_orders.rs",
        "trading/algo/paper/hook_start.rs",
        "trading/algo/paper/hook_tests.rs",
        "trading/algo/paper/report_tests.rs",
        "trading/algo/paper/sleeves.rs",
        "trading/algo/paper/stops_tests.rs",
        "trading/algo/paper/tasks_tests.rs",
        "trading/algo/paper/test_support.rs",
        "trading/algo/paper/transport.rs",
        "trading/algo/paper/transport_tests.rs",
        "trading/algo/targets_run.rs",
    ];
    /// The module list of the paper broker: it says which files of the folder are test modules.
    const PAPER_MOD: &str = include_str!("paper/mod.rs");

    /// The part of a file that the code rules of an order file read. In `PAPER_DIR` it is the whole file, or nothing for a
    /// file that `paper/mod.rs` declares as a test module. In another order file it is the text before the first `#[cfg(test)]`.
    fn order_code<'a>(rel: &str, raw: &'a str) -> &'a str {
        let Some(name) = rel.strip_prefix(PAPER_DIR).and_then(|f| f.strip_suffix(".rs")) else {
            return raw.split("#[cfg(test)]").next().unwrap_or("");
        };
        let lines: Vec<&str> = PAPER_MOD.lines().collect();
        let decl = [format!("mod {name};"), format!("pub mod {name};")];
        if lines.windows(2).any(|w| w[0] == "#[cfg(test)]" && decl.iter().any(|d| d == w[1])) { "" } else { raw }
    }

    /// The rules for the order file. It may have the orders path and the paper host constant, and nothing else:
    /// - the live host never appears (each match of the live host name must be the end of the paper host name);
    /// - the code (`order_code`) reads no `APCA_` variable (the data keys, the base URL setting), has no trading base helper
    ///   and no JSON post helper;
    /// - each host in a string of that code (`https://` and a letter) is the paper host.
    fn order_file_violations(w: &Words, rel: &str, raw: &str) -> Vec<String> {
        let mut out = vec![];
        let low = squeeze(raw).to_lowercase();
        let mut from = 0;
        while let Some(i) = low[from..].find(&w.api_host) {
            let at = from + i;
            if !low[..at].ends_with("paper-") {
                out.push(format!("{rel}: the live host appears (not as the paper host)"));
            }
            from = at + w.api_host.len();
        }
        let code = order_code(rel, raw);
        if code.contains("APCA_") {
            out.push(format!("{rel}: order code reads an APCA_ variable"));
        }
        let code_low = squeeze(code).to_lowercase();
        for needle in [&w.tbase, &w.post, &"apca_".to_string()] {
            if code_low.contains(&needle.to_lowercase()) {
                out.push(format!("{rel}: order code uses '{needle}'"));
            }
        }
        let own = format!("https://{}", w.paper_host);
        for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
            let mut rest = line;
            while let Some(i) = rest.find("https://") {
                let after = &rest[i + 8..];
                if after.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && !rest[i..].starts_with(&own) {
                    out.push(format!("{rel}: a host other than the paper host in order code: {line}"));
                }
                rest = after;
            }
        }
        out
    }

    /// The problems of one file (the path under `src`, the text).
    fn violations(w: &Words, rel: &str, raw: &str) -> Vec<String> {
        if ORDER_FILES.contains(&rel) {
            return order_file_violations(w, rel, raw);
        }
        let sq = squeeze(raw);
        let mut out = if rel.starts_with(PAPER_DIR) { order_file_violations(w, rel, raw) } else { vec![] };
        if sq.contains(&w.order_path) {
            out.push(format!("{rel} has an orders endpoint"));
        }
        if raw.contains(&w.quoted_word) || sq.contains(&w.slash_word) {
            out.push(format!("{rel} has an orders path or word"));
        }
        // A path built from calls: the data path prefix with the word within 40 characters after it.
        let prefix = &w.order_path[..4];
        let mut from = 0;
        while let Some(i) = sq[from..].find(prefix) {
            let at = from + i + prefix.len();
            let window: String = sq[at..].chars().take(40).collect();
            if window.contains(&w.word) {
                out.push(format!("{rel} builds an orders path"));
            }
            from = at;
        }
        let low = sq.to_lowercase();
        for needle in [&w.paper_host, &w.tbase, &w.api_host, &w.post] {
            let (n, ok) = (low.matches(&needle.to_lowercase()).count(), allowed(w, rel, needle));
            if n != ok {
                out.push(format!("{rel}: '{needle}' found {n} times, allowed {ok}"));
            }
        }
        out
    }

    /// A TRIPWIRE, not a proof. It scans every `*.rs` file under `rust/src` for an order endpoint, a trading host, the
    /// trading base helper and a post call, and it joins pieces of strings built with `+`, `concat!`, `.to_string()`
    /// and the like. A determined author can still hide a word. The real protection is that `fa algo` uses only
    /// `DataClient` and `DataUrl`, which send `GET` on the data host and nothing else.
    #[test]
    fn no_order_code_in_the_repo() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        rs_files(&root, &mut files);
        assert!(files.len() > 100, "the walk found {} files", files.len());
        let w = words();
        let mut bad = vec![];
        for f in &files {
            let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            bad.extend(violations(&w, &rel, &std::fs::read_to_string(f).unwrap()));
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn the_tripwire_catches_planted_forms() {
        let w = words();
        let word = &w.word;
        let planted = [
            format!("fn f(base: &str) -> String {{ format!(\"{{}}/v2/{{}}\", base, \"{}\".to_string() + \"{}\") }}", &word[..3], &word[3..]),
            format!("use crate::hostnet::{{{}}}; fn f() {{ {}(u, b, 1.0); }}", w.post, w.post),
            format!("const U: &str = concat!(\"https://{}\", \"{}\", \"/v2/\", \"{}\");", &w.paper_host[..5], &w.paper_host[5..], word),
        ];
        for text in &planted {
            assert!(!violations(&w, "trading/algo/planted.rs", text).is_empty(), "not caught: {text}");
        }
        // The order files and each file of the paper broker: the real one is clean; a planted live host, a planted setting,
        // a planted other host and a planted post are caught.
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut paper = vec![];
        rs_files(&src.join(PAPER_DIR), &mut paper);
        let paper: Vec<String> = paper.iter().map(|p| p.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/")).collect();
        for f in ORDER_FILES {
            assert!(src.join(f).is_file(), "{f}");
        }
        let live = ["api", "alpaca", "markets"].join(".");
        let var = ["APCA", "API", "BASE", "URL"].join("_");
        let mut code_files = 0;
        for f in ORDER_FILES.iter().copied().chain(paper.iter().map(String::as_str)) {
            let real = std::fs::read_to_string(src.join(f)).unwrap();
            assert!(violations(&w, f, &real).is_empty(), "{f}: {:?}", violations(&w, f, &real));
            let mut planted_order = vec![
                format!("{real}\nconst L: &str = \"https://{live}\";\n"),
                format!("{real}\nconst L: &str = \"https://{}\" ;\nconst M: &str = \"{live}\";\n", w.paper_host),
            ];
            // A test module has no code part: only the live host rule reads it (as the test part of an order file).
            if !order_code(f, &real).is_empty() {
                code_files += 1;
                for line in [format!("fn f() {{ std::env::var(\"{var}\"); }}"), "const O: &str = \"https://evil.example.com/x\";".to_string(), format!("fn g() {{ {}(u, b, 1.0); }}", w.post)] {
                    // At the end of a file of the paper broker; before the tests of another order file.
                    planted_order.push(if f.starts_with(PAPER_DIR) { format!("{real}\n{line}\n") } else { real.replacen("#[cfg(test)]", &format!("{line}\n#[cfg(test)]"), 1) });
                }
            }
            for text in &planted_order {
                assert!(!violations(&w, f, text).is_empty(), "{f} not caught: {}", &text[text.len().saturating_sub(120)..]);
            }
        }
        assert!(code_files > 20, "{code_files} files with code");
        // Order code in any other file is caught, also in a file next to the order file.
        let order_line = format!("fn f(b: &str) -> String {{ format!(\"{{}}{}\", b) }}", w.order_path);
        for other in ["trading/algo/engine.rs", "trading/algo/cli.rs", "market/alpaca.rs", "trading/algo/paper/planted.rs"] {
            assert!(!violations(&w, other, &order_line).is_empty(), "{other}");
        }
        // The paper host in another file is caught too (only the old read-only uses are in the table).
        assert!(!violations(&w, "trading/algo/cli.rs", &format!("const H: &str = \"https://{}.alpaca.markets\";", w.paper_host)).is_empty());
        // A clean file has no problem.
        assert!(violations(&w, "trading/algo/clean.rs", "fn f() { let u = format!(\"{}/v2/stocks/bars\", base); }").is_empty());
    }

    #[test]
    fn stored_bars_become_close_and_open_inputs() {
        let dir = std::env::temp_dir().join(format!("fa-algo-bars-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SPY_5m.csv"), "Datetime,open,high,low,close,volume\n2026-09-21 09:30:00-04:00,99,1,1,100,5\n2026-09-21 09:35:00-04:00,102,1,1,101,5\n2026-09-22 09:30:00-04:00,1,1,1,102,5\n").unwrap();
        let (v, name, minutes) = read_stored_bars(&dir, "SPY", "2026-09-21").unwrap();
        assert_eq!((name.as_str(), minutes, v.len()), ("SPY_5m.csv", 5, 4));
        // 09:30 EDT = T0 - 2600 s. Order: open 1, close 1 (09:35) before open 2 (09:35), close 2.
        let t = (1_790_000_000 - 2600) * 1000;
        let shape: Vec<(i64, &str)> = v.iter().map(|i| (i.read_ms, i.kind.as_str())).collect();
        assert_eq!(shape, vec![(t, "bar_open"), (t + 300_000, "bar"), (t + 300_000, "bar_open"), (t + 600_000, "bar")]);
        assert!((v[2].mid() - 102.0).abs() < 1e-9 && (v[1].mid() - 100.0).abs() < 1e-9);
        // No input has a data time after its read time.
        assert!(v.iter().all(|i| i.check().is_ok() && i.quote_ms <= i.read_ms));
        assert!(read_stored_bars(&dir, "SPY", "2026-01-05").unwrap_err().contains("no bars"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_look_ahead_guard_refuses_a_planted_read_time_and_a_disorder() {
        // A close bar with read_ms = the bar OPEN: its data (the close) is after its read time.
        let bars = [(T0, 5, 100.0, 101.0)];
        let mut v = bar_inputs("SPY", &bars);
        let close = v.iter_mut().find(|i| i.kind == "bar").unwrap();
        close.read_ms = T0;
        assert!(close.check().unwrap_err().contains("after"));
        let dir = std::env::temp_dir().join(format!("fa-algo-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let line = |i: &Input| serde_json::to_string(i).unwrap();
        let good = bar_inputs("SPY", &bars);
        let p = dir.join("planted.jsonl");
        std::fs::write(&p, v.iter().map(line).collect::<Vec<_>>().join("\n")).unwrap();
        assert!(read_recorded(&p).unwrap_err().contains("after"));
        let p2 = dir.join("order.jsonl");
        std::fs::write(&p2, [line(&good[1]), line(&good[0])].join("\n")).unwrap();
        assert!(read_recorded(&p2).unwrap_err().contains("out of order"));
        let p3 = dir.join("good.jsonl");
        std::fs::write(&p3, good.iter().map(line).collect::<Vec<_>>().join("\n")).unwrap();
        assert_eq!(read_recorded(&p3).unwrap(), good);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
