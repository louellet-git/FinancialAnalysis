//! Option chains for the paper trader: the quotes of one underlying, from the Alpaca `indicative` feed.
//!
//! `Chains::live` gets a chain with `market::options_cli::fetch_alpaca` (the client and the request limit of the other
//! Alpaca reads), one time for each symbol of a run, and `from_snapshot` makes a `Chain` of it. No file is written.
//! The feed is the free one: its bid and ask are modified quotes, not the OPRA quotes. An index (SPX, XSP and so on)
//! is refused: no bot uses one, and Alpaca has no level of an index. No Cboe request is made (T-20261121-cboe-off).
//! The option name parser is also used by `market::options_cli` and `market::option_history`.

use super::calendar::{days_from_civil, parse_iso, Date};
use super::pricing::Quote;
use crate::market::alpaca::{self, ChainItem};
use crate::market::options::{self, OptionChainSnapshot};
use crate::market::options_cli::fetch_alpaca;
use crate::market::option_arb::is_european;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveQuote {
    pub bid: f64,
    pub ask: f64,
    pub iv: f64,
    pub delta: f64,
    pub volume: f64,
    pub open_interest: f64,
    /// The time of the quote, UTC seconds.
    pub time: Option<i64>,
}

/// All quotes of one underlying.
#[derive(Debug)]
pub struct Chain {
    pub symbol: String,
    /// Key: expiry, call, strike in thousandths of a dollar.
    quotes: HashMap<(Date, bool, i64), LiveQuote>,
}

/// `SPY261120C00728000`: root, expiry YYMMDD, C or P, strike in thousandths. `None` for any other
/// root (for example `B1SPY...`, the adjusted options) or a bad text.
pub(crate) fn parse_option(text: &str, root: &str) -> Option<(Date, bool, i64)> {
    let rest = text.strip_prefix(root)?;
    let b = rest.as_bytes();
    if b.len() != 15 || !b.iter().enumerate().all(|(i, c)| if i == 6 { *c == b'C' || *c == b'P' } else { c.is_ascii_digit() }) {
        return None;
    }
    let n = |a: usize, z: usize| rest[a..z].parse::<i64>().ok();
    let date = days_from_civil(2000 + n(0, 2)? as i32, n(2, 4)? as u32, n(4, 6)? as u32);
    Some((date, b[6] == b'C', n(7, 15)?))
}

impl Chain {
    /// A chain from its parts (the caller owns the source).
    pub fn new(symbol: &str, quotes: HashMap<(Date, bool, i64), LiveQuote>) -> Chain {
        Chain { symbol: symbol.to_string(), quotes }
    }

    /// The adapter: the snapshot gives bid, ask, implied volatility and volume; the reply items give the delta and the
    /// quote time of each contract. A missing number is NaN, and `quote` refuses it.
    pub fn from_snapshot(snap: &OptionChainSnapshot, items: &[ChainItem]) -> Chain {
        let by_symbol: HashMap<&str, &ChainItem> = items.iter().map(|i| (i.symbol.as_str(), i)).collect();
        let mut quotes = HashMap::new();
        for q in &snap.quotes {
            let Some(expiry) = parse_iso(&q.expiry) else { continue };
            let item = by_symbol.get(q.contract_symbol.as_str());
            let n = |x: Option<f64>| x.unwrap_or(f64::NAN);
            quotes.insert(
                (expiry, q.option_type == "call", (q.strike * 1000.0).round() as i64),
                LiveQuote {
                    bid: n(q.bid),
                    ask: n(q.ask),
                    iv: n(q.implied_volatility),
                    delta: n(item.and_then(|i| i.delta)),
                    volume: n(q.volume.map(|v| v as f64)),
                    open_interest: n(q.open_interest.map(|v| v as f64)),
                    time: item.and_then(|i| i.quote_t),
                },
            );
        }
        Chain::new(&snap.ticker, quotes)
    }

    /// The counts for a line to a person: calls, puts, and the usable calls and puts.
    pub fn counts(&self) -> [usize; 4] {
        let mut n = [0; 4];
        for &(expiry, call, thousandths) in self.quotes.keys() {
            let side = usize::from(!call);
            n[side] += 1;
            if self.quote(call, thousandths as f64 / 1000.0, expiry).is_some() {
                n[2 + side] += 1;
            }
        }
        n
    }

    pub fn len(&self) -> usize {
        self.quotes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.quotes.is_empty()
    }

    /// Test only: take the volatility from one quote.
    #[cfg(test)]
    pub(crate) fn drop_volatility(&mut self, call: bool, strike: f64, expiry: Date) {
        self.quotes.get_mut(&(expiry, call, (strike * 1000.0).round() as i64)).expect("listed").iv = f64::NAN;
    }

    /// The raw quote of one option, if the chain lists it.
    pub fn get(&self, call: bool, strike: f64, expiry: Date) -> Option<&LiveQuote> {
        self.quotes.get(&(expiry, call, (strike * 1000.0).round() as i64))
    }

    /// A usable quote: the chain lists the option with `bid > 0`, `ask >= bid` and an implied volatility above 0.
    /// Otherwise `None` (the caller uses the model price).
    pub fn quote(&self, call: bool, strike: f64, expiry: Date) -> Option<Quote> {
        let q = self.get(call, strike, expiry)?;
        if !(q.bid > 0.0 && q.ask >= q.bid && q.iv > 0.0) {
            return None;
        }
        Some(Quote { bid: q.bid, ask: q.ask, mid: 0.5 * (q.bid + q.ask), iv: q.iv, delta: if q.delta.is_nan() { 0.0 } else { q.delta } })
    }
}

type Source = Box<dyn FnMut(&str) -> Result<Chain, String>>;

/// The chains of one run. The source is asked one time for each symbol; a failure is kept too. `default` has no source.
#[derive(Default)]
pub struct Chains {
    source: Option<Source>,
    cache: HashMap<String, Result<Arc<Chain>, String>>,
}

/// The chain of the Alpaca indicative feed (GET requests only). It prints the counts to stderr, no quote.
fn alpaca_chain(repo: &Path, symbol: &str) -> Result<Chain, String> {
    let now = alpaca::now_utc();
    let f = fetch_alpaca(repo, symbol, &alpaca::ny_day(now).0, None, None, &options::utc_stamp(now).0)?;
    let chain = Chain::from_snapshot(&f.snap, &f.items);
    let [calls, puts, usable_calls, usable_puts] = chain.counts();
    eprintln!("fa: {symbol} indicative chain: {calls} calls ({usable_calls} usable), {puts} puts ({usable_puts} usable), {} requests", f.requests);
    if chain.is_empty() {
        return Err("the indicative chain is empty".into());
    }
    Ok(chain)
}

impl Chains {
    /// The chains from the Alpaca indicative feed. No request is made before `get`.
    pub fn live(repo: &Path) -> Chains {
        let repo = repo.to_path_buf();
        Chains::with_source(Box::new(move |symbol| alpaca_chain(&repo, symbol)))
    }

    pub fn with_source(source: Source) -> Chains {
        Chains { source: Some(source), cache: HashMap::new() }
    }

    /// Put a chain in (the tests use this).
    pub fn insert(&mut self, chain: Chain) {
        self.cache.insert(chain.symbol.clone(), Ok(Arc::new(chain)));
    }

    pub fn get(&mut self, symbol: &str) -> Result<Arc<Chain>, String> {
        if is_european(symbol) {
            return Err(format!("{symbol} is an index: the paper trader reads no index chain (Alpaca has no index level)"));
        }
        let source = &mut self.source;
        self.cache
            .entry(symbol.to_string())
            .or_insert_with(|| match source {
                Some(f) => f(symbol).map(Arc::new),
                None => Err("no chain source".into()),
            })
            .clone()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Two expiries of SPY, one option with no ask, one with bid 0, one with no volatility (invented values).
    pub fn fixture() -> Chain {
        let (d1, d2) = (days_from_civil(2026, 11, 20), days_from_civil(2026, 11, 27));
        let lq = |bid: f64, ask: f64, iv: f64, delta: f64, volume: f64, oi: f64| LiveQuote { bid, ask, iv, delta, volume, open_interest: oi, time: None };
        let nan = f64::NAN;
        let mut q = HashMap::new();
        q.insert((d1, true, 736_000), lq(3.1, 3.2, 0.15, 0.48, 5000.0, 100.0));
        q.insert((d1, true, 737_000), lq(2.5, 2.6, 0.15, 0.4, nan, nan));
        q.insert((d1, false, 735_000), lq(2.0, 2.1, 0.16, -0.45, nan, nan));
        q.insert((d1, false, 730_000), lq(0.0, 0.0, 0.0, 0.0, nan, nan));
        q.insert((d1, false, 725_000), lq(0.0, 0.03, 0.2, -0.05, nan, nan));
        q.insert((d2, true, 736_500), lq(4.0, 4.2, 0.17, nan, nan, nan));
        q.insert((d2, true, 737_500), lq(3.0, 3.2, nan, 0.3, nan, nan));
        Chain::new("SPY", q)
    }

    #[test]
    fn parses_the_option_names() {
        assert_eq!(parse_option("SPY261120C00728000", "SPY"), Some((days_from_civil(2026, 11, 20), true, 728_000)));
        assert_eq!(parse_option("SPY261120P00728500", "SPY"), Some((days_from_civil(2026, 11, 20), false, 728_500)));
        assert_eq!(parse_option("B1SPY261120C00728000", "SPY"), None);
        assert_eq!(parse_option("SPYG261120C00728000", "SPY"), None);
        assert_eq!(parse_option("SPY261120X00728000", "SPY"), None);
        assert_eq!(parse_option("SPY2611", "SPY"), None);
    }

    #[test]
    fn quotes_come_from_the_chain_and_bad_ones_do_not() {
        let c = fixture();
        assert_eq!(c.len(), 7);
        assert_eq!(c.counts(), [4, 3, 3, 1]);
        let exp = days_from_civil(2026, 11, 20);
        let q = c.quote(true, 736.0, exp).unwrap();
        assert_eq!((q.bid, q.ask, q.iv, q.delta), (3.1, 3.2, 0.15, 0.48));
        assert!((q.mid - 3.15).abs() < 1e-12);
        // A strike with decimals matches in thousandths.
        assert!(c.get(true, 736.5, days_from_civil(2026, 11, 27)).is_some());
        // No ask, or bid 0, is no price. The missing strike and expiry are none.
        assert!(c.get(false, 730.0, exp).is_some() && c.quote(false, 730.0, exp).is_none());
        assert!(c.get(false, 725.0, exp).is_some() && c.quote(false, 725.0, exp).is_none());
        assert!(c.quote(true, 999.0, exp).is_none());
        assert!(c.quote(true, 736.0, exp + 7).is_none());
        // No delta is not a failure; no volatility is.
        assert_eq!(c.quote(true, 736.5, days_from_civil(2026, 11, 27)).unwrap().delta, 0.0);
        assert!(c.quote(true, 737.5, days_from_civil(2026, 11, 27)).is_none());
    }

    #[test]
    fn the_adapter_reads_an_alpaca_reply() {
        // Invented values: a call, a put, a call with no ask, a put with no volatility, a put with an old quote.
        let page = serde_json::json!({"snapshots": {
            "SPY261120C00700000": {"latestQuote": {"bp": 7.0, "ap": 7.5, "t": "2026-11-19T15:00:00.5Z"}, "impliedVolatility": 0.21, "greeks": {"delta": 0.55}},
            "SPY261120P00700000": {"latestQuote": {"bp": 6.0, "ap": 6.4, "t": "2026-11-19T15:01:00Z"}, "impliedVolatility": 0.22, "greeks": {"delta": -0.45}},
            "SPY261120C00701000": {"latestQuote": {"bp": 5.0, "ap": 0.0, "t": "2026-11-19T15:00:00Z"}, "impliedVolatility": 0.2},
            "SPY261120P00701000": {"latestQuote": {"bp": 4.0, "ap": 4.4, "t": "2026-11-19T15:00:00Z"}},
            "SPY261120P00699000": {"latestQuote": {"bp": 3.0, "ap": 3.3, "t": "2026-11-13T20:59:00Z"}, "impliedVolatility": 0.25},
        }});
        let items = alpaca::parse_chain(&page).unwrap();
        let snap = crate::market::options_cli::chain_snapshot(&items, "spy", "2026-11-19", Some(700.2), "indicative", &["SPY".to_string()]);
        let c = Chain::from_snapshot(&snap, &items);
        let exp = days_from_civil(2026, 11, 20);
        assert_eq!((c.symbol.as_str(), c.len()), ("SPY", 5));
        let t = |s: &str| alpaca::parse_rfc3339(s);
        let call = c.quote(true, 700.0, exp).unwrap();
        assert_eq!((call.bid, call.ask, call.iv, call.delta), (7.0, 7.5, 0.21, 0.55));
        let put = c.quote(false, 700.0, exp).unwrap();
        assert_eq!((put.bid, put.ask, put.iv, put.delta), (6.0, 6.4, 0.22, -0.45));
        assert_eq!(c.get(false, 700.0, exp).unwrap().time, t("2026-11-19T15:01:00Z"));
        assert!(c.quote(true, 701.0, exp).is_none(), "no ask");
        assert!(c.quote(false, 701.0, exp).is_none(), "no volatility");
        // An old quote is a quote; its time says that it is old.
        assert!(c.quote(false, 699.0, exp).is_some());
        assert_eq!(c.get(false, 699.0, exp).unwrap().time, t("2026-11-13T20:59:00Z"));
    }

    #[test]
    fn the_source_is_asked_one_time_for_each_symbol_and_never_for_an_index() {
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = asked.clone();
        let mut chains = Chains::with_source(Box::new(move |s| {
            log.borrow_mut().push(s.to_string());
            if s == "SPY" { Ok(fixture()) } else { Err("HTTP 429".into()) }
        }));
        for _ in 0..2 {
            assert_eq!(chains.get("SPY").unwrap().len(), 7);
            assert_eq!(chains.get("QQQ").unwrap_err(), "HTTP 429");
        }
        for index in ["SPX", "XSP"] {
            assert!(chains.get(index).unwrap_err().contains("is an index"));
        }
        assert_eq!(*asked.borrow(), ["SPY", "QQQ"]);
        assert!(Chains::default().get("SPY").is_err());
    }
}
