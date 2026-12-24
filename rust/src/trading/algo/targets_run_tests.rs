//! The tests of `targets_run.rs`.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

const T: &str = "2027-03-22";

fn ms(date: &str, h: i64, m: i64) -> i64 {
    (crate::trading::calendar::parse_iso(date).unwrap() as i64 * 86_400 + (h + 4) * 3600 + m * 60) * 1000
}

#[derive(Default)]
struct Broker {
    cash: f64,
    last_equity: f64,
    equity: f64,
    positions: Vec<(String, String)>,
    orders: Vec<Value>,
    fractionable: BTreeMap<String, bool>,
    /// A fractional LIMIT order is rejected with HTTP 422 (the last note of the Alpaca page: market orders only).
    reject_fractional: bool,
    /// A new order fills at once.
    fill: bool,
    log: Vec<(Method, String, Option<String>)>,
    /// The current price of a position (`current_price`), when a test sets it.
    prices: BTreeMap<String, f64>,
    /// Every request gets this HTTP status (for example 429).
    status_all: Option<u16>,
    /// The order replies have no `filled_avg_price`.
    no_avg: bool,
    /// A whole-share order is rejected (HTTP 403, a plain refusal).
    reject_whole: bool,
    markers: paper::marker_mock::Markers,
}

struct Mock(Rc<RefCell<Broker>>);

impl Transport for Mock {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<paper::Reply, String> {
        let mut b = self.0.borrow_mut();
        b.log.push((method, url.to_string(), body.map(String::from)));
        let path = url.strip_prefix(paper::PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
        let ok = |v: Value| Ok(paper::Reply { status: 200, body: v.to_string() });
        if let Some(code) = b.status_all {
            return Ok(paper::Reply { status: code, body: "{\"message\":\"too many requests\"}".into() });
        }
        if let Some(r) = b.markers.reply(method, &path, body) {
            return Ok(r);
        }
        match (method, path.as_str()) {
            (Method::Get, "/v2/account") => ok(json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": b.equity.to_string(), "cash": b.cash.to_string(), "last_equity": b.last_equity.to_string()})),
            (Method::Get, "/v2/positions") => ok(Value::Array(b.positions.iter().map(|(s, q)| json!({"symbol": s, "qty": q, "current_price": b.prices.get(s).map(|p| p.to_string())})).collect())),
            (Method::Get, p) if p.starts_with("/v2/calendar") => ok(json!([{"date": p.split("start=").nth(1).unwrap().split('&').next().unwrap(), "open": "09:30", "close": "16:00"}])),
            (Method::Get, p) if p.starts_with("/v2/account/activities") => ok(json!([])),
            (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => ok(json!({"timestamp": [1], "equity": [100_000.0]})),
            (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(Value::Array(b.orders.clone())),
            (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(b.orders.iter().filter(|o| o["status"] == "accepted").cloned().collect())),
            (Method::Get, p) if p.starts_with("/v2/assets/") => {
                let s = p.trim_start_matches("/v2/assets/");
                match b.fractionable.get(s) {
                    Some(f) => ok(json!({"symbol": s, "tradable": true, "fractionable": f})),
                    None => Ok(paper::Reply { status: 404, body: "{}".into() }),
                }
            }
            (Method::Post, "/v2/orders") => {
                let r: Value = serde_json::from_str(body.unwrap()).unwrap();
                let u = paper::parse_units(r["qty"].as_str().unwrap()).unwrap();
                if b.reject_fractional && u % UNITS_PER_SHARE != 0 && r["type"] == "limit" {
                    return Ok(paper::Reply { status: 422, body: "{\"message\":\"fractional orders are not supported for this order type\"}".into() });
                }
                if b.reject_whole && u % UNITS_PER_SHARE == 0 {
                    return Ok(paper::Reply { status: 403, body: "{\"message\":\"insufficient buying power\"}".into() });
                }
                let mut o = r.clone();
                o["id"] = json!(format!("o{}", b.orders.len() + 1));
                o["status"] = json!(if b.fill { "filled" } else { "accepted" });
                o["filled_qty"] = json!(if b.fill { r["qty"].as_str().unwrap().to_string() } else { "0".into() });
                o["filled_avg_price"] = if b.no_avg { Value::Null } else { json!("100") };
                o["submitted_at"] = json!("2027-03-22T14:00:00Z");
                if b.fill {
                    let sym = r["symbol"].as_str().unwrap().to_string();
                    let sign = if r["side"] == "buy" { 1 } else { -1 };
                    let cur = b.positions.iter().find(|p| p.0 == sym).map(|p| paper::parse_units(&p.1).unwrap()).unwrap_or(0);
                    let new = cur + sign * u;
                    b.positions.retain(|p| p.0 != sym);
                    if new != 0 {
                        b.positions.push((sym, paper::fmt_units(new)));
                    }
                }
                b.orders.push(o.clone());
                ok(o)
            }
            (Method::Get, p) if p.starts_with("/v2/orders/") => {
                let id = p.trim_start_matches("/v2/orders/");
                match b.orders.iter().find(|o| o["id"] == id) {
                    Some(o) => ok(o.clone()),
                    None => Ok(paper::Reply { status: 404, body: "{}".into() }),
                }
            }
            (Method::Delete, _) => Ok(paper::Reply { status: 204, body: String::new() }),
            _ => Ok(paper::Reply { status: 404, body: format!("no route {path}") }),
        }
    }
}

#[derive(Clone, Default)]
struct Buf(Rc<RefCell<Vec<u8>>>);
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
    fn lines(&self) -> Vec<Value> {
        String::from_utf8_lossy(&self.0.borrow()).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
}

fn target(t: &str, w: f64) -> Target {
    Target { rebalance_date: T.into(), ticker: t.into(), rank: 1, weight: w, written_by: "louellet-git".into() }
}

/// Invented values: last_equity 100,000, so the sleeve capital is 20,000 USD; 5% a name = 1,000 USD.
fn broker() -> Rc<RefCell<Broker>> {
    let mut fr = BTreeMap::new();
    for (s, f) in [("AAA", true), ("BBB", true), ("CCC", false), ("OLD", true)] {
        fr.insert(s.to_string(), f);
    }
    Rc::new(RefCell::new(Broker { cash: 100_000.0, last_equity: 100_000.0, equity: 100_000.0, fractionable: fr, fill: true, ..Broker::default() }))
}

fn run(b: &Rc<RefCell<Broker>>, targets: Vec<Target>, buf: &Buf) -> TargetsRun {
    TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, targets, T, vec![])
}

fn quotes(at: i64) -> impl FnMut(&str) -> Result<(i64, f64, f64), String> {
    move |s: &str| Ok((at - 500, if s == "CCC" { 299.95 } else { 99.95 }, if s == "CCC" { 300.05 } else { 100.05 }))
}

fn posts(b: &Rc<RefCell<Broker>>) -> Vec<Value> {
    b.borrow().log.iter().filter(|x| x.0 == Method::Post && x.1.ends_with("/v2/orders")).map(|x| serde_json::from_str(x.2.as_deref().unwrap()).unwrap()).collect()
}

fn loop_for(r: &mut TargetsRun, from: i64, steps: i64) {
    for k in 0..steps {
        let t = from + k * 5_000;
        r.step(t, &mut quotes(t));
    }
}

#[test]
fn an_order_day_sells_first_then_buys_fractional_and_whole_shares_one_order_a_name() {
    // The sleeve holds 3 OLD (not in the file); the file: AAA and BBB (fractionable) and CCC (not fractionable), 5% each.
    let b = broker();
    b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3", "filled_qty": "3", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
    b.borrow_mut().positions.push(("OLD".into(), "3".into()));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05), target("CCC", 0.05)], &buf);
    let lines = r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    assert!(lines[0].contains("the order day") && r.cap == 0, "the cap is set when the plan is known: {lines:?}");
    loop_for(&mut r, ms(T, 10, 0), 40);
    assert_eq!(r.cap, 12, "2 x 4 names off target + 4");
    let p = posts(&b);
    let mut got: Vec<(&str, &str, &str)> = p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["side"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect();
    assert_eq!(got[0], ("OLD", "sell", "3"), "sells first");
    got[1..].sort();
    assert_eq!(got[1..], [("AAA", "buy", "9.9950"), ("BBB", "buy", "9.9950"), ("CCC", "buy", "3")], "1,000 / 100.05 rounded down to 4 decimals; CCC whole (3.33 -> 3); the buys go as their quotes come in turn");
    let p: Vec<Value> = ["OLD", "AAA"].iter().map(|n| p.iter().find(|o| o["symbol"] == *n).unwrap().clone()).collect();
    assert!(p.iter().all(|o| o["type"] == "limit" && o["time_in_force"] == "day"));
    assert_eq!((p[0]["limit_price"].as_str(), p[1]["limit_price"].as_str()), (Some("99.95"), Some("100.05")), "a sell at the bid, a buy at the ask");
    assert!(p[1]["client_order_id"].as_str().unwrap().starts_with("fa-2027-03-22-dcf-stocks-targets-AAA-"));
    assert_eq!(r.held.get("AAA"), Some(&99_950));
    assert!(!r.held.contains_key("OLD"));
    // The journal says which rule applied.
    let intents: Vec<Value> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_intent").collect();
    let rule_of = |n: &str| intents.iter().find(|v| v["request"]["symbol"] == n).unwrap()["rule"].as_str().unwrap().to_string();
    assert!(rule_of("AAA").contains("fractional limit") && rule_of("CCC").contains("whole shares"));
    // One order a name a day: more loops send nothing more.
    loop_for(&mut r, ms(T, 11, 0), 20);
    assert_eq!(posts(&b).len(), 4);
}

#[test]
fn not_an_order_day_sends_no_new_order_and_the_cap_holds() {
    // The 5th market day after the file: no order.
    let b = broker();
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![]);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    assert_eq!((r.order_day, r.cap), (None, 0));
    loop_for(&mut r, ms("2027-03-29", 10, 0), 10);
    assert!(posts(&b).is_empty());
    // An order day at its cap: 1 name, cap 6; 5 orders counted today: no new order (the order and its cancel would pass 6).
    let b = broker();
    for k in 1..=5 {
        b.borrow_mut().orders.push(json!({"id": format!("c{k}"), "client_order_id": format!("fa-2027-03-22-dcf-stocks-targets-ZZZ{k}-{k:04}"), "symbol": "ZZZ", "side": "buy", "status": "filled", "qty": "0", "filled_qty": "0", "submitted_at": "2027-03-22T14:00:00Z"}));
    }
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    assert_eq!(r.orders_today, 5);
    loop_for(&mut r, ms(T, 10, 0), 10);
    assert_eq!(r.cap, 6, "1 name off target: 2 x 1 + 4");
    assert!(posts(&b).is_empty());
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("cap reached")));
}

#[test]
fn a_fractional_reject_is_followed_at_once_by_whole_shares_and_the_rest_of_the_day_is_whole() {
    // A broker that rejects fractional orders: in ONE firing, AAA gets one reject and one whole-share order; BBB gets whole shares only.
    let b = broker();
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 20);
    assert!(r.failed.is_none(), "a reject is not an API error");
    let p = posts(&b);
    let of = |n: &str| p.iter().filter(|o| o["symbol"] == n).map(|o| o["qty"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // 1,000 / 100.05 = 9.995: the fractional 9.9950 is rejected; whole shares: the nearest 10 is above 5% of the sleeve, so 9.
    let (first, second) = if p[0]["symbol"] == "AAA" { ("AAA", "BBB") } else { ("BBB", "AAA") };
    assert_eq!(of(first), vec!["9.9950", "9"], "one reject and one whole-share order at once");
    assert_eq!(of(second), vec!["9"], "whole shares only for the others");
    let rej = buf.lines().into_iter().find(|v| v["kind"] == "targets_reject").unwrap();
    assert!(rej["rule"].as_str().unwrap().contains("fractional limit") && rej["note"].as_str().unwrap().contains("follows at once"));
    // Both the reject and the whole-share order count in the cap.
    assert_eq!(r.orders_today, 3);
    // An order-type reason is a fractional reject too; another 4xx is a plain refusal.
    assert!(is_fractional_reject("HTTP 422: {\"message\":\"order type not supported for this asset\"}"));
    assert!(!is_fractional_reject("HTTP 403: {\"message\":\"insufficient buying power\"}"));
}

#[test]
fn a_name_that_cannot_be_traded_gets_an_alert_and_no_replacement() {
    // DDD has no asset reply (not readable: whole shares); one share of DDD (1,500) is above 5% of the sleeve and it is not fractionable.
    let b = broker();
    b.borrow_mut().fractionable.insert("DDD".into(), false);
    let buf = Buf::default();
    let mut r = run(&b, vec![target("DDD", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..6 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 1_499.9, 1_500.1)));
    }
    assert!(posts(&b).is_empty());
    let alerts: Vec<Value> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_alert").collect();
    assert_eq!(alerts.len(), 1, "one ALERT a name");
    assert!(alerts[0]["alert"].as_str().unwrap().contains("DDD") && alerts[0]["alert"].as_str().unwrap().contains("no replacement"));
}

#[test]
fn the_close_of_a_fractional_position_after_a_rejected_fractional_limit_sell() {
    // The sleeve holds 3.4567 OLD, which is not in the file: the sell of the rule is a limit sell of all of it; the broker rejects it (a fraction);
    // then the 3 whole shares go with a limit sell and the part 0.4567 with ONE market day order.
    let b = broker();
    b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3.4567", "filled_qty": "3.4567", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
    b.borrow_mut().positions.push(("OLD".into(), "3.4567".into()));
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 10);
    // The posts: the rejected fractional sell 3.4567, the whole-share sell 3, the market part 0.4567; the fractional buy of AAA is rejected too.
    let p = posts(&b);
    let old: Vec<(&str, &str, &str)> = p.iter().filter(|o| o["symbol"] == "OLD").map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["client_order_id"].as_str().unwrap())).collect();
    assert_eq!(old.len(), 3, "{p:?}");
    assert_eq!((old[0].0, old[0].1), ("3.4567", "limit"));
    assert_eq!((old[1].0, old[1].1), ("3", "limit"));
    assert_eq!((old[2].0, old[2].1), ("0.4567", "market"));
    assert!(old[2].2.contains("-dcf-stocks-mpart-OLD-"), "the market part has its own id");
    assert!(p.iter().filter(|o| o["symbol"] == "OLD").all(|o| o["side"] == "sell"));
    assert!(!r.held.contains_key("OLD"), "closed: {:?}", r.held);
    let rules: Vec<String> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_intent" && v["request"]["symbol"] == "OLD").map(|v| v["rule"].as_str().unwrap().to_string()).collect();
    assert!(rules[1].contains("whole-share fallback") && rules[2].contains("market close of the part"), "{rules:?}");
    // The part outside 09:35 to 15:55 waits; at the finish a part that did not close is an ALERT.
    let b = broker();
    b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "0.25", "filled_qty": "0.25", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
    b.borrow_mut().positions.push(("OLD".into(), "0.25".into()));
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![], &buf);
    r.start(ms(T, 15, 50), &[], &BTreeSet::new()).unwrap();
    r.step(ms(T, 15, 50), &mut quotes(ms(T, 15, 50)));
    r.step(ms(T, 15, 56), &mut quotes(ms(T, 15, 56)));
    r.finish(ms(T, 15, 56));
    assert!(posts(&b).iter().all(|o| o["type"] != "market"), "no market order from 15:55");
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("a person closes it")));
}

#[test]
fn the_start_keeps_the_g5_checks_the_reconcile_and_the_sleeve_cash() {
    // A position that no order of ours made: no start.
    let b = broker();
    b.borrow_mut().positions.push(("ZZZ".into(), "1".into()));
    let buf = Buf::default();
    assert!(run(&b, vec![target("AAA", 0.05)], &buf).start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("position not ours"));
    // The account daily loss stop: no start.
    let b = broker();
    b.borrow_mut().equity = 99_000.0;
    assert!(run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("account daily loss stop"));
    // The sleeve's own cash: a sleeve that holds 19,500 USD of BBB (bought today, so no sell of BBB today: one order a name a day) has 500 USD
    // of its own: the buy of 1,000 USD of AAA does not go, although the account has the cash. BBB is not in the file, so AAA waits for its sell.
    let b = broker();
    b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-22-dcf-stocks-targets-BBB-0001", "symbol": "BBB", "side": "buy", "status": "filled", "qty": "195", "filled_qty": "195", "filled_avg_price": "100", "submitted_at": "2027-03-22T13:40:00Z"}));
    b.borrow_mut().positions.push(("BBB".into(), "195".into()));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 10);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_note" && v["ticker"] == "AAA" && v["note"].as_str().unwrap().contains("the buy waits for the sell of BBB")), "{:?}", buf.lines());
    assert!(ordered(&b).iter().all(|n| n != "AAA"));
    // A kill file stops the run: the open orders are cancelled, the positions are kept.
    let dir = std::env::temp_dir().join(format!("fa-targets-kill-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let kill = dir.join("KILL");
    std::fs::write(&kill, "x").unwrap();
    let b = broker();
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![kill]);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 5);
    assert!(posts(&b).is_empty());
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_stop"));
}

#[test]
fn a_dry_run_sends_nothing_and_a_fractional_reject_text_is_recognized() {
    let b = broker();
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), false, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![]);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 5);
    assert!(posts(&b).is_empty());
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_intent" && v["dry_run"] == true));
    assert!(is_fractional_reject("HTTP 422: {\"message\":\"fractional orders are not supported\"}"));
    assert!(!is_fractional_reject("HTTP 422: {\"message\":\"insufficient buying power\"}") && !is_fractional_reject("HTTP 500: fraction"));
}

#[test]
fn fa_algo_close_of_the_dcf_sleeve_sells_the_held_units_and_after_a_reject_the_whole_shares_and_one_market_part() {
    let held = |b: &Rc<RefCell<Broker>>, q: &str| {
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": q, "filled_qty": q, "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().positions.push(("OLD".into(), q.into()));
    };
    // A person closes OLD (3.4567) on a day that is not an order day; the broker rejects the fractional limit sell.
    let b = broker();
    held(&b, "3.4567");
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    assert!(r.order_day.is_none());
    for k in 0..8 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    let p = posts(&b);
    assert_eq!(p.iter().map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["side"].as_str().unwrap())).collect::<Vec<_>>(), vec![("3.4567", "limit", "sell"), ("3", "limit", "sell"), ("0.4567", "market", "sell")]);
    assert!(p[0]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-OLD-") && p[1]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-OLD-") && p[2]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-mpart-OLD-"));
    assert!(r.person_close_done() && !r.held.contains_key("OLD"));
    // A kill file refuses it without --after-kill; with it the close goes and the journal records the flag.
    let dir = std::env::temp_dir().join(format!("fa-targets-close-kill-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let kill = dir.join("KILL");
    std::fs::write(&kill, "x").unwrap();
    let b = broker();
    held(&b, "2");
    assert!(TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(Buf::default()), 60, vec![], T, vec![kill.clone()]).with_person_close(vec!["OLD".into()], false).start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("--after-kill"));
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![kill]).with_person_close(vec!["OLD".into()], true);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..4 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    assert_eq!(posts(&b).len(), 1);
    assert!(buf.lines().iter().any(|v| v["kind"] == "paper_close_start" && v["after_kill"] == true && v["kill_file_present"] == true));
    // At the cap of the day (10 on a day that is not an order day): one closing order above the cap goes (`-closecap-`), a second one is refused.
    let b = broker();
    held(&b, "2");
    b.borrow_mut().positions.push(("NEW".into(), "1".into()));
    b.borrow_mut().orders.push(json!({"id": "x2", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-NEW-0002", "symbol": "NEW", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
    for k in 1..=5 {
        b.borrow_mut().orders.push(json!({"id": format!("c{k}"), "client_order_id": format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "symbol": "ZZZ", "side": "sell", "status": "canceled", "qty": "1", "filled_qty": "0", "submitted_at": "2027-03-29T14:00:00Z"}));
    }
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into(), "NEW".into()], false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..10 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    let p = posts(&b);
    assert_eq!(p.len(), 1, "one closing order above the cap");
    assert!(p[0]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-closecap-"));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("a second one is refused")));
}

#[test]
fn fa_algo_close_all_reads_the_held_names_from_the_ledger_of_the_broker_history_and_sells_at_most_the_held_units() {
    // No local file: the broker history alone. dcf-stocks holds 3 OLD (by its prefix); spy-a holds 1 SPY (another prefix: not this sleeve's).
    let b = broker();
    b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3", "filled_qty": "3", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
    b.borrow_mut().orders.push(json!({"id": "x2", "client_order_id": "fa-2027-03-19-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2027-03-19T15:00:00Z"}));
    b.borrow_mut().positions = vec![("OLD".into(), "3".into()), ("SPY".into(), "1".into())];
    let buf = Buf::default();
    // As `fa algo close --all`: the names are the held names of the ledger after the start.
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec![], false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    assert_eq!(r.held.keys().cloned().collect::<Vec<_>>(), vec!["OLD".to_string()], "the sleeve's prefix only, from the broker history");
    let all: Vec<String> = r.held.keys().cloned().collect();
    let mut r = r.with_person_close(all, false);
    for k in 0..4 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    let p = posts(&b);
    assert_eq!(p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["side"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect::<Vec<_>>(), vec![("OLD", "sell", "3")], "at most the held units; never SPY");
    // A sell above the held units is refused (long only).
    r.held.insert("OLD".into(), 10_000);
    r.done_today.remove("OLD");
    let now = r.now_ms;
    r.quotes.insert("OLD".into(), (now - 100, 99.95, 100.05));
    r.send_order("OLD", true, 20_000, paper::CLOSE_ID, "test");
    assert_eq!(posts(&b).len(), 1);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("more than the sleeve holds")));
}

#[test]
fn a_closecap_order_in_the_history_of_today_refuses_a_second_one() {
    // Invented: today (not an order day) the history has 5 closes and their 5 cancels (the cap of 10) and the one closing order above the cap
    // (an earlier `fa algo close`). A second `fa algo close` of OLD the same day sends nothing: control 4 permits one.
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "2", "2", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "2".into()));
    for k in 1..=5 {
        hist(&b, &format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "ZZZ", "sell", "1", "0", "canceled", "0");
    }
    hist(&b, "fa-2027-03-29-dcf-stocks-closecap-ZZZ-0016", "ZZZ", "sell", "1", "0", "canceled", "0");
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    assert!(r.closecap_used, "restored from the broker history of today");
    loop_for(&mut r, ms("2027-03-29", 10, 0), 6);
    assert!(posts(&b).is_empty(), "{:?}", posts(&b));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("a second one is refused")));
}

#[test]
fn fa_algo_close_all_of_12_names_waits_for_the_6_a_minute_and_drops_no_name() {
    // Invented: 12 names of 2 shares; not an order day (the cap of a close is 10, then the one closing order above it). At 6 orders a minute the
    // close waits for the window: 9 closes and the one -closecap- order go (10 orders); the 11th and 12th are refused at the cap, never dropped
    // silently by the 6 a minute.
    let b = broker();
    let names: Vec<String> = (0..12).map(|k| format!("N{k:02}")).collect();
    for n in &names {
        b.borrow_mut().fractionable.insert(n.clone(), true);
        hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "2", "2", "filled", "100");
        b.borrow_mut().positions.push((n.clone(), "2".into()));
    }
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(names.clone(), false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms("2027-03-29", 10, 0), 120);
    let p = posts(&b);
    assert_eq!(p.len(), 10, "{:?}", p.iter().map(|o| o["client_order_id"].clone()).collect::<Vec<_>>());
    assert_eq!(p.iter().filter(|o| o["client_order_id"].as_str().unwrap().contains("-closecap-")).count(), 1);
    let refused: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_refused").map(|v| v["ticker"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(refused.len(), 2, "the 2 names above the cap are refused with a line: {refused:?}");
}

#[test]
fn fa_algo_close_all_of_5_names_on_order_day_0_sends_5_orders() {
    // Invented: the sleeve holds 2 shares of 5 names; today is the order day 0 of the targets of T; `fa algo close --all` (no plan, no targets).
    let b = broker();
    for n in ["AAA", "BBB", "CCC", "DDD", "EEE"] {
        b.borrow_mut().fractionable.insert(n.into(), true);
        hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "2", "2", "filled", "100");
        b.borrow_mut().positions.push((n.into(), "2".into()));
    }
    let buf = Buf::default();
    let r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec![], false);
    let mut r = r;
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    assert_eq!(r.order_day, Some(0));
    let all: Vec<String> = r.held.keys().cloned().collect();
    let mut r = r.with_person_close(all, false);
    loop_for(&mut r, ms(T, 10, 0), 60);
    let p = posts(&b);
    assert_eq!(p.len(), 5, "one sell a name, inside max(the order-day cap, 10): {p:?}");
    assert!(p.iter().all(|o| o["side"] == "sell" && o["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-")), "no -closecap- order is needed: {p:?}");
}

fn hist(b: &Rc<RefCell<Broker>>, cid: &str, sym: &str, side: &str, qty: &str, filled: &str, status: &str, avg: &str) {
    let n = b.borrow().orders.len() + 1;
    b.borrow_mut().orders.push(json!({"id": format!("h{n}"), "client_order_id": cid, "symbol": sym, "side": side, "status": status, "qty": qty, "filled_qty": filled, "filled_avg_price": avg, "submitted_at": format!("{}T15:00:00Z", &cid[3..13])}));
}

#[test]
fn a_dcf_sleeve_fall_of_10_percent_from_its_peak_or_2_percent_in_a_day_stops_it() {
    // Invented: 100 OLD bought at 100 (10,000 of a start capital of 20,000). The close of 2027-03-19 was 130 (P&L +3,000, a peak value of
    // 23,000); now OLD is 100 (P&L 0, value 20,000): 3,000 below the peak, at least 10% of it: no start.
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "100".into()));
    b.borrow_mut().prices.insert("OLD".into(), 100.0);
    let closes = |c: f64| -> paper::DailyCloses { Box::new(move |_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-19".to_string(), c)])) };
    let mut r = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes(130.0));
    let e = r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err();
    assert!(e.contains("a stop of sleeve dcf-stocks") && e.contains("its peak 23000.00"), "{e}");
    // The day stop: the close before was 105 (value 20,500; 2% is 410); the start sees 105; then the quote falls to 100 (value 20,000): stopped.
    b.borrow_mut().prices.insert("OLD".into(), 105.0);
    let buf = Buf::default();
    let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes(105.0));
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..10 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 99.95, 100.05)));
    }
    assert!(r.failed.as_deref().is_some_and(|f| f.contains("the daily loss stop of sleeve dcf-stocks")), "{:?}", r.failed);
    let n = r.stop_numbers.clone().unwrap();
    assert_eq!((n.prev_value, n.value), (20_500.0, 20_000.0));
}

#[test]
fn a_dcf_sleeve_fall_of_10_percent_from_a_peak_made_after_the_start_stops_it_in_the_run() {
    // The stops are checked with the account read, every 30 s (the steps here are 30 s apart). Invented: 100 OLD bought at 100; the close before was 100 (value 20,000 = the start capital, the peak at the start). In the run OLD
    // rises to 200 (value 30,000: a new peak), then falls to 169 (value 26,900): 3,100 below the peak, at least 10% of it, and far above the
    // value at the previous close (no daily loss): the drawdown branch alone stops the sleeve.
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "100".into()));
    b.borrow_mut().prices.insert("OLD".into(), 100.0);
    let closes: paper::DailyCloses = Box::new(|_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-26".to_string(), 100.0)]));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..2 {
        let t = ms("2027-03-29", 10, 0) + k * 30_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 199.95, 200.05)));
    }
    assert!(r.failed.is_none(), "{:?}", r.failed);
    assert_eq!(r.stop_numbers.clone().unwrap().peak_value, 30_000.0);
    // 171: value 27,100, 2,900 below the peak: not yet.
    for k in 2..4 {
        let t = ms("2027-03-29", 10, 0) + k * 30_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 170.95, 171.05)));
    }
    assert!(r.failed.is_none(), "{:?}", r.failed);
    for k in 4..6 {
        let t = ms("2027-03-29", 10, 0) + k * 30_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 168.95, 169.05)));
    }
    assert!(r.failed.as_deref().is_some_and(|f| f.contains("the sleeve stop of dcf-stocks") && f.contains("its peak 30000.00")), "{:?}", r.failed);
    let n = r.stop_numbers.clone().unwrap();
    assert_eq!((n.prev_value, n.value, n.peak_value), (20_000.0, 26_900.0, 30_000.0));
}

#[test]
fn the_cap_of_20_names_with_18_at_target_is_2_x_2_plus_4() {
    // Invented: 20 names at 5% of 20,000 (1,000 each); whole shares (no asset flag) at an ask of 100.05: 9 shares a name; 18 names hold 9.
    let b = broker();
    let names: Vec<String> = (0..20).map(|k| format!("N{k:02}")).collect();
    for n in &names {
        b.borrow_mut().fractionable.insert(n.clone(), false);
    }
    for n in names.iter().take(18) {
        hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "9", "9", "filled", "100");
        b.borrow_mut().positions.push((n.clone(), "9".into()));
    }
    let buf = Buf::default();
    let mut r = run(&b, names.iter().map(|n| target(n, 0.05)).collect(), &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 25);
    assert_eq!(r.cap, 8, "2 names off target; failed {:?} quotes {}", r.failed, r.quotes.len());
    let p = posts(&b);
    assert_eq!(p.iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect::<BTreeSet<_>>(), BTreeSet::from(["N18".to_string(), "N19".to_string()]));
}

#[test]
fn a_rejected_fractional_trim_sells_only_whole_shares_of_the_sell_quantity() {
    // AAA stays in the targets: the sleeve holds 15.5; its target at 100.05 is 9.995: the trim is a sell of 5.505. The broker rejects the
    // fractional limit sell: the whole 5 shares go with a limit sell; no market order; the rest of the position stays.
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-AAA-0001", "AAA", "buy", "15.5", "15.5", "filled", "100");
    b.borrow_mut().positions.push(("AAA".into(), "15.5".into()));
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 10);
    let p = posts(&b);
    assert_eq!(p.iter().map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["side"].as_str().unwrap())).collect::<Vec<_>>(), vec![("5.5050", "limit", "sell"), ("5", "limit", "sell")]);
    assert_eq!(r.held.get("AAA"), Some(&105_000), "10.5 stay");
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_intent" && v["rule"].as_str().unwrap().contains("fractional trim")));
    // A sell above the held units is refused (long only), also in the rule path.
    let now = r.now_ms;
    r.quotes.insert("AAA".into(), (now - 100, 99.95, 100.05));
    r.done_today.remove("AAA");
    r.send_order("AAA", true, 200_000, RULE_ID, "test");
    assert_eq!(posts(&b).len(), 2);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("more than the sleeve holds")));
}

#[test]
fn an_extra_day_takes_the_remaining_quantity_of_the_order_day_and_never_sizes_again() {
    // The order day 2027-03-22: a buy of 9.995 AAA filled 5 (then cancelled). On the extra day 2027-03-23 the ask is 50: a new sizing would
    // buy 19.99; the extra day buys the remaining 4.995 of the order day's plan. BBB (not held, no order on the order day) gets nothing: it is
    // never retried, and the end of the day has an ALERT for it (gate cycle 2).
    let b = broker();
    hist(&b, "fa-2027-03-22-dcf-stocks-targets-AAA-0001", "AAA", "buy", "9.995", "5", "canceled", "100");
    b.borrow_mut().positions.push(("AAA".into(), "5".into()));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf);
    let lines = r.start(ms("2027-03-23", 10, 0), &[], &BTreeSet::new()).unwrap();
    assert!(lines[0].contains("extra day 1") && r.cap == 6, "{lines:?}");
    for k in 0..10 {
        let t = ms("2027-03-23", 10, 0) + k * 5_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 49.95, 50.05)));
    }
    let p = posts(&b);
    assert_eq!(p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect::<Vec<_>>(), vec![("AAA", "4.9950")]);
    r.finish(ms("2027-03-23", 15, 55));
    let alerts: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect();
    assert!(alerts.iter().any(|a| a.starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22") && a.contains("day 1 of 3") && a.contains("not retried")), "{alerts:?}");
    assert!(alerts.iter().all(|a| !a.starts_with("ALERT: AAA")), "AAA had an order on the order day: {alerts:?}");
}

#[test]
fn a_fill_in_the_run_moves_the_own_cash_and_the_stop_numbers() {
    // Invented: an empty sleeve on the order day; the file has AAA at 5%; the broker fills the buy of 9.995 at 100 at once.
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    let (cap, cash0) = (r.start_capital, r.cash_all);
    assert_eq!(cash0, 0.0);
    loop_for(&mut r, ms(T, 10, 0), 10);
    assert_eq!(r.held.get("AAA"), Some(&99_950));
    assert!((r.cash_all - -999.5).abs() < 1e-9, "the cash flow of the fill: -9.995 x 100 = {}", r.cash_all);
    // The own cash of the next buy is the start capital plus the cash flows (no open buy left).
    assert!((cap + r.cash_all - (cap - 999.5)).abs() < 1e-9);
    // AAA falls to 90: the value is the start capital - 999.5 + 9.995 x 90 = the start capital - 99.95.
    let now = r.now_ms;
    r.quotes.insert("AAA".into(), (now, 89.95, 90.05));
    assert!(r.sleeve_stop_now().is_none());
    let n = r.stop_numbers.clone().unwrap();
    assert!((n.value - (cap - 99.95)).abs() < 1e-6, "{n:?}");
}

#[test]
fn a_fill_with_no_fill_price_and_no_mark_fails_closed_with_an_alert() {
    // Invented: the buy of AAA is sent and not filled; then the broker reports it filled with no `filled_avg_price`, and the run has no mark.
    let b = broker();
    b.borrow_mut().fill = false;
    b.borrow_mut().no_avg = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 3);
    assert_eq!(posts(&b).len(), 1);
    {
        let mut bb = b.borrow_mut();
        let o = bb.orders.last_mut().unwrap();
        o["status"] = json!("filled");
        o["filled_qty"] = o["qty"].clone();
    }
    r.quotes.clear();
    r.fill_prices.clear();
    r.last_poll_ms = 0;
    let t = ms(T, 10, 1);
    r.step(t, &mut |_s: &str| Err("no quote".into()));
    assert_eq!(r.held.get("AAA"), Some(&99_950), "the position follows the broker");
    assert_eq!(r.cash_all, 0.0, "never a price of 0");
    assert!(r.failed.as_deref().is_some_and(|f| f.contains("no fill price and no mark")), "{:?}", r.failed);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("ALERT: AAA: a fill of 9.9950 with no fill price and no mark")));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_fill" && v["ticker"] == "AAA" && v["filled"] == "9.9950" && v["price"].is_null()), "the journal has the fill");
    // A sell with no price and no mark that closes the position: the 0 entry leaves the ledger.
    r.failed = None;
    r.open.clear();
    r.open.push(TOrd { cid: "c".into(), id: "x".into(), ticker: "AAA".into(), sell: true, units: 99_950, status: "new".into(), filled: 0, sent_ms: 0, cancel_sent: false });
    r.update(0, &json!({"filled_qty": "9.995", "status": "filled"}));
    assert!(!r.held.contains_key("AAA"), "{:?}", r.held);
}

#[test]
fn a_name_whose_fractional_order_and_whole_share_fallback_both_fail_is_not_ordered_on_day_0() {
    // Invented: the order day; the broker rejects the fractional buy of AAA, and the whole-share fallback is refused too (the broker answers 403
    // to it). AAA got no accepted order: it is not in the ordered set, so the end of the day has its ALERT.
    let b = broker();
    b.borrow_mut().reject_fractional = true;
    b.borrow_mut().reject_whole = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    loop_for(&mut r, ms(T, 10, 0), 10);
    assert_eq!(posts(&b).iter().map(|o| o["qty"].as_str().unwrap().to_string()).collect::<Vec<_>>(), vec!["9.9950", "9"], "the fractional order and its whole-share fallback were sent; both were refused");
    assert!(!r.day0_ordered.contains("AAA"), "{:?}", r.day0_ordered);
    r.finish(ms(T, 15, 55));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().starts_with("ALERT: AAA: no order of the rule on the order day")));
}

#[test]
fn a_target_name_with_no_order_on_the_order_day_gets_an_alert_at_the_end_of_the_day() {
    // Invented: the order day of AAA, BBB and CCC; the quote of BBB has a spread of 20% (no trade that day), so BBB gets no order.
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05), target("CCC", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..40 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut |s: &str| Ok(if s == "BBB" { (t - 500, 90.0, 110.0) } else if s == "CCC" { (t - 500, 299.95, 300.05) } else { (t - 500, 99.95, 100.05) }));
    }
    let mut got: Vec<String> = posts(&b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect();
    got.sort();
    assert_eq!(got, vec!["AAA", "CCC"]);
    r.finish(ms(T, 15, 55));
    let alerts: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect();
    assert_eq!(alerts.iter().filter(|a| a.contains("no order of the rule on the order day")).count(), 1, "{alerts:?}");
    assert!(alerts.iter().any(|a| a.starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22") && a.contains("day 0 of 3")), "{alerts:?}");
}

#[test]
fn an_http_429_is_an_api_error_and_each_call_is_journalled() {
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call" && v["path"] == "/v2/account" && v["ok"] == true), "control 7");
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call_intent" && v["path"] == "/v2/account"), "control 7: the intent before the call");
    b.borrow_mut().status_all = Some(429);
    loop_for(&mut r, ms(T, 10, 0), 20);
    assert!(r.failed.as_deref().is_some_and(|f| f.contains("3 API errors in a row")), "{:?}", r.failed);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call" && v["ok"] == false && v["error"].as_str().unwrap().contains("HTTP 429")));
}

#[test]
fn at_most_six_orders_a_minute_in_the_targets_run() {
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    let t0 = ms(T, 10, 0);
    r.sent_ms = (0..6).map(|k| t0 + k).collect();
    loop_for(&mut r, t0, 8);
    assert!(posts(&b).is_empty(), "6 orders in the last minute: no 7th");
    loop_for(&mut r, t0 + 61_000, 8);
    assert_eq!(posts(&b).len(), 1);
}

#[test]
fn the_sleeve_cash_is_the_capital_plus_the_cash_flows_so_a_loss_is_not_cash() {
    // 195 BBB bought today at 100 (19,500 of the capital 20,000); now BBB is 5, below its target of 1,000 USD, so no sell is open. Marked positions
    // would leave 20,000 - 975 = 19,025 "cash"; the cash flows leave 500: the buy of 1,000 USD of AAA is refused.
    let b = broker();
    hist(&b, "fa-2027-03-22-dcf-stocks-targets-BBB-0001", "BBB", "buy", "195", "195", "filled", "100");
    b.borrow_mut().positions.push(("BBB".into(), "195".into()));
    b.borrow_mut().prices.insert("BBB".into(), 5.0);
    let closes: paper::DailyCloses = Box::new(|_: &[String], _: &str, _: &str| Ok(vec![]));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf).with_closes(closes);
    // The fall of BBB is itself a stop: this test looks at the cash only, so the stops of the start are not read here.
    let _ = r.start(ms(T, 10, 0), &[], &BTreeSet::new());
    r.prev_close_value = 0.0;
    r.peak_pnl = -1e9;
    r.failed = None;
    r.stopped = false;
    if r.order_day.is_none() {
        r.order_day = Some(0);
    }
    for k in 0..10 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut |s: &str| Ok((t - 500, if s == "BBB" { 4.99 } else { 99.95 }, if s == "BBB" { 5.01 } else { 100.05 })));
    }
    assert!(posts(&b).is_empty());
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("the sleeve's own cash")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_refused").collect::<Vec<_>>());
}

#[test]
fn a_close_part_that_does_not_close_after_a_send_is_an_alert() {
    // OLD 3.4567 leaves the targets; the fractional sell is rejected; the whole 3 fill; the market part is sent and does not fill (cancelled).
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3.4567", "3.4567", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "3.4567".into()));
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..2 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    b.borrow_mut().fill = false;
    loop_for(&mut r, ms(T, 10, 0) + 10_000, 12);
    assert!(posts(&b).iter().any(|o| o["type"] == "market"), "the market part was sent");
    r.finish(ms(T, 15, 55));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("did not close")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
}

#[test]
fn a_person_close_counts_its_steps_in_the_cap_and_the_closecap_exception_is_one_order() {
    // At the cap of a day that is not an order day (10: 5 orders and 5 cancels), a person closes OLD 2.5: the one closing order above the cap
    // goes (`-closecap-`); the broker rejects it as fractional; the whole-share step would pass the cap: it is refused and an ALERT says so.
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "2.5", "2.5", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "2.5".into()));
    for k in 1..=5 {
        hist(&b, &format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "ZZZ", "sell", "1", "0", "canceled", "0");
    }
    b.borrow_mut().reject_fractional = true;
    let buf = Buf::default();
    let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
    r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..6 {
        let t = ms("2027-03-29", 10, 0) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    let p = posts(&b);
    assert_eq!(p.len(), 1, "only the one closing order above the cap: {p:?}");
    assert!(p[0]["client_order_id"].as_str().unwrap().contains("-closecap-"));
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("cannot go on")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
}
// ---------------------------------------------------------------- control 4, item 2: the stop of a day holds across containers

fn markers(b: &Rc<RefCell<Broker>>) -> Vec<String> {
    b.borrow().markers.list.iter().map(|x| x.0.clone()).collect()
}

#[test]
fn a_daily_loss_stop_in_container_1_holds_the_sleeve_in_a_fresh_container_2_on_the_same_day_and_not_on_the_next_day() {
    // The case of 2026-12-10, with invented values: 100 OLD bought at 100; the close before was 105 (value 20,500; 2% is 410).
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "100".into()));
    b.borrow_mut().prices.insert("OLD".into(), 105.0);
    let closes = || -> paper::DailyCloses { Box::new(|_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-26".to_string(), 105.0)])) };
    const D: &str = "2027-03-29";
    // Container 1: the quote falls to 100 (value 20,000): the daily loss stop; the stop writes the marker of the sleeve.
    let buf = Buf::default();
    let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes());
    r.start(ms(D, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..10 {
        let t = ms(D, 11, 49) + k * 5_000;
        r.step(t, &mut |_s: &str| Ok((t - 500, 99.95, 100.05)));
    }
    let why = r.failed.clone().unwrap();
    assert!(why.contains("the daily loss stop of sleeve dcf-stocks"), "{why}");
    r.stop(&why);
    assert_eq!(markers(&b), vec!["fa-stop-dcf-stocks-2027-03-29".to_string()]);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_stop_marker"));
    // Container 2 (a new run, no journal), the quote back at 105 (no stop now): the marker refuses the start, and nothing is sent.
    let n = b.borrow().log.len();
    let buf2 = Buf::default();
    let mut r2 = run(&b, vec![target("OLD", 0.05)], &buf2).with_closes(closes());
    let e = r2.start(ms(D, 13, 45), &[], &BTreeSet::new()).unwrap_err();
    assert!(e.contains("a stop of dcf-stocks at 12:00:00 New York today (marker fa-stop-dcf-stocks-2027-03-29) holds sleeve dcf-stocks"), "{e}");
    assert!(b.borrow().log[n..].iter().all(|x| x.0 == Method::Get), "only reads: {:?}", &b.borrow().log[n..]);
    // A close by a person may run after the stop (a note).
    let mut rp = run(&b, vec![], &Buf::default()).with_closes(closes()).with_person_close(vec!["OLD".into()], false);
    assert!(rp.start(ms(D, 14, 0), &[], &BTreeSet::new()).is_ok());
    // The next New York day starts clean.
    let mut r3 = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes());
    assert!(r3.start(ms("2027-03-30", 10, 0), &[], &BTreeSet::new()).is_ok());
    // The markers not readable: no start.
    b.borrow_mut().markers.get_fails = true;
    let mut r4 = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes());
    assert!(r4.start(ms("2027-03-30", 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("the stop markers are not readable"));
}

#[test]
fn an_account_stop_writes_the_account_marker_and_a_marker_of_another_sleeve_does_not_hold_this_one() {
    // A marker of spy-a of today: the dcf sleeve starts.
    let b = broker();
    b.borrow_mut().markers.list.push(("fa-stop-spy-a-2027-03-22".into(), "2027-03-22T14:00:00Z".into()));
    assert!(run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 0), &[], &BTreeSet::new()).is_ok());
    // The account daily loss stop at the start: the account marker is written, so that every sleeve stops for the day.
    b.borrow_mut().equity = 98_000.0;
    let e = run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 5), &[], &BTreeSet::new()).unwrap_err();
    assert!(e.contains("account daily loss stop"), "{e}");
    assert_eq!(markers(&b), vec!["fa-stop-spy-a-2027-03-22".to_string(), "fa-stop-account-2027-03-22".to_string()]);
    b.borrow_mut().equity = 100_000.0;
    let e = run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 10), &[], &BTreeSet::new()).unwrap_err();
    assert!(e.contains("a stop of account") && e.contains("holds sleeve dcf-stocks"), "{e}");
}

#[test]
fn a_failed_marker_write_of_the_dcf_run_gives_the_alert_line_and_the_run_stays_stopped() {
    let b = broker();
    b.borrow_mut().markers.post_fails = true;
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    r.stop_scope = Some(paper::SLEEVE_DCF.into());
    r.failed = Some("the daily loss stop of sleeve dcf-stocks (a test)".into());
    r.stop("the daily loss stop of sleeve dcf-stocks (a test)");
    assert_eq!(b.borrow().markers.posts, paper::STOP_MARKER_TRIES);
    assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().starts_with("ALERT STOP MARKER NOT WRITTEN dcf-stocks 2027-03-22 10:00:00")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
    for k in 0..5 {
        let t = ms(T, 10, 1) + k * 5_000;
        r.step(t, &mut quotes(t));
    }
    assert!(posts(&b).is_empty(), "no order after the stop");
}

fn alerts_of(buf: &Buf) -> Vec<String> {
    buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect()
}

fn refusals(buf: &Buf) -> Vec<String> {
    buf.lines().iter().filter(|v| v["kind"] == "targets_refused").map(|v| v["reason"].as_str().unwrap().to_string()).collect()
}

fn ordered(b: &Rc<RefCell<Broker>>) -> Vec<String> {
    let mut v: Vec<String> = posts(b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect();
    v.sort();
    v
}

#[test]
fn the_asset_read_of_a_class_share_asks_the_dot_form_and_keeps_the_answer_under_the_store_name() {
    let b = broker();
    b.borrow_mut().fractionable.insert("BF.B".into(), true);
    let mut r = run(&b, vec![target("BF-B", 0.05)], &Buf::default());
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    let assets: Vec<String> = b.borrow().log.iter().filter(|x| x.1.contains("/v2/assets/")).map(|x| x.1.rsplit('/').next().unwrap().to_string()).collect();
    assert_eq!(assets, ["BF.B"]);
    assert!(r.facts["BF-B"].is_some_and(|f| f.fractionable), "{:?}", r.facts);
}

/// The quote of `bad` is one-sided (the error text of `parse_latest_quote` for an ask of 0), the others are good.
fn quotes_but(at: i64, bad: &'static [&'static str]) -> impl FnMut(&str) -> Result<(i64, f64, f64), String> {
    move |s: &str| if bad.contains(&s) { Err("bad quote: bid 99.9, ask 0".into()) } else { quotes(at)(s) }
}

#[test]
fn a_one_sided_quote_of_a_held_name_and_of_a_new_name_does_not_block_the_order_day() {
    // OLD is held and not in the file (a sell, first in the plan); VVV is a new name of the file. Both quotes have ask 0.
    let b = broker();
    b.borrow_mut().fractionable.insert("VVV".into(), true);
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3", "3", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "3".into()));
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05), target("VVV", 0.05), target("CCC", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..30 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut quotes_but(t, &["OLD", "VVV"]));
    }
    assert_eq!(r.cap, 12, "2 x 4 names off target (OLD, AAA, VVV, CCC) + 4");
    assert_eq!(ordered(&b), ["AAA", "CCC"]);
    assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
    // The quotes come back: the sell of OLD and the buy of VVV go.
    loop_for(&mut r, ms(T, 10, 10), 20);
    assert_eq!(ordered(&b), ["AAA", "CCC", "OLD", "VVV"]);
}

#[test]
fn a_buy_ahead_of_a_sell_with_no_quote_counts_the_unsold_name_at_its_full_value() {
    // Invented: the sleeve capital is 20,000 USD. OLD (not in the file, no usable quote) was bought at 100. A buy of AAA is 9.9950 x 100.05 = 1,000.00 USD.
    let day = |old: &str, px: &str| {
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", old, old, "filled", px);
        b.borrow_mut().positions.push(("OLD".into(), old.into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..20 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut quotes_but(t, &["OLD"]));
        }
        (b, buf, r)
    };
    let notes = |buf: &Buf| buf.lines().iter().filter(|v| v["kind"] == "targets_note" && v["note"].as_str().unwrap().contains("the buy waits for the sell of OLD")).count();
    // OLD at 19,000 USD: 19,000 plus 1,000 is inside 20,000, so AAA goes ahead of the sell.
    let (b, buf, _) = day("190", "100");
    assert_eq!((ordered(&b), notes(&buf)), (vec!["AAA".to_string()], 0));
    // OLD at 19,100 USD: AAA does not fit. It waits, with one journal line and no refusal.
    let (b, buf, mut r) = day("191", "100");
    assert_eq!((ordered(&b), notes(&buf)), (vec![], 1));
    assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
    // The quote of OLD comes back: the sell goes first, then AAA gets its order on the same day.
    loop_for(&mut r, ms(T, 10, 10), 20);
    assert_eq!(posts(&b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["OLD", "AAA"]);
    // The gross alone: 150 OLD bought at 100 (own cash 5,000 USD) with an old quote at 130: 19,500 plus 1,000 is over 20,000. At 120 AAA goes.
    for (px, want) in [(130.0, vec![]), (120.0, vec!["AAA".to_string()])] {
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "150", "150", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "150".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..20 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |s: &str| if s == "OLD" { Ok((t - 60_000, px, px)) } else { quotes(t)(s) });
        }
        assert_eq!((ordered(&b), notes(&buf)), (want.clone(), usize::from(want.is_empty())), "{px}");
    }
}

#[test]
fn a_buy_after_a_refused_sell_counts_the_unsold_name_at_its_full_value() {
    // Invented: capital 20,000 USD; 150 OLD (not in the file) bought at 100, so the own cash is 5,000 USD. AAA is a buy of 1,000 USD.
    // OLD has a fresh quote with a mid of 130 and a spread of 20%: its sell is refused for the day. 19,500 + 1,000 is over 20,000.
    for (mid, want) in [(130.0, vec![]), (120.0, vec!["AAA".to_string()])] {
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "150", "150", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "150".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..20 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |s: &str| if s == "OLD" { Ok((t - 500, mid * 0.9, mid * 1.1)) } else { quotes(t)(s) });
        }
        assert!(refusals(&buf).iter().any(|x| x.contains("spread")), "{:?}", refusals(&buf));
        assert_eq!(ordered(&b), want, "{mid}");
    }
}

#[test]
fn an_old_quote_of_a_name_to_sell_does_not_hold_the_other_orders() {
    let b = broker();
    hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3", "3", "filled", "100");
    b.borrow_mut().positions.push(("OLD".into(), "3".into()));
    let mut r = run(&b, vec![target("AAA", 0.05)], &Buf::default());
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..10 {
        let t = ms(T, 10, 0) + k * 5_000;
        r.step(t, &mut |s: &str| Ok((if s == "OLD" { t - 60_000 } else { t - 500 }, 99.95, 100.05)));
    }
    assert_eq!(ordered(&b), ["AAA"]);
}

#[test]
fn a_one_sided_quote_on_an_extra_day_does_not_hold_the_other_remaining_names() {
    let b = broker();
    for (k, n) in ["AAA", "BBB"].iter().enumerate() {
        hist(&b, &format!("fa-2027-03-22-dcf-stocks-targets-{n}-000{k}"), n, "buy", "5", "0", "canceled", "100");
    }
    let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &Buf::default());
    r.start(ms("2027-03-23", 10, 0), &[], &BTreeSet::new()).unwrap();
    for k in 0..10 {
        let t = ms("2027-03-23", 10, 0) + k * 5_000;
        r.step(t, &mut quotes_but(t, &["AAA"]));
    }
    assert_eq!(ordered(&b), ["BBB"]);
}

#[test]
fn a_full_request_budget_delays_a_buy_and_never_refuses_it() {
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    let t0 = ms(T, 10, 2);
    r.budget = Budget::new(60);
    // One name is asked for first, then 59 requests fill the minute: room for none or for one, never for the account and the order.
    r.asked.insert("AAA".into());
    r.quotes.insert("AAA".into(), (t0, 99.95, 100.05));
    (0..59).for_each(|_| r.budget.force(t0));
    r.step(t0, &mut quotes(t0));
    assert!(posts(&b).is_empty() && refusals(&buf).is_empty(), "{:?}", refusals(&buf));
    loop_for(&mut r, t0 + 61_000, 2);
    assert_eq!(ordered(&b), ["AAA"]);
    assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
}

#[test]
fn quote_reads_that_fill_the_budget_leave_room_for_the_account_and_the_order() {
    // 10 requests a minute and 12 quote reads a minute asked for, and 12 names (more than the minute holds): the account first, then the quotes.
    let b = broker();
    let names: Vec<String> = (0..12).map(|k| format!("N{k:02}")).collect();
    for n in &names {
        b.borrow_mut().fractionable.insert(n.clone(), true);
    }
    let buf = Buf::default();
    let mut r = run(&b, names.iter().map(|n| target(n, 0.05)).collect(), &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    r.budget = Budget::new(10);
    loop_for(&mut r, ms(T, 10, 2), 600);
    assert_eq!(ordered(&b), names);
    assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
    assert!(r.failed.is_none(), "{:?}", r.failed);
}

#[test]
fn the_alert_of_no_order_on_the_order_day_waits_for_the_end_of_the_day() {
    // Two chunks of one order day; the spread of BBB is 20%.
    let wide = |t: i64| move |s: &str| Ok(if s == "BBB" { (t - 500, 90.0, 110.0) } else { (t - 500, 99.95, 100.05) });
    let b = broker();
    let targets = || vec![target("AAA", 0.05), target("BBB", 0.05)];
    let chunk = |from: i64, end: i64| {
        let buf = Buf::default();
        let mut r = run(&b, targets(), &buf);
        r.start(from, &[], &BTreeSet::new()).unwrap();
        for k in 0..20 {
            let t = from + k * 5_000;
            r.step(t, &mut wide(t));
        }
        r.finish(end);
        alerts_of(&buf).into_iter().filter(|a| a.contains("no order of the rule on the order day")).collect::<Vec<_>>()
    };
    assert_eq!(chunk(ms(T, 10, 0), ms(T, 10, 9)), Vec::<String>::new());
    let last = chunk(ms(T, 15, 46), ms(T, 15, 55));
    assert_eq!(last.len(), 1, "{last:?}");
    assert!(last[0].starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22"), "{last:?}");
    // An extra day writes it at the end of each run.
    let extra = chunk(ms("2027-03-23", 10, 0), ms("2027-03-23", 10, 9));
    assert!(extra.len() == 1 && extra[0].contains("day 1 of 3"), "{extra:?}");
}

#[test]
fn a_stop_on_the_order_day_ends_the_day_and_writes_the_alert_at_once() {
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    r.stop_scope = Some(paper::SLEEVE_DCF.into());
    r.stop("the daily loss stop of sleeve dcf-stocks (a test)");
    r.finish(ms(T, 10, 5));
    assert!(alerts_of(&buf).iter().any(|a| a.starts_with("ALERT: AAA: no order of the rule")), "{:?}", alerts_of(&buf));
}

#[test]
fn an_error_that_ends_the_run_early_on_the_order_day_writes_the_alert() {
    // Quality and Risk, gate of pull request 679: an error is no stop of control 4 (no scope), and the run ends before the end of the day.
    let b = broker();
    let buf = Buf::default();
    let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
    r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
    r.failed = Some("an error of the run (a test)".into());
    r.stop("an error of the run (a test)");
    assert!(r.stop_scope.is_none());
    r.finish(ms(T, 10, 5));
    assert!(alerts_of(&buf).iter().any(|a| a.starts_with("ALERT: AAA: no order of the rule")), "{:?}", alerts_of(&buf));
}
