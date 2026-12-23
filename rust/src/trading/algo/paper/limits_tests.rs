use super::*;
use super::test_support::*;

    #[test]
    fn the_limit_constant_is_the_paper_table() {
        assert_eq!((LIMITS.gross_pct, LIMITS.position_entry_pct, LIMITS.position_market_pct, LIMITS.issuer_pct, LIMITS.adv_pct), (100.0, 10.0, 15.0, 15.0, 1.0));
        assert_eq!((LIMITS.day_loss_pct, LIMITS.sleeve_stop_pct, LIMITS.order_pct), (2.0, 10.0, 5.0));
        assert_eq!((LIMITS.orders_per_day, LIMITS.orders_per_min, LIMITS.max_qty), (10, 6, 1));
    }

    #[test]
    fn each_limit_refuses_and_a_missing_fact_refuses() {
        assert!(check_order(&buy1(700.0), &good_facts(), true).0.is_empty());
        let refuses = |f: Facts, req: OrderReq, word: &str| {
            let (no, _) = check_order(&req, &f, true);
            assert!(no.iter().any(|m| m.contains(word)), "{word}: {no:?}");
        };
        // 5% of the capital for one order, 10% at entry (a small capital), gross, liquidity, cash.
        refuses(Facts { capital: Some(10_000.0), ..good_facts() }, buy1(700.0), "one order");
        refuses(Facts { capital: Some(1_000.0), cash: Some(1e6), ..good_facts() }, buy1(700.0), "one position at entry");
        refuses(Facts { gross: Some(100_000.0), ..good_facts() }, buy1(700.0), "gross exposure");
        refuses(Facts { adv: Some(50_000.0), ..good_facts() }, buy1(700.0), "liquidity");
        // A missing fact refuses in a real run.
        refuses(Facts { capital: None, ..good_facts() }, buy1(700.0), "capital is not known");
        refuses(Facts { cash: None, ..good_facts() }, buy1(700.0), "cash is not known");
        refuses(Facts { gross: None, ..good_facts() }, buy1(700.0), "gross exposure is not known");
        refuses(Facts { adv: None, ..good_facts() }, buy1(700.0), "dollar volume is not known");
        refuses(Facts { position_qty: None, ..good_facts() }, buy1(700.0), "position is not known");
        // In a dry run a missing fact is listed, not a refusal.
        let (no, skipped) = check_order(&buy1(700.0), &Facts { capital: None, cash: None, gross: None, adv: None, budget_left: 1, position_qty: Some(0), ..Facts::default() }, false);
        assert!(no.is_empty() && skipped.len() >= 3, "{no:?} {skipped:?}");
        // The size cap of step A.
        refuses(good_facts(), OrderReq { qty: 2, ..buy1(700.0) }, "outside 1..=1");
        refuses(Facts { position_qty: Some(1), ..good_facts() }, buy1(700.0), "position would be 2");
    }

    // ---- the trading window (section 8, "Trading window")

    #[test]
    fn the_window_has_fixed_times_and_moves_with_an_early_close() {
        let hm = |h: i64, m: i64| h * 3600 + m * 60;
        let normal = window_for(hm(16, 0));
        assert_eq!(normal, Window { earliest: hm(9, 35), no_new: hm(15, 45), latest: hm(15, 55) });
        // 2026-12-24 closes at 13:00: the last two times are 15 and 5 minutes before it.
        let early = window_for(hm(13, 0));
        assert_eq!(early, Window { earliest: hm(9, 35), no_new: hm(12, 45), latest: hm(12, 55) });
        let buy = |w: &Window, t: i64| window_refusal(w, t, Side::Buy);
        let sell = |w: &Window, t: i64| window_refusal(w, t, Side::Sell);
        assert!(buy(&normal, hm(9, 34) + 59).unwrap().contains("no order before 09:35") && sell(&normal, hm(9, 34)).is_some());
        assert!(buy(&normal, hm(9, 35)).is_none() && sell(&normal, hm(9, 35)).is_none());
        assert!(buy(&normal, hm(15, 44) + 59).is_none());
        assert!(buy(&normal, hm(15, 45)).unwrap().contains("opens or adds"), "a buy is refused from 15:45");
        assert!(sell(&normal, hm(15, 45)).is_none() && sell(&normal, hm(15, 54) + 59).is_none(), "a closing sell may go until 15:55");
        assert!(sell(&normal, hm(15, 55)).unwrap().contains("no order from 15:55") && buy(&normal, hm(15, 55)).is_some());
        assert!(buy(&early, hm(12, 44)).is_none() && buy(&early, hm(12, 45)).is_some() && sell(&early, hm(12, 54)).is_none() && sell(&early, hm(12, 55)).is_some());
    }

    #[test]
    fn a_stock_run_sends_no_order_outside_the_window_and_a_closing_sell_goes_until_15_55() {
        let mut r = rig("win-stock");
        let at = |hh: i64, mm: i64, ss: i64| ny_ms("2026-09-21", hh, mm) + ss * 1000;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(9, 34, 59), 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("no order before 09:35"), "{}", r.buf.text());
        decide(&mut r.h, 1, Side::Buy, 1, &inp(at(9, 35, 0), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "09:35 is inside the window");
        // The position is held. A sell that closes it goes at 15:45 and until 15:55; a buy would not.
        decide(&mut r.h, 2, Side::Sell, 1, &inp(at(15, 54, 59), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "{}", r.buf.text());
        decide(&mut r.h, 3, Side::Buy, 1, &inp(at(15, 45, 0), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2);
        assert!(r.buf.text().contains("opens or adds to a position from 15:45"), "{}", r.buf.text());
        decide(&mut r.h, 4, Side::Buy, 1, &inp(at(15, 55, 0), 100.0, 100.1));
        decide(&mut r.h, 5, Side::Sell, 1, &inp(at(15, 55, 1), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "nothing from 15:55");
    }

    #[test]
    fn on_an_early_close_day_the_window_moves_with_the_close_and_the_run_needs_the_calendar() {
        // The calendar says that today closes at 13:00 (the fixture of 2026-12-24 has the same close): 12:45 and 12:55 are the two last times.
        let mut r = rig_with("win-early", "", 60, false);
        r.w.borrow_mut().calendar_close = Some("13:00".into());
        started(&mut r).unwrap();
        assert_eq!(r.h.day_close, Some(13 * 3600));
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 44), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        decide(&mut r.h, 1, Side::Sell, 1, &inp(at(12, 55), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "no order from 12:55");
        decide(&mut r.h, 2, Side::Sell, 1, &inp(at(12, 54), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "a closing sell at 12:54");
        // A normal day: 12:45 is nothing special.
        let mut r = rig("win-normal");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 45), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // The calendar cannot be read: the stock run does not start (fail closed), and sends and reads nothing more.
        let mut r = rig_with("win-nocal", "", 60, false);
        r.w.borrow_mut().calendar_close = None;
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("market calendar is not readable") && e.contains("does not start"), "{e}");
        assert!(posts(&r).is_empty());
    }

    #[test]
    fn the_option_run_uses_the_window_and_the_calendar_of_the_day_too() {
        // 2026-09-21 is an early-close day in this fixture (13:00).
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().iter_mut().for_each(|(d, c)| {
            if d == "2026-09-21" {
                *c = "13:00".into();
            }
        });
        let (mut r, s) = orig_with("win-opt", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        r.clock.set(at(12, 45) / 1000);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 45), 700.0, 700.1));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("from 12:45"), "{}", refusal_text(&r));
        r.clock.set(at(12, 44) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at(12, 44) / 1000 - 2);
        decide(&mut r.h, 1, Side::Buy, 1, &inp(at(12, 44), 700.0, 700.1));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // The calendar has no entry for today: the run does not start.
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().retain(|(d, _)| d != "2026-09-21");
        let (_, s) = orig_with("win-opt-noday", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("not a trading day"), "today must be in the calendar");
    }

    #[test]
    fn flat_at_close_sells_our_position_between_15_45_and_15_55_and_the_default_leaves_it() {
        let at = |hh: i64, mm: i64, ss: i64| ny_ms("2026-09-21", hh, mm) + ss * 1000;
        let mut r = rig("flat-on");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 44, 59), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1, "before 15:45 nothing");
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        let p = posts(&r);
        assert_eq!(p.len(), 2, "{}", r.buf.text());
        let b: Value = serde_json::from_str(p[1].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap(), b["qty"].as_str().unwrap()), ("sell", "100.20", "day", "1"), "a limit at the bid");
        // Flat now: no second sell.
        r.h.poll(&inp(at(15, 47, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 2);
        // The default: the position stays.
        let mut r = rig("flat-off");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1);
        // After 15:55 nothing, and never after a stop.
        let mut r = rig("flat-late");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 55, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1);
        let mut r = rig("flat-stopped");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.stop(Stop::Until, &inp(at(15, 45, 0), 100.0, 100.1), None);
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1, "no order after a stop");
    }

    #[test]
    fn flat_at_close_sells_the_option_at_the_bid_in_the_closing_window() {
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        let mut r = orig("flat-opt");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.clock.set(at(15, 46) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at(15, 46) / 1000 - 2);
        r.h.poll(&inp(at(15, 46), 700.0, 700.1));
        let p = oposts(&r);
        assert_eq!(p.len(), 2, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), (OSYM, "sell", "10.00"));
    }

    #[test]
    fn a_task_has_the_full_session_by_default_and_a_shorter_window_needs_its_reason() {
        let env = parse_envelope(&envelope_text()).unwrap();
        // The committed file without its windows: every task then has the full session.
        let text: String = tasks_text().lines().filter(|l| !l.starts_with("latest_until") && !l.starts_with("window_reason")).map(|l| format!("{l}\n")).collect();
        let tasks = parse_order_tasks(&text).unwrap();
        assert!(tasks.iter().all(|t| t.latest_until.is_none() && t.latest() == "15:55" && !t.flat_at_close), "no latest_until: the envelope time, no flat at close");
        for t in &tasks {
            admit(t, &env, "2026-11-30").unwrap();
        }
        // The run argument is checked against the default too.
        let req = TaskRequest { name: "paper-spy-step-a", strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "15:55", instrument: Instrument::Stock, sleeve: "spy-a" };
        assert!(check_order_task(&req, &tasks, "2026-11-30").is_ok());
        assert!(check_order_task(&TaskRequest { until: "15:56", ..req }, &tasks, "2026-11-30").is_err());
        // An earlier end needs a window_reason.
        let base = tasks[0].clone();
        let short = OrderTask { latest_until: Some("11:55".into()), ..base.clone() };
        assert!(admit(&short, &env, "2026-11-30").unwrap_err().contains("needs a window_reason"));
        assert!(admit(&OrderTask { window_reason: Some("  ".into()), ..short.clone() }, &env, "2026-11-30").unwrap_err().contains("needs a window_reason"));
        assert!(admit(&OrderTask { window_reason: Some("the hypothesis trades the morning only".into()), ..short }, &env, "2026-11-30").is_ok());
        // The unknown keys stay refused; the new keys parse.
        assert!(parse_order_tasks(&tasks_text().replacen("poll_secs = 5", "poll_secs = 5\nflat_at_close = true\nwindow_reason = \"x\"", 1)).is_ok());
        assert!(parse_order_tasks(&tasks_text().replacen("poll_secs = 5", "poll_secs = 5\nnope = 1", 1)).is_err());
    }

    #[test]
    fn a_day_that_reached_the_cap_and_refused_the_next_order_is_risk_pass_with_a_cap_reached_line() {
        let e = report_env();
        // 5 orders and 5 cancels are 10 of 10. The next order was refused at the cap (the journal has it). No breach.
        let mut d = rep_data();
        d.orders = (1..=5).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        let journal = json!({"kind": "paper_refused", "reasons": ["10 orders today: the cap is 10 (cap reached)"]}).to_string();
        let r = evaluate_report(&d, "2026-09-21", &e, Some(&journal));
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l.contains("cap reached (10 of 10 orders a day)") && l.contains("not a breach")), "{:?}", r.lines);
        // It does not block the start of the next day.
        assert!(breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| panic!("asked for a file")).is_ok());
        // One cancel more is 11: a breach.
        d.orders.push(rep_order(6, OSYM, Side::Buy, 1, 0, 0.0, 10.4, 700));
        assert!(evaluate_report(&d, "2026-09-21", &e, None).verdict().starts_with("RISK BREACH"));
    }

    #[test]
    fn the_refusal_at_the_cap_stops_the_run_as_a_planned_stop() {
        let mut r = rig("cap-stop");
        r.w.borrow_mut().fill = false;
        r.h.orders_today = LIMITS.orders_per_day;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.h.stop_request().unwrap().contains("cap reached"), "{:?}", r.h.stop_request());
    }

    // ---- gate G3, cycle 2 of the window commit

    #[test]
    fn the_tenth_order_never_makes_eleven_and_the_day_is_cap_reached_not_a_breach() {
        // The probe: 4 orders that were cancelled at their TTL (8) and 1 filled buy (9). Before the fix a 10th order went, did not fill, and its own
        // TTL cancel made 11. Now the 10th is refused (its cancel would not fit), and the run stops as the planned stop "cap reached".
        let mut r = rig("cap-probe");
        r.w.borrow_mut().fill = false;
        for k in 0..4i64 {
            let t = T0 + k * 40_000;
            decide(&mut r.h, k as usize, Side::Buy, 1, &inp(t, 100.0, 100.1));
            r.h.poll(&inp(t + 31_000, 100.0, 100.1));
            r.h.poll(&inp(t + 33_000, 100.0, 100.1));
        }
        assert_eq!(r.h.orders_today, 8);
        r.w.borrow_mut().fill = true;
        decide(&mut r.h, 4, Side::Buy, 1, &inp(T0 + 200_000, 100.0, 100.1));
        assert_eq!((posts(&r).len(), r.h.orders_today), (5, 9));
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 5, Side::Sell, 1, &inp(T0 + 240_000, 100.0, 100.1));
        r.h.poll(&inp(T0 + 271_000, 100.0, 100.1));
        r.h.poll(&inp(T0 + 273_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 5, "no 10th order");
        assert!(r.h.orders_today <= LIMITS.orders_per_day, "{}", r.h.orders_today);
        assert!(r.h.stop_request().unwrap().contains("cap reached"), "{:?}", r.h.stop_request());
        // The same day in the report: 5 orders, 4 cancels (9) and a refusal at the cap: RISK PASS with "cap reached".
        let e = report_env();
        let mut d = rep_data();
        d.orders = (1..=4).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        d.orders.push(rep_order(5, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 500));
        d.positions = vec![(OSYM.into(), UNITS_PER_SHARE)];
        d.prices.option_close = vec![(OSYM.into(), "2026-09-21".into(), 10.4)];
        let journal = json!({"kind": "paper_refused", "reasons": ["9 orders today: the cap is 10 (cap reached)"]}).to_string();
        let rep = evaluate_report(&d, "2026-09-21", &e, Some(&journal));
        assert_eq!(rep.verdict(), "RISK PASS", "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("cap reached (9 of 10 orders a day)")), "{:?}", rep.lines);
        assert!(breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| panic!("asked for a file")).is_ok(), "it does not block the next start");
    }
