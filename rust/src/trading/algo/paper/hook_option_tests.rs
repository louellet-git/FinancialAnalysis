use super::*;
use super::test_support::*;

    // ---- the entry and the contract

    #[test]
    fn step_b_buys_one_call_nearest_21_days_at_the_money_with_a_limit_at_the_ask() {
        let mut r = orig("b-entry");
        decide(&mut r.h, 0, Side::Buy, 50, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        // 21 days after 2026-09-21 is 2026-10-12; the strike nearest to the SPY mid 700.05 is 700.
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["qty"].as_str().unwrap(), b["type"].as_str().unwrap(), b["time_in_force"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), (OSYM, "buy", "1", "limit", "day", "10.40"));
        assert!(b["client_order_id"].as_str().unwrap().contains("-demo-SPYOPT-"), "{b}");
        assert!(b.get("legs").is_none() && b.get("order_class").is_none(), "no multi-leg order");
        assert!(r.log.borrow().iter().all(|q| !q.url.contains("exercise")), "the program never exercises");
        let l = r.buf.lines();
        let c = l.iter().find(|v| v["kind"] == "paper_contract").unwrap();
        assert_eq!((c["price_source"].as_str().unwrap(), c["open_interest"].as_f64().unwrap(), c["open_interest_source"].as_str().unwrap().starts_with("the contract list")), ("indicative", 900.0, true));
        // The day P&L marks the long call at its bid (control 6 e): -1040 USD paid, bid 10.00 x 100 = 1000 USD.
        let i = spy(T0 + 5000);
        r.h.poll(&i);
        assert!((r.h.day_pnl() - (-40.0)).abs() < 1e-6, "{}", r.h.day_pnl());
    }

    #[test]
    fn the_expiry_choice_and_the_window_of_control_6_d() {
        // No contract at 21 days: the nearest inside 7 to 45 wins (11 days is 10 away, 32 days is 11 away).
        let no21: Vec<_> = base_contracts().into_iter().filter(|c| !c.symbol.starts_with("SPY261012")).collect();
        let (mut r, s) = orig_with("b-no21", no21, vec![quote("SPY261002C00700000", Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("SPY261002C00700000"));
        // Only 5 days and 46 days: refused, no request for an order.
        let far: Vec<_> = vec![contract("SPY260926C00700000", Some(900.0)), contract("SPY261106C00700000", Some(900.0))];
        let (mut r, s) = orig_with("b-far", far, vec![], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("7 to 45"), "{}", refusal_text(&r));
    }

    // ---- control 6 a

    #[test]
    fn control_6_a_one_long_call_only_one_position_no_put_no_short_no_second_contract() {
        let f = Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), running_pct: Some(40.0), position_qty: Some(0), adv: Some(1e9), budget_left: 50, option_positions: Some(0), ..Facts::default() };
        let buy = |sym: &str, q: i64| OrderReq { instrument: Instrument::Option, symbol: sym.into(), side: Side::Buy, qty: q, limit: 10.0 };
        assert!(check_order(&buy(OSYM, 1), &f, true).0.is_empty());
        for (sym, word) in [("SPY261012P00700000", "not a call"), ("SPXW261012C07000000", "not a call"), ("QQQ261012C00500000", "not a call"), ("SPY", "not a call"), ("SPY1261012C00700000", "not a call")] {
            assert!(check_order(&buy(sym, 1), &f, true).0.iter().any(|m| m.contains(word)), "{sym}");
        }
        assert!(check_order(&buy(OSYM, 2), &f, true).0.iter().any(|m| m.contains("outside 1..=1")));
        // A second option position (any contract) refuses; the count must be known.
        assert!(check_order(&buy(OSYM, 1), &Facts { option_positions: Some(1), ..f.clone() }, true).0.iter().any(|m| m.contains("at most one")));
        assert!(check_order(&buy(OSYM, 1), &Facts { option_positions: None, ..f.clone() }, true).0.iter().any(|m| m.contains("number of option positions is not known")));
        // No short leg: a sell with no position is refused, and so is a sell of 2.
        let sell = OrderReq { side: Side::Sell, ..buy(OSYM, 1) };
        assert!(check_order(&sell, &Facts { position_qty: Some(0), ..f.clone() }, true).0.iter().any(|m| m.contains("negative")));
        assert!(check_order(&sell, &Facts { position_qty: Some(1), ..f.clone() }, true).0.is_empty());
        // Through the hook: an account that holds another option position refuses the entry and sends nothing.
        let w = oworld();
        w.borrow_mut().extra_positions.push((OTHER_SYM.into(), 1));
        let (mut r, s) = orig_with("b-6a-hook", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        assert!(s.unwrap_err().contains("position not ours"), "the start refuses a position that no order of ours made");
        r.h.stop(Stop::Until, &spy(T0), None);
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn a_second_entry_while_a_position_is_open_is_refused_through_the_hook() {
        let mut r = orig("b-6a-second");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 10_000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("would be 2") || refusal_text(&r).contains("at most one"), "{}", refusal_text(&r));
    }

    // ---- control 6 b

    #[test]
    fn control_6_b_the_max_loss_is_the_debit_times_100_and_must_be_inside_the_cap_and_the_cash() {
        let f = Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), running_pct: Some(40.0), position_qty: Some(0), adv: Some(1e9), budget_left: 50, option_positions: Some(0), ..Facts::default() };
        let buy = |limit: f64| OrderReq { instrument: Instrument::Option, symbol: OSYM.into(), side: Side::Buy, qty: 1, limit };
        // 5% of 100,000 is 5,000 USD: a debit of 50.00 is 5,000 (allowed), 50.01 is over.
        assert!(check_order(&buy(50.0), &f, true).0.is_empty());
        assert!(check_order(&buy(50.01), &f, true).0.iter().any(|m| m.contains("one order") && m.contains("5001.00")));
        // The cash, not the buying power: 1,000 USD of cash refuses a debit of 10.40 (1,040 USD).
        let no = check_order(&buy(10.4), &Facts { cash: Some(1_000.0), ..f.clone() }, true).0;
        assert!(no.iter().any(|m| m.contains("no margin") && m.contains("1040.00")), "{no:?}");
        assert!(check_order(&buy(10.4), &Facts { cash: Some(1_040.0), ..f.clone() }, true).0.is_empty());
        assert!(check_order(&buy(10.4), &Facts { cash: None, ..f.clone() }, true).0.iter().any(|m| m.contains("cash is not known")));
        // The gross exposure counts the debit x 100.
        assert!(check_order(&buy(10.4), &Facts { gross: Some(99_000.0), ..f.clone() }, true).0.iter().any(|m| m.contains("gross exposure")));
        // The 10% position limit uses the debit x 100 too: sleeve 8,000 USD, debit 1,040 USD is 13% (the order cap fires as well).
        assert!(check_order(&buy(10.4), &Facts { capital: Some(8_000.0), ..f.clone() }, true).0.iter().any(|m| m.contains("one position at entry")));
        // The debit is not known (no ask): refused by the quote check, and no order goes out.
        let (mut r, s) = orig_with("b-6b-noask", base_contracts(), vec![quote(OSYM, Some(10.0), None, 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("no ask"), "{}", refusal_text(&r));
        // Through the hook: a cash of 1,000 USD refuses the entry.
        let w = oworld();
        w.borrow_mut().cash = 1_000.0;
        let (mut r, s) = orig_with("b-6b-cash", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("no margin"), "{}", refusal_text(&r));
    }

    // ---- control 6 c

    #[test]
    fn control_6_c_each_quote_refusal_sends_nothing_and_says_why() {
        let mut cases: Vec<(&str, Vec<crate::market::alpaca::ChainItem>, Option<f64>, &str)> = vec![
            ("missing", vec![], Some(900.0), "missing"),
            ("crossed", vec![quote(OSYM, Some(10.5), Some(10.4), 2)], Some(900.0), "crossed"),
            ("stale", vec![quote(OSYM, Some(10.0), Some(10.4), 16)], Some(900.0), "16 s old"),
            ("wide", vec![quote(OSYM, Some(9.0), Some(11.0), 2)], Some(900.0), "spread"),
            ("low-oi", vec![quote(OSYM, Some(10.0), Some(10.4), 2)], Some(499.0), "below 500"),
            ("no-oi", vec![quote(OSYM, Some(10.0), Some(10.4), 2)], None, "not known"),
        ];
        for (name, quotes, oi, word) in cases.drain(..) {
            let mut contracts = base_contracts();
            for c in contracts.iter_mut() {
                c.open_interest = oi;
            }
            let (mut r, s) = orig_with(&format!("b-6c-{name}"), contracts, quotes, oworld(), true);
            s.unwrap();
            decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
            assert!(oposts(&r).is_empty(), "{name}: an order was sent");
            assert!(refusal_text(&r).contains(word), "{name}: {}", refusal_text(&r));
        }
        // The limit is never above the ask: an ask of 10.409 gives 10.40.
        let (mut r, s) = orig_with("b-6c-limit", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.409), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("\"limit_price\":\"10.40\""));
        // An open interest on the snapshot is used before the contract list.
        let mut with_oi = quote(OSYM, Some(10.0), Some(10.4), 2);
        with_oi.open_interest = Some(777.0);
        let (mut r, s) = orig_with("b-6c-snap-oi", base_contracts(), vec![with_oi], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(r.buf.lines().iter().find(|v| v["kind"] == "paper_contract").unwrap()["open_interest"], 777.0);
    }

    // ---- the close and control 6 e

    #[test]
    fn the_sell_rule_closes_the_call_with_a_limit_at_the_bid_and_a_wrong_reply_symbol_stops_the_run() {
        let mut r = orig("b-close");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // A bid of 11.00 on the tick: the limit is the bid. A bid between two ticks (11.003) is rounded UP, never below the bid.
        *r.quotes.borrow_mut() = vec![quote(OSYM, Some(11.0), Some(11.6), 1)];
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        let p = oposts(&r);
        assert_eq!(p.len(), 2);
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap()), (OSYM, "sell", "11.00", "day"));
        let mut r5 = orig("b-close-off-tick");
        decide(&mut r5.h, 0, Side::Buy, 1, &spy(T0));
        *r5.quotes.borrow_mut() = vec![quote(OSYM, Some(11.003), Some(11.6), 1)];
        decide(&mut r5.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        assert!(oposts(&r5)[1].body.as_deref().unwrap().contains("\"limit_price\":\"11.01\""), "{:?}", oposts(&r5)[1].body);
        assert_eq!(r.w.borrow().pos, 0);
        // A close with no bid sends nothing (a person closes it).
        let mut r2 = orig("b-close-nobid");
        decide(&mut r2.h, 0, Side::Buy, 1, &spy(T0));
        *r2.quotes.borrow_mut() = vec![quote(OSYM, None, Some(11.6), 1)];
        decide(&mut r2.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        assert_eq!(oposts(&r2).len(), 1);
        assert!(refusal_text(&r2).contains("no bid"), "{}", refusal_text(&r2));
        // A sell with no position of ours is refused as a short.
        let mut r3 = orig("b-close-flat");
        decide(&mut r3.h, 0, Side::Sell, 1, &spy(T0));
        assert!(oposts(&r3).is_empty() && refusal_text(&r3).contains("no option contract"), "{}", refusal_text(&r3));
        // The reply check compares the option symbol.
        let mut r4 = orig("b-reply-symbol");
        r4.w.borrow_mut().reply_symbol = Some(OTHER_SYM);
        decide(&mut r4.h, 0, Side::Buy, 1, &spy(T0));
        assert!(r4.h.stop_request().unwrap().contains("symbol"), "{:?}", r4.h.stop_request());
    }

    #[test]
    fn control_6_e_the_alert_starts_at_the_first_loop_of_the_last_two_trading_days_and_repeats_in_each_loop() {
        let mut r = orig("b-6e-alert");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // The expiry is Monday 2026-10-12: the last trading day before it is Friday 10-09, and the one before is Thursday 10-08. The task ends at 11:55,
        // so the line must be there before noon: from the first loop of 10-08, whatever the time.
        r.h.poll(&spy(ny_ms("2026-10-07", 15, 59)));
        assert!(r.buf.lines().iter().all(|v| v["kind"] != "paper_alert"), "no alert before the last two trading days");
        for k in 0..3 {
            r.h.poll(&spy(ny_ms("2026-10-08", 9, 31) + k * 5_000));
        }
        let alerts: Vec<Value> = r.buf.lines().into_iter().filter(|v| v["kind"] == "paper_alert").collect();
        assert_eq!(alerts.len(), 3, "one ALERT line in each loop");
        let a0 = alerts[0]["alert"].as_str().unwrap();
        assert!(a0.starts_with("ALERT:") && a0.contains("never exercises") && a0.contains("before 15:00 New York on 2026-10-09") && !a0.contains("PAST"), "{a0}");
        r.h.poll(&spy(ny_ms("2026-10-09", 9, 31)));
        assert_eq!(r.buf.lines().iter().filter(|v| v["kind"] == "paper_alert").count(), 4, "and on the last day, before noon");
        r.h.poll(&spy(ny_ms("2026-10-09", 15, 1)));
        let last = r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_alert").unwrap();
        assert!(last["alert"].as_str().unwrap().contains("PAST"), "{last}");
    }

    #[test]
    fn control_6_e_a_holiday_moves_the_alert_and_an_early_close_moves_the_deadline() {
        // The calendar of the fixture: 2026-12-25 is a holiday and 2026-12-24 closes at 13:00. A contract that expires on Monday 2026-12-28 has the last
        // trading day 2026-12-24 (not 12-25, which the weekday rule would give), and the person closes before 12:00 that day (one hour before the close).
        let sym = "SPY261228C00700000";
        let mut cal = plain_calendar();
        cal.retain(|(d, _)| d != "2026-12-25");
        cal.iter_mut().for_each(|(d, c)| {
            if d == "2026-12-24" {
                *c = "13:00".into();
            }
        });
        let w = oworld();
        w.borrow_mut().calendar = Some(cal);
        let contracts = vec![contract(sym, Some(900.0)), contract("SPY261228C00699000", Some(900.0))];
        let (mut r, s) = orig_with("b-6e-holiday", contracts, vec![quote(sym, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        // The position is bought on 2026-12-08, 20 days before the expiry. In December New York is on standard time (UTC-5): one hour more than `ny_ms`.
        let std_ms = |date: &str, hh: i64, mm: i64| ny_ms(date, hh, mm) + 3600 * 1000;
        let day = std_ms("2026-12-08", 10, 0);
        r.clock.set(day / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(day / 1000 - 2);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(day, 700.0, 700.1));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        r.h.poll(&inp(std_ms("2026-12-22", 10, 0), 700.0, 700.1));
        assert!(r.buf.lines().iter().all(|v| v["kind"] != "paper_alert"), "12-22 is three trading days before the expiry");
        r.h.poll(&inp(std_ms("2026-12-23", 9, 31), 700.0, 700.1));
        let a = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_alert").expect("the first loop of the second-to-last trading day (12-23)");
        assert!(a["alert"].as_str().unwrap().contains("before 12:00 New York on 2026-12-24"), "{a}");
        r.h.poll(&inp(std_ms("2026-12-24", 13, 1), 700.0, 700.1));
        assert!(r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_alert").unwrap()["alert"].as_str().unwrap().contains("PAST"));
    }

    #[test]
    fn control_6_e_a_position_that_no_order_of_ours_made_and_a_notice_are_stops() {
        let mut r = orig("b-6e-unknown");
        r.w.borrow_mut().extra_positions.push((OTHER_SYM.into(), 1));
        r.h.poll(&spy(T0 + 11_000));
        assert!(r.h.stop_request().unwrap().contains("no order of ours made"), "{:?}", r.h.stop_request());
        // A notice: refused at the start, and a stop in the run.
        let w = oworld();
        w.borrow_mut().notices.push(json!({"activity_type": "OPASN", "date": "2026-09-20", "symbol": OTHER_SYM, "qty": "1"}));
        let (_, s) = orig_with("b-6e-notice-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("exercise or assignment"), "start");
        let mut r = orig("b-6e-notice-run");
        r.w.borrow_mut().notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-21", "symbol": OTHER_SYM, "qty": "1"}));
        r.h.poll(&spy(T0 + 301_000));
        assert!(r.h.stop_request().unwrap().contains("exercise or assignment"), "{:?}", r.h.stop_request());
        // An expiry (OPEXP) is a notice too: at the start and in the run (the read asks for it; the mock gives only the types that are asked for).
        let w = oworld();
        w.borrow_mut().notices.push(json!({"activity_type": "OPEXP", "date": "2026-09-20", "symbol": OTHER_SYM, "qty": "1"}));
        let (_, s) = orig_with("b-6e-opexp-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("expiry, exercise or assignment"), "start");
        let mut r = orig("b-6e-opexp-run");
        r.w.borrow_mut().notices.push(json!({"activity_type": "OPEXP", "date": "2026-09-21", "symbol": OTHER_SYM, "qty": "1"}));
        r.h.poll(&spy(T0 + 301_000));
        assert!(r.h.stop_request().is_some_and(|s| s.contains("expiry, exercise or assignment")), "{:?}", r.h.stop_request());
    }

    #[test]
    fn control_6_e_the_daily_stop_marks_a_long_option_at_its_bid_and_at_zero_with_no_bid() {
        // Debit 25.00 x 100 = 2,500 USD (inside the 5% cap). Bid 24.00 marks it at 2,400: P&L -100. With no bid the mark is zero: -2,500, below -2,000.
        let w = oworld();
        let (mut r, s) = orig_with("b-6e-mark", base_contracts(), vec![quote(OSYM, Some(24.0), Some(25.0), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 5_000));
        assert!((r.h.day_pnl() + 100.0).abs() < 1e-6 && r.h.stop_request().is_none(), "{}", r.h.day_pnl());
        *r.quotes.borrow_mut() = vec![quote(OSYM, None, Some(25.0), 1)];
        r.h.poll(&spy(T0 + 10_000));
        assert!((r.h.day_pnl() + 2500.0).abs() < 1e-6, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"), "{:?}", r.h.stop_request());
    }

    // ---- the other controls on the option branch

    #[test]
    fn the_kill_file_the_other_process_and_the_cap_apply_to_the_option_branch() {
        let mut r = orig("b-kill");
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("kill file"));
        // An open option order that this process did not send stops the run before the POST.
        let mut r = orig("b-other");
        r.w.borrow_mut().orders.push(OOrd { id: "x-1".into(), cid: "fa-2026-09-21-demo-SPYOPT-0009".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "accepted".into(), avg: None });
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(r.h.stop_request().unwrap().contains("another process"), "{:?}", r.h.stop_request());
        // The cap of 10 orders a day counts the option orders at the broker.
        let w = oworld();
        for n in 1..=5 {
            w.borrow_mut().orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-21-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "canceled".into(), avg: None });
        }
        let (mut r, s) = orig_with("b-cap", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("10 orders today"), "{}", refusal_text(&r));
    }

    #[test]
    fn a_call_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_close_it() {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("b-continue", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        assert_eq!(r.h.start_position(), Some((1, 9.0)));
        decide(&mut r.h, 0, Side::Sell, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        assert!(p[0].body.as_deref().unwrap().contains("\"side\":\"sell\""));
        // The same call with no order of ours behind it is not ours.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
        }
        let (_, s) = orig_with("b-not-ours", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn a_dry_run_of_step_b_names_the_contract_makes_no_order_request_and_previews_the_checks() {
        let log = Rc::new(RefCell::new(0));
        let quotes = Rc::new(RefCell::new(vec![quote(OSYM, Some(10.0), Some(10.4), 2)]));
        let feed = FixtureFeed { contracts: base_contracts(), quotes, reads: log.clone(), ..Default::default() };
        let buf = Buf::default();
        let dir = tmp("b-dry");
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60).with_options(Box::new(feed)).with_clock(Box::new(|| T0 / 1000));
        h.start_dry();
        h.poll(&spy(T0));
        decide(&mut h, 0, Side::Buy, 1, &spy(T0));
        h.finish();
        let l = buf.lines();
        let pre = l.iter().find(|v| v["kind"] == "paper_option_preview").unwrap();
        assert_eq!((pre["symbol"].as_str().unwrap(), pre["price_source"].as_str().unwrap(), pre["max_loss"].as_f64().unwrap()), (OSYM, "indicative", 1040.0));
        assert!(l.iter().any(|v| v["kind"] == "paper_would_send" && v["request"]["symbol"] == OSYM && v["request"]["limit_price"] == "10.40"));
        assert!(!h.is_send());
    }

    // ================================================================ gate G3 of step B: the findings

    // ---- MAJ 1: a refused second buy never replaces the held contract

    #[test]
    fn a_refused_second_buy_never_replaces_the_held_contract() {
        let other = "SPY261012C00701000";
        let (mut r, s) = orig_with("g3-second", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2), quote(other, Some(9.0), Some(9.4), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1);
        // A second Buy decision at another spot (the strike 701 would be nearest): no new order, and the contract stays.
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 10_000, 700.95, 701.05));
        assert_eq!(oposts(&r).len(), 1, "no second order");
        assert!(refusal_text(&r).contains("at most one open option position"), "{}", refusal_text(&r));
        assert_eq!(r.h.opt.as_ref().unwrap().contract.as_ref().map(|c| c.0.as_str()), Some(OSYM), "the held contract is still the first");
        // The daily mark points at the first contract: bid 10.00 x 100 less the 1,040 USD paid.
        r.h.poll(&spy(T0 + 15_000));
        assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "{}", r.h.day_pnl());
        // And the exit sells the first contract.
        decide(&mut r.h, 2, Side::Sell, 1, &spy(T0 + 20_000));
        let p = oposts(&r);
        assert_eq!(p.len(), 2);
        assert!(p[1].body.as_deref().unwrap().contains(OSYM) && !p[1].body.as_deref().unwrap().contains(other), "{:?}", p[1].body);
    }

    #[test]
    fn a_buy_that_the_broker_refuses_does_not_set_the_contract() {
        // The cash is too small: the order is refused by the checks, so the run holds no contract (a later exit has nothing to close).
        let w = oworld();
        w.borrow_mut().cash = 500.0;
        let (mut r, s) = orig_with("g3-refused-buy", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(r.h.opt.as_ref().unwrap().contract.is_none(), "a refused order sets no contract");
    }

    // ---- MAJ 4: the calendar, the expiry and the end of the task

    #[test]
    fn an_entry_needs_the_market_calendar_a_trading_day_for_the_expiry_and_an_expiry_inside_the_task() {
        // The calendar cannot be read: fail closed, no order.
        let w = oworld();
        w.borrow_mut().calendar = None;
        let (r, s) = orig_with("g3-cal-down", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        assert!(s.unwrap_err().contains("market calendar is not readable") , "the run does not start without the calendar");
        assert!(oposts(&r).is_empty());
        // The calendar fails after the start: the entry fails closed too (the held calendar has no expiry that is a trading day).
        let (mut r, s) = orig_with("g3-cal-down-later", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        r.h.opt.as_mut().unwrap().calendar = None;
        r.w.borrow_mut().calendar = None;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("market calendar is not readable") && refusal_text(&r).contains("fail closed"), "{}", refusal_text(&r));
        // The expiry is a holiday of the calendar (an invented one): refused.
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().retain(|(d, _)| d != "2026-10-12");
        let (mut r, s) = orig_with("g3-cal-holiday", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("not a trading day"), "{}", refusal_text(&r));
        // The expiry 2026-10-12 is after the end of the task 2026-10-09: refused. On the end day itself it is allowed.
        let mut r = orig("g3-end");
        r.h.task_end = Some("2026-10-09".into());
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("after the end 2026-10-09 of the order task"), "{}", refusal_text(&r));
        r.h.task_end = Some("2026-10-12".into());
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // No end date known: a real entry is refused.
        let mut r = orig("g3-no-end");
        r.h.task_end = None;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("end date of the order task is not known"), "{}", refusal_text(&r));
        // The calendar is a read on the paper host constant, with GET.
        let r = orig("g3-cal-url");
        let mut r = r;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let cal: Vec<Req> = r.log.borrow().iter().filter(|q| q.url.contains("/v2/calendar")).cloned().collect();
        // One read at the start, for the 45 days of the longest expiry; the entry uses it.
        assert_eq!(cal.len(), 1);
        assert!(cal[0].method == Method::Get && cal[0].url == "https://paper-api.alpaca.markets/v2/calendar?start=2026-09-07&end=2026-11-05", "{:?}", cal[0]);
    }

    // ---- the contract choice: the nearest strike inside the debit cap that passes control 6 c

    fn priced_chain() -> (Vec<crate::market::alpaca::ContractInfo>, Vec<crate::market::alpaca::ChainItem>) {
        let strikes = [(700_000, 10.0, 10.4), (701_000, 9.0, 9.4), (705_000, 3.8, 4.0), (708_000, 1.0, 2.0), (710_000, 2.3, 2.4)];
        let contracts = strikes.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes = strikes.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        (contracts, quotes)
    }

    #[test]
    fn the_strike_is_the_nearest_whose_debit_is_inside_the_cap_and_which_passes_control_6_c() {
        // The account is 100,000 USD: the sleeve is 5,000 USD and 5% of it is 250 USD. The strikes by distance: 700 (debit 1,040), 701 (940), 705 (400),
        // 708 (200, but a spread of 1.00 on a mid of 1.50 is over 10%), 710 (240). So 710 is the first that passes both.
        let (contracts, quotes) = priced_chain();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3-strike", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), ("SPY261012C00710000", "2.40"));
        // The sleeve capital is the base: with 1,000,000 USD the cap is 2,500 USD and the nearest strike (700, debit 1,040) is taken.
        let (contracts, quotes) = priced_chain();
        let (mut r, s) = orig_with("g3-strike-rich", contracts, quotes, oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("SPY261012C00700000"));
        // No strike passes (the nearest has a stale quote, the others are over the cap): no order, and the text says why.
        let (contracts, mut quotes) = priced_chain();
        quotes.retain(|q| q.symbol != "SPY261012C00710000");
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3-strike-none", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        let t = refusal_text(&r);
        assert!(t.contains("no strike of the expiry 2026-10-12 passes") && t.contains("over 5% of the sleeve capital") && t.contains("spread") && t.contains("missing"), "{t}");
    }

    // ---- the capital basis: the sleeve capital for every percent limit

    #[test]
    fn the_percent_limits_use_the_sleeve_capital_not_the_account() {
        // Step A: the sleeve spy-a has 15% of the account. With 100,000 USD that is 15,000 USD, and 5% of it is 750 USD for one order.
        let mut r = rig_with("g3-cap-a", "", 60, false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_sleeve(SLEEVE_STOCK);
        started(&mut r).unwrap();
        assert!((r.h.day_loss_limit() - 300.0).abs() < 1e-9, "2% of the sleeve capital 15,000 is 300, not 2% of the account: {}", r.h.day_loss_limit());
        assert_eq!(r.h.facts.capital, Some(15_000.0));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 759.0, 759.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("one order"), "759.10 USD is over 750 USD: {}", r.buf.text());
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 1000, 749.8, 749.9));
        assert_eq!(posts(&r).len(), 1, "749.90 USD is inside 750 USD");
        // A small account: 10,000 USD gives a sleeve of 1,500 USD and a cap of 75 USD for one order: 100.10 USD is refused.
        let mut r = rig_with("g3-cap-small", "", 60, false);
        r.w.borrow_mut().equity = 10_000.0;
        r.w.borrow_mut().history = (200, json!({"equity": [9_900.0, 10_000.0]}).to_string());
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("one order"), "{}", r.buf.text());
        // Step B: the sleeve spy-opt-b has 5%: a 1,000,000 USD account gives 50,000 USD, a cap of 2,500 USD and a daily loss limit of 1,000 USD.
        let r = orig("g3-cap-b");
        assert_eq!(r.h.facts.capital, Some(50_000.0));
        assert!((r.h.day_loss_limit() - 1_000.0).abs() < 1e-9);
    }

    // ---- MIN: the journals, the fills, the quote age, the feed errors

    #[test]
    fn the_option_fills_of_the_journal_carry_the_multiplier_and_the_stock_fills_stay_out() {
        let prior = [
            json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "broker": {"symbol": "SPY", "side": "buy", "filled_qty": "1", "filled_avg_price": "700.00"}}),
            json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", "broker": {"symbol": OSYM, "side": "buy", "filled_qty": "1", "filled_avg_price": "10.40"}}),
            json!({"kind": "paper_status", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0002", "broker": {"symbol": OSYM, "side": "sell", "filled_qty": "1", "filled_avg_price": "11.00"}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
        let feed = || FixtureFeed::default();
        // The option sleeve: -1,040 + 1,100 = +60 USD (each contract is 100 shares); the stock fill of spy-a does not enter.
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60).with_sleeve(SLEEVE_OPTION).with_options(Box::new(feed()));
        assert!((h.cash_flow - 60.0).abs() < 1e-9, "{}", h.cash_flow);
        // The stock sleeve: only the share, -700 USD.
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60).with_sleeve(SLEEVE_STOCK);
        assert!((h.cash_flow + 700.0).abs() < 1e-9, "{}", h.cash_flow);
    }

    #[test]
    fn the_age_of_an_option_quote_is_measured_from_the_read_of_the_snapshot() {
        // The SPY quote was read at T0, and the snapshot read returns 20 s later: the option quote (2 s old at T0) is 22 s old then.
        let mut r = orig("g3-age");
        r.clock.set(T0 / 1000 + 20);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("22 s old"), "{}", refusal_text(&r));
        // 14 s later is inside 15 s, and the printed age is from the same read.
        r.clock.set(T0 / 1000 + 13);
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        assert_eq!(r.buf.lines().iter().rfind(|v| v["kind"] == "paper_contract").unwrap()["quote_age_secs"], 15);
        // The same for a close.
        let mut r = orig("g3-age-close");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.clock.set(T0 / 1000 + 30);
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("32 s old"), "{}", refusal_text(&r));
    }

    #[test]
    fn a_failed_read_of_the_option_feed_is_logged_counts_as_an_api_error_and_never_sets_the_mark_to_zero() {
        let mut r = orig("g3-feed-error");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 5_000));
        assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "mark 10.00: {}", r.h.day_pnl());
        r.fail_quotes.set(true);
        for k in 1..=2 {
            r.h.poll(&spy(T0 + 5_000 + k * 5_000));
            assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "the last mark stays: {}", r.h.day_pnl());
            assert!(r.h.stop_request().is_none());
        }
        let errors: Vec<Value> = r.buf.lines().into_iter().filter(|v| v["kind"] == "paper_error" && v["stage"] == "option mark").collect();
        assert_eq!(errors.len(), 2, "one logged line for each failed read");
        assert_eq!(errors[1]["feed_errors_in_a_row"], 2);
        // The third in a row ends the run.
        r.h.poll(&spy(T0 + 20_000));
        assert!(r.h.stop_request().unwrap().contains("3 reads of the option feed failed in a row"), "{:?}", r.h.stop_request());
        // A good read in between resets the count.
        let mut r = orig("g3-feed-error-reset");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 2_000)); // a good read sets the mark (before it the mark is zero and the daily stop would fire)
        r.fail_quotes.set(true);
        r.h.poll(&spy(T0 + 5_000));
        r.h.poll(&spy(T0 + 10_000));
        r.fail_quotes.set(false);
        r.h.poll(&spy(T0 + 15_000));
        r.fail_quotes.set(true);
        r.h.poll(&spy(T0 + 20_000));
        assert!(r.h.stop_request().is_none());
    }

    // ---- MIN: the day P&L of a dry run and of a send run

    #[test]
    fn a_dry_run_buy_of_one_share_gives_a_day_pnl_of_the_price_move_only() {
        let buf = Buf::default();
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(buf.clone()), "", 60);
        h.start_dry();
        h.poll(&inp(T0, 100.0, 100.1));
        decide(&mut h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        // The simulated fill is at the limit 100.10. The mid is now 100.25: the day P&L is 0.15, not 100.25.
        h.poll(&inp(T0 + 5_000, 100.2, 100.3));
        assert!((h.day_pnl() - 0.15).abs() < 1e-9, "{}", h.day_pnl());
        h.finish();
        let end = buf.lines().into_iter().find(|v| v["kind"] == "paper_end").unwrap();
        assert!((end["broker_day_pnl"].as_f64().unwrap() - 0.15).abs() < 1e-9, "{end}");
        assert_eq!(end["broker_pos"], 1);
    }

    #[test]
    fn a_send_buy_of_one_share_filled_at_p_with_a_later_mid_m_gives_a_day_pnl_of_m_minus_p_only() {
        let mut r = rig("pnl-send");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // Filled at the limit P = 100.10 (the mock fills at the limit). The mid is now M = 100.25.
        r.h.poll(&inp(T0 + 5_000, 100.2, 100.3));
        assert!((r.h.day_pnl() - (100.25 - 100.10)).abs() < 1e-9, "{}", r.h.day_pnl());
        r.h.finish();
        let end = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_end").unwrap();
        assert!((end["broker_day_pnl"].as_f64().unwrap() - 0.15).abs() < 1e-9, "{end}");
    }

    // ---- gate G3, cycle 3

    #[test]
    fn the_strike_search_goes_from_the_money_up_to_15_percent_above_and_stops_at_the_first_strike_that_passes() {
        // Invented values. The account is 100,000 USD: the debit cap is 250 USD (5% of the sleeve of 5,000 USD). Spot 700.05.
        // 700, 701, 702 are over the cap; 704 is inside the cap (200 USD) but has an open interest of 400; 706 passes everything (150 USD); 708 would pass too.
        let rows: [(i64, f64, f64, f64); 6] = [(700_000, 10.0, 10.4, 900.0), (701_000, 9.0, 9.4, 900.0), (702_000, 8.0, 8.4, 900.0), (704_000, 1.9, 2.0, 400.0), (706_000, 1.4, 1.5, 900.0), (708_000, 1.0, 1.1, 900.0)];
        let contracts: Vec<_> = rows.iter().map(|(k, _, _, oi)| contract(&format!("SPY261012C{k:08}"), Some(*oi))).collect();
        let quotes: Vec<_> = rows.iter().map(|(k, b, a, _)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-search", contracts.clone(), quotes.clone(), w.clone(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), ("SPY261012C00706000", "1.50"));
        // The request: one contract list from about the money (2 USD below) to 15% above the quote; one request of snapshots for the candidates.
        let ranges = r.ranges.borrow();
        assert_eq!(ranges.len(), 1);
        assert!((ranges[0].0 - 698.05).abs() < 1e-9 && (ranges[0].1 - 700.05 * 1.15).abs() < 1e-9, "{ranges:?}");
        assert_eq!(*r.quote_reqs.borrow(), vec![6], "one snapshot request for the candidates");
        drop(ranges);
        // The JOURNAL shows the candidates tried before the chosen one, with the reason of each (Quality, 2026-12-02).
        let line = r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_contract").unwrap();
        let tried: Vec<String> = line["tried_before"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(tried.len(), 4, "{tried:?}");
        for (k, why) in [("00700000", "over 5% of the sleeve"), ("00701000", "over 5% of the sleeve"), ("00702000", "over 5% of the sleeve"), ("00704000", "below 500")] {
            assert!(tried.iter().any(|t| t.contains(k) && t.contains(why)), "{k}: {tried:?}");
        }
        assert_eq!(line["symbol"], "SPY261012C00706000");
        // None passes: all strikes are over the cap or have a low open interest: no order.
        let none: Vec<_> = contracts.iter().filter(|c| !c.symbol.contains("C00706") && !c.symbol.contains("C00708")).cloned().collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-none", none, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        let t = refusal_text(&r);
        assert!(t.contains("no strike of the expiry 2026-10-12 passes") && t.contains("over 5% of the sleeve capital") && t.contains("below 500"), "{t}");
    }

    #[test]
    fn many_strikes_are_read_in_chunks_and_the_search_stops_at_the_first_chunk_with_a_pass() {
        // 45 strikes over the cap: the third chunk of 20 has the first strike that passes. Three snapshot requests, not 45.
        let mut rows = vec![];
        for k in 0..45i64 {
            let strike = 700_000 + k * 500;
            let ask = if k == 41 { 1.5 } else { 30.0 };
            rows.push((strike, ask - 0.1, ask));
        }
        let contracts: Vec<_> = rows.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes: Vec<_> = rows.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-chunks", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 699.9, 700.0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        assert_eq!(*r.quote_reqs.borrow(), vec![20, 20, 5]);
        // An early pass stops at the first chunk.
        let mut rows2 = rows.clone();
        rows2[1].2 = 1.5;
        rows2[1].1 = 1.4;
        let contracts: Vec<_> = rows2.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes: Vec<_> = rows2.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-chunks-early", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 699.9, 700.0));
        assert_eq!(*r.quote_reqs.borrow(), vec![20]);
    }

    #[test]
    fn a_sell_to_close_is_never_sent_after_a_stop_or_a_kill() {
        // After a stop (control 4) the run sends no order at all, the close included.
        let mut r = orig("g3c3-stop-sell");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.stop(Stop::Until, &spy(T0 + 1000), None);
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 2000));
        assert_eq!(oposts(&r).len(), 1, "only the entry");
        assert!(refusal_text(&r).contains("the run is stopped"), "{}", refusal_text(&r));
        // With the kill file present the close is refused too.
        let mut r = orig("g3c3-kill-sell");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 2000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("kill file"), "{}", refusal_text(&r));
    }
