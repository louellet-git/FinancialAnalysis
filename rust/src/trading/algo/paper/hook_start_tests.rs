use super::*;
use super::test_support::*;

    #[test]
    fn start_refuses_a_held_position_open_orders_and_a_sleeve_stop() {
        let mut r = rig_with("held", "", 60, false);
        r.w.borrow_mut().pos = 3;
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("holds 3"));
        let mut r = rig_with("openord", "", 60, false);
        r.w.borrow_mut().orders.push(Ord1 { id: "o9".into(), cid: "x".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("open orders"));
        // No liquidity figure: the limit cannot be checked, so the run is refused (fail closed).
        let mut r = rig_with("noadv", "", 60, false);
        assert!(r.h.start(T0, Err("no bars".into()), &r.dir.join("peak.json")).unwrap_err().contains("liquidity"));
        // The sleeve stop: a peak file with a peak 12% above the equity.
        let dir = tmp("peak");
        let p = dir.join("peak.json");
        std::fs::write(&p, "{\"peak_equity\": 113636.4}").unwrap();
        assert!(sleeve_peak(&p, 100_000.0, 0.0).unwrap_err().contains("sleeve stop"));
        assert!(sleeve_peak(&p, 105_000.0, 0.0).is_ok());
        std::fs::write(&p, "garbage").unwrap();
        assert!(sleeve_peak(&p, 105_000.0, 0.0).is_err(), "an unreadable file refuses");
        assert_eq!(sleeve_peak(&dir.join("new.json"), 50_000.0, 0.0).unwrap(), 50_000.0);
        // The peak of the broker history counts when no file exists (a new container): 12% below it refuses, 5% below passes.
        assert!(sleeve_peak(&dir.join("fresh.json"), 100_000.0, 113_636.4).unwrap_err().contains("sleeve stop"));
        assert_eq!(sleeve_peak(&dir.join("fresh2.json"), 100_000.0, 105_000.0).unwrap(), 105_000.0);
    }

    #[test]
    fn the_counter_the_cap_and_the_next_id_come_from_the_broker_when_the_journal_is_empty() {
        let mut r = rig_with("state-today", "", 60, false);
        // Today (2026-09-21): three of our orders, the largest counter 3. Noise: another day, and an order of a person.
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        our_order(&r.w, "2026-09-21", 2, "sell", "filled");
        our_order(&r.w, "2026-09-21", 3, "buy", "canceled");
        our_order(&r.w, "2026-09-18", 7, "buy", "canceled");
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "canceled".into() });
        started(&mut r).unwrap();
        assert_eq!((r.h.counter, r.h.orders_today), (3, 4), "the old day and the person's order do not count; the cancelled order counts twice (the order and its cancel)");
        assert!(r.h.day_pnl().abs() < 1e-9, "a buy and a sell at the same price: no P&L");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        let body: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!(body["client_order_id"], "fa-2026-09-21-demo-SPY-0004", "the next id follows the largest counter at the broker");
        // The start line of the journal names the state.
        let l = r.buf.lines();
        let start = l.iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert_eq!((start["orders_today_at_broker"].as_i64(), start["next_counter"].as_i64()), (Some(3), Some(4)));
        // The local journal stays a second record: its higher counter and count win.
        let prior: String = (1..=5).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"fa-2026-09-21-demo-SPY-{n:04}\",\"t_ms\":{}}}\n", T0 - 3_600_000)).collect();
        let mut r2 = rig_with("state-journal", &prior, 60, false);
        our_order(&r2.w, "2026-09-21", 1, "buy", "filled");
        r2.w.borrow_mut().pos = 1;
        started(&mut r2).unwrap();
        assert_eq!((r2.h.counter, r2.h.orders_today), (5, 5));
    }

    #[test]
    fn the_ten_a_day_cap_counts_the_orders_at_the_broker() {
        let mut r = rig_with("state-cap", "", 60, false);
        // A cancel counts as an order: 5 orders that were cancelled are 10 in all.
        for n in 1..=5 {
            our_order(&r.w, "2026-09-21", n, "buy", "canceled");
        }
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 120_000, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("10 orders today"), "{}", r.buf.text());
        // Eight are not a refusal (the ninth order and its possible cancel fit); the broker count is the base even for orders with no fill.
        let mut r = rig_with("state-cap9", "", 60, false);
        for n in 1..=8 {
            our_order(&r.w, "2026-09-21", n, "buy", "expired");
        }
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 120_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
    }

    #[test]
    fn the_day_loss_stop_uses_the_fills_at_the_broker() {
        // We bought 1 share today at 700 (a fill at the broker), and the account holds it.
        let mut r = rig_with("state-pnl", "", 60, false);
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        r.w.borrow_mut().pos = 1;
        started(&mut r).unwrap();
        assert_eq!(r.h.start_position(), Some((1, 700.0)));
        r.h.day_loss_limit = 40.0;
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1)); // mid 700: 0
        assert!(r.h.stop_request().is_none());
        r.h.poll(&inp(T0 + 2000, 659.0, 659.2)); // mid 659.1: -40.9
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    #[test]
    fn a_position_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_sell_it() {
        let mut r = rig_with("state-continue", "", 60, false);
        our_order(&r.w, "2026-09-18", 1, "buy", "filled"); // an earlier day: the same position
        r.w.borrow_mut().pos = 1;
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("continues it")), "{lines:?}");
        assert_eq!(r.h.start_position(), Some((1, 700.0)));
        assert_eq!(r.h.broker_pos, 1);
        assert!(r.h.stop_request().is_none());
        // The P&L of today starts from the close of the day before (699): a mid of 700 is +1.
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1));
        assert!((r.h.day_pnl() - 1.0).abs() < 1e-9, "{}", r.h.day_pnl());
        // The demo rule may sell it: the sell goes out. A buy would break the cap of step A (long only stays).
        decide(&mut r.h, 0, Side::Sell, 1, &inp(T0 + 2000, 700.2, 700.3));
        let b: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str(), b["limit_price"].as_str()), (Some("sell"), Some("700.20")));
        assert_eq!(r.w.borrow().pos, 0);
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 3000, 700.2, 700.3));
        assert_eq!(posts(&r).len(), 1, "a second sell would make the position negative");
        // A buy of a second share is refused by the cap (the run continues 1 share at most).
        let mut r2 = rig_with("state-continue2", "", 60, false);
        our_order(&r2.w, "2026-09-18", 1, "buy", "filled");
        r2.w.borrow_mut().pos = 1;
        started(&mut r2).unwrap();
        decide(&mut r2.h, 0, Side::Buy, 1, &inp(T0 + 2000, 700.2, 700.3));
        assert!(posts(&r2).is_empty() && r2.buf.text().contains("position would be 2"));
    }

    #[test]
    fn a_position_that_is_not_ours_refuses_the_start_and_sends_and_cancels_nothing() {
        // (held, our orders as (date, side, status))
        type Case<'a> = (&'a str, i64, Vec<(&'a str, &'a str, &'a str)>);
        let cases: [Case; 5] = [
            ("none of ours", 1, vec![]),
            ("more than step A", 2, vec![("2026-09-18", "buy", "filled"), ("2026-09-21", "buy", "filled")]),
            ("a difference", 1, vec![("2026-09-18", "buy", "filled"), ("2026-09-21", "buy", "filled")]),
            ("a short", -1, vec![("2026-09-21", "sell", "filled")]),
            ("ours never filled", 1, vec![("2026-09-21", "buy", "canceled")]),
        ];
        for (name, held, orders) in cases {
            let mut r = rig_with(&format!("notours-{name}"), "", 60, false);
            for (n, (date, side, status)) in orders.iter().enumerate() {
                our_order(&r.w, date, n + 1, side, status);
            }
            // An open order of ours: it is not cancelled by a refused start.
            our_order(&r.w, "2026-09-21", 9, "buy", "accepted");
            r.w.borrow_mut().pos = held;
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("position not ours: tell the Head of Staff"), "{name}: {e}");
            assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_start_refused"), "{name}");
            r.h.stop(Stop::Kill, &inp(T0 + 1000, 100.0, 100.1), None);
            let (log, w) = (r.log.clone(), r.w.clone());
            drop(r.h);
            assert!(log.borrow().iter().all(|q| q.method == Method::Get), "{name}: only reads: {:?}", log.borrow().iter().filter(|q| q.method != Method::Get).collect::<Vec<_>>());
            assert_eq!(w.borrow().pos, held, "{name}: the position is kept");
            assert_eq!(w.borrow().orders.last().unwrap().status, "accepted", "{name}: nothing is cancelled");
        }
        // G5: a position of ours that a person closed by hand (no prefix) is a difference of the ledger too: refused (before G5 a flat account passed).
        let mut r = rig_with("notours-closed", "", 60, false);
        our_order(&r.w, "2026-09-18", 1, "buy", "filled");
        assert!(started(&mut r).unwrap_err().contains("position not ours"));
        let mut r = rig_with("notours-today-flat", "", 60, false);
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        assert!(started(&mut r).unwrap_err().contains("position not ours"));
    }

    #[test]
    fn the_sleeve_peak_comes_from_the_broker_history_and_a_missing_history_refuses() {
        // The largest point is 120000: the equity 100000 is 16.7% below it.
        let mut r = rig_with("peak-stop", "", 60, false);
        r.w.borrow_mut().history = (200, json!({"equity": [110_000.0, 120_000.0, null, 100_000.0]}).to_string());
        assert!(started(&mut r).unwrap_err().contains("sleeve stop"));
        assert!(posts(&r).is_empty());
        // 5% below the peak passes, and the null point is skipped.
        let mut r = rig_with("peak-ok", "", 60, false);
        r.w.borrow_mut().history = (200, json!({"equity": [null, 105_000.0, 100_000.0]}).to_string());
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("sleeve peak 105000.00")), "{lines:?}");
        assert_eq!(std::fs::read_to_string(r.dir.join("peak.json")).unwrap().trim(), "{\"peak_equity\":105000.0}");
        // The history cannot be read: refuse (fail closed).
        for (name, reply) in [("http", (500, "{}".to_string())), ("empty", (200, "{}".to_string())), ("all null", (200, json!({"equity": [null, null]}).to_string())), ("text", (200, "nonsense".to_string())), ("bad point", (200, json!({"equity": [100_000.0, "x"]}).to_string())), ("negative", (200, json!({"equity": [100_000.0, -5.0]}).to_string())), ("only zero", (200, json!({"equity": [0.0, 0.0]}).to_string()))] {
            let mut r = rig_with(&format!("peak-{name}"), "", 60, false);
            r.w.borrow_mut().history = reply;
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("portfolio history"), "{name}: {e}");
            assert!(r.log.borrow().iter().all(|q| q.method == Method::Get), "{name}");
        }
        assert_eq!(parse_history_peak(&json!({"equity": [1.5, 3.0, null, 2.0]})).unwrap(), 3.0);
        // The real reply of a paper account (2026-11-30): zeros before the account had money, then 100000.
        let real = json!({"timestamp": [1, 2, 3, 4], "equity": [0.0, 0.0, 100_000.0, 100_000.0], "profit_loss": [0.0, 0.0, 0.0, 0.0], "base_value": 100_000.0, "timeframe": "1D"});
        assert_eq!(parse_history_peak(&real).unwrap(), 100_000.0);
    }

    #[test]
    fn a_full_page_of_orders_refuses_because_the_list_may_be_cut() {
        let mut r = rig_with("full-page", "", 60, false);
        // A full page with no time: the next page cannot be asked for.
        let page: Vec<Value> = (0..MAX_ORDER_LIST).map(|n| json!({"client_order_id": format!("person-{n}"), "symbol": "SPY", "side": "buy", "status": "filled"})).collect();
        r.w.borrow_mut().all_override = Some(Value::Array(page).to_string());
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("order history") && e.contains("full page"), "{e}");
        // A full page that the next read gives again (the mock ignores `after`): no new order, so the history is not known.
        let mut r = rig_with("full-page-2", "", 60, false);
        let page: Vec<Value> = (0..MAX_ORDER_LIST).map(|n| json!({"id": format!("p{n}"), "client_order_id": format!("person-{n}"), "symbol": "SPY", "side": "buy", "status": "canceled", "submitted_at": "2026-09-18T14:00:00Z"})).collect();
        r.w.borrow_mut().all_override = Some(Value::Array(page).to_string());
        assert!(started(&mut r).unwrap_err().contains("brought no new order"));
    }

    // ---- two processes at the same time

    #[test]
    fn an_order_of_another_process_between_the_start_and_the_send_stops_the_run_and_is_not_adopted() {
        // (an open order, or an order of ours today that this process did not send) appears after the start.
        for (name, status) in [("open", "accepted"), ("filled", "filled")] {
            let mut r = rig(&format!("twoproc-{name}"));
            // The second process read the same counter and sent ...-0001 first.
            r.w.borrow_mut().orders.push(Ord1 { id: "other-1".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: status.into() });
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
            assert!(posts(&r).is_empty(), "{name}: no POST");
            let why = r.h.stop_request().unwrap_or_else(|| panic!("{name}: the run was not stopped"));
            assert!(why.contains("another process"), "{name}: {why}");
            assert!(r.h.tracked.iter().all(|t| t.broker_id.is_none()), "{name}: nothing adopted");
            assert!(!r.buf.text().contains("\"kind\":\"paper_intent\""), "{name}: no intent is written for a refused send");
        }
        // The same view as the broker: our own earlier order does not stop the run.
        let mut r = rig("twoproc-same");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 2000, 100.2, 100.3));
        assert_eq!(posts(&r).len(), 2);
        assert!(r.h.stop_request().is_none());
        // An order of a person (not our prefix) is not ours: the open one stops the run (it is not ours to adopt), a closed one does not.
        let mut r = rig("twoproc-person");
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "filled".into() });
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // When the check cannot read the broker, the order is refused (fail closed).
        let mut r = rig("twoproc-unread");
        r.w.borrow_mut().all_override = Some("not a list".into());
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("cannot check the orders of today"));
    }

    #[test]
    fn a_refused_client_id_stops_the_run_and_the_existing_order_is_not_adopted() {
        for code in [422u16, 409] {
            let mut r = rig(&format!("dup-{code}"));
            r.w.borrow_mut().post_override = Some(Ok((code, "{\"message\":\"client_order_id must be unique\"}".into())));
            // An order with this id exists at the broker (it appears when the POST arrives): the lookup must not be used.
            r.w.borrow_mut().on_post.push(Ord1 { id: "o-x".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: "accepted".into() });
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
            assert_eq!(posts(&r).len(), 1);
            assert!(r.h.stop_request().unwrap().contains("not adopted"), "{code}");
            assert!(r.h.tracked.iter().all(|t| t.broker_id.is_none()));
            assert!(r.log.borrow().iter().all(|q| !q.url.contains("by_client_order_id")), "{code}: no lookup");
        }
    }

    // ---- MIN: the surviving mutants of the first gate

    #[test]
    fn m06_the_cap_is_by_sleeve_so_the_stock_orders_of_spy_a_do_not_count_in_the_option_sleeve() {
        // G5: each sleeve has its own cap of 10 a day. Ten orders of spy-a today leave the cap of spy-opt-b untouched.
        let stock_order = |w: &Rc<RefCell<OWorld>>, n: usize| w.borrow_mut().orders.push(OOrd { id: format!("s-{n}"), cid: format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), symbol: "SPY".into(), side: "buy".into(), qty: 1, limit: "700.00".into(), status: "expired".into(), avg: None });
        let w = oworld();
        (1..=10).for_each(|n| stock_order(&w, n));
        let (mut r, s) = orig_with("g3-m06", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        assert_eq!(r.h.orders_today, 0);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // Nine option orders of its own today: the next one is refused (its cancel would not fit).
        let opt_order = |w: &Rc<RefCell<OWorld>>, n: usize| w.borrow_mut().orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-21-spy-opt-b-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "expired".into(), avg: None });
        let w = oworld();
        (1..=9).for_each(|n| opt_order(&w, n));
        let (mut r, s) = orig_with("g3-m06-own", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("9 orders today"), "{}", refusal_text(&r));
    }

    #[test]
    fn m16_a_quantity_that_differs_from_ours_on_our_own_contract_is_a_stop_and_refuses_the_start() {
        let mut r = orig("g3-m16");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // The account now holds 2 of our own contract (a person bought one): a stop.
        r.w.borrow_mut().pos = 2;
        r.h.poll(&spy(T0 + 11_000));
        assert!(r.h.stop_request().unwrap().contains("no order of ours made") && r.h.stop_request().unwrap().contains("quantity 2 (our quantity 1)"), "{:?}", r.h.stop_request());
        // At the start: the account holds 1 of the contract, and our orders net 0 (a buy and a sell, both filled).
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            for (n, side) in [(1, "buy"), (2, "sell")] {
                b.orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-18-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: side.into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            }
        }
        let (_, s) = orig_with("g3-m16-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn m19_two_option_positions_at_the_start_refuse_the_run_even_when_one_is_ours() {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            b.extra_positions.push((OTHER_SYM.into(), 1));
            // G5: the second position is ours too (in the ledger), so the reconcile passes and the count of control 6 a refuses.
            b.orders.push(OOrd { id: "o-2".into(), cid: "fa-2026-09-18-demo-SPYOPT-0002".into(), symbol: OTHER_SYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "filled".into(), avg: None });
        }
        let (_, s) = orig_with("g3-m19", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("holds 2 option positions"), "both positions are ours; the count alone refuses");
        // A second position that is not ours: the reconcile refuses.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            b.extra_positions.push((OTHER_SYM.into(), 1));
        }
        let (_, s) = orig_with("g3-m19-foreign", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn m18_and_m20_the_option_flag_and_the_capital_share_range_are_checked() {
        let text = envelope_text();
        // M18: [options] long_only = false is refused by the constants (the code allows long options only).
        let from = "long_only = true              # a: a long call or put";
        assert!(text.contains(from));
        let e = check_envelope_constants(&parse_envelope(&text.replacen(from, "long_only = false             # a: a long call or put", 1)).unwrap()).unwrap_err();
        assert!(e.contains("options.long_only"), "{e}");
        // M20: `admit` itself refuses a capital share outside (0, 100] (no check of the constants runs before it here).
        let task = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        for (share, ok) in [("0.0", false), ("-1.0", false), ("100.5", false), ("100.0", true), ("0.1", true)] {
            let env = parse_envelope(&text.replacen("capital_share_pct = 5.0", &format!("capital_share_pct = {share}"), 1)).unwrap();
            let r = admit(&task, &env, "2026-11-30");
            assert_eq!(r.is_ok(), ok, "{share}: {r:?}");
            if !ok {
                assert!(r.unwrap_err().contains("not in (0, 100]"), "{share}");
            }
        }
    }

    #[test]
    fn a_start_marks_a_held_call_at_its_bid_and_the_option_reads_count_in_the_budget() {
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.avg_entry = 10.4;
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        // The broker's last day price is 9.50; the bid is 6.00: the sleeve P&L at the start is -1,040 + 600 = -440 (the run marks at the bid too).
        let (r, s) = orig_with("start-bid", base_contracts(), vec![quote(OSYM, Some(6.0), Some(6.4), 2)], w, true);
        s.unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["sleeve_pnl"].as_f64().unwrap() + 440.0).abs() < 1e-6, "{start}");
        // The contract list and the snapshots are inside the request budget: with no budget left the feed is not read at all.
        let mut r = orig("feed-budget");
        r.h.budget = Budget::new(0);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0 + 1000));
        assert!(r.ranges.borrow().is_empty(), "the contract list was not read");
        assert!(refusal_text(&r).contains("the request budget of the minute is used"));
    }

    #[test]
    fn a_failed_patch_reads_the_replacement_back_by_its_new_client_id() {
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        let t0 = at("2026-10-09", 14, 30);
        // The PATCH times out after the broker made the replacement: it is read by its new client id, adopted and tracked.
        let mut r = orig("patch-timeout-made");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true;
        tick(&mut r, t0, 12.0);
        r.w.borrow_mut().patch_timeout = Some(true);
        tick(&mut r, t0 + 300_000, 11.5);
        let new_cid = r.w.borrow().orders.last().unwrap().cid.clone();
        assert!(r.log.borrow().iter().any(|q| q.url.contains(&format!("by_client_order_id?client_order_id={new_cid}"))), "read by the new client id");
        let t = r.h.tracked.iter().find(|t| t.working).unwrap();
        assert_eq!((t.client_order_id.as_str(), t.broker_id.as_deref(), t.limit), (new_cid.as_str(), Some("ord-3"), 11.5), "adopted and tracked");
        assert!(r.buf.text().contains("it is adopted") && r.buf.lines().iter().any(|v| v["kind"] == "paper_replace"));
        assert!(r.h.stop_request().is_none());
        // The replacement fills: the run follows it (the 6 e close of the day is not lost).
        r.w.borrow_mut().orders.last_mut().unwrap().status = "filled".into();
        tick(&mut r, t0 + 310_000, 11.5);
        assert_eq!(r.h.broker_pos, 0, "the fill of the adopted replacement");
        let patches = r.log.borrow().iter().filter(|q| q.method == Method::Patch).count();
        assert_eq!(patches, 1, "the same id is never sent again");
        // The PATCH times out before the broker made it: no replacement; the old order works on at its old limit and the failed reprice is journalled.
        let mut r = orig("patch-timeout-none");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true;
        tick(&mut r, t0, 12.0);
        r.w.borrow_mut().patch_timeout = Some(false);
        tick(&mut r, t0 + 300_000, 11.5);
        let t = r.h.tracked.iter().find(|t| t.working).unwrap();
        assert_eq!((t.broker_id.as_deref(), t.limit, t.status.as_str()), (Some("ord-2"), 12.0, "accepted"), "the old order at its old limit");
        assert_eq!(r.w.borrow().orders.last().unwrap().status, "accepted");
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "reprice" && v["note"].as_str().unwrap_or("").contains("failed reprice")), "{}", r.buf.text());
        assert!(r.h.stop_request().is_none(), "a reprice that did not happen is not a stop");
    }
