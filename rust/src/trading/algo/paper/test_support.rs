use super::*;
pub(super) use crate::trading::algo::engine::{Config, Engine};
pub(super) use crate::trading::algo::{Intent, Strategy};
pub(super) use std::cell::RefCell;
pub(super) use std::rc::Rc;
pub(super) use std::sync::Mutex;

    pub(super) static ENV_LOCK: Mutex<()> = Mutex::new(());

    pub(super) const T0: i64 = 1_790_000_000_000; // 2026-09-21 10:13:20 New York, a Monday

    pub(super) const ACCOUNT_NUMBER: &str = "PASECRETNUMBER999";

    pub(super) const KEY: &str = "KEYIDVALUE123";

    pub(super) const SECRET: &str = "SECRETVALUE456";

    #[derive(Clone, Debug)]
    pub(super) struct Req {
        pub(super) method: Method,
        pub(super) url: String,
        pub(super) body: Option<String>,
    }

    pub(super) struct Ord1 {
        pub(super) id: String,
        pub(super) cid: String,
        pub(super) side: String,
        pub(super) qty: i64,
        pub(super) limit: String,
        pub(super) status: String,
    }

    pub(super) struct World {
        pub(super) pos: i64,
        pub(super) cash: f64,
        pub(super) equity: f64,
        pub(super) status: &'static str,
        pub(super) orders: Vec<Ord1>,
        /// A new order fills at once.
        pub(super) fill: bool,
        /// An open order fills at its next read.
        fill_on_get: bool,
        pub(super) post_override: Option<Result<(u16, String), String>>,
        /// The body of every read of one order (a wrong reply).
        pub(super) get_override: Option<String>,
        pub(super) fail_all: bool,
        pub(super) clock_open: bool,
        /// The reply of `GET /v2/account/portfolio/history` (status, body).
        pub(super) history: (u16, String),
        /// The reply of the list of all orders of `status=all` (a test sets it); else the orders of the world.
        pub(super) all_override: Option<String>,
        /// Orders that appear at the broker when the next POST arrives (another process sent them).
        pub(super) on_post: Vec<Ord1>,
        /// The close of the day in the reply of `GET /v2/calendar` (`None`: the call fails).
        pub(super) calendar_close: Option<String>,
        /// The cancel race: a DELETE of an open order finds it filled (the fill arrived first).
        pub(super) fill_on_cancel: bool,
        /// The equity of the day before (`None`: the equity now).
        pub(super) last_equity: Option<f64>,
        /// Every request gets this HTTP status (for example 429).
        pub(super) status_all: Option<u16>,
        /// The `lastday_price` of the held SPY position (the close of the day before).
        pub(super) lastday: String,
        /// The market value of one held SPY share.
        pub(super) value_per_share: f64,
        pub(super) markers: super::marker_mock::Markers,
    }

    pub(super) fn world() -> Rc<RefCell<World>> {
        Rc::new(RefCell::new(World { pos: 0, cash: 100_000.0, equity: 100_000.0, status: "ACTIVE", orders: vec![], fill: true, fill_on_get: false, post_override: None, get_override: None, fail_all: false, clock_open: true, on_post: vec![], calendar_close: Some("16:00".into()), fill_on_cancel: false, last_equity: None, status_all: None, history: (200, json!({"timestamp": [1, 2, 3, 4], "equity": [99_000.0, 100_000.0, null, 100_000.0], "timeframe": "1D"}).to_string()), all_override: None, lastday: "699.00".into(), value_per_share: 700.0, markers: Default::default() }))
    }

    pub(super) struct Mock {
        pub(super) log: Rc<RefCell<Vec<Req>>>,
        pub(super) w: Rc<RefCell<World>>,
    }

    fn order_json(o: &Ord1) -> String {
        let filled = o.status == "filled";
        json!({"id": o.id, "client_order_id": o.cid, "status": o.status, "symbol": "SPY", "side": o.side, "qty": o.qty.to_string(), "type": "limit", "time_in_force": "day", "limit_price": o.limit,
               "filled_qty": if filled { o.qty.to_string() } else { "0".into() }, "filled_avg_price": if filled { json!(o.limit) } else { Value::Null }, "submitted_at": "2026-09-21T14:13:20Z", "account_number": ACCOUNT_NUMBER})
        .to_string()
    }

    impl Transport for Mock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
            self.log.borrow_mut().push(Req { method, url: url.to_string(), body: body.map(String::from) });
            let mut w = self.w.borrow_mut();
            if w.fail_all {
                return Err(format!("connection reset (headers {KEY} {SECRET})"));
            }
            if let Some(code) = w.status_all {
                return Ok(Reply { status: code, body: "{\"message\":\"too many requests\"}".into() });
            }
            let path = url.strip_prefix(PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            if let Some(r) = w.markers.reply(method, &path, body) {
                return Ok(r);
            }
            let ok = |b: String| Ok(Reply { status: 200, body: b });
            match (method, path.as_str()) {
                (Method::Get, "/v2/clock") => ok(json!({"is_open": w.clock_open, "next_open": "2026-09-22T09:30:00-04:00"}).to_string()),
                (Method::Get, "/v2/account") => ok(json!({"status": w.status, "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": w.equity.to_string(), "cash": w.cash.to_string(), "last_equity": w.last_equity.unwrap_or(w.equity).to_string(), "account_number": ACCOUNT_NUMBER}).to_string()),
                (Method::Get, "/v2/positions") => {
                    let list = if w.pos == 0 { vec![] } else { vec![json!({"symbol": "SPY", "qty": w.pos.to_string(), "market_value": (w.pos as f64 * w.value_per_share).to_string(), "avg_entry_price": "700.00", "lastday_price": w.lastday, "account_number": ACCOUNT_NUMBER})] };
                    ok(Value::Array(list).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => Ok(Reply { status: w.history.0, body: w.history.1.clone() }),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => ok("[]".into()),
                (Method::Get, p) if p.starts_with("/v2/calendar") => match &w.calendar_close {
                    Some(close) => {
                        let date = p.split("start=").nth(1).and_then(|r| r.split('&').next()).unwrap_or("");
                        ok(json!([{"date": date, "open": "09:30", "close": close}]).to_string())
                    }
                    None => Ok(Reply { status: 500, body: "{}".into() }),
                },
                (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(w.all_override.clone().unwrap_or_else(|| Value::Array(w.orders.iter().map(|o| serde_json::from_str(&order_json(o)).unwrap()).collect()).to_string())),
                (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(w.orders.iter().filter(|o| o.status == "accepted").map(|o| serde_json::from_str(&order_json(o)).unwrap()).collect()).to_string()),
                (Method::Post, "/v2/orders") => {
                    let extra = std::mem::take(&mut w.on_post);
                    w.orders.extend(extra);
                    if let Some(r) = w.post_override.clone() {
                        return r.map(|(status, body)| Reply { status, body });
                    }
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    let n = w.orders.len() + 1;
                    let (qty, side, fill) = (b["qty"].as_str().unwrap().parse::<i64>().unwrap(), b["side"].as_str().unwrap().to_string(), w.fill);
                    let o = Ord1 { id: format!("ord-{n}"), cid: b["client_order_id"].as_str().unwrap().into(), side: side.clone(), qty, limit: b["limit_price"].as_str().unwrap().into(), status: if fill { "filled".into() } else { "accepted".into() } };
                    if fill {
                        w.pos += if side == "buy" { qty } else { -qty };
                    }
                    let out = order_json(&o);
                    w.orders.push(o);
                    ok(out)
                }
                (Method::Get, p) if p.starts_with("/v2/orders:by_client_order_id") => {
                    let cid = p.split("client_order_id=").nth(1).unwrap_or("").to_string();
                    match w.orders.iter().find(|o| o.cid == cid) {
                        Some(o) => ok(order_json(o)),
                        None => Ok(Reply { status: 404, body: "{\"message\":\"order not found\"}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders/") => {
                    if let Some(b) = w.get_override.clone() {
                        return ok(b);
                    }
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let fill_on_get = w.fill_on_get;
                    let mut pos_change = 0;
                    let Some(o) = w.orders.iter_mut().find(|o| o.id == id) else { return Ok(Reply { status: 404, body: "{}".into() }) };
                    if fill_on_get && o.status == "accepted" {
                        o.status = "filled".into();
                        pos_change = if o.side == "buy" { o.qty } else { -o.qty };
                    }
                    let out = order_json(o);
                    w.pos += pos_change;
                    ok(out)
                }
                (Method::Delete, p) if p.starts_with("/v2/orders/") => {
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let race = w.fill_on_cancel;
                    let mut filled = 0;
                    if let Some(o) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") {
                        if race {
                            o.status = "filled".into();
                            filled = if o.side == "buy" { o.qty } else { -o.qty };
                        } else {
                            o.status = "canceled".into();
                        }
                    }
                    w.pos += filled;
                    Ok(Reply { status: 204, body: String::new() })
                }
                _ => Ok(Reply { status: 404, body: format!("no route {path}") }),
            }
        }
    }

    #[derive(Clone, Default)]
    pub(super) struct Buf(Rc<RefCell<Vec<u8>>>);

    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Buf {
        pub(super) fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.borrow()).to_string()
        }
        pub(super) fn lines(&self) -> Vec<Value> {
            self.text().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
        }
    }

    pub(super) fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fa-paper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub(super) fn inp(ms: i64, bid: f64, ask: f64) -> Input {
        Input { quote_ms: ms - 50, read_ms: ms, symbol: "SPY".into(), bid, ask, kind: "quote".into() }
    }

    pub(super) struct Rig {
        pub(super) h: PaperHook,
        pub(super) buf: Buf,
        pub(super) log: Rc<RefCell<Vec<Req>>>,
        pub(super) w: Rc<RefCell<World>>,
        pub(super) dir: PathBuf,
    }

    pub(super) fn rig_with(name: &str, prior: &str, budget: usize, start: bool) -> Rig {
        let (w, log, buf, dir) = (world(), Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), prior, budget);
        if start {
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        }
        Rig { h, buf, log, w, dir }
    }

    pub(super) fn rig(name: &str) -> Rig {
        rig_with(name, "", 60, true)
    }

    pub(super) fn decide(h: &mut PaperHook, id: usize, side: Side, qty: i64, i: &Input) {
        h.decision(&DecisionCtx { id, side, qty, limit: None, pos_before: 0, input: i });
    }

    pub(super) fn posts(r: &Rig) -> Vec<Req> {
        r.log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect()
    }

    pub(super) fn live_host() -> String {
        let parts = ["api", "alpaca", "markets"];
        format!("https://{}", parts.join("."))
    }

    // ---- control 3: limits

    pub(super) fn good_facts() -> Facts {
        Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), running_pct: Some(40.0), position_qty: Some(0), adv: Some(1e9), budget_left: 50, ..Facts::default() }
    }

    pub(super) fn buy1(px: f64) -> OrderReq {
        OrderReq { instrument: Instrument::Stock, symbol: "SPY".into(), side: Side::Buy, qty: 1, limit: px }
    }

    // ---- round 2: where an order run may start

    pub(super) fn host_env(name: &str, file_text: Option<&str>, vars: &[&str]) -> (OrderEnv, PathBuf) {
        let dir = tmp(name);
        let file = dir.join("home").join(".config").join("fa").join("order-host");
        if let Some(t) = file_text {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, t).unwrap();
        }
        (OrderEnv { vars: vars.iter().map(|s| s.to_string()).collect(), host_file: Some(file), hostname: "laptop-7".into(), windows: false, entrypoint: None }, dir.join("repo"))
    }

    // ---- the state from the broker at each start

    pub(super) fn our_order(w: &Rc<RefCell<World>>, date: &str, n: usize, side: &str, status: &str) {
        w.borrow_mut().orders.push(Ord1 { id: format!("old-{date}-{n}"), cid: format!("fa-{date}-demo-SPY-{n:04}"), side: side.into(), qty: 1, limit: "700.00".into(), status: status.into() });
    }

    pub(super) fn started(r: &mut Rig) -> Result<Vec<String>, String> {
        r.h.start(T0, Ok(2.0e9), &r.dir.join("peak.json"))
    }

    // ================================================================ step B: one long SPY call (fixtures made by hand, no real quote)

    /// T0 is Monday 2026-09-21 10:13:20 New York. 21 days later is Monday 2026-10-12; its last trading day before the expiry is Friday 2026-10-09.
    pub(super) const OSYM: &str = "SPY261012C00700000";

    pub(super) const OTHER_SYM: &str = "SPY261016C00705000";

    pub(super) fn contract(sym: &str, oi: Option<f64>) -> crate::market::alpaca::ContractInfo {
        let o = option::parse_occ(sym).unwrap();
        crate::market::alpaca::ContractInfo { symbol: sym.into(), expiry: o.expiry, call: o.call, strike: o.strike, open_interest: oi }
    }

    pub(super) fn quote(sym: &str, bid: Option<f64>, ask: Option<f64>, age: i64) -> crate::market::alpaca::ChainItem {
        crate::market::alpaca::ChainItem { symbol: sym.into(), bid, ask, quote_t: Some(T0 / 1000 - age), ..Default::default() }
    }

    #[derive(Default)]
    pub(super) struct FixtureFeed {
        pub(super) contracts: Vec<crate::market::alpaca::ContractInfo>,
        pub(super) quotes: Rc<RefCell<Vec<crate::market::alpaca::ChainItem>>>,
        pub(super) reads: Rc<RefCell<usize>>,
        /// A test sets it: each read of quotes fails.
        pub(super) fail_quotes: Rc<std::cell::Cell<bool>>,
        /// The strike range of each request of the contract list, and the number of symbols of each request of snapshots.
        pub(super) ranges: Rc<RefCell<Vec<(f64, f64)>>>,
        pub(super) quote_reqs: Rc<RefCell<Vec<usize>>>,
    }

    impl OptionFeed for FixtureFeed {
        fn contracts(&mut self, _u: &str, _from: &str, _to: &str, a: f64, b: f64) -> Result<Vec<crate::market::alpaca::ContractInfo>, String> {
            *self.reads.borrow_mut() += 1;
            self.ranges.borrow_mut().push((a, b));
            Ok(self.contracts.clone())
        }
        fn quotes(&mut self, symbols: &[String]) -> Result<Vec<crate::market::alpaca::ChainItem>, String> {
            *self.reads.borrow_mut() += 1;
            self.quote_reqs.borrow_mut().push(symbols.len());
            if self.fail_quotes.get() {
                return Err("the feed is down".into());
            }
            Ok(self.quotes.borrow().iter().filter(|q| symbols.contains(&q.symbol)).cloned().collect())
        }
    }

    pub(super) fn base_contracts() -> Vec<crate::market::alpaca::ContractInfo> {
        // From 2026-09-21: 261002 is 11 days, 261012 is 21 days, 261023 is 32 days, 261106 is 46 days (outside).
        let mut v = vec![];
        for e in ["261002", "261012", "261023", "261106"] {
            for k in [699_000, 700_000, 701_000] {
                v.push(contract(&format!("SPY{e}C{k:08}"), Some(900.0)));
            }
            v.push(contract(&format!("SPY{e}P00700000"), Some(900.0)));
        }
        v
    }

    pub(super) struct OOrd {
        pub(super) id: String,
        pub(super) cid: String,
        pub(super) symbol: String,
        pub(super) side: String,
        pub(super) qty: i64,
        pub(super) limit: String,
        pub(super) status: String,
        pub(super) avg: Option<String>,
    }

    pub(super) struct OWorld {
        pub(super) pos: i64,
        pub(super) avg_entry: f64,
        pub(super) extra_positions: Vec<(String, i64)>,
        pub(super) cash: f64,
        pub(super) equity: f64,
        pub(super) orders: Vec<OOrd>,
        pub(super) notices: Vec<Value>,
        pub(super) reply_symbol: Option<&'static str>,
        /// The days of `GET /v2/calendar`: `(date, close)`. `None`: the call fails (HTTP 500).
        pub(super) calendar: Option<Vec<(String, String)>>,
        /// A new order stays open (`accepted`) until a test fills it.
        pub(super) hold: bool,
        /// A PATCH times out: `Some(true)` after the broker made the replacement, `Some(false)` before.
        pub(super) patch_timeout: Option<bool>,
        /// A POST with this client id loses a race: another process sent a sell with this id a moment before, so the broker keeps that order and
        /// refuses this one (HTTP `race_status`: 422, or 409).
        pub(super) race_cid: Option<String>,
        pub(super) race_status: u16,
        /// The `submitted_at` of each order of the mock (a takeover test sets a fresh time so the 5-minute reprice rule is tested).
        pub(super) submitted_at: String,
        markers: super::marker_mock::Markers,
    }

    /// The weekdays from 2026-09-01 to 2027-03-31 with the close 16:00 and no holiday (an invented calendar for the fixtures).
    pub(super) fn plain_calendar() -> Vec<(String, String)> {
        let (a, b) = (crate::trading::calendar::parse_iso("2026-09-01").unwrap(), crate::trading::calendar::parse_iso("2027-03-31").unwrap());
        (a..=b).filter(|d| crate::trading::calendar::weekday(*d) < 5).map(|d| (crate::trading::calendar::iso(d), "16:00".to_string())).collect()
    }

    fn oorder_json(o: &OOrd, w: &OWorld) -> String {
        let filled = o.status == "filled";
        json!({"id": o.id, "client_order_id": o.cid, "status": o.status, "symbol": w.reply_symbol.unwrap_or(&o.symbol), "asset_class": "us_option", "position_intent": if o.side == "buy" { "buy_to_open" } else { "sell_to_close" },
               "side": o.side, "qty": o.qty.to_string(), "type": "limit", "time_in_force": "day", "limit_price": o.limit,
               "filled_qty": if filled { o.qty.to_string() } else { "0".into() }, "filled_avg_price": if filled { json!(o.avg.clone().unwrap_or(o.limit.clone())) } else { Value::Null }, "submitted_at": w.submitted_at, "account_number": ACCOUNT_NUMBER})
        .to_string()
    }

    pub(super) struct OMock {
        pub(super) log: Rc<RefCell<Vec<Req>>>,
        pub(super) w: Rc<RefCell<OWorld>>,
    }

    impl Transport for OMock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
            self.log.borrow_mut().push(Req { method, url: url.to_string(), body: body.map(String::from) });
            let mut w = self.w.borrow_mut();
            let path = url.strip_prefix(PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            if let Some(r) = w.markers.reply(method, &path, body) {
                return Ok(r);
            }
            let ok = |b: String| Ok(Reply { status: 200, body: b });
            match (method, path.as_str()) {
                (Method::Get, "/v2/account") => ok(json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": w.equity.to_string(), "cash": w.cash.to_string(), "last_equity": w.equity.to_string(), "account_number": ACCOUNT_NUMBER}).to_string()),
                (Method::Get, "/v2/positions") => {
                    let mut list = vec![];
                    if w.pos != 0 {
                        list.push(json!({"symbol": OSYM, "asset_class": "us_option", "qty": w.pos.to_string(), "market_value": (w.pos as f64 * w.avg_entry * 100.0).to_string(), "avg_entry_price": w.avg_entry.to_string(), "lastday_price": "9.50"}));
                    }
                    for (s, q) in &w.extra_positions {
                        if option::parse_occ(s).is_some() {
                            list.push(json!({"symbol": s, "asset_class": "us_option", "qty": q.to_string(), "market_value": "500", "avg_entry_price": "5"}));
                        } else {
                            list.push(json!({"symbol": s, "asset_class": "us_equity", "qty": q.to_string(), "market_value": (*q as f64 * 700.0).to_string(), "avg_entry_price": "700", "lastday_price": "699"}));
                        }
                    }
                    ok(Value::Array(list).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => ok(json!({"timestamp": [1, 2], "equity": [99_000.0, 100_000.0]}).to_string()),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => {
                    // Only the activity types that the request asks for.
                    let types = p.split("activity_types=").nth(1).and_then(|r| r.split('&').next()).unwrap_or("").to_string();
                    ok(Value::Array(w.notices.iter().filter(|n| types.split(',').any(|t| n["activity_type"] == t)).cloned().collect()).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/calendar") => {
                    let param = |k: &str| p.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
                    let (start, end) = (param("start"), param("end"));
                    match &w.calendar {
                        Some(days) => ok(Value::Array(days.iter().filter(|(d, _)| *d >= start && *d <= end).map(|(d, c)| json!({"date": d, "open": "09:30", "close": c, "session_open": "0930", "session_close": "1600"})).collect()).to_string()),
                        None => Ok(Reply { status: 500, body: "{\"message\":\"calendar down\"}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(Value::Array(w.orders.iter().map(|o| serde_json::from_str(&oorder_json(o, &w)).unwrap()).collect()).to_string()),
                (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(w.orders.iter().filter(|o| o.status == "accepted").map(|o| serde_json::from_str(&oorder_json(o, &w)).unwrap()).collect()).to_string()),
                (Method::Post, "/v2/orders") => {
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    if let Some(rc) = w.race_cid.clone().filter(|rc| Some(rc.as_str()) == b["client_order_id"].as_str()) {
                        let n = w.orders.len() + 1;
                        let other = OOrd { id: format!("ord-{n}"), cid: rc, symbol: b["symbol"].as_str().unwrap().into(), side: "sell".into(), qty: 1, limit: b["limit_price"].as_str().unwrap().into(), status: "accepted".into(), avg: None };
                        w.orders.push(other);
                        return Ok(Reply { status: w.race_status, body: "{\"code\":40010001,\"message\":\"client_order_id must be unique\"}".into() });
                    }
                    // The broker refuses a client id that it knows (HTTP 422): two processes that make the same id cannot both send it.
                    if w.orders.iter().any(|o| Some(o.cid.as_str()) == b["client_order_id"].as_str()) {
                        return Ok(Reply { status: 422, body: "{\"code\":40010001,\"message\":\"client_order_id must be unique\"}".into() });
                    }
                    let (qty, side) = (b["qty"].as_str().unwrap().parse::<i64>().unwrap(), b["side"].as_str().unwrap().to_string());
                    let hold = w.hold;
                    let o = OOrd { id: format!("ord-{}", w.orders.len() + 1), cid: b["client_order_id"].as_str().unwrap().into(), symbol: b["symbol"].as_str().unwrap().into(), side: side.clone(), qty, limit: b["limit_price"].as_str().unwrap().into(), status: if hold { "accepted".into() } else { "filled".into() }, avg: None };
                    if !hold {
                        let sign = if side == "buy" { 1 } else { -1 };
                        let limit: f64 = o.limit.parse().unwrap();
                        if option::parse_occ(&o.symbol).is_some() {
                            w.avg_entry = if side == "buy" { limit } else { w.avg_entry };
                            w.pos += sign * qty;
                            w.cash -= sign as f64 * qty as f64 * limit * 100.0;
                        } else {
                            // A stock order (the sleeve spy-a on the same account as spy-opt-b).
                            w.cash -= sign as f64 * qty as f64 * limit;
                            match w.extra_positions.iter_mut().find(|(s, _)| *s == o.symbol) {
                                Some(p) => p.1 += sign * qty,
                                None => w.extra_positions.push((o.symbol.clone(), sign * qty)),
                            }
                            w.extra_positions.retain(|p| p.1 != 0);
                        }
                    }
                    let out = oorder_json(&o, &w);
                    w.orders.push(o);
                    ok(out)
                }
                (Method::Get, p) if p.starts_with("/v2/orders/") => {
                    let id = p.trim_start_matches("/v2/orders/");
                    match w.orders.iter().find(|o| o.id == id) {
                        Some(o) => ok(oorder_json(o, &w)),
                        None => Ok(Reply { status: 404, body: "{}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders:by_client_order_id") => {
                    let cid = p.split("client_order_id=").nth(1).unwrap_or("").to_string();
                    match w.orders.iter().find(|o| o.cid == cid) {
                        Some(o) => ok(oorder_json(o, &w)),
                        None => Ok(Reply { status: 404, body: "{\"message\":\"order not found\"}".into() }),
                    }
                }
                (Method::Patch, _) if w.patch_timeout == Some(false) => Err("operation timed out".into()),
                (Method::Patch, p) if p.starts_with("/v2/orders/") => {
                    // A replacement: the old order is `replaced`, a new one (a new id, the new client id and limit) works on.
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    let n = w.orders.len() + 1;
                    let Some(old) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") else { return Ok(Reply { status: 422, body: "{}".into() }) };
                    old.status = "replaced".into();
                    let o = OOrd { id: format!("ord-{n}"), cid: b["client_order_id"].as_str().unwrap().into(), symbol: old.symbol.clone(), side: old.side.clone(), qty: old.qty, limit: b["limit_price"].as_str().unwrap().into(), status: "accepted".into(), avg: None };
                    let out = oorder_json(&o, &w);
                    w.orders.push(o);
                    if w.patch_timeout == Some(true) {
                        return Err("operation timed out".into());
                    }
                    ok(out)
                }
                (Method::Delete, p) => {
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    if let Some(o) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") {
                        o.status = "canceled".into();
                    }
                    Ok(Reply { status: 204, body: String::new() })
                }
                _ => Ok(Reply { status: 404, body: format!("no route {path}") }),
            }
        }
    }

    pub(super) struct ORig {
        pub(super) h: PaperHook,
        pub(super) buf: Buf,
        pub(super) log: Rc<RefCell<Vec<Req>>>,
        pub(super) w: Rc<RefCell<OWorld>>,
        pub(super) quotes: Rc<RefCell<Vec<crate::market::alpaca::ChainItem>>>,
        pub(super) dir: PathBuf,
        /// The clock of the option reads (UTC seconds): the time at which a snapshot read returns.
        pub(super) clock: Rc<std::cell::Cell<i64>>,
        pub(super) fail_quotes: Rc<std::cell::Cell<bool>>,
        pub(super) ranges: Rc<RefCell<Vec<(f64, f64)>>>,
        pub(super) quote_reqs: Rc<RefCell<Vec<usize>>>,
    }

    pub(super) fn oworld() -> Rc<RefCell<OWorld>> {
        Rc::new(RefCell::new(OWorld { pos: 0, avg_entry: 0.0, extra_positions: vec![], cash: 100_000.0, equity: 1_000_000.0, orders: vec![], notices: vec![], reply_symbol: None, calendar: Some(plain_calendar()), hold: false, patch_timeout: None, race_cid: None, race_status: 422, submitted_at: "2026-09-21T14:13:20Z".into(), markers: Default::default() }))
    }

    pub(super) fn orig_with(name: &str, contracts: Vec<crate::market::alpaca::ContractInfo>, quotes: Vec<crate::market::alpaca::ChainItem>, w: Rc<RefCell<OWorld>>, start: bool) -> (ORig, Result<Vec<String>, String>) {
        orig_build(name, contracts, quotes, w, start, false, T0)
    }

    /// The same, for a close-only run when `close_only`, started at `start_ms`.
    pub(super) fn orig_build(name: &str, contracts: Vec<crate::market::alpaca::ContractInfo>, quotes: Vec<crate::market::alpaca::ChainItem>, w: Rc<RefCell<OWorld>>, start: bool, close_only: bool, start_ms: i64) -> (ORig, Result<Vec<String>, String>) {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let quotes = Rc::new(RefCell::new(quotes));
        let reads = Rc::new(RefCell::new(0));
        let (clock, fail_quotes) = (Rc::new(std::cell::Cell::new(T0 / 1000)), Rc::new(std::cell::Cell::new(false)));
        let c = clock.clone();
        let (ranges, quote_reqs) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
        let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 600)
            .with_sleeve(SLEEVE_OPTION)
            .with_options(Box::new(FixtureFeed { contracts, quotes: quotes.clone(), reads: reads.clone(), fail_quotes: fail_quotes.clone(), ranges: ranges.clone(), quote_reqs: quote_reqs.clone() }))
            .with_task_end(Some("2026-12-31".into()))
            .with_clock(Box::new(move || c.get()));
        if close_only {
            h = h.with_close_only();
        }
        clock.set(start_ms / 1000);
        let started = if start { h.start(start_ms, Ok(2.0e9), &dir.join("peak.json")) } else { Ok(vec![]) };
        (ORig { h, buf, log, w, quotes, dir, clock, fail_quotes, ranges, quote_reqs }, started)
    }

    pub(super) fn orig(name: &str) -> ORig {
        let (r, s) = orig_with(name, base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        r
    }

    pub(super) fn oposts(r: &ORig) -> Vec<Req> {
        r.log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect()
    }

    pub(super) fn spy(ms: i64) -> Input {
        inp(ms, 700.0, 700.1)
    }

    pub(super) fn refusal_text(r: &ORig) -> String {
        r.buf.lines().iter().filter(|v| v["kind"] == "paper_refused").map(|v| v["reasons"].to_string()).collect::<Vec<_>>().join(" | ")
    }

    /// UTC milliseconds of a New York time on a date of the fixtures (daylight time until 2026-11-01, UTC-4).
    pub(super) fn ny_ms(date: &str, hh: i64, mm: i64) -> i64 {
        (crate::trading::calendar::parse_iso(date).unwrap() as i64 * 86_400 + (hh + 4) * 3600 + mm * 60) * 1000
    }

    // ---- the admission, the envelope, the report

    pub(super) fn envelope_text() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ENVELOPE_FILE)).unwrap()
    }

    pub(super) fn tasks_text() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ORDER_TASKS_FILE)).unwrap()
    }

    // The fixtures of the report (made by hand). Today is 2026-09-21 (T0); the history has the two days before it.
    pub(super) fn rep_order(n: usize, symbol: &str, side: Side, qty: i64, filled: i64, avg: f64, limit: f64, t: i64) -> ReportOrder {
        ReportOrder { cid: if option::parse_occ(symbol).is_some() { format!("fa-2026-09-21-spy-opt-b-demo-SPYOPT-{n:04}") } else { format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}") }, date: "2026-09-21".into(), symbol: symbol.into(), side, status: if filled > 0 { "filled".into() } else { "canceled".into() }, kind: "limit".into(), tif: "day".into(), qty, filled_qty: filled, qty_units: qty * UNITS_PER_SHARE, filled_units: filled * UNITS_PER_SHARE, filled_avg: avg, limit: Some(limit), submitted_secs: Some(T0 / 1000 + t) }
    }

    /// An order task of a sleeve with its dates (`first`: `first_build_date`).
    pub(super) fn task_of(sleeve: &str, word: &str, end: &str, first: Option<&str>) -> OrderTask {
        let strategy = if sleeve == SLEEVE_DCF { STRATEGY_TARGETS } else { "demo" };
        let first = first.map_or(String::new(), |f| format!("first_build_date = \"{f}\"\n"));
        let text = format!("[[task]]\nname = \"paper-{sleeve}\"\nowner_word = \"{word}\"\nend = \"{end}\"\nstrategy = \"{strategy}\"\nbroker = \"alpaca-paper\"\npoll_secs = 5\nsleeve = \"{sleeve}\"\n{first}");
        parse_order_tasks(&text).unwrap().remove(0)
    }

    /// A task of each known sleeve, active on every date of the test reports.
    pub(super) fn rep_tasks() -> Vec<OrderTask> {
        KNOWN_SLEEVES.iter().map(|s| task_of(s, "2026-01-01", "2027-12-31", (*s == SLEEVE_DCF).then_some("2026-01-01"))).collect()
    }

    pub(super) fn rep_data() -> ReportData {
        ReportData {
            now_secs: T0 / 1000,
            equity: Some(1_000_000.0),
            last_equity: Some(1_002_000.0),
            history: vec![("2026-09-17".into(), 1_000_000.0), ("2026-09-18".into(), 1_002_000.0)],
            orders: vec![rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 0), rep_order(2, OSYM, Side::Sell, 1, 1, 11.0, 11.0, 600)],
            positions: vec![],
            notices: vec![],
            prices: Default::default(),
            events: vec![],
            adjustments: vec![],
            targets: vec![],
            first_build_date: Some("2027-03-22".into()),
            order_tasks: Ok(rep_tasks()),
            benchmarks: vec![],
            price_errors: vec![],
            calendar: Default::default(),
            stop_marks: vec![],
        }
    }

    pub(super) fn report_env() -> Envelope {
        parse_envelope(&envelope_text()).unwrap()
    }

    // ================================================================ G5: the sleeves run at the same time on one account

    /// A hook of `sleeve` on a shared world (a second process on the same account). `None`: the old id form of spy-a.
    pub(super) fn rig_on(name: &str, w: &Rc<RefCell<World>>, sleeve: Option<&str>) -> Rig {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 90);
        if let Some(sl) = sleeve {
            h = h.with_sleeve(sl);
        }
        Rig { h, buf, log, w: w.clone(), dir }
    }

    pub(super) fn sleeve_order(w: &Rc<RefCell<World>>, cid: &str, side: &str, status: &str) {
        let n = w.borrow().orders.len() + 1;
        w.borrow_mut().orders.push(Ord1 { id: format!("g5-{n}"), cid: cid.into(), side: side.into(), qty: 1, limit: "700.00".into(), status: status.into() });
    }

    // ---- fa algo close, the adjustments, the broker events (Quality and Risk, 2026-11-30)

    pub(super) fn rig_build(name: &str, w: &Rc<RefCell<World>>, sleeve: &str, f: impl FnOnce(PaperHook) -> PaperHook) -> Rig {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = f(PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 90).with_sleeve(sleeve));
        Rig { h, buf, log, w: w.clone(), dir }
    }

    // ---------------------------------------------------------------- control 4, item 2: the stop of a day holds across containers

    pub(super) fn marker(name: &str, created: &str) -> Value {
        json!({"id": "wl-1", "account_id": "acct-test", "name": name, "created_at": created, "updated_at": created})
    }
