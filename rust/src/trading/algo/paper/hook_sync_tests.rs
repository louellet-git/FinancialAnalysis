use super::*;
use super::test_support::*;

    #[test]
    fn a_start_on_the_expiry_day_reads_the_calendar_back_and_writes_the_alert() {
        // A call of ours bought on 2026-10-09 expires on Monday 2026-10-12. A start on the expiry day must still know the trading days before it.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-10-09-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("g3-expiry-day", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, false);
        s.unwrap();
        let day = ny_ms("2026-10-12", 9, 40);
        r.h.start(day, Ok(2.0e9), &r.dir.join("peak.json")).unwrap();
        let cal = r.log.borrow().iter().find(|q| q.url.contains("/v2/calendar")).cloned().unwrap();
        assert!(cal.url.contains("start=2026-09-28"), "14 days back: {}", cal.url);
        r.h.poll(&spy(day + 5_000));
        let a = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_alert").expect("an ALERT on the expiry day");
        assert!(a["alert"].as_str().unwrap().contains("PAST") && a["alert"].as_str().unwrap().contains("2026-10-09"), "{a}");
        // The second guard: a calendar with no trading day before the expiry makes the ALERT due all the same.
        let only: Vec<serde_json::Value> = vec![json!({"date": "2026-10-12", "open": "09:30", "close": "16:00"})];
        let c = option::MarketCalendar::parse(&serde_json::Value::Array(only)).unwrap();
        assert!(option::alert_line(OSYM, "2026-10-12", day / 1000, Some(&c)).is_some());
    }

    // ---- the engine position follows the broker

    /// Buys once at T0 (with an optional limit) while flat; sells whenever it holds a position after one minute (like the demo: it sells only what it holds).
    struct BuyThenSell(Option<f64>);

    impl Strategy for BuyThenSell {
        fn name(&self) -> &'static str {
            "demo"
        }
        fn params(&self) -> String {
            String::new()
        }
        fn on_input(&mut self, i: &Input, pos: i64) -> Vec<Intent> {
            if i.read_ms == T0 && pos == 0 {
                vec![Intent { side: Side::Buy, qty: 1, limit: self.0 }]
            } else if i.read_ms >= T0 + 60_000 && pos > 0 {
                vec![Intent { side: Side::Sell, qty: pos, limit: None }]
            } else {
                vec![]
            }
        }
    }

    fn engine_cfg(dir: &Path) -> Config {
        Config { max_pos: 1, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: dir.join("STOP"), kill_file: None, feed: "test".into() }
    }

    #[test]
    fn a_buy_that_the_simulator_fills_and_the_broker_cancels_unfilled_leaves_the_engine_flat_and_the_sell_signal_makes_no_order() {
        let r = rig("sync-down");
        r.w.borrow_mut().fill = false; // the broker never fills: the TTL cancel ends the order with 0 filled
        let (log, buf, dir) = (r.log.clone(), r.buf.clone(), r.dir.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(None), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!(e.position(), 1, "the simulator filled the buy");
        assert!(e.on_input(&inp(T0 + 31_000, 100.0, 100.1))); // the TTL cancel is sent
        assert!(e.on_input(&inp(T0 + 33_000, 100.0, 100.1))); // the read shows canceled, filled 0
        assert_eq!(e.position(), 0, "the engine follows the broker");
        assert!(e.journal.iter().any(|v| v["kind"] == "broker_sync" && v["broker_qty"] == 0 && v["simulator_qty"] == 1 && v["pos"] == 0), "{:?}", e.journal);
        let sync = buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["broker_filled_qty"].as_i64(), sync["simulator_filled_qty"].as_i64(), sync["broker_status"].as_str()), (Some(0), Some(1), Some("canceled")));
        // Four minutes later the rule would sell a held position: it holds none, so no order and no refusal.
        assert!(e.on_input(&inp(T0 + 240_000, 100.5, 100.6)));
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 1, "the entry only: no order is sent to make the two agree, and no sell");
        assert!(buf.lines().iter().all(|v| v["kind"] != "paper_refused"), "no refusal: {}", buf.text());
        assert!(e.on_input(&inp(T0 + 245_000, 100.5, 100.6)), "the run goes on");
        // The cash follows too: the simulator buy at 100.10 is undone, so the P&L is 0 at any price.
        assert!(e.finish().pnl_net.abs() < 1e-9);
    }

    #[test]
    fn a_fill_at_the_broker_that_the_simulator_did_not_make_syncs_the_engine_up_to_one() {
        // The limit 100.05 is below the simulator price (the ask 100.10): the simulator cancels; the broker fills at the limit at once.
        let r = rig("sync-up");
        let (log, buf, dir, w) = (r.log.clone(), r.buf.clone(), r.dir.clone(), r.w.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(Some(100.05)), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!((w.borrow().pos, e.position()), (1, 1), "the broker holds 1, and the engine follows it");
        let sync = buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["broker_filled_qty"].as_i64(), sync["simulator_filled_qty"].as_i64()), (Some(1), Some(0)));
        assert!(e.journal.iter().any(|v| v["kind"] == "broker_sync" && v["pos"] == 1 && v["price"] == 100.05), "{:?}", e.journal);
        // The rule can now sell the position that the broker holds.
        assert!(e.on_input(&inp(T0 + 60_000, 100.2, 100.3)));
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 2);
        assert!(posts[1].body.as_deref().unwrap().contains("\"side\":\"sell\""));
    }

    #[test]
    fn a_dry_run_and_an_order_with_equal_fills_make_no_sync() {
        let r = rig("sync-none");
        let (buf, dir) = (r.buf.clone(), r.dir.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(None), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!(e.position(), 1);
        assert!(buf.lines().iter().all(|v| v["kind"] != "paper_sync"));
        assert!(e.journal.iter().all(|v| v["kind"] != "broker_sync"));
    }

    #[test]
    fn a_fill_in_the_cancel_race_is_synced_and_the_next_buy_is_refused_by_the_broker_position() {
        // The simulator did not fill the buy (its limit was broken); the broker order stays open; the TTL cancel arrives after the broker filled it.
        let mut r = rig("sync-race");
        {
            let mut w = r.w.borrow_mut();
            w.fill = false;
            w.fill_on_cancel = true;
        }
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.sim_result(0, &json!({"kind": "cancel", "reason": "limit", "qty": 1}));
        r.h.poll(&inp(T0 + 31_000, 100.0, 100.1)); // the TTL cancel: the broker says it filled first
        r.h.poll(&inp(T0 + 33_000, 100.0, 100.1)); // the read of the order shows filled 1
        assert_eq!((r.w.borrow().pos, r.h.broker_pos), (1, 1));
        let sync = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["simulator_filled_qty"].as_i64(), sync["broker_filled_qty"].as_i64(), sync["broker_status"].as_str()), (Some(0), Some(1), Some("filled")));
        assert_eq!(r.h.take_syncs().len(), 1, "the engine gets the difference");
        // The next buy: refresh() reads the broker position (1) before the send, so the size limit refuses it.
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 40_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "no second buy");
        assert!(r.buf.text().contains("position would be 2"), "{}", r.buf.text());
    }
