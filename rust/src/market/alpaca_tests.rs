//! The tests of `alpaca.rs`.

use super::*;
use std::rc::Rc;

fn keys() -> Keys {
    Keys { id: "KEYIDVALUE".into(), secret: "SECRETVALUE99".into() }
}

/// A request of daily bars from 2024-01-01 to `to`; today is 2026-11-19.
fn q<'a>(symbols: &'a [&str], to: &'a str) -> StockQuery<'a> {
    let list: &'a [String] = Box::leak(symbols.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_boxed_slice());
    StockQuery { symbols: list, timeframe: "1Day", start: "2024-01-01", to, today: "2026-11-19", adjustment: "split", feed: "iex" }
}

/// A reply of the documentation: https://docs.alpaca.markets/reference/stockbars
const STOCK: &str = r#"{"bars":{"AAPL":[
        {"t":"2022-01-03T05:00:00Z","o":177.83,"h":182.88,"l":177.71,"c":182.01,"v":104487900,"n":656078,"vw":181.1},
        {"t":"2022-01-04T05:00:00Z","o":182.63,"h":182.94,"l":179.12,"c":179.7,"v":99310400,"n":595980,"vw":180.9},
        {"t":"bad","o":1,"h":1,"l":1,"c":1}]},
        "next_page_token":"QUFQTHxEfDIwMjItMDEtMDRUMDU6MDA6MDAuMDAwMDAwMDAwWg=="}"#;

#[test]
fn rfc3339() {
    assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(parse_rfc3339("2024-01-18T05:00:00Z"), Some(1_705_554_000));
    assert_eq!(parse_rfc3339("2024-01-18T00:00:00-05:00"), Some(1_705_554_000));
    assert_eq!(parse_rfc3339("2024-01-18T05:00:00.123456789Z"), Some(1_705_554_000));
    assert_eq!(parse_rfc3339("2024-01-18"), None);
    assert_eq!(parse_rfc3339("2024-01-18T05:00:00"), None);
}

#[test]
fn stock_bar_page_and_errors() {
    let page: Value = serde_json::from_str(STOCK).unwrap();
    let bars = parse_bars(&page).unwrap();
    assert_eq!(bars["AAPL"].len(), 2, "a bar with a bad time is dropped");
    assert_eq!(bars["AAPL"][0].c, 182.01);
    assert_eq!(parse_bars(&serde_json::json!({"bars": null, "next_page_token": null})).unwrap().len(), 0);
    let err = parse_bars(&serde_json::json!({"message": "forbidden."})).unwrap_err();
    assert!(err.contains("forbidden"), "{err}");
    assert!(parse_bars(&serde_json::json!({})).is_err());
}

#[test]
fn daily_rows_use_the_new_york_date_and_skip_a_running_day() {
    let bars = parse_bars(&serde_json::from_str(STOCK).unwrap()).unwrap().remove("AAPL").unwrap();
    // 2022-01-04 15:00 UTC is 10:00 New York: that day is running.
    let rows = daily_rows(&bars, parse_rfc3339("2022-01-04T15:00:00Z").unwrap());
    assert_eq!(rows.iter().map(|r| r.date.as_str()).collect::<Vec<_>>(), ["2022-01-03"]);
    // After 16:20 New York time the day is complete.
    let rows = daily_rows(&bars, parse_rfc3339("2022-01-04T21:30:00Z").unwrap());
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].close, 179.7);
    assert_eq!(rows[1].volume, 99_310_400);
    assert!(rows.iter().all(|r| r.adj_close.is_none()));
    // A summer bar (04:00 UTC) has the same date.
    assert_eq!(ny_day(parse_rfc3339("2024-06-07T04:00:00Z").unwrap()).0, "2024-06-07");
}

#[test]
fn the_keys_are_in_headers_and_not_in_errors() {
    let seen = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let s2 = seen.clone();
    let client = Client::new(keys(), Box::new(move |url| {
        s2.borrow_mut().push(url.to_string());
        Err("HTTP 401 for x; headers KEYIDVALUE SECRETVALUE99".into())
    }));
    let e = client.stock_bars(&q(&["IBM"], "2024-02-01")).unwrap_err();
    let text = e.to_string();
    assert!(!text.contains("KEYIDVALUE") && !text.contains("SECRETVALUE99") && text.contains("***"), "{text}");
    assert!(seen.borrow().iter().all(|u| !u.contains("KEYIDVALUE") && !u.contains("SECRETVALUE99") && !u.contains("api_key")));
    // A reply that repeats the key is scrubbed too.
    let client = Client::new(keys(), Box::new(|_| Ok(br#"{"message":"bad key KEYIDVALUE"}"#.to_vec())));
    let e = client.stock_bars(&q(&["IBM"], "2024-02-01")).unwrap_err();
    assert!(!e.to_string().contains("KEYIDVALUE"), "{e}");
    let limited = Client::new(keys(), Box::new(|_| Err("HTTP 429 for https://data.alpaca.markets/x".into())));
    assert!(matches!(limited.stock_bars(&q(&["IBM"], "2024-02-01")), Err(FetchError::RateLimited(_))));
}

#[test]
fn the_url_of_stock_bars() {
    let seen = Rc::new(std::cell::RefCell::new(String::new()));
    let s2 = seen.clone();
    let client = Client::new(keys(), Box::new(move |url| {
        *s2.borrow_mut() = url.to_string();
        Ok(br#"{"bars":{},"next_page_token":null}"#.to_vec())
    }));
    client.stock_bars(&q(&["AAPL", "BRK.B"], "2024-02-01")).unwrap();
    let url = seen.borrow().clone();
    assert_eq!(url, "https://data.alpaca.markets/v2/stocks/bars?symbols=AAPL,BRK.B&timeframe=1Day&start=2024-01-01&end=2024-02-01T23:59:59Z&limit=10000&adjustment=split&feed=iex&sort=asc");
    // A window that reaches today has no `end`.
    client.stock_bars(&q(&["AAPL"], "2026-11-19")).unwrap();
    assert!(!seen.borrow().contains("end="));
    assert_eq!(api_symbol("brk-b"), "BRK.B");
}

#[test]
fn the_url_of_option_bars_has_no_end_for_today() {
    let seen = Rc::new(std::cell::RefCell::new(String::new()));
    let s2 = seen.clone();
    let client = Client::new(keys(), Box::new(move |url| {
        *s2.borrow_mut() = url.to_string();
        Ok(br#"{"bars":{},"next_page_token":null}"#.to_vec())
    }));
    let c = vec!["SPY261224C00760000".to_string()];
    client.option_bars(&c, "2024-01-01", "2024-02-01").unwrap();
    assert_eq!(seen.borrow().as_str(), "https://data.alpaca.markets/v1beta1/options/bars?symbols=SPY261224C00760000&timeframe=1Day&start=2024-01-01&end=2024-02-01T23:59:59Z&limit=10000&sort=asc");
    // A window that reaches today has no `end` (an `end` today gets HTTP 403 on the free plan, 2026-12-03).
    let today = ny_day(now_utc()).0;
    client.option_bars(&c, "2024-01-01", &today).unwrap();
    assert!(!seen.borrow().contains("end="), "{}", seen.borrow());
}

// ---- a fake server with the paging rule of the documentation

fn param(url: &str, name: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix(&format!("{name}="))).map(|v| v.replace("%3D", "="))
}

/// Serves bars for the symbols `T0000`... Each symbol has `rows` daily bars. The page has `limit` points of all
/// symbols together, sorted by symbol, then by time (the rule of the documentation); the token is an offset.
fn fake_server(rows: usize, calls: Rc<Cell<usize>>) -> Get {
    Box::new(move |url| {
        calls.set(calls.get() + 1);
        let symbols: Vec<String> = param(url, "symbols").unwrap().split(',').map(String::from).collect();
        let limit: usize = param(url, "limit").map_or(1000, |l| l.parse().unwrap());
        let offset: usize = param(url, "page_token").map_or(0, |t| t.trim_start_matches("QUFQ").trim_end_matches('=').parse().unwrap());
        let total = symbols.len() * rows;
        let mut bars = serde_json::Map::new();
        for i in offset..total.min(offset + limit) {
            let (s, r) = (&symbols[i / rows], i % rows);
            let day = 17_000 + r as i64; // days since 1970; midnight New York is 05:00 UTC in winter, close enough for a fake
            let t = format!("{}T05:00:00Z", iso(day as i32));
            bars.entry(s.clone()).or_insert_with(|| Value::Array(vec![])).as_array_mut().unwrap().push(serde_json::json!({"t": t, "o": 10.0, "h": 11.0, "l": 9.0, "c": 10.5, "v": 100}));
        }
        let next = if offset + limit < total { Value::String(format!("QUFQ{}==", offset + limit)) } else { Value::Null };
        Ok(serde_json::to_vec(&serde_json::json!({"bars": bars, "next_page_token": next})).unwrap())
    })
}

fn tickers(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("T{i:04}")).collect()
}

fn fixed_now() -> i64 {
    parse_rfc3339("2026-11-19T12:00:00Z").unwrap()
}

#[test]
fn one_thousand_tickers_need_ten_requests_for_an_update() {
    let calls = Rc::new(Cell::new(0));
    let src = Alpaca::new(Client::new(keys(), fake_server(7, calls.clone())), "iex", fixed_now);
    let out = src.fetch_many(&tickers(1000), Some("2026-11-07"), "2026-11-19").unwrap();
    assert_eq!(out.len(), 1000);
    assert!(out.values().all(|r| r.len() == 7), "7 rows of 7 days for each ticker");
    assert_eq!(calls.get(), 10, "100 symbols in a request, 700 points fit in one page");
    assert_eq!(src.requests(), 10);
}

#[test]
fn paging_follows_the_token_and_a_full_history_counts_its_pages() {
    // 200 tickers with 2,520 days (10 years): 100 symbols * 2,520 = 252,000 points = 26 pages of 10,000; two chunks.
    let calls = Rc::new(Cell::new(0));
    let src = Alpaca::new(Client::new(keys(), fake_server(2520, calls.clone())), "iex", fixed_now);
    let out = src.fetch_many(&tickers(200), None, "2026-11-19").unwrap();
    assert!(out.values().all(|r| r.len() == 2520), "every row of every page, in order");
    assert_eq!(calls.get(), 52);
    // 1,000 tickers of 10 years: 10 chunks * 26 pages = 260 requests, 156 seconds at 0.4 s.
    assert_eq!(10 * 26, 260);
    let one = out.values().next().unwrap();
    assert!(one.windows(2).all(|w| w[0].date < w[1].date));
}

#[test]
fn the_source_form() {
    let one_page = STOCK.split(",\n        \"next_page_token\"").next().unwrap().to_string() + ",\"next_page_token\":null}";
    let src = Alpaca::new(Client::new(keys(), Box::new(move |_| Ok(one_page.clone().into_bytes()))), "iex", fixed_now);
    assert_eq!(src.name(), "alpaca");
    assert!(!src.adjusts_dividends());
    assert_eq!(src.detail().as_deref(), Some("feed=iex adjustment=split"));
    assert_eq!(src.batch_size(), 100);
    let rows = src.fetch("aapl", None, "2026-11-19").unwrap();
    assert_eq!(rows.iter().map(|r| r.date.as_str()).collect::<Vec<_>>(), ["2022-01-03", "2022-01-04"]);
}

#[test]
fn the_contract_list_stays_on_the_paper_host_whatever_the_base_url_setting_says() {
    // The variable is set to a lookalike host, to the live host and to a host with a user part: the URL and the request stay on the constant host.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let old = std::env::var(TRADING_BASE_ENV).ok();
    let live = format!("https://{}", ["api", "alpaca", "markets"].join("."));
    for setting in [live.as_str(), "https://paper-api.alpaca-markets.com", "https://paper-api.alpaca.markets@evil.example", "https://evil.example"] {
        std::env::set_var(TRADING_BASE_ENV, setting);
        assert_eq!(trading_base(), TRADING_BASE, "{setting}");
        let url = contracts_url("SPY", "active", "2026-12-07", "2027-01-14", 670.0, 690.0).unwrap();
        assert!(url.starts_with("https://paper-api.alpaca.markets/v2/options/contracts?"), "{url}");
        let seen: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
        let s = seen.clone();
        let get: Get = Box::new(move |u| {
            s.borrow_mut().push(u.to_string());
            Ok(br#"{"option_contracts":[],"next_page_token":null}"#.to_vec())
        });
        let c = Client::new(keys(), get);
        assert!(c.contracts("SPY", "active", "2026-12-07", "2027-01-14", 670.0, 690.0).unwrap().is_empty());
        assert!(seen.borrow().iter().all(|u| u.starts_with("https://paper-api.alpaca.markets/") && !u.contains("evil") && !u.contains(&live)), "{:?}", seen.borrow());
    }
    match old {
        Some(v) => std::env::set_var(TRADING_BASE_ENV, v),
        None => std::env::remove_var(TRADING_BASE_ENV),
    }
}

#[test]
fn contracts_and_chain_fixtures() {
    // https://docs.alpaca.markets/reference/get-options-contracts
    let page: Value = serde_json::from_str(r#"{"option_contracts":[
            {"id":"a","symbol":"SPY240419C00500000","name":"SPY Apr 19 2024 500 Call","status":"inactive","tradable":false,"expiration_date":"2024-04-19","root_symbol":"SPY","underlying_symbol":"SPY","type":"call","style":"american","strike_price":"500","size":"100","open_interest":"10","close_price":"1.5"},
            {"symbol":"SPY240419P00500500","expiration_date":"2024-04-19","type":"put","strike_price":500.5},
            {"symbol":"broken"}],"next_page_token":null}"#).unwrap();
    let c = parse_contracts(&page).unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0], ContractInfo { symbol: "SPY240419C00500000".into(), expiry: "2024-04-19".into(), call: true, strike: 500.0, open_interest: Some(10.0) });
    assert!(!c[1].call && c[1].strike == 500.5);
    // https://docs.alpaca.markets/reference/optionchain (the sample contract of the page)
    let chain: Value = serde_json::from_str(r#"{"snapshots":{"AAPL240426C00162500":{"latestTrade":{"t":"2024-04-23T19:59:59Z","x":"C","p":4.1,"s":1,"c":"I"},
            "latestQuote":{"t":"2024-04-23T20:00:00Z","ax":"C","ap":4.3,"as":10,"bx":"C","bp":4.15,"bs":12,"c":"A"},
            "greeks":{"delta":0.5,"gamma":0.1,"theta":-0.2,"vega":0.1,"rho":0.01},"impliedVolatility":0.337},
            "AAPL240426P00162500":{"latestQuote":{"bp":0,"ap":0}}},"next_page_token":null}"#).unwrap();
    let items = parse_chain(&chain).unwrap();
    assert_eq!(items.len(), 2);
    let call = items.iter().find(|i| i.symbol.contains("C00162500")).unwrap();
    assert_eq!((call.bid, call.ask, call.last, call.iv), (Some(4.15), Some(4.3), Some(4.1), Some(0.337)));
    assert_eq!((call.quote_t, call.open_interest), (Some(1_713_902_400), None), "the quote time is read; this feed gives no open interest");
    let put = items.iter().find(|i| i.symbol.contains("P00162500")).unwrap();
    assert_eq!((put.bid, put.ask, put.iv), (None, None, None), "a zero quote is no quote");
    assert!(parse_chain(&serde_json::json!({"message":"x"})).is_err());
}
