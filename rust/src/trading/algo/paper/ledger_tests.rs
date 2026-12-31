use super::*;
use super::test_support::*;

    #[test]
    fn the_known_sleeve_of_an_id_and_the_ids_of_a_sleeve() {
        for (cid, want) in [
            ("fa-2026-12-01-spy-a-demo-SPY-0001", Some("spy-a")),
            ("fa-2026-12-01-spy-opt-b-demo-SPYOPT-0001", Some("spy-opt-b")),
            ("fa-2026-12-01-dcf-stocks-demo-SPY-0001", Some("dcf-stocks")),
            ("fa-2026-11-27-demo-SPY-0003", Some("spy-a")),
            ("fa-2026-11-27-demo-SPYOPT-0003", Some("spy-opt-b")),
            ("fa-2026-12-01-other-demo-SPY-0001", None),
            ("person-own-order", None),
            ("fa-2026-13-01-spy-a-demo-SPY-0001", None),
        ] {
            assert_eq!(known_sleeve_of(cid), want, "{cid}");
        }
        assert!(is_sleeve_id("fa-2026-12-01-dcf-stocks-demo-SPY-0001", "dcf-stocks", "demo", "SPY"));
        assert!(!is_sleeve_id("fa-2026-12-01-dcf-stocks-demo-SPY-0001", "spy-a", "demo", "SPY"), "another sleeve's id is not ours");
        assert!(is_sleeve_id("fa-2026-11-27-demo-SPY-0003", "spy-a", "demo", "SPY") && !is_sleeve_id("fa-2026-11-27-demo-SPY-0003", "dcf-stocks", "demo", "SPY"));
    }

    #[test]
    fn the_sum_of_the_sleeve_ledgers_equals_the_broker_total_after_a_part_fill_of_each() {
        // Invented orders: spy-a bought 2 and 1 was filled (then cancelled); dcf-stocks bought 3 and 2 were filled; a person's order is not in a ledger.
        let list = vec![
            json!({"id": "1", "client_order_id": "fa-2026-12-01-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-12-01T15:00:00Z"}),
            json!({"id": "2", "client_order_id": "fa-2026-12-01-dcf-stocks-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "3", "filled_qty": "2", "filled_avg_price": "701", "submitted_at": "2026-12-01T15:01:00Z"}),
            json!({"id": "3", "client_order_id": "person-1", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "1", "filled_qty": "0", "submitted_at": "2026-12-01T15:02:00Z"}),
        ];
        let led = ledger_orders(&list).unwrap();
        assert_eq!(led.len(), 2);
        let pos = ledger_positions(&led);
        assert_eq!((pos["SPY"]["spy-a"], pos["SPY"]["dcf-stocks"]), (UNITS_PER_SHARE, 2 * UNITS_PER_SHARE));
        assert!(reconcile(&[("SPY".into(), 3 * UNITS_PER_SHARE)], &led).is_ok(), "1 + 2 = 3");
        for (broker, why) in [(4, "a share with no prefix"), (2, "a share of ours closed by someone else")] {
            let e = reconcile(&[("SPY".into(), broker * UNITS_PER_SHARE)], &led).unwrap_err();
            assert!(e.contains("position not ours") && e.contains("spy-a 1") && e.contains("dcf-stocks 2"), "{why}: {e}");
        }
        assert!(reconcile(&[("SPY".into(), 3 * UNITS_PER_SHARE), ("AAPL".into(), 5 * UNITS_PER_SHARE)], &led).unwrap_err().contains("AAPL: the broker holds 5"), "a manual position in another symbol");
        // A sleeve that is short in its own ledger is refused even when the sum agrees (long only by sleeve).
        let mut short = led.clone();
        short.push(LedgerOrder { cid: "fa-2026-12-01-spy-a-demo-SPY-0002".into(), sleeve: "spy-a", symbol: "SPY".into(), side: Side::Sell, filled_units: 2 * UNITS_PER_SHARE });
        assert!(reconcile(&[("SPY".into(), UNITS_PER_SHARE)], &short).is_err());
        // Through two hooks on one account: part fills of 1 of 2 for each sleeve, the broker holds 2: each sleeve starts with its own 1.
        let w = world();
        w.borrow_mut().pos = 2;
        let hist = vec![
            json!({"id": "a1", "client_order_id": "fa-2026-09-18-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-09-18T15:00:00Z"}),
            json!({"id": "b1", "client_order_id": "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-09-18T15:01:00Z"}),
        ];
        w.borrow_mut().all_override = Some(Value::Array(hist).to_string());
        let mut a = rig_on("g5-part-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-part-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        assert_eq!((a.h.broker_pos, b.h.broker_pos), (1, 1));
    }

    #[test]
    fn the_order_history_is_read_in_pages_and_each_order_once() {
        // 1,100 invented orders, a page of 500 at a time from `after` (the boundary second is read again; the ids keep each order once).
        let orders: Vec<Value> = (0..1100).map(|i| json!({"id": format!("o{i}"), "client_order_id": format!("person-{i}"), "submitted_at": crate::usage::format_utc(1_800_000_000 + i / 3)})).collect();
        let mut calls = 0;
        let all = read_order_history(
            &mut |path: &str| {
                calls += 1;
                let after = path.split("after=").nth(1).and_then(|r| r.split('&').next()).unwrap();
                let t = crate::market::alpaca::parse_rfc3339(after).unwrap();
                let page: Vec<Value> = orders.iter().filter(|o| crate::market::alpaca::parse_rfc3339(o["submitted_at"].as_str().unwrap()).unwrap() > t).take(MAX_ORDER_LIST).cloned().collect();
                Ok(Value::Array(page))
            },
            LEDGER_FROM,
        )
        .unwrap();
        assert_eq!(all.len(), 1100);
        assert!(calls >= 3);
        // A read error is an error (fail closed).
        assert!(read_order_history(&mut |_| Err("HTTP 500".to_string()), LEDGER_FROM).unwrap_err().contains("order history"));
    }

    #[test]
    fn a_sell_of_sleeve_a_is_refused_when_a_holds_nothing_and_b_holds_one_share() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("g5-sell-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-sell-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        assert_eq!((a.h.broker_pos, b.h.broker_pos), (0, 1));
        // The broker total is 1, but it is B's share: A never sells it (long only by sleeve).
        decide(&mut a.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&a).is_empty());
        assert!(a.buf.text().contains("would make the position negative (position 0"), "{}", a.buf.text());
        assert_eq!(w.borrow().pos, 1, "B's share stays");
        // B may sell its own share.
        decide(&mut b.h, 0, Side::Sell, 1, &inp(T0 + 2000, 700.0, 700.1));
        assert_eq!(posts(&b).len(), 1, "{}", b.buf.text());
        assert_eq!(w.borrow().pos, 0);
    }

    #[test]
    fn an_open_order_of_another_sleeve_is_expected_and_an_opposite_one_makes_the_order_wait() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        // B has an open sell of its share. A starts (another sleeve's open order is expected) and wants to buy: the order waits, the run goes on.
        sleeve_order(&w, "fa-2026-09-21-dcf-stocks-demo-SPY-0001", "sell", "accepted");
        let mut a = rig_on("g5-wash-a", &w, Some("spy-a"));
        started(&mut a).unwrap();
        decide(&mut a.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&a).is_empty(), "no order opposite to B's open sell");
        assert!(a.h.stop_request().is_none(), "a wait is not a stop");
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_wait" && v["reason"].as_str().unwrap().contains("wash trade")), "{}", a.buf.text());
        // The same side is not opposite: an open buy of B lets A buy.
        w.borrow_mut().orders.last_mut().unwrap().side = "buy".into();
        decide(&mut a.h, 1, Side::Buy, 1, &inp(T0 + 2000, 700.0, 700.1));
        assert_eq!(posts(&a).len(), 1, "{}", a.buf.text());
        // An open order with no known prefix stops the sleeve; one of its own sleeve that this process did not send stops it too.
        let w2 = world();
        let mut c = rig_on("g5-foreign", &w2, Some("spy-a"));
        started(&mut c).unwrap();
        sleeve_order(&w2, "person-own-order", "buy", "accepted");
        decide(&mut c.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(c.h.stop_request().unwrap().contains("no known sleeve prefix"), "{:?}", c.h.stop_request());
        let w3 = world();
        let mut d = rig_on("g5-twin", &w3, Some("spy-a"));
        started(&mut d).unwrap();
        sleeve_order(&w3, "fa-2026-09-21-spy-a-demo-SPY-0042", "buy", "accepted");
        decide(&mut d.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(d.h.stop_request().unwrap().contains("another process") && d.h.stop_request().unwrap().contains("sleeve spy-a"), "{:?}", d.h.stop_request());
        // At the start: an open order of the sleeve itself (an earlier firing) refuses; one of another sleeve does not.
        let w4 = world();
        sleeve_order(&w4, "fa-2026-09-21-spy-a-demo-SPY-0007", "buy", "accepted");
        assert!(started(&mut rig_on("g5-own-open", &w4, Some("spy-a"))).unwrap_err().contains("earlier firing"));
        assert!(started(&mut rig_on("g5-other-open", &w4, Some("dcf-stocks"))).is_ok());
    }

    #[test]
    fn a_manual_position_with_no_prefix_blocks_the_start_of_every_sleeve_and_is_a_breach_in_the_report() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        sleeve_order(&w, "person-own-order", "buy", "filled");
        w.borrow_mut().pos = 2;
        for (name, sl) in [("g5-manual-a", "spy-a"), ("g5-manual-b", "dcf-stocks")] {
            let mut r = rig_on(name, &w, Some(sl));
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("position not ours") && e.contains("SPY: the broker holds 2, the sleeve ledgers sum to 1"), "{sl}: {e}");
            assert!(posts(&r).is_empty());
        }
        // The report of today has the BREACH line, and the gate asks for the CLEARED file.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-dcf-stocks-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), 2 * UNITS_PER_SHARE)];
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(r.breaches.iter().any(|b| b.contains("position not ours") && b.contains("holds 2 SPY") && b.contains("sum to 1")), "{:?}", r.breaches);
        let e = breach_gate(&d, &report_env(), "spy-a", &scan_dates(&d), &mut |f| Ok(f != "trading/algo/CLEARED-2026-09-21")).unwrap_err();
        assert!(e.contains("CLEARED-2026-09-21") && e.contains("position not ours"), "{e}");
    }

    #[test]
    fn the_account_daily_loss_stop_stops_both_sleeves() {
        let w = world();
        let mut a = rig_on("g5-acct-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-acct-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        // The account falls 2.5% below the equity of the day before (invented values).
        {
            let mut x = w.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 97_500.0;
        }
        a.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        b.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        for (n, r) in [("A", &a), ("B", &b)] {
            assert!(r.h.stop_request().is_some_and(|s| s.contains("account daily loss stop")), "{n}: {:?}", r.h.stop_request());
        }
        // A start on such a day is refused.
        assert!(started(&mut rig_on("g5-acct-c", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        // With no readable equity of the day before, no start (fail closed).
        let w2 = world();
        w2.borrow_mut().last_equity = Some(-1.0);
        assert!(started(&mut rig_on("g5-acct-none", &w2, Some("spy-a"))).unwrap_err().contains("last_equity"));
        // 0.3% below is not a stop (the stop is 2% of the 20% of the sleeves that run: 0.4%).
        let w3 = world();
        {
            let mut x = w3.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 99_700.0;
        }
        let mut c = rig_on("g5-acct-ok", &w3, Some("spy-a"));
        started(&mut c).unwrap();
        c.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        assert!(c.h.stop_request().is_none(), "{:?}", c.h.stop_request());
    }

    #[test]
    fn a_sleeve_stop_stops_only_its_own_sleeve() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("g5-sstop-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-sstop-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        // The daily loss stop of A: 2% of its 15,000 USD is 300 USD. Its share falls from the close of 699 (the base of today) to 398.
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        b.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        assert!(a.h.stop_request().unwrap().contains("daily loss stop of sleeve spy-a"), "{:?}", a.h.stop_request());
        assert!(b.h.stop_request().is_none(), "B holds nothing: it goes on");
        // The sleeve stop (a fall of 10% of the peak VALUE of the sleeve, one basis with the report): a local P&L peak of 1,800 (a peak value of
        // 16,800; 10% is 1,680) 1,801 above the P&L now refuses A's start, and B starts.
        let a2 = rig_on("g5-sstop-a2", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&a2.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        let mut a2 = a2;
        let e = started(&mut a2).unwrap_err();
        assert!(e.contains("the sleeve stop of spy-a") && e.contains("only this sleeve stops"), "{e}");
        assert!(started(&mut rig_on("g5-sstop-b2", &w, Some("dcf-stocks"))).is_ok());
        // The refused start of A2 wrote the marker of its sleeve stop; B2 started (a marker of another sleeve does not hold B). The marker is taken
        // away here to test the stop in the run alone.
        assert_eq!(w.borrow().markers.list.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["fa-stop-spy-a-2026-09-21"]);
        w.borrow_mut().markers.list.clear();
        // In the run: a local peak of 1,600 USD (a peak value of 16,600; 10% is 1,660; the start passes: 1,601 below) and a fall of the share to 598: the P&L is about -102, 1,702
        // below the peak.
        let a3 = rig_on("g5-sstop-a3", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&a3.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1600.0}").unwrap();
        let mut a3 = a3;
        started(&mut a3).unwrap();
        a3.h.poll(&inp(T0 + 5_000, 598.0, 598.1));
        assert!(a3.h.stop_request().unwrap().contains("the sleeve stop of spy-a"), "{:?}", a3.h.stop_request());
    }

    #[test]
    fn a_wash_trade_refusal_of_the_broker_is_a_refusal_not_an_api_error() {
        let mut r = rig("g5-wash-reject");
        r.w.borrow_mut().post_override = Some(Ok((403, json!({"code": 40310000, "message": "potential wash trade detected. use complex orders"}).to_string())));
        for k in 0..4 {
            decide(&mut r.h, k, Side::Buy, 1, &inp(T0 + k as i64 * 20_000, 700.0, 700.1));
        }
        assert_eq!(r.h.api_errors, 0, "not an API error");
        assert!(r.h.stop_request().is_none(), "four refusals do not end the run");
        assert!(r.buf.text().contains("refused a possible wash trade"), "{}", r.buf.text());
        assert!(r.log.borrow().iter().all(|q| !q.url.contains("by_client_order_id")), "no read by client id: no order exists");
        // Another HTTP 403 is an API error, as before.
        let mut r = rig("g5-other-403");
        r.w.borrow_mut().post_override = Some(Ok((403, "{\"message\":\"forbidden\"}".into())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 700.0, 700.1));
        assert_eq!(r.h.api_errors, 1);
    }

    fn adj(date: &str, sleeve: &str, symbol: &str, qty: i64) -> Adjustment {
        Adjustment { date: date.into(), sleeve: sleeve.into(), symbol: symbol.into(), qty, reason: "a person closed it by hand after a stop".into(), by_whom: "a person".into() }
    }

    #[test]
    fn an_adjustment_removes_a_position_so_the_reconcile_passes_after_a_manual_close() {
        // spy-a bought 1 share; a person sold it by hand (no order of ours): the account holds none.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        let e = started(&mut rig_on("adj-none", &w, Some("spy-a"))).unwrap_err();
        assert!(e.contains("position not ours"), "{e}");
        let mut r = rig_build("adj-row", &w, "spy-a", |h| h.with_adjustments(vec![adj("2026-09-21", "spy-a", "SPY", 1)]));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 0);
        // The report: without the row a BREACH; with it none, and the row of the day is printed.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("holds none")));
        d.adjustments = vec![adj("2026-09-21", "spy-a", "SPY", 1)];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.breaches.is_empty(), "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("adjustment of 2026-09-21") && l.contains("sleeve spy-a removes 1 SPY") && l.contains("valued at the last bar value (at least 15 minutes old) of 2026-09-21")), "{:?}", rep.lines);
    }

    #[test]
    fn a_negative_or_too_large_adjustment_fails_closed() {
        let row = |q: &str| format!("[[adjustment]]\ndate = \"2026-09-21\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = {q}\nreason = \"manual close\"\nby_whom = \"a person\"\n");
        assert_eq!(parse_adjustments(&row("1")).unwrap(), vec![Adjustment { reason: "manual close".into(), ..adj("2026-09-21", "spy-a", "SPY", 1) }]);
        for q in ["-1", "0"] {
            assert!(parse_adjustments(&row(q)).unwrap_err().contains("not positive"), "{q}");
        }
        // Larger than the sleeve holds at the end of its date: it would make the sleeve short. Also dated before the buy.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for (name, a) in [("adj-large", adj("2026-09-21", "spy-a", "SPY", 2)), ("adj-early", adj("2026-09-17", "spy-a", "SPY", 1)), ("adj-other", adj("2026-09-21", "dcf-stocks", "SPY", 1))] {
            let mut r = rig_build(name, &w, "spy-a", |h| h.with_adjustments(vec![a]));
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("never makes a sleeve short"), "{name}: {e}");
        }
        // The same in the report: a BREACH.
        let led = vec![LedgerOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), sleeve: "spy-a", symbol: "SPY".into(), side: Side::Buy, filled_units: UNITS_PER_SHARE }];
        assert!(build_ledger(&led, &[], &[adj("2026-09-21", "spy-a", "SPY", 2)]).is_err());
        assert!(build_ledger(&led, &[], &[adj("2026-09-21", "spy-a", "SPY", -1)]).is_err());
    }

    #[test]
    fn an_unknown_field_in_the_adjustments_file_is_refused() {
        let base = "[[adjustment]]\ndate = \"2026-09-21\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = 1\nreason = \"r\"\nby_whom = \"p\"\n";
        assert!(parse_adjustments(base).is_ok());
        // No price and no broker id in a row (decision of 2026-11-30), and no other field.
        for extra in ["price = 700.0", "broker_order_id = \"x\"", "colour = \"red\""] {
            let e = parse_adjustments(&format!("{base}{extra}\n")).unwrap_err();
            assert!(e.contains("unknown field"), "{extra}: {e}");
        }
        assert!(parse_adjustments("[[adjust]]\n").is_err(), "an unknown table");
        assert!(parse_adjustments(&base.replace("spy-a", "spy-z")).unwrap_err().contains("sleeve"));
        // The committed file has no row and parses.
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ADJUSTMENTS_FILE)).unwrap();
        assert!(parse_adjustments(&committed).unwrap().is_empty());
        assert!(committed.contains("append-only") && committed.contains("Head of Quality and Risk"));
    }

    #[test]
    fn a_broker_expiry_or_exercise_goes_to_the_sleeve_that_holds_the_contract_and_the_ledger_balances() {
        let led = vec![LedgerOrder { cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), sleeve: "spy-opt-b", symbol: OSYM.into(), side: Side::Buy, filled_units: UNITS_PER_SHARE }];
        let ev = |kind: &str| json!([{"activity_type": kind, "date": "2026-10-12", "symbol": OSYM, "qty": "-1"}]);
        // Without the event the broker (no position) and the ledger (1 call) differ.
        assert!(reconcile(&[], &led).is_err());
        let exp = parse_option_events(&ev("OPEXP")).unwrap();
        assert_eq!(exp, vec![OptEvent { kind: "OPEXP".into(), date: "2026-10-12".into(), symbol: OSYM.into(), qty: 1 }]);
        assert!(reconcile(&[], &build_ledger(&led, &exp, &[]).unwrap()).is_ok(), "an expiry: no file row needed");
        // An exercise: the call leaves the sleeve and 100 shares come in, at the strike.
        let exc = parse_option_events(&ev("OPEXC")).unwrap();
        let l = build_ledger(&led, &exc, &[]).unwrap();
        assert!(reconcile(&[("SPY".into(), 100 * UNITS_PER_SHARE)], &l).is_ok());
        assert_eq!(ledger_positions(&l)["SPY"]["spy-opt-b"], 100 * UNITS_PER_SHARE);
        // A contract that no sleeve holds is not ours; two sleeves that hold it: fail closed; an event with no symbol: fail closed.
        assert_eq!(build_ledger(&[], &exp, &[]).unwrap(), vec![]);
        let two = vec![led[0].clone(), LedgerOrder { cid: "fa-2026-10-01-dcf-stocks-demo-SPY-0001".into(), sleeve: "dcf-stocks", ..led[0].clone() }];
        assert!(build_ledger(&two, &exp, &[]).is_err());
        assert!(parse_option_events(&json!([{"activity_type": "OPEXP", "date": "2026-10-12", "qty": "1"}])).is_err());
    }

    #[test]
    fn the_sleeve_peak_is_rebuilt_from_the_broker_history_in_a_new_container_and_the_file_follows_it() {
        // Invented values: spy-a bought 1 share at 700 on 09-18; the close of 09-18 was 2,300 (P&L +1,600); it is 699 now (P&L -1). A new container
        // has no peak file: the rebuilt P&L peak 1,800 (close 2,500) is 1,801 above the P&L now, over 10% of the peak value 16,800 (1,680).
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 2500.0)]) };
        let mut r = rig_build("m1-rebuild", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        assert!(!sleeve_peak_path(&r.dir.join("peak.json"), "spy-a").exists(), "a new container");
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("the sleeve stop of spy-a") && e.contains("its peak 16800.00"), "{e}");
        // The refused start wrote the marker of the stop; it is taken away to test the next cases alone.
        w.borrow_mut().markers.list.clear();
        // A failed read of the closes: no start (fail closed).
        let mut r = rig_build("m1-fail", &w, "spy-a", |h| h.with_closes(Box::new(|_: &[String], _: &str, _: &str| Err("HTTP 500".into()))));
        assert!(started(&mut r).unwrap_err().contains("cannot be rebuilt"));
        // In the run the file follows a new peak (each loop), and the finish writes it.
        let mut r = rig_on("m1-file", &w, Some("spy-a"));
        started(&mut r).unwrap();
        let file = sleeve_peak_path(&r.dir.join("peak.json"), "spy-a");
        let read = |f: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap()["peak_pnl"].as_f64().unwrap();
        assert_eq!(read(&file), 0.0);
        r.h.poll(&inp(T0 + 5_000, 900.0, 900.1));
        assert!((read(&file) - 200.05).abs() < 0.01, "{}", read(&file));
        r.h.last_mid = 950.0;
        r.h.finish();
        assert!((read(&file) - 250.0).abs() < 0.01, "{}", read(&file));
    }

    // ---- S3: the sleeve's own cash, two sleeves at the same moment, HTTP 429

    #[test]
    fn a_sleeve_whose_own_cash_is_spent_is_refused_even_when_the_account_has_cash() {
        // The check: a buy above the sleeve's own cash is refused; a missing own cash refuses (fail closed); the account cash stays the second guard.
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(699.99), ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash")));
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: None, ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash is not known")));
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(700.0), ..good_facts() }, true).0.is_empty());
        // Through a hook: invented values: last_equity 4,000 (spy-a has 15% = 600 USD of its own) and an account cash of 100,000. The buy of 700 is
        // refused for the sleeve's own cash, although the account has the cash.
        let w = world();
        w.borrow_mut().last_equity = Some(4_000.0);
        let mut r = rig_on("own-cash", &w, Some("spy-a"));
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 699.9, 700.0));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("the sleeve's own cash"), "{}", r.buf.text());
    }

    #[test]
    fn two_sleeves_deciding_at_the_same_moment_never_pass_their_capital_shares_and_the_account_cash_is_a_refusal() {
        // One account, the two sleeves that run, invented values: last_equity 1,000,000 (spy-a 150,000 and spy-opt-b 50,000 of their own) and an
        // account cash of 1,500. A buys 1 SPY at 700.10 (inside its own cash); B's call costs 1,040 (inside its own cash) but the account cash left is
        // 799.90: B is REFUSED (not retried). Each sleeve's open orders and positions stay inside its own capital share.
        let make_a = |name: &str, w: &Rc<RefCell<OWorld>>| {
            let (log, dir, buf) = (Rc::new(RefCell::new(vec![])), tmp(name), Buf::default());
            let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
            let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60).with_sleeve(SLEEVE_STOCK);
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
            (h, log, buf)
        };
        let w = oworld();
        w.borrow_mut().cash = 1_500.0;
        let (mut a, alog, _) = make_a("same-moment-a", &w);
        let (mut b, s) = orig_with("same-moment-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(alog.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        assert!(oposts(&b).is_empty());
        assert!(refusal_text(&b).contains("no margin"), "{}", refusal_text(&b));
        assert!(b.buf.lines().iter().any(|v| v["kind"] == "paper_refused"), "a refusal, not a retry");
        decide(&mut b.h, 1, Side::Buy, 1, &spy(T0));
        assert!(oposts(&b).is_empty(), "the next decision is refused again: nothing is sent above the cash");
        // Each sleeve's own cash after the decisions: its capital share less its position and its open buys, never below 0 here.
        let last = 1_000_000.0;
        a.last_mid = 700.05;
        assert!(a.sleeve_own_cash(last).unwrap() >= 0.0 && a.sleeve_own_cash(last).unwrap() <= SLEEVE_STOCK_SHARE_PCT / 100.0 * last);
        assert!((b.h.sleeve_own_cash(last).unwrap() - SLEEVE_OPTION_SHARE_PCT / 100.0 * last).abs() < 1e-6, "B holds nothing and has no open buy");
    }

    #[test]
    fn an_http_429_is_an_api_error_and_three_in_a_row_end_the_run() {
        // One 429 is one API error (not a wash-trade refusal).
        let mut r = rig("http-429");
        r.w.borrow_mut().post_override = Some(Ok((429, "{\"message\":\"too many requests\"}".into())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 700.0, 700.1));
        assert_eq!(r.h.api_errors, 1);
        // The broker answers 429 to every request: three in a row end the run (control 5).
        let mut r = rig("http-429-all");
        r.w.borrow_mut().status_all = Some(429);
        r.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 32_000, 700.0, 700.1));
        assert!(r.h.stop_request().is_some_and(|s| s.contains("3 API errors in a row")), "{:?}", r.h.stop_request());
    }

    #[test]
    fn the_ledger_counts_units_of_one_ten_thousandth_of_a_share_with_no_float() {
        assert_eq!(UNITS_PER_SHARE, 10_000);
        for (text, want) in [("1", 10_000), ("0.25", 2_500), ("3.4567", 34_567), ("-2", -20_000), ("1.250000000", 12_500), (".5", 5_000), ("12", 120_000)] {
            assert_eq!(parse_units(text).unwrap(), want, "{text}");
        }
        // More than 4 decimals that are not zero: fail closed (the ledger never rounds).
        for bad in ["0.12345", "1.000000001", "abc", "", "1e3", "1.2.3"] {
            assert!(parse_units(bad).is_err(), "{bad}");
        }
        assert!(parse_units("0.12345").unwrap_err().contains("more than 4 decimals"));
        assert_eq!(units_of(&json!("0.5")).unwrap(), 5_000);
        assert_eq!(units_of(&json!(2)).unwrap(), 20_000);
        assert_eq!(units_of(&Value::Null).unwrap(), 0);
        assert_eq!((fmt_units(34_567), fmt_units(20_000), fmt_units(-2_500)), ("3.4567".to_string(), "2".to_string(), "-0.2500".to_string()));
        assert_eq!(whole_shares(30_000, "x").unwrap(), 3);
        assert!(whole_shares(30_001, "x").unwrap_err().contains("not a whole number"));
        // A fractional fill of the sleeve dcf-stocks and a whole share of spy-a in one ledger: the reconcile is exact.
        let list = vec![
            json!({"id": "1", "client_order_id": "fa-2026-12-02-dcf-stocks-targets-AAA-0001", "symbol": "AAA", "side": "buy", "status": "filled", "qty": "3.4567", "filled_qty": "3.4567", "filled_avg_price": "100"}),
            json!({"id": "2", "client_order_id": "fa-2026-12-02-dcf-stocks-targets-AAA-0002", "symbol": "AAA", "side": "sell", "status": "filled", "qty": "0.4567", "filled_qty": "0.456700000", "filled_avg_price": "101"}),
            json!({"id": "3", "client_order_id": "fa-2026-12-02-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "700"}),
        ];
        let led = ledger_orders(&list).unwrap();
        assert_eq!(ledger_positions(&led)["AAA"]["dcf-stocks"], 30_000);
        assert!(reconcile(&[("AAA".into(), 30_000), ("SPY".into(), 10_000)], &led).is_ok());
        assert!(reconcile(&[("AAA".into(), 30_001), ("SPY".into(), 10_000)], &led).unwrap_err().contains("AAA: the broker holds 3.0001"));
        // A fill with a ninth decimal that is not zero refuses the ledger.
        let mut odd = list.clone();
        odd[1]["filled_qty"] = json!("0.456700001");
        assert!(ledger_orders(&odd).unwrap_err().contains("more than 4 decimals"));
        // The positions of the broker: fractional ones are read exactly.
        let p = parse_all_positions(&json!([{"symbol": "AAA", "qty": "3"}, {"symbol": "BBB", "qty": "0.25"}])).unwrap();
        assert_eq!((p[0].units, p[1].units), (30_000, 2_500));
        // A run of whole shares refuses a fraction in its own ledger (fail closed); another sleeve's fraction does not stop it.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_on("units-whole", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 1);
    }

    #[test]
    fn three_sleeves_deciding_together_stay_under_the_sum_of_their_shares() {
        // Each sleeve's buys are bounded by its own cash (its share of last_equity less its positions and open buys); the 3 shares sum to 40% of
        // the account. Invented: last_equity 100,000; spy-a and spy-opt-b at their own cash bound, the dcf sleeve at 20%.
        let last = 100_000.0;
        let w = world();
        let mut a = rig_on("three-a", &w, Some("spy-a"));
        started(&mut a).unwrap();
        let ow = oworld();
        let (b, s) = orig_with("three-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], ow, true);
        s.unwrap();
        let own = [a.h.sleeve_own_cash(last).unwrap(), b.h.sleeve_own_cash(last).unwrap(), last * SLEEVE_DCF_SHARE_PCT / 100.0];
        assert!(own.iter().sum::<f64>() <= last * default_running_pct().unwrap() / 100.0 + 1e-6, "{own:?}");
        assert_eq!(default_running_pct(), Some(40.0));
        // A buy above a sleeve's own cash is refused whatever the account cash (the account cash is the second guard).
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(own[0].min(699.0)), ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash")));
    }
