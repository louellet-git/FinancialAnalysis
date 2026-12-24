//! Alpaca Market Data API: daily and intraday stock bars, option contracts, option bars and option
//! chain snapshots. A published API with a free key (the Basic plan; a paper account is enough, see #230).
//!
//! The code follows the official documentation read on 2026-11-19 (URLs in each function). It was NOT run
//! against the real server: there was no key. Each parser is a function of the reply text, and each
//! test uses a text built from the documented reply.
//!
//! - Base addresses: `https://data.alpaca.markets` (data) and `https://paper-api.alpaca.markets` (the contract
//!   list of the trading API). Both are constants. The contract list is read with the data keys, so no setting changes
//!   its host (`APCA_API_BASE_URL` is NOT read), and its host is compared exactly before the request.
//! - Authentication: the headers `APCA-API-KEY-ID` and `APCA-API-SECRET-KEY`, never the URL. The keys come from
//!   the environment (`APCA_API_KEY_ID`, `APCA_API_SECRET_KEY`), else from `<repo>/.env`. Each error text has
//!   the key values taken out.
//! - Free plan: the feed `iex` (stocks) and `indicative` (options), 200 requests each minute. This client waits
//!   0.4 second between two requests (150 each minute).
//! - Paging: a reply has `next_page_token`; the next request gives it as `page_token`. The `limit` counts data
//!   points of all symbols together, and the points are sorted by symbol and then by time.

use super::keys::{read_key, scrub_all, urlenc};
use super::price_source::{finite_rows, sort_dedupe_rows, FetchError, Get, PriceSource, Row};
use super::round6;
use crate::trading::calendar::{iso, ny_offset, parse_iso};
use serde_json::Value;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub const KEY_ID_ENV: &str = "APCA_API_KEY_ID";
pub const SECRET_ENV: &str = "APCA_API_SECRET_KEY";
pub const TRADING_BASE_ENV: &str = "APCA_API_BASE_URL";
pub const FEED_ENV: &str = "APCA_DATA_FEED";
pub const DATA_BASE: &str = "https://data.alpaca.markets";
pub const TRADING_BASE: &str = "https://paper-api.alpaca.markets";
/// Seconds between two requests (the free plan allows 200 each minute).
pub const PAUSE_SECONDS: f64 = 0.4;
/// The stock history of the free plan starts in 2016 (`docs/about-market-data-api`).
pub const FIRST_DAY: &str = "2016-01-01";
/// The largest page of bars (`limit`, stock bars and option bars).
pub const BARS_LIMIT: usize = 10_000;
/// Symbols in one request of stock bars. The documentation names no limit for stock bars; the option
/// endpoints name 100. This is the cautious value.
pub const SYMBOLS_PER_REQUEST: usize = 100;

#[derive(Clone)]
pub struct Keys {
    pub id: String,
    pub secret: String,
}

impl Keys {
    /// Both keys, or `None` when one is missing.
    pub fn read(repo: &Path) -> Option<Keys> {
        Some(Keys { id: read_key(repo, KEY_ID_ENV)?, secret: read_key(repo, SECRET_ENV)? })
    }
    pub fn scrub(&self, text: &str) -> String {
        scrub_all(text, &[&self.id, &self.secret])
    }
}

/// The feed of the stock data: `APCA_DATA_FEED`, else `iex` (the only feed without a paid plan).
pub fn feed_from_env() -> String {
    std::env::var(FEED_ENV).ok().map(|f| f.trim().to_lowercase()).filter(|f| matches!(f.as_str(), "iex" | "sip" | "otc")).unwrap_or_else(|| "iex".into())
}

/// The host of the contract list: the constant. The variable `TRADING_BASE_ENV` is not read: the data keys go to this host, so a setting must not
/// move them to another host (docs/QUALITY-STANDARDS.md section 8, control 1).
pub fn trading_base() -> String {
    TRADING_BASE.to_string()
}

/// The host of an https URL, exactly as written: `None` for a URL that is not https, has a user, a port, an escape or a
/// space. The order code (`trading/algo/paper/`) and the contract list use this one function; the data module never
/// calls the order code.
pub fn exact_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let bad = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '@' | ':' | '\\' | '%');
    if host.is_empty() || host.chars().any(bad) || url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }
    Some(host)
}

/// The URL of the contract list. The parsed host must equal the host of `TRADING_BASE`, exactly (the same compare as the order path); any other
/// result is an error and no request is made.
pub fn contracts_url(underlying: &str, status: &str, expiry_from: &str, expiry_to: &str, strike_min: f64, strike_max: f64) -> Result<String, FetchError> {
    contracts_url_of_type(underlying, status, expiry_from, expiry_to, strike_min, strike_max, true)
}

/// `contracts_url` for the calls (`call`) or the puts.
pub fn contracts_url_of_type(underlying: &str, status: &str, expiry_from: &str, expiry_to: &str, strike_min: f64, strike_max: f64, call: bool) -> Result<String, FetchError> {
    let kind = if call { "call" } else { "put" };
    let url = format!(
        "{}/v2/options/contracts?underlying_symbols={underlying}&status={status}&expiration_date_gte={expiry_from}&expiration_date_lte={expiry_to}&strike_price_gte={strike_min:.2}&strike_price_lte={strike_max:.2}&type={kind}&limit=10000",
        trading_base()
    );
    if exact_host(&url) != TRADING_BASE.strip_prefix("https://") {
        return Err(FetchError::Failed("refused: the contract list URL is not on the paper host".into()));
    }
    Ok(url)
}

/// A client that sends the keys in headers, counts its requests, and takes the keys out of each error.
pub struct Client {
    keys: Keys,
    get: Get,
    count: Cell<usize>,
}

impl Client {
    pub fn new(keys: Keys, get: Get) -> Client {
        Client { keys, get, count: Cell::new(0) }
    }

    /// The real server.
    pub fn live(keys: Keys) -> Client {
        let (id, secret) = (keys.id.clone(), keys.secret.clone());
        let scrub_keys = keys.clone();
        let get: Get = Box::new(move |url| {
            let headers = [("APCA-API-KEY-ID", id.as_str()), ("APCA-API-SECRET-KEY", secret.as_str())];
            crate::hostnet::get_api(url, &headers, PAUSE_SECONDS).map_err(|e| scrub_keys.scrub(&e))
        });
        Client::new(keys, get)
    }

    /// The number of requests so far.
    pub fn requests(&self) -> usize {
        self.count.get()
    }

    /// One request, no paging (a read with a `limit` that must not follow `next_page_token`).
    pub fn get_one(&self, url: &str) -> Result<Value, FetchError> {
        self.call(url)
    }

    fn call(&self, url: &str) -> Result<Value, FetchError> {
        self.count.set(self.count.get() + 1);
        let bytes = (self.get)(url).map_err(|e| super::price_source::classify(self.keys.scrub(&e)))?;
        serde_json::from_slice(&bytes).map_err(|e| FetchError::Failed(self.keys.scrub(&format!("Alpaca reply is not JSON: {e}"))))
    }

    /// Request `base` and its next pages. `each` reads one page. `base` has a query already.
    pub fn paged(&self, base: &str, mut each: impl FnMut(&Value) -> Result<(), String>) -> Result<(), FetchError> {
        let mut token: Option<String> = None;
        for _ in 0..1_000_000 {
            let url = match &token {
                Some(t) => format!("{base}&page_token={}", urlenc(t)),
                None => base.to_string(),
            };
            let page = self.call(&url)?;
            each(&page).map_err(|e| FetchError::Failed(self.keys.scrub(&e)))?;
            token = page["next_page_token"].as_str().filter(|t| !t.is_empty()).map(String::from);
            if token.is_none() {
                return Ok(());
            }
        }
        Err(FetchError::Failed("Alpaca paging did not end".into()))
    }
}

// ---------------------------------------------------------------- time

/// UTC seconds of an RFC 3339 text (`2024-01-18T05:00:00Z`, with a fraction or an offset `-05:00`).
pub fn parse_rfc3339(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() < 20 || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let day = parse_iso(text)? as i64;
    let n = |a: usize, z: usize| text.get(a..z)?.parse::<i64>().ok();
    let secs = day * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let mut rest = &text[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    match rest {
        "Z" | "z" => Some(secs),
        _ if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) && rest.as_bytes()[3] == b':' => {
            let off = rest[1..3].parse::<i64>().ok()? * 3600 + rest[4..6].parse::<i64>().ok()? * 60;
            Some(if rest.starts_with('+') { secs - off } else { secs + off })
        }
        _ => None,
    }
}

/// The New York date (`YYYY-MM-DD`) and the second of that day for a UTC second.
pub fn ny_day(utc: i64) -> (String, i64) {
    let local = utc + ny_offset(utc);
    (iso(local.div_euclid(86_400) as i32), local.rem_euclid(86_400))
}

pub fn now_utc() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

// ---------------------------------------------------------------- bars

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub utc: i64,
    pub o: f64,
    pub h: f64,
    pub l: f64,
    pub c: f64,
    pub v: f64,
}

/// The bars of one page, by symbol. Documentation: `https://docs.alpaca.markets/reference/stockbars` and
/// `.../optionbars`: `{"bars": {"AAPL": [{"t","o","h","l","c","v","n","vw"}]}, "next_page_token": ...}`.
/// `"bars": null` is an empty page. An error reply has a `message`.
pub fn parse_bars(page: &Value) -> Result<BTreeMap<String, Vec<Bar>>, String> {
    let bars = match page.get("bars") {
        Some(Value::Object(m)) => m,
        Some(Value::Null) => return Ok(BTreeMap::new()),
        _ => {
            let msg = page["message"].as_str().map(|m| m.chars().take(200).collect::<String>());
            return Err(match msg {
                Some(m) => format!("Alpaca error: {m}"),
                None => "Alpaca reply has no bars".into(),
            });
        }
    };
    let mut out = BTreeMap::new();
    for (symbol, list) in bars {
        let mut v = Vec::new();
        for b in list.as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let (Some(utc), Some(o), Some(h), Some(l), Some(c)) = (b["t"].as_str().and_then(parse_rfc3339), b["o"].as_f64(), b["h"].as_f64(), b["l"].as_f64(), b["c"].as_f64()) else { continue };
            v.push(Bar { utc, o, h, l, c, v: b["v"].as_f64().unwrap_or(0.0) });
        }
        out.insert(symbol.clone(), v);
    }
    Ok(out)
}

/// The day of the end of a request: no `end` when the window reaches today (the free plan cannot ask
/// for the latest 15 minutes, and the default of the API is 15 minutes ago), else the end of that day.
fn end_param(to: &str, today: &str) -> String {
    if to >= today {
        String::new()
    } else {
        format!("&end={to}T23:59:59Z")
    }
}

/// A request of stock bars. `timeframe` is `1Day`, `5Min`, ... `adjustment` is `raw`, `split`, `dividend` or `all`.
/// `today` is the date of today (a window that reaches it has no `end`).
pub struct StockQuery<'a> {
    pub symbols: &'a [String],
    pub timeframe: &'a str,
    pub start: &'a str,
    pub to: &'a str,
    pub today: &'a str,
    pub adjustment: &'a str,
    pub feed: &'a str,
}

impl Client {
    /// Bars of stocks. Documentation: `GET /v2/stocks/bars` (https://docs.alpaca.markets/reference/stockbars).
    pub fn stock_bars(&self, q: &StockQuery) -> Result<BTreeMap<String, Vec<Bar>>, FetchError> {
        let base = format!(
            "{DATA_BASE}/v2/stocks/bars?symbols={}&timeframe={}&start={}{}&limit={BARS_LIMIT}&adjustment={}&feed={}&sort=asc",
            q.symbols.join(","),
            q.timeframe,
            q.start,
            end_param(q.to, q.today),
            q.adjustment,
            q.feed
        );
        let mut all: BTreeMap<String, Vec<Bar>> = BTreeMap::new();
        self.paged(&base, |page| {
            for (s, mut v) in parse_bars(page)? {
                all.entry(s).or_default().append(&mut v);
            }
            Ok(())
        })?;
        Ok(all)
    }

    /// Daily bars of option contracts, up to 100 symbols in one request.
    /// Documentation: `GET /v1beta1/options/bars` (https://docs.alpaca.markets/reference/optionbars).
    /// A window that reaches today (New York date) has no `end`, as for the stock bars: an `end` later than
    /// 15 minutes ago asks for recent OPRA data, and the free plan gets HTTP 403 ("OPRA agreement is not signed").
    pub fn option_bars(&self, contracts: &[String], from: &str, to: &str) -> Result<BTreeMap<String, Vec<Bar>>, FetchError> {
        let today = ny_day(now_utc()).0;
        let base = format!("{DATA_BASE}/v1beta1/options/bars?symbols={}&timeframe=1Day&start={from}{}&limit={BARS_LIMIT}&sort=asc", contracts.join(","), end_param(to, &today));
        let mut all: BTreeMap<String, Vec<Bar>> = BTreeMap::new();
        self.paged(&base, |page| {
            for (s, mut v) in parse_bars(page)? {
                all.entry(s).or_default().append(&mut v);
            }
            Ok(())
        })?;
        Ok(all)
    }
}

/// The ONE function from a store name to an Alpaca symbol: Alpaca writes a share class with a dot (`BRK.B`), the store with a dash (`BRK-B`).
/// Each stock read uses it, and keeps the answer under the store name.
pub fn api_symbol(ticker: &str) -> String {
    ticker.to_uppercase().replace('-', ".")
}

/// The daily rows of the bars of one stock. A bar is at midnight New York time (the API gives 04:00 or
/// 05:00 UTC). The row of today stays out until 16:20 New York time (the session ended, and the free plan
/// is 15 minutes late).
pub fn daily_rows(bars: &[Bar], now_utc: i64) -> Vec<Row> {
    let (today, now_secs) = ny_day(now_utc);
    let rows = bars
        .iter()
        .filter_map(|b| {
            let (date, _) = ny_day(b.utc);
            if date == today && now_secs < 16 * 3600 + 20 * 60 {
                return None;
            }
            Some(Row { date, open: round6(b.o), high: round6(b.h), low: round6(b.l), close: round6(b.c), volume: b.v as i64, adj_close: None, dividend: None, split: None })
        })
        .collect();
    finite_rows(sort_dedupe_rows(rows))
}

// ---------------------------------------------------------------- price source

/// The price source `alpaca`: daily bars of the stock bars endpoint with `adjustment=split` (the same
/// series as the Nasdaq source: split adjusted, not dividend adjusted; the record of the cache says so).
/// Many symbols go in one request, so 1,000 tickers are a small number of requests.
pub struct Alpaca {
    client: Client,
    feed: String,
    now: fn() -> i64,
}

impl Alpaca {
    pub fn new(client: Client, feed: &str, now: fn() -> i64) -> Alpaca {
        Alpaca { client, feed: feed.to_string(), now }
    }
    pub fn live(keys: Keys) -> Alpaca {
        Alpaca::new(Client::live(keys), &feed_from_env(), now_utc)
    }
    pub fn requests(&self) -> usize {
        self.client.requests()
    }
}

impl PriceSource for Alpaca {
    fn name(&self) -> &'static str {
        "alpaca"
    }
    fn adjusts_dividends(&self) -> bool {
        false
    }
    fn detail(&self) -> Option<String> {
        Some(format!("feed={} adjustment=split", self.feed))
    }
    fn batch_size(&self) -> usize {
        SYMBOLS_PER_REQUEST
    }
    fn fetch(&self, ticker: &str, from: Option<&str>, to: &str) -> Result<Vec<Row>, FetchError> {
        Ok(self.fetch_many(&[ticker.to_uppercase()], from, to)?.remove(&ticker.to_uppercase()).unwrap_or_default())
    }
    fn fetch_many(&self, tickers: &[String], from: Option<&str>, to: &str) -> Result<HashMap<String, Vec<Row>>, FetchError> {
        let now = (self.now)();
        let today = iso((now.div_euclid(86_400)) as i32);
        let start = from.filter(|f| *f > FIRST_DAY).unwrap_or(FIRST_DAY);
        let mut out = HashMap::new();
        for chunk in tickers.chunks(SYMBOLS_PER_REQUEST) {
            let api: Vec<String> = chunk.iter().map(|t| api_symbol(t)).collect();
            let bars = self.client.stock_bars(&StockQuery { symbols: &api, timeframe: "1Day", start, to, today: &today, adjustment: "split", feed: &self.feed })?;
            for t in chunk {
                let rows = bars.get(&api_symbol(t)).map(|b| daily_rows(b, now)).unwrap_or_default();
                out.insert(t.to_uppercase(), rows);
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- option contracts and chain

#[derive(Debug, Clone, PartialEq)]
pub struct ContractInfo {
    pub symbol: String,
    pub expiry: String,
    pub call: bool,
    pub strike: f64,
    /// The open interest of the contract list (`open_interest`, text in the reply), the count of the day before. `None` when the field is missing.
    pub open_interest: Option<f64>,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// One page of `GET /v2/options/contracts` (https://docs.alpaca.markets/reference/get-options-contracts):
/// `{"option_contracts": [{"symbol","expiration_date","type","strike_price", ...}], "next_page_token"}`.
/// The strike can be text or a number.
pub fn parse_contracts(page: &Value) -> Result<Vec<ContractInfo>, String> {
    let list = match page.get("option_contracts") {
        Some(Value::Array(a)) => a,
        Some(Value::Null) => return Ok(Vec::new()),
        _ => return Err(format!("Alpaca error: {}", page["message"].as_str().unwrap_or("no option_contracts").chars().take(200).collect::<String>())),
    };
    let mut out = Vec::new();
    for c in list {
        let (Some(symbol), Some(expiry), Some(kind), Some(strike)) = (c["symbol"].as_str(), c["expiration_date"].as_str(), c["type"].as_str(), number(&c["strike_price"])) else { continue };
        out.push(ContractInfo { symbol: symbol.to_string(), expiry: expiry.chars().take(10).collect(), call: kind.eq_ignore_ascii_case("call"), strike, open_interest: number(&c["open_interest"]).filter(|x| x.is_finite() && *x >= 0.0) });
    }
    Ok(out)
}

impl Client {
    /// The contracts of an underlying with an expiry in a window and a strike in a range. `status` is `active` or
    /// `inactive` (expired). The depth of the inactive list is not in the documentation (#231).
    pub fn contracts(&self, underlying: &str, status: &str, expiry_from: &str, expiry_to: &str, strike_min: f64, strike_max: f64) -> Result<Vec<ContractInfo>, FetchError> {
        self.contracts_of_type(underlying, status, expiry_from, expiry_to, strike_min, strike_max, true)
    }

    /// `contracts` for the calls (`call`) or the puts.
    #[allow(clippy::too_many_arguments)]
    pub fn contracts_of_type(&self, underlying: &str, status: &str, expiry_from: &str, expiry_to: &str, strike_min: f64, strike_max: f64, call: bool) -> Result<Vec<ContractInfo>, FetchError> {
        let base = contracts_url_of_type(underlying, status, expiry_from, expiry_to, strike_min, strike_max, call)?;
        let mut all = Vec::new();
        self.paged(&base, |page| {
            all.extend(parse_contracts(page)?);
            Ok(())
        })?;
        Ok(all)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChainItem {
    pub symbol: String,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub last: Option<f64>,
    pub iv: Option<f64>,
    /// `greeks.delta` of the snapshot.
    pub delta: Option<f64>,
    pub volume: Option<f64>,
    /// The time of the latest quote (`latestQuote.t`), UTC seconds.
    pub quote_t: Option<i64>,
    /// `openInterest` of the snapshot, when the reply has the field (the indicative feed of 2026-11-30 has not).
    pub open_interest: Option<f64>,
}

/// One page of `GET /v1beta1/options/snapshots/{underlying}` (https://docs.alpaca.markets/reference/optionchain):
/// `{"snapshots": {"AAPL240426C00162500": {"latestQuote": {"bp","ap",...}, "latestTrade": {"p",...}, "greeks": {...},
/// "impliedVolatility": 0.337, "dailyBar": {...}}}, "next_page_token": ...}`.
pub fn parse_chain(page: &Value) -> Result<Vec<ChainItem>, String> {
    let Some(map) = page.get("snapshots").and_then(Value::as_object) else {
        return Err(format!("Alpaca error: {}", page["message"].as_str().unwrap_or("no snapshots").chars().take(200).collect::<String>()));
    };
    let pos = |v: &Value| v.as_f64().filter(|x| x.is_finite() && *x > 0.0);
    Ok(map
        .iter()
        .map(|(symbol, s)| ChainItem {
            symbol: symbol.clone(),
            bid: pos(&s["latestQuote"]["bp"]),
            ask: pos(&s["latestQuote"]["ap"]),
            last: pos(&s["latestTrade"]["p"]),
            iv: s["impliedVolatility"].as_f64().filter(|x| x.is_finite()),
            delta: s["greeks"]["delta"].as_f64().filter(|x| x.is_finite()),
            volume: s["dailyBar"]["v"].as_f64(),
            quote_t: s["latestQuote"]["t"].as_str().and_then(parse_rfc3339),
            open_interest: number(&s["openInterest"]).filter(|x| x.is_finite() && *x >= 0.0),
        })
        .collect())
}

impl Client {
    /// The snapshots of named contracts (one request, no paging): `GET /v1beta1/options/snapshots?symbols=A,B&feed=indicative`
    /// (https://docs.alpaca.markets/reference/optionsnapshots). The reply has the shape of the chain page.
    pub fn option_snapshots(&self, symbols: &[String], feed: &str) -> Result<Vec<ChainItem>, FetchError> {
        let url = format!("{DATA_BASE}/v1beta1/options/snapshots?symbols={}&feed={feed}", symbols.join(","));
        let page = self.get_one(&url)?;
        parse_chain(&page).map_err(FetchError::Failed)
    }
}

impl Client {
    /// The whole chain of an underlying, all pages. `feed` is `indicative` (free) or `opra`.
    pub fn chain(&self, underlying: &str, feed: &str) -> Result<Vec<ChainItem>, FetchError> {
        let base = format!("{DATA_BASE}/v1beta1/options/snapshots/{}?feed={feed}&limit=1000", underlying.to_uppercase());
        let mut all = Vec::new();
        self.paged(&base, |page| {
            all.extend(parse_chain(page)?);
            Ok(())
        })?;
        Ok(all)
    }
}

#[cfg(test)]
#[path = "alpaca_tests.rs"]
mod tests;
