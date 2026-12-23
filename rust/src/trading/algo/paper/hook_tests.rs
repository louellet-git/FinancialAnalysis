use super::*;
use super::test_support::*;

    /// The requests of a start on a flat account: the account, the stop markers, the calendar, the portfolio history, the positions, the orders (the
    /// history), the option events, the open orders.
    const START_REQUESTS: usize = 8;

    #[test]
    fn the_hook_reads_the_account_for_each_order_and_refuses_when_it_cannot() {
        let mut r = rig("failclosed");
        // The account call fails after the start: capital is unknown, the order is refused and no POST is made.
        r.w.borrow_mut().fail_all = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        let l = r.buf.lines();
        let refused = l.iter().find(|v| v["kind"] == "paper_refused").expect("refused");
        assert!(refused["reasons"].to_string().contains("cannot check"), "{refused}");
    }

    // ---- control 4: stops

    #[test]
    fn the_stop_cancels_open_orders_keeps_the_position_and_sends_no_new_order() {
        let mut r = rig("stop");
        r.w.borrow_mut().fill = false; // the entry stays open
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // The position is 1 share at the broker (an earlier fill).
        r.w.borrow_mut().pos = 1;
        let before = r.log.borrow().len();
        r.h.stop(Stop::MaxLoss, &inp(T0 + 5000, 99.0, 99.1), None);
        {
            let log = r.log.borrow();
            assert!(log[before..].iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")), "the open order is cancelled");
            assert!(log[before..].iter().all(|q| q.method != Method::Post), "no new POST after the stop");
        }
        assert_eq!(r.w.borrow().orders[0].status, "canceled");
        assert_eq!(r.w.borrow().pos, 1, "the position is kept");
        // The log line: the position that is kept, no account number.
        let l = r.buf.lines();
        let stop = l.iter().find(|v| v["kind"] == "paper_stop").expect("stop line");
        // The position that the sleeve keeps is its own ledger (0: its entry did not fill), not the broker total of all sleeves (1).
        assert_eq!((stop["reason"].as_str(), stop["position_kept_qty"].as_i64(), stop["broker_total_qty"].as_i64(), stop["cancelled"].as_i64()), (Some("max loss"), Some(0), Some(1), Some(1)));
        assert!(stop.get("position_kept_avg_entry_price").is_some());
        assert!(!r.buf.text().contains(ACCOUNT_NUMBER));
        // After the stop no decision sends an order, whatever the facts.
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 6000, 99.0, 99.1));
        assert!(posts(&r).len() == 1 && r.buf.text().contains("the run is stopped"));
    }

    #[test]
    fn a_loss_stop_through_the_engine_keeps_the_broker_position() {
        struct Once;
        impl Strategy for Once {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 { vec![Intent { side: Side::Buy, qty: 50, limit: None }] } else { vec![] }
            }
        }
        let r = rig("engine");
        let (w, log, buf) = (r.w.clone(), r.log.clone(), r.buf.clone());
        let cfg = Config { max_pos: 1, long_only: true, max_loss: 0.05, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: r.dir.join("STOP"), kill_file: None, feed: "test".into() };
        let mut e = Engine::new(cfg, Once, None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1000, 100.0, 100.1))); // the simulator fills 1 share (not 50)
        assert_eq!(w.borrow().pos, 1);
        assert!(!e.on_input(&inp(T0 + 2000, 99.0, 99.1))); // the simulator loss stop
        let s = e.finish();
        assert_eq!(s.stop.label(), "max loss");
        assert_eq!(w.borrow().pos, 1, "the position at the broker is kept: a person closes it");
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 1, "the entry only: no close order at the stop");
        assert!(posts[0].body.as_ref().unwrap().contains("\"qty\":\"1\""), "the size 50 is cut to 1");
        // The journal has the pair of the entry: the order, the broker reply and the simulator fill side by side.
        let pair = buf.lines().into_iter().find(|v| v["kind"] == "paper_pair").expect("pair");
        assert_eq!(pair["broker"]["status"], "filled");
        assert_eq!(pair["simulator"]["kind"], "fill");
        assert!(pair["request"]["client_order_id"].is_string() && pair["decision"]["bid"] == 100.0);
        // The stop line has the position that is kept and the simulator close (the simulator flattens its own position for its P&L).
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["position_kept_qty"] == 1 && v["simulator_close"]["why"] == "max loss"));
    }

    #[test]
    fn the_broker_loss_stop_asks_the_engine_to_stop() {
        let mut r = rig("lossstop");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().is_none());
        r.h.day_loss_limit = 0.5; // the fill was at 100.10
        r.h.poll(&inp(T0 + 1000, 99.7, 99.9)); // mid 99.8: -0.30
        assert!(r.h.stop_request().is_none());
        r.h.poll(&inp(T0 + 2000, 99.4, 99.6)); // mid 99.5: -0.60
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    // ---- control 5: ids

    #[test]
    fn client_order_ids_are_unique_short_journaled_and_never_repeated() {
        let mut r = rig("ids");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 1000, 100.2, 100.3));
        let ids: Vec<String> = r.buf.lines().iter().filter(|v| v["kind"] == "paper_intent").map(|v| v["client_order_id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert!(ids.iter().all(|i| i.len() <= 128 && i.starts_with("fa-2026-09-21-demo-SPY-")), "{ids:?}");
        // A restart: the journal of the day is the prior text. The counter goes on and the old ids stay in the set.
        let mut r2 = rig_with("ids2", &r.buf.text(), 60, true);
        decide(&mut r2.h, 0, Side::Buy, 1, &inp(T0 + 60_000, 100.0, 100.1));
        let new_id = r2.buf.lines().iter().find(|v| v["kind"] == "paper_intent").unwrap()["client_order_id"].as_str().unwrap().to_string();
        assert!(!ids.contains(&new_id), "{new_id}");
        // If the counter were reset, the id would be in the journal already: refused, not sent.
        let mut r3 = rig_with("ids3", &r.buf.text(), 60, true);
        r3.h.counter = 0;
        decide(&mut r3.h, 0, Side::Buy, 1, &inp(T0 + 60_000, 100.0, 100.1));
        assert!(posts(&r3).is_empty());
        assert!(r3.buf.lines().iter().any(|v| v["kind"] == "paper_refused" && v["reasons"].to_string().contains("in the journal already")));
    }

    #[test]
    fn a_failed_send_reads_the_order_by_its_client_id_and_never_retries() {
        let mut r = rig("timeout");
        r.w.borrow_mut().post_override = Some(Err("timeout".into()));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        assert!(r.log.borrow().iter().any(|q| q.url.contains("orders:by_client_order_id?client_order_id=fa-2026-09-21-demo-SPY-0001")));
    }

    #[test]
    fn three_api_errors_in_a_row_end_the_run() {
        let mut r = rig("errors");
        r.w.borrow_mut().fail_all = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1)); // each order reads the account and the positions: two errors each
        assert!(r.h.stop_request().unwrap().contains("3 API errors in a row"));
    }

    // ---- control 6: caps

    #[test]
    fn orders_are_day_limit_orders_with_the_quote_as_the_limit() {
        let mut r = rig("shape");
        decide(&mut r.h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
        let b: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["type"].as_str(), b["time_in_force"].as_str(), b["qty"].as_str(), b["limit_price"].as_str(), b["side"].as_str(), b["symbol"].as_str()), (Some("limit"), Some("day"), Some("1"), Some("100.10"), Some("buy"), Some("SPY")));
        assert!(b.get("order_class").is_none() && b.get("extended_hours").is_none() && b.get("stop_price").is_none());
        // The sell goes at the bid.
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 5000, 100.2, 100.3));
        let s: Value = serde_json::from_str(posts(&r)[1].body.as_ref().unwrap()).unwrap();
        assert_eq!((s["side"].as_str(), s["limit_price"].as_str()), (Some("sell"), Some("100.20")));
    }

    #[test]
    fn no_option_and_no_other_symbol() {
        for s in ["SPY261218C00600000", "SPY 261218C00600000", "SPY251219P00600000", "spy", "QQQ", "SPY1", ""] {
            let (no, _) = check_order(&OrderReq { symbol: s.into(), ..buy1(700.0) }, &good_facts(), true);
            assert!(!no.is_empty(), "'{s}' was not refused");
        }
        assert!(is_stock_symbol("SPY") && is_stock_symbol("BRK.B") && !is_stock_symbol("SPY261218C00600000"));
        let a = |s: &str| crate::trading::algo::cli::parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert!(a("--strategy demo --broker alpaca-paper --symbol SPY261218C00600000").is_err());
        assert!(a("--strategy demo --broker alpaca-paper --symbol QQQ").is_err());
        assert!(a("--strategy demo --broker alpaca-paper --symbol SPY").is_ok());
        assert!(a("--strategy demo --broker alpaca-live").is_err());
        assert!(a("--strategy demo --send").is_err(), "--send needs the broker");
    }

    #[test]
    fn no_margin_the_order_value_must_be_inside_the_cash() {
        let (no, _) = check_order(&buy1(700.0), &Facts { cash: Some(699.99), ..good_facts() }, true);
        assert!(no.iter().any(|m| m.contains("no margin")), "{no:?}");
        assert!(check_order(&buy1(700.0), &Facts { cash: Some(700.0), ..good_facts() }, true).0.is_empty());
        let mut r = rig("cash");
        r.w.borrow_mut().cash = 50.0;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
    }

    #[test]
    fn at_most_six_orders_a_minute_and_ten_a_day_and_the_budget() {
        let f = |t: usize, m: usize| Facts { orders_today: t, orders_last_min: m, ..good_facts() };
        // An order and its possible cancel must both fit: 8 lets one more go (9, and 10 with its cancel); 9 and 10 refuse.
        assert!(check_order(&buy1(700.0), &f(8, 5), true).0.is_empty());
        assert!(check_order(&buy1(700.0), &f(9, 0), true).0.iter().any(|m| m.contains("9 orders today") && m.contains("cap reached")));
        assert!(check_order(&buy1(700.0), &f(10, 0), true).0.iter().any(|m| m.contains("orders today")));
        assert!(check_order(&buy1(700.0), &f(0, 6), true).0.iter().any(|m| m.contains("last minute")));
        let sell = OrderReq { side: Side::Sell, ..buy1(700.0) };
        let held = Facts { position_qty: Some(1), ..f(10, 6) };
        assert!(check_order(&sell, &held, true).0.len() == 2, "no exception for any order");
        // Through the hook: ten real orders in the journal of the day.
        let prior: String = (1..=10).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"old-{n}\",\"t_ms\":{}}}\n", T0 - 3_600_000)).collect();
        let mut r = rig_with("daycap", &prior, 60, true);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("orders today"));
        // Six orders in the last minute from the journal.
        let prior: String = (1..=6).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"old-{n}\",\"t_ms\":{}}}\n", T0 - 10_000)).collect();
        let mut r = rig_with("mincap", &prior, 60, true);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("last minute"));
        // The request budget: the shared budget of the minute.
        let mut b = Budget::new(2);
        assert!(b.take(T0) && b.take(T0 + 1) && !b.take(T0 + 2) && b.take(T0 + 61_000));
        let mut r = rig_with("budget", "", START_REQUESTS, true); // the start used all of the budget
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(posts(&r).is_empty());
    }

    // ---- control 7: journal

    #[test]
    fn the_order_journal_is_under_the_ignored_folder_and_each_line_has_the_time() {
        let p = journal_path(Path::new("/repo/data/processed/algo"), "2026-09-21", "demo", "spy-a");
        assert_eq!(p, Path::new("/repo/data/processed/algo/2026-09-21/demo-spy-a-orders.jsonl"));
        // Each sleeve has its own file; the report also reads the old file of step A.
        assert_eq!(journal_path(Path::new("/r"), "2026-09-21", "demo", "spy-opt-b"), Path::new("/r/2026-09-21/demo-spy-opt-b-orders.jsonl"));
        let all = journal_paths(Path::new("/r"), "2026-09-21", "demo");
        assert_eq!(all.len(), 3);
        assert!(all.contains(&PathBuf::from("/r/2026-09-21/demo-orders.jsonl")) && all.iter().all(|p| p.starts_with("/r/2026-09-21")));
        let gi = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.gitignore")).unwrap();
        assert!(gi.lines().any(|l| l.trim() == "data/processed/"), "data/processed/ is not ignored");
        let mut r = rig("journal");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.finish();
        let l = r.buf.lines();
        assert!(l.iter().all(|v| v["t_ms"].is_i64()));
        let pos = |k: &str| l.iter().position(|v| v["kind"] == k).unwrap();
        assert!(pos("paper_intent") < pos("paper_order"), "the intent is written before the call");
        assert_eq!(l.iter().find(|v| v["kind"] == "paper_order").unwrap()["broker"]["filled_avg_price"], "100.10");
    }

    // ---- control 8: long only

    #[test]
    fn a_sell_that_makes_the_position_negative_is_refused() {
        let sell = OrderReq { side: Side::Sell, ..buy1(700.0) };
        let (no, _) = check_order(&sell, &Facts { position_qty: Some(0), ..good_facts() }, true);
        assert!(no.iter().any(|m| m.contains("negative")), "{no:?}");
        assert!(check_order(&sell, &Facts { position_qty: Some(1), open_sell_qty: 1, ..good_facts() }, true).0.iter().any(|m| m.contains("negative")));
        assert!(check_order(&sell, &Facts { position_qty: Some(1), ..good_facts() }, true).0.is_empty());
        let mut r = rig("short");
        decide(&mut r.h, 0, Side::Sell, 50, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("negative"));
    }

    // ---- round 2: the replies of the server are checked

    fn good_reply() -> Value {
        json!({"id": "x1", "client_order_id": "fa-2026-09-21-demo-SPY-0001", "symbol": "SPY", "side": "buy", "qty": "1", "type": "limit", "time_in_force": "day", "limit_price": "100.10", "status": "accepted", "filled_qty": "0", "filled_avg_price": null})
    }

    fn send_with_reply(name: &str, reply: Value) -> Rig {
        let mut r = rig(name);
        r.w.borrow_mut().post_override = Some(Ok((200, reply.to_string())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r
    }

    #[test]
    fn a_reply_that_does_not_match_the_request_marks_the_order_failed_and_stops_the_run() {
        let r = send_with_reply("reply-good", good_reply());
        assert!(r.h.stop_request().is_none(), "the good reply is accepted");
        assert_eq!(r.h.tracked[0].broker_id.as_deref(), Some("x1"));
        for (field, bad) in [("client_order_id", json!("other")), ("symbol", json!("QQQ")), ("side", json!("sell")), ("qty", json!("2")), ("limit_price", json!("100.20")), ("type", json!("market")), ("time_in_force", json!("gtc")), ("id", json!(""))] {
            let mut v = good_reply();
            v[field] = bad;
            // A reply with no id is read again by the client id: the broker has no such order, so it fails too.
            let r = send_with_reply(&format!("reply-{field}"), v);
            let why = r.h.stop_request().unwrap_or_else(|| panic!("{field}: the run was not stopped"));
            assert!(why.contains("does not match") || why.contains("no order id"), "{field}: {why}");
            assert_eq!(r.h.tracked[0].status, "refused", "{field}");
            assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "reply check"), "{field}");
        }
    }

    #[test]
    fn a_filled_quantity_above_the_order_or_negative_or_not_whole_is_refused() {
        let filled = |fq: Value, avg: Value| {
            let mut v = good_reply();
            v["filled_qty"] = fq;
            v["filled_avg_price"] = avg;
            v["status"] = json!("filled");
            v
        };
        let ok = send_with_reply("fq-ok", filled(json!("1"), json!("100.10")));
        assert!(ok.h.stop_request().is_none());
        assert_eq!(ok.h.broker_pos, 1);
        for (name, v) in [("above", filled(json!("2"), json!("100.10"))), ("fraction", filled(json!("0.5"), json!("100.10"))), ("negative", filled(json!("-1"), json!("100.10"))), ("text", filled(json!("many"), json!("100.10"))), ("no price", filled(json!("1"), Value::Null)), ("zero price", filled(json!("1"), json!("0")))] {
            let r = send_with_reply(&format!("fq-{name}"), v);
            assert!(r.h.stop_request().is_some(), "{name}: not refused");
            assert_eq!(r.h.broker_pos, 0, "{name}: the position must not move");
        }
    }

    #[test]
    fn a_reply_with_no_id_is_read_by_the_client_id_so_no_open_order_is_untracked() {
        let mut r = rig("noid");
        r.w.borrow_mut().on_post.push(Ord1 { id: "pre-1".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: "accepted".into() });
        let mut v = good_reply();
        v.as_object_mut().unwrap().remove("id");
        r.w.borrow_mut().post_override = Some(Ok((200, v.to_string())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().is_none());
        assert_eq!(r.h.tracked[0].broker_id.as_deref(), Some("pre-1"), "the open order is tracked");
        assert!(r.log.borrow().iter().any(|q| q.url.contains("orders:by_client_order_id")));
    }

    #[test]
    fn a_status_read_for_another_order_or_with_a_bad_fill_stops_the_run() {
        for (name, body) in [("other id", {
            let mut v = good_reply();
            v["id"] = json!("ord-9");
            v
        }), ("other client id", {
            let mut v = good_reply();
            v["id"] = json!("ord-1");
            v["client_order_id"] = json!("zzz");
            v
        }), ("fill above", {
            let mut v = good_reply();
            v["id"] = json!("ord-1");
            v["filled_qty"] = json!("5");
            v["filled_avg_price"] = json!("100.1");
            v
        })] {
            let mut r = rig(&format!("status-{name}"));
            r.w.borrow_mut().fill = false;
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
            assert!(r.h.stop_request().is_none());
            r.w.borrow_mut().get_override = Some(body.to_string());
            r.h.poll(&inp(T0 + 3000, 100.0, 100.1));
            assert!(r.h.stop_request().is_some(), "{name}");
            assert_eq!(r.h.broker_pos, 0, "{name}");
        }
    }

    #[test]
    fn the_cancels_at_a_stop_skip_the_budget_and_the_error_count() {
        // The start used the whole budget: a normal call would be refused.
        let prior = json!({"kind": "paper_intent", "dry_run": false, "client_order_id": "fa-2026-09-21-demo-SPY-0009", "t_ms": T0 - 3_600_000}).to_string();
        let mut r = rig_with("critical", &prior, START_REQUESTS, true);
        r.w.borrow_mut().orders.push(Ord1 { id: "o9".into(), cid: "fa-2026-09-21-demo-SPY-0009".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert!(r.log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/o9")), "the cancel was sent");
        assert_eq!(r.w.borrow().orders[0].status, "canceled");
        // The calls at the stop do not wait for the budget, but they count in it (the sleeve's 100 a minute).
        assert!(r.h.budget.times.len() > START_REQUESTS, "the stop calls are counted: {}", r.h.budget.times.len());
        // Failing calls at the stop do not count as API errors.
        let mut r = rig("critical-errors");
        r.w.borrow_mut().fail_all = true;
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert_eq!(r.h.api_errors, 0);
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn an_exit_with_no_stop_cancels_the_open_orders() {
        let mut r = rig("abnormal");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        let (h, log, w, buf) = (r.h, r.log.clone(), r.w.clone(), r.buf.clone());
        drop(h); // an Err path or an unwind: no stop() was called
        assert!(log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")));
        assert_eq!(w.borrow().orders[0].status, "canceled");
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["reason"] == "abnormal exit"));
        // After a normal stop, the drop sends nothing more.
        let mut r = rig("normal-drop");
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let n = r.log.borrow().len();
        let log = r.log.clone();
        drop(r.h);
        assert_eq!(log.borrow().len(), n);
    }

    #[test]
    fn a_restart_keeps_the_day_pnl_from_the_journal() {
        let line = |kind: &str, cid: &str, side: &str, avg: &str| json!({"kind": kind, "client_order_id": cid, "broker": {"side": side, "filled_qty": "1", "filled_avg_price": avg}}).to_string();
        // A buy at 100 (seen twice: the later line replaces the first) and a sell at 98.5: -1.5 USD.
        let prior = [line("paper_order", "a", "buy", "100"), line("paper_status", "a", "buy", "100"), line("paper_status", "b", "sell", "98.5")].join("\n");
        let mut r = rig_with("restart-pnl", &prior, 60, true);
        assert!((r.h.day_pnl() - -1.5).abs() < 1e-9, "{}", r.h.day_pnl());
        r.h.day_loss_limit = 1.0;
        r.h.poll(&inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    #[test]
    fn one_failed_send_counts_once_in_the_error_count() {
        let mut r = rig("count-once");
        r.w.borrow_mut().post_override = Some(Err("timeout".into()));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(r.h.api_errors, 1, "the POST counts once; the read by client id (404) does not count");
    }

    // ---- round 3: cancel only our own orders; the falling fill; the paths

    #[test]
    fn a_refused_start_with_an_open_order_that_is_not_ours_sends_no_cancel() {
        let mut r = rig_with("foreign-start", "", 60, false);
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("open orders"));
        // The hook is dropped (and a stop is asked): nothing is cancelled, because start() did not complete.
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let (log, w) = (r.log.clone(), r.w.clone());
        drop(r.h);
        assert!(log.borrow().iter().all(|q| q.method != Method::Delete), "no DELETE: {:?}", log.borrow());
        assert_eq!(w.borrow().orders[0].status, "accepted");
    }

    #[test]
    fn a_stop_cancels_only_the_orders_that_this_program_sent() {
        let mut r = rig("ours-only");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1)); // ord-1, ours
        // The person's own order, and an order with our prefix that is not in the journal.
        for (id, cid) in [("p1", "person-own-order"), ("p2", "fa-2026-09-21-demo-SPY-0099")] {
            r.w.borrow_mut().orders.push(Ord1 { id: id.into(), cid: cid.into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        }
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let w = r.w.borrow();
        let status = |id: &str| w.orders.iter().find(|o| o.id == id).unwrap().status.clone();
        assert_eq!((status("ord-1").as_str(), status("p1").as_str(), status("p2").as_str()), ("canceled", "accepted", "accepted"));
        assert_eq!(r.log.borrow().iter().filter(|q| q.method == Method::Delete).count(), 1);
    }

    #[test]
    fn a_status_read_that_falls_from_filled_1_to_filled_0_is_refused_and_stops_the_run() {
        let mut reply = good_reply();
        reply["status"] = json!("partially_filled"); // still open for the program
        reply["filled_qty"] = json!("1");
        reply["filled_avg_price"] = json!("100.10");
        let mut r = send_with_reply("fall", reply);
        assert!(r.h.stop_request().is_none());
        assert_eq!(r.h.broker_pos, 1);
        let mut back = good_reply();
        back["id"] = json!("x1");
        back["status"] = json!("partially_filled");
        back["filled_qty"] = json!("0");
        r.w.borrow_mut().get_override = Some(back.to_string());
        r.h.poll(&inp(T0 + 3000, 100.0, 100.1));
        assert!(r.h.stop_request().unwrap().contains("fell from 1 to 0"));
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "status check"));
    }

    // ---- MAJ 2: a cancel counts as an order

    #[test]
    fn a_cancel_counts_toward_the_ten_a_day_cap_at_run_time() {
        let mut r = rig("cancel-count");
        r.w.borrow_mut().fill = false;
        for k in 0..5i64 {
            let t = T0 + k * 40_000;
            decide(&mut r.h, k as usize, Side::Buy, 1, &inp(t, 100.0, 100.1));
            r.h.poll(&inp(t + 31_000, 100.0, 100.1)); // the order is open for 30 s: the TTL cancel
            r.h.poll(&inp(t + 33_000, 100.0, 100.1)); // the read of the cancelled order
            assert_eq!(r.h.orders_today, 2 * (k as usize + 1), "an order and its cancel");
        }
        assert_eq!(posts(&r).len(), 5);
        // 5 orders and 5 cancels are 10: the 6th order is refused.
        decide(&mut r.h, 5, Side::Buy, 1, &inp(T0 + 200_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 5, "no 6th order");
        assert!(r.buf.text().contains("10 orders today"), "{}", r.buf.text());
        assert_eq!(r.buf.lines().iter().filter(|v| v["kind"] == "paper_cancel").count(), 5);
    }

    #[test]
    fn the_cancels_of_a_stop_and_of_an_earlier_run_of_the_day_count_too() {
        // The cancels at a stop count (the number only matters for the report and a restart, but it must be counted).
        let mut r = rig("cancel-stop");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(r.h.orders_today, 1);
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert_eq!(r.h.orders_today, 2, "the cancel at the stop is counted");
        // A restart: the journal of the day has the order and its cancel, which are 2 of the cap.
        let prior = [json!({"kind": "paper_intent", "dry_run": false, "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "t_ms": T0}), json!({"kind": "paper_cancel", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "ok": true, "t_ms": T0 + 31_000}), json!({"kind": "paper_cancel", "dry_run": true})]
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60);
        assert_eq!(h.orders_today, 2);
    }

    #[test]
    fn the_report_counts_a_cancel_as_an_order() {
        let e = report_env();
        // 6 orders of which 5 were cancelled are 11 orders in all: over the cap of 10.
        let mut d = rep_data();
        d.orders = (1..=6).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        d.orders[0].status = "expired".into();
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert!(r.breaches.iter().any(|b| b.contains("6 orders and 5 cancels") && b.contains("11 in all")), "{:?}", r.breaches);
        // 5 orders of which 4 were cancelled are 9: no breach on the count.
        d.orders.truncate(5);
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert!(r.breaches.iter().all(|b| !b.contains("cancels")), "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l.contains("sleeve spy-opt-b: 5 order(s) and 4 cancel(s)")), "{:?}", r.lines);
    }
