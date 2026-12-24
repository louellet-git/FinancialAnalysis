use super::*;
use super::test_support::*;

    #[test]
    fn a_replace_chain_with_a_part_fill_on_the_first_and_the_rest_on_the_last_gives_the_right_ledger() {
        // Invented orders of spy-a: A (2 shares, 1 filled) is replaced by B, B by C; C fills the rest. Two readings of a replacement's quantity:
        // B and C have the rest (1), or the whole (2) with the earlier fill in their filled quantity. Both must give 2 shares once.
        let o = |id: &str, n: u32, qty: &str, fq: &str, avg: Option<&str>, status: &str, replaces: Option<&str>, by: Option<&str>| json!({"id": id, "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": qty, "filled_qty": fq, "filled_avg_price": avg, "status": status, "replaces": replaces, "replaced_by": by, "submitted_at": format!("2026-09-21T14:0{n}:00Z")});
        let rest = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("B")), o("B", 2, "1", "0", None, "replaced", Some("A"), Some("C")), o("C", 3, "1", "1", Some("702"), "filled", Some("B"), None)];
        let whole = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("B")), o("B", 2, "2", "1", Some("700"), "replaced", Some("A"), Some("C")), o("C", 3, "2", "2", Some("701"), "filled", Some("B"), None)];
        for (name, list) in [("the rest", rest), ("the whole", whole)] {
            let list = follow_replace_chains(list).unwrap();
            let led = ledger_orders(&list).unwrap();
            assert_eq!(ledger_positions(&led)["SPY"]["spy-a"], 2 * UNITS_PER_SHARE, "{name}");
            assert!(reconcile(&[("SPY".into(), 2 * UNITS_PER_SHARE)], &led).is_ok(), "{name}");
            // The cash: 1 at 700 and 1 at 702 (the second fill alone).
            let own = parse_order_list(&list, "spy-a", "demo", "SPY", &|s| s == "SPY", 1, None).unwrap();
            let cash: f64 = own.iter().map(DayOrder::cash_flow).sum();
            assert!((cash + 1402.0).abs() < 1e-6, "{name}: {cash}");
            // The report reads the same: 3 orders (each replacement counts as an order), 2 shares filled.
            let rep = parse_report_list(&list).unwrap();
            assert_eq!((rep.len(), rep.iter().map(|r| r.filled_qty).sum::<i64>()), (3, 2), "{name}");
        }
        // A chain whose fields do not agree, or a replaced order that is not in the history: fail closed.
        let bad = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("X")), o("B", 2, "1", "0", None, "accepted", Some("A"), None)];
        assert!(follow_replace_chains(bad).is_err());
        assert!(follow_replace_chains(vec![o("B", 2, "1", "0", None, "accepted", Some("GONE"), None)]).is_err());
    }

    #[test]
    fn a_start_with_fills_and_no_source_of_the_daily_closes_refuses() {
        // The production default of `PaperHook::new` has no source of the closes (the tests set one): the peak cannot be rebuilt, so no start.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_build("no-closes", &w, "spy-a", |h| h.with_no_closes());
        assert!(started(&mut r).unwrap_err().contains("no source of the daily closes"));
        // A sleeve with no fill needs no close.
        let mut r = rig_build("no-closes-flat", &world(), "spy-a", |h| h.with_no_closes());
        assert!(started(&mut r).is_ok());
    }

    #[test]
    fn after_a_notice_a_person_closes_what_the_event_left_and_a_run_is_still_refused() {
        // Invented: spy-opt-b bought 1 call on 09-18; it was exercised today (OPEXC): the account holds 100 SPY of the option sleeve and no call.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
            x.notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-21", "symbol": OSYM, "qty": "-1"}));
            x.extra_positions.push(("SPY".into(), 100));
        }
        // The notice still refuses the start of a run.
        let (_, s) = orig_with("notice-run", base_contracts(), vec![], w.clone(), true);
        assert!(s.unwrap_err().contains("expiry, exercise or assignment"));
        // A close by a person starts (the notice named in a note) and sells the 100 shares of the ledger.
        let (mut r, _) = orig_with("notice-close", base_contracts(), vec![], w.clone(), false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_close(false, false);
        let lines = r.h.start(T0, Err("not read".into()), &r.dir.join("peak.json")).unwrap();
        assert!(lines.iter().any(|l| l.contains("OPEXC 2026-09-21") && l.contains("may run after a notice")), "{lines:?}");
        r.h.close_send(T0, Ok((T0 - 500, 700.0, 700.1))).unwrap();
        let p = oposts(&r);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((p.len(), b["symbol"].as_str(), b["side"].as_str(), b["qty"].as_str(), b["limit_price"].as_str()), (1, Some("SPY"), Some("sell"), Some("100"), Some("700.00")));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-opt-b-close-SPYOPT-"));
        let intent = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_intent").unwrap();
        assert!(intent["after_notices"].to_string().contains("OPEXC 2026-09-21"), "the journal line of the order names the notice: {intent}");
        assert!(w.borrow().extra_positions.is_empty(), "the shares are sold");
        // The report: a note that names the notice; the stock sell of the option sleeve's close is not a breach.
        let mut d = rep_data();
        d.orders = vec![
            ReportOrder { date: "2026-09-18".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, -86_400 * 3) },
            ReportOrder { cid: "fa-2026-09-21-spy-opt-b-close-SPYOPT-0002".into(), ..rep_order(2, "SPY", Side::Sell, 100, 100, 700.0, 700.0, 60) },
        ];
        d.events = vec![OptEvent { kind: "OPEXC".into(), date: "2026-09-21".into(), symbol: OSYM.into(), qty: 1 }];
        d.positions = vec![];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.lines.iter().any(|l| l.contains("closing order fa-2026-09-21-spy-opt-b-close-SPYOPT-0002 by a person after the broker notice(s) OPEXC 2026-09-21")), "{:?}", rep.lines);
        assert!(rep.breaches.iter().all(|b| !b.contains("SPYOPT-0002") && !b.contains("position not ours") && !b.contains("short")), "{:?}", rep.breaches);
    }

    #[test]
    fn a_start_with_no_local_journal_keeps_a_positive_cash_flow_of_the_broker() {
        // 2026-12-04, firing B of spy-a in a new container: today a sale, a buy and a sale (invented prices, cash flow +506.00), flat; the share of
        // the day before has the base 508.50. The day P&L is 506.00 - 508.50 = -2.50, not -508.50 (the false stop of that day).
        let cf = start_day_cash_flow(506.00, 0.0, 0.0, false) - 508.50;
        assert!((cf + 2.50).abs() < 1e-9, "{cf}");
        // The option sleeve: the call of the day before (base 2.00 x 100) sold at 1.20: -80, not -200.
        assert!((start_day_cash_flow(120.0, 0.0, 0.0, false) - 200.0 + 80.0).abs() < 1e-9);
        // A journal that knows every order of the day: the lower cash flow stays (the larger loss).
        assert_eq!(start_day_cash_flow(506.0, 506.0, 500.0, true), 500.0);
        assert_eq!(start_day_cash_flow(-700.0, -700.0, -650.0, true), -700.0);
        // No journal and a negative cash flow (a buy of today): the broker's figure, as before.
        assert_eq!(start_day_cash_flow(-700.0, 0.0, 0.0, false), -700.0);
        // 2026-12-08, spy-a firing C in a new container: the broker's day is +0.50 net (8 fills, invented prices), the journal has only the last buy at 504.50, and its
        // broker figure is the same -504.50; the carried share has the base 501. The day cash flow is +0.50 - 501 = -500.50, not -1005.50.
        let cf = start_day_cash_flow(0.50, -504.50, -504.50, true) - 501.0;
        assert!((cf + 500.50).abs() < 1e-9, "{cf}");
        // The same partial journal, but its one fill lower than the broker's (a larger loss in the journal): only the difference lowers the day.
        let cf = start_day_cash_flow(0.50, -504.50, -505.50, true);
        assert!((cf + 0.50).abs() < 1e-9, "{cf}");
    }

    #[test]
    fn a_sale_of_a_position_of_an_earlier_day_in_a_new_container_gives_the_true_day_pnl_and_no_stop() {
        // Stock (spy-a), invented values: day 1 (09-18) a buy of 1 share at 700, close 701; day 2 (today, 09-21) a sale at 703; flat. A new
        // container (no local journal) starts after the sale. The day P&L is 703 - 701 = +2; before the fix the start lost the +703 and saw -701.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders.push(Ord1 { id: "g5-2".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0002".into(), side: "sell".into(), qty: 1, limit: "703.00".into(), status: "filled".into() });
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 701.0)]) };
        let mut r = rig_build("daycf-stock", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        started(&mut r).unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() - 2.0).abs() < 1e-9, "{start}");
        assert_eq!(r.h.broker_pos, 0);
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1));
        assert!((r.h.day_pnl() - 2.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!((r.h.sleeve_pnl() - 3.0).abs() < 1e-9, "the whole history: 703 - 700: {}", r.h.sleeve_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
        // Option (spy-opt-b): day 1 a buy of the call at 2.00; today a sale at 1.20 (invented); flat. The day P&L is 120 - 200 = -80 (before the fix -200).
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "2.00".into(), status: "filled".into(), avg: None });
            b.orders.push(OOrd { id: "o-2".into(), cid: "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0002".into(), symbol: OSYM.into(), side: "sell".into(), qty: 1, limit: "1.20".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("daycf-option", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 80.0).abs() < 1e-9, "{start}");
        // A limit between the true loss (80) and the false one (200): the true day P&L gives no stop.
        r.h.day_loss_limit = 100.0;
        r.h.poll(&spy(T0 + 1000));
        assert!((r.h.day_pnl() + 80.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
    }

    #[test]
    fn a_new_container_whose_journal_has_only_its_own_fill_keeps_the_fills_of_the_earlier_firings() {
        // The pattern of 2026-12-08 (spy-a firing C), invented values: day 1 (09-18) a buy of 1 share at 700. Today (09-21) firing A sells it at
        // 703 (0002); firing C, in a new container, buys 1 at 702 (0003), and its journal has only 0003. The next start of firing C: broker day
        // +703 - 702 = +1; the share is held, so the carried base is the broker's close of the day before (lastday_price 699 in the mock): day cash
        // flow +1 - 699 = -698, day P&L +4 at the mark 702. Before the fix the minimum of the whole broker day (+1) and the partial journal (-702)
        // gave -702 - 699 = -1401 and a day P&L of -699: a false stop at the limit of 300.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders.push(Ord1 { id: "g5-2".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0002".into(), side: "sell".into(), qty: 1, limit: "703.00".into(), status: "filled".into() });
        w.borrow_mut().orders.push(Ord1 { id: "g5-3".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0003".into(), side: "buy".into(), qty: 1, limit: "702.00".into(), status: "filled".into() });
        w.borrow_mut().pos = 1;
        let journal = json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0003", "broker": {"symbol": "SPY", "side": "buy", "filled_qty": "1", "filled_avg_price": "702.00"}}).to_string();
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 701.0)]) };
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp("daycf-partial-journal"));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &journal, 90).with_sleeve("spy-a").with_closes(Box::new(closes));
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 698.0).abs() < 1e-9, "{start}");
        assert_eq!(r.h.broker_pos, 1);
        r.h.day_loss_limit = 300.0;
        r.h.poll(&inp(T0 + 1000, 701.9, 702.1));
        assert!((r.h.day_pnl() - 4.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
    }

    /// The form of the spy-a day of 2026-12-08 at the broker, with invented prices, on the mock day 09-21: the share of the day before (close 501), then 8 fills of
    /// firings A and C (net +0.50), 1 share held. A start in a new container whose journal has `journal` (lines of `paper_order`).
    fn day_1208_start(name: &str, journal: &[(&str, &str, &str, &str)]) -> (Rig, f64) {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for (i, (side, px)) in [("sell", "504.00"), ("buy", "502.00"), ("sell", "503.00"), ("buy", "501.00"), ("sell", "500.00"), ("buy", "498.00"), ("sell", "499.00"), ("buy", "504.50")].iter().enumerate() {
            w.borrow_mut().orders.push(Ord1 { id: format!("d-{i}"), cid: format!("fa-2026-09-21-spy-a-demo-SPY-{:04}", i + 2), side: (*side).into(), qty: 1, limit: (*px).into(), status: "filled".into() });
        }
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.lastday = "501.00".into();
        }
        let text: String = journal.iter().map(|(cid, sym, side, px)| json!({"kind": "paper_order", "client_order_id": cid, "broker": {"symbol": sym, "side": side, "filled_qty": "1", "filled_avg_price": px}}).to_string() + "\n").collect();
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &text, 90).with_sleeve("spy-a");
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        let cf = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap()["day_cash_flow"].as_f64().unwrap();
        (r, cf)
    }

    #[test]
    fn the_start_of_firing_c_of_2026_12_08_gives_the_true_day_cash_flow_for_each_kind_of_journal() {
        const C: &str = "fa-2026-09-21-spy-a-demo-SPY-0009";
        // 1. New container, the journal has only its own buy 0009 (504.50), the broker the whole day: +0.50 - 501 = -500.50 (the old rule:
        //    min(+0.50, -504.50) - 501 = -1005.50, the false stop of 12-08). No stop at the limit of 300 and the mid 504.40.
        let (mut r, cf) = day_1208_start("d1208-partial", &[(C, "SPY", "buy", "504.50")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
        r.h.day_loss_limit = 300.0;
        r.h.poll(&inp(T0 + 1000, 504.39, 504.41));
        assert!((r.h.day_pnl() - 3.90).abs() < 1e-6, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
        // 3. The journal has a larger loss for the same id (a fill at 505.50 that the broker shows at 504.50): the larger loss is kept, -1.00 more.
        let (_, cf) = day_1208_start("d1208-larger", &[(C, "SPY", "buy", "505.50")]);
        assert!((cf + 501.50).abs() < 1e-6, "{cf}");
        // A journal figure that is HIGHER than the broker for the same id does not raise the day.
        let (_, cf) = day_1208_start("d1208-higher", &[(C, "SPY", "buy", "503.50")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
        // 4. One container for the whole day (the journal has every id of today): the result is the old rule, min(broker, journal).
        let all: Vec<(String, &str, &str)> = [("sell", "504.00"), ("buy", "502.00"), ("sell", "503.00"), ("buy", "501.00"), ("sell", "500.00"), ("buy", "498.00"), ("sell", "499.00"), ("buy", "504.50")].iter().enumerate().map(|(i, (sd, px))| (format!("fa-2026-09-21-spy-a-demo-SPY-{:04}", i + 2), *sd, *px)).collect();
        let lines: Vec<(&str, &str, &str, &str)> = all.iter().map(|(c, sd, px)| (c.as_str(), "SPY", *sd, *px)).collect();
        let (_, cf) = day_1208_start("d1208-all", &lines);
        let old_rule = 0.50f64.min(0.50) - 501.0;
        assert!((cf - old_rule).abs() < 1e-6 && (cf + 500.50).abs() < 1e-6, "{cf}");
        // 5. Ids of the other sleeves in the journal (a dcf-stocks stock fill and a spy-opt-b option fill) do not change the spy-a number.
        let (_, cf) = day_1208_start("d1208-others", &[(C, "SPY", "buy", "504.50"), ("fa-2026-09-21-dcf-stocks-targets-VIRT-0001", "VIRT", "buy", "1000.00"), ("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", OSYM, "buy", "5.00")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn a_start_follows_a_replace_chain_that_carries_its_earlier_fills() {
        // Invented orders of spy-a today: A (2 shares, 1 filled) was replaced by B, whose filled quantity 1 carries A's fill (B has the whole 2), then
        // B was cancelled. The sleeve bought 1 share once, at 700. Without the chain the start would count 2 shares and 1,400 USD.
        let w = world();
        w.borrow_mut().pos = 1;
        let chain = json!([
            {"id": "A", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "status": "replaced", "replaced_by": "B", "submitted_at": "2026-09-21T14:00:00Z"},
            {"id": "B", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0002", "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "status": "canceled", "replaces": "A", "submitted_at": "2026-09-21T14:01:00Z"}
        ]);
        w.borrow_mut().all_override = Some(chain.to_string());
        let mut r = rig_on("start-chain", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 1);
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 700.0).abs() < 1e-6, "one fill of 700, counted once: {start}");
        assert!((start["sleeve_pnl"].as_f64().unwrap() + 1.0).abs() < 1e-6, "-700 + the mark 699: {start}");
    }

    /// A start of spy-a with invented orders of today at the broker (`orders`) and a journal of `paper_status` lines `(order number, side, filled,
    /// average price)`. It gives the day cash flow of the start.
    fn chain_start_cash_flow(name: &str, orders: &Value, pos: i64, journal: &[(u32, &str, &str, &str)]) -> f64 {
        let w = world();
        w.borrow_mut().pos = pos;
        w.borrow_mut().all_override = Some(orders.to_string());
        let text: String = journal.iter().map(|(n, side, fq, avg)| json!({"kind": "paper_status", "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "broker": {"symbol": "SPY", "side": side, "filled_qty": fq, "filled_avg_price": avg}}).to_string() + "\n").collect();
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &text, 90).with_sleeve("spy-a");
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap()["day_cash_flow"].as_f64().unwrap()
    }

    fn chain_order(n: u32, side: &str, qty: &str, filled: &str, avg: &str, replaces: Option<u32>, replaced_by: Option<u32>) -> Value {
        let id = |n: u32| format!("o{n}");
        json!({"id": id(n), "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "symbol": "SPY", "side": side, "type": "limit", "time_in_force": "day", "qty": qty, "filled_qty": filled, "filled_avg_price": avg, "status": if replaced_by.is_some() { "replaced" } else { "canceled" }, "replaces": replaces.map(id), "replaced_by": replaced_by.map(id), "submitted_at": format!("2026-09-21T14:0{n}:00Z")})
    }

    #[test]
    fn the_journal_counts_the_carried_fill_of_a_replace_chain_once() {
        // Quality's probe (2026-12-08): A (2 shares, 1 filled at 700) is replaced by B, which carries A's fill; B is cancelled.
        let orders = json!([chain_order(1, "buy", "2", "1", "700", None, Some(2)), chain_order(2, "buy", "2", "1", "700", Some(1), None)]);
        let cf = chain_start_cash_flow("journal-chain-2", &orders, 1, &[(1, "buy", "1", "700"), (2, "buy", "1", "700")]);
        assert!((cf + 700.0).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn the_journal_counts_a_chain_of_three_once_next_to_an_order_with_no_chain() {
        // A (3 shares, 1 at 700) -> B (2 filled, 1 more at 702) -> C (cancelled): 2 shares for 1,402. D, with no chain, sells 1 at 705.
        let orders = json!([
            chain_order(1, "buy", "3", "1", "700", None, Some(2)),
            chain_order(2, "buy", "3", "2", "701", Some(1), Some(3)),
            chain_order(3, "buy", "3", "2", "701", Some(2), None),
            chain_order(4, "sell", "1", "1", "705", None, None),
        ]);
        let all = [(1, "buy", "1", "700"), (2, "buy", "2", "701"), (3, "buy", "2", "701"), (4, "sell", "1", "705")];
        let cf = chain_start_cash_flow("journal-chain-3", &orders, 1, &all);
        assert!((cf + 697.0).abs() < 1e-6, "{cf}");
        // The journal of a new container has only the last order of the chain: it is compared with the whole chain at the broker.
        let cf = chain_start_cash_flow("journal-chain-3-last", &orders, 1, &[all[2], all[3]]);
        assert!((cf + 697.0).abs() < 1e-6, "{cf}");
        // A lower journal figure of the order with no chain still counts (704, not 705).
        let cf = chain_start_cash_flow("journal-chain-3-low", &orders, 1, &[all[0], all[1], all[2], (4, "sell", "1", "704")]);
        assert!((cf + 698.0).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn before_16_20_the_report_names_the_price_of_today_as_the_last_bar_value() {
        // Invented: spy-a holds 1 SPY and spy-opt-b 1 call, both bought on 2026-09-21; the report of that date.
        let midnight = i64::from(crate::trading::calendar::parse_iso("2026-09-21").unwrap()) * 86_400;
        let at = |utc_secs: i64| {
            let mut d = rep_data();
            d.now_secs = midnight + utc_secs;
            d.orders = vec![rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, 0), rep_order(2, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 0)];
            d.positions = vec![("SPY".into(), UNITS_PER_SHARE), (OSYM.into(), UNITS_PER_SHARE)];
            d.prices.spy_raw = vec![("2026-09-21".into(), 701.0)];
            d.prices.option_close = vec![(OSYM.into(), "2026-09-21".into(), 10.5)];
            d
        };
        let lines = |d: &ReportData| evaluate_report(d, "2026-09-21", &report_env(), None).lines;
        // 16:19 and 16:20 New York (UTC-4).
        let (before, after) = (lines(&at(20 * 3_600 + 19 * 60)), lines(&at(20 * 3_600 + 20 * 60)));
        assert_eq!(before.len(), after.len());
        let changed: Vec<String> = before.iter().zip(&after).filter(|(b, a)| b != a).map(|(b, a)| b.strip_prefix(a.as_str()).unwrap_or(b).to_string()).collect();
        let named = |s: &str| format!("; the price of 2026-09-21 for {s} is the last bar value (at least 15 minutes old)");
        assert_eq!(changed, vec![named("SPY"), named(OSYM)], "{before:?}");
        // With no price: the stop text does not name a close either.
        let mut d = at(16 * 3_600);
        d.prices = Default::default();
        d.price_errors = vec!["HTTP 500".into()];
        let stops = evaluate_report(&d, "2026-09-21", &report_env(), None).stops;
        assert_eq!(stops.iter().filter(|x| x.contains("STOP NOT CHECKABLE on 2026-09-21: no last bar value (at least 15 minutes old) for the held name(s)")).count(), 2, "{stops:?}");
    }
