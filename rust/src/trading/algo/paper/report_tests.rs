use super::*;
use super::test_support::*;

    #[test]
    fn the_report_passes_a_clean_day_and_prints_the_pairs_and_the_spread_paid() {
        let journal = [
            json!({"kind": "paper_pair", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", "decision": {"bid": 10.0, "ask": 10.4}, "simulator": {"fill_price": 700.1}}).to_string(),
            json!({"kind": "paper_refused", "reasons": ["x"]}).to_string(),
        ]
        .join("\n");
        let r = evaluate_report(&rep_data(), "2026-09-21", &report_env(), Some(&journal));
        assert!(r.breaches.is_empty(), "{:?}", r.breaches);
        assert_eq!(r.verdict(), "RISK PASS");
        let text = r.lines.join("\n");
        assert!(text.contains("our orders 2 (filled 2") && text.contains("refused 1") && text.contains("simulator fill 700.1000") && text.contains("spread paid") && text.contains("indicative"), "{text}");
        // Without the journal: the broker fields only.
        let r = evaluate_report(&rep_data(), "2026-09-21", &report_env(), None);
        assert!(r.lines.join("\n").contains("broker fields only") && r.verdict() == "RISK PASS");
        // A date with no order passes too.
        assert_eq!(evaluate_report(&rep_data(), "2026-09-18", &report_env(), None).verdict(), "RISK PASS");
    }

    #[test]
    fn the_report_breaches_for_each_reason() {
        let e = report_env();
        let check = |d: ReportData, word: &str| {
            let r = evaluate_report(&d, "2026-09-21", &e, None);
            assert!(r.verdict().starts_with("RISK BREACH: ") && r.breaches.iter().any(|b| b.contains(word)), "{word}: {:?}", r.breaches);
        };
        let clean = rep_data;
        // More than 10 orders in a day.
        let mut d = clean();
        d.orders = (1..=11).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        check(d, "11 orders");
        // More than 6 orders inside 60 seconds.
        let mut d = clean();
        d.orders = (1..=7).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 5)).collect();
        check(d, "inside 60 seconds");
        // A market order, a gtc order, a put, another symbol, a quantity of 2.
        let mut d = clean();
        d.orders[0].kind = "market".into();
        check(d, "not limit");
        let mut d = clean();
        d.orders[0].tif = "gtc".into();
        check(d, "time in force");
        let mut d = clean();
        d.orders = vec![rep_order(1, "SPY261012P00700000", Side::Buy, 1, 0, 0.0, 10.4, 0)];
        check(d, "does not allow");
        let mut d = clean();
        d.orders = vec![rep_order(1, "QQQ", Side::Buy, 1, 0, 0.0, 10.4, 0)];
        check(d, "does not allow");
        let mut d = clean();
        d.orders[0].qty = 2;
        check(d, "quantity 2");
        // An order worth more than 5% of the sleeve capital: the sleeve has 5% of 1,002,000 USD = 50,100 USD, 5% of it is 2,505 USD; 60.00 x 100 = 6,000 USD.
        let mut d = clean();
        d.orders[0].limit = Some(60.0);
        check(d, "over 5%");
        // A short: a sell with no earlier buy.
        let mut d = clean();
        d.orders = vec![rep_order(1, OSYM, Side::Sell, 1, 1, 11.0, 11.0, 0)];
        check(d, "short position");
        // The daily loss: from 1,002,000 to 980,000 is 2.2%.
        let mut d = clean();
        d.equity = Some(980_000.0);
        check(d, "daily loss");
        // The sleeve stop: 10% below the peak.
        let mut d = clean();
        d.history = vec![("2026-09-18".into(), 1_200_000.0)];
        d.equity = Some(1_070_000.0);
        d.last_equity = Some(1_070_000.0);
        check(d, "sleeve stop");
        // An unreadable daily loss with orders.
        let mut d = clean();
        d.equity = None;
        check(d, "cannot be checked");
        // A notice, a position that no order of ours made, and our position that is gone.
        let mut d = clean();
        d.notices = vec!["2026-09-21".into()];
        check(d, "exercise or assignment");
        // A stock order in the option sleeve, an option order in the stock sleeve, an id of no sleeve, and a sleeve whose limits are not checkable.
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-spy-a-demo-SPYOPT-0001".into();
        check(d, "allows [\"stock\"]");
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-mystery-demo-SPY-0001".into();
        check(d, "no sleeve of the envelope");
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-dcf-stocks-demo-SPY-0001".into();
        check(d, "not an order day of 6 g");
        let mut d = clean();
        d.positions = vec![(OTHER_SYM.into(), UNITS_PER_SHARE)];
        check(d, "no order of ours made");
        let mut d = clean();
        d.orders.pop();
        check(d, "closed, exercised or assigned");
        // Several reasons are all in the last line.
        let mut d = clean();
        d.orders[0].kind = "market".into();
        d.notices = vec!["2026-09-21".into()];
        let v = evaluate_report(&d, "2026-09-21", &e, None).verdict();
        assert!(v.contains("not limit") && v.contains("exercise or assignment") && v.lines().count() == 1, "{v}");
    }

    #[test]
    fn the_gate_list_shows_each_date_and_the_record_finds_a_changed_verdict() {
        let e = report_env();
        // 09-18 has the first order; a notice on 09-21 is a breach.
        let mut d = rep_data();
        d.orders.push(ReportOrder { date: "2026-09-18".into(), cid: "fa-2026-09-18-demo-SPY-0001".into(), ..rep_order(1, "SPY", Side::Buy, 1, 0, 0.0, 700.0, 100) });
        d.history.push(("2026-09-18".into(), 1_000_000.0));
        let clean = gate_days(&d, &e, &mut |f| panic!("asked for {f}")).unwrap();
        assert_eq!(clean.iter().map(|x| (x.date.as_str(), x.verdict.as_str())).collect::<Vec<_>>(), [("2026-09-18", "PASS"), ("2026-09-19", "PASS"), ("2026-09-20", "PASS"), ("2026-09-21", "PASS")]);
        d.notices = vec!["2026-09-21".into()];
        let days = gate_days(&d, &e, &mut |_| Ok(false)).unwrap();
        assert!(days[3].blocks() && days[3].verdict == "BREACH" && days[3].why.contains("exercise or assignment") && !days[0].blocks(), "{days:?}");
        // The list and the gate of a start agree, with the CLEARED file and without it.
        for cleared in [false, true] {
            let days = gate_days(&d, &e, &mut |_| Ok(cleared)).unwrap();
            let gate = breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| Ok(cleared));
            assert_eq!(days.iter().any(GateDay::blocks), gate.is_err(), "cleared {cleared}");
        }
        assert!(gate_days(&d, &e, &mut |_| Err("git timed out".into())).is_err(), "fail closed");
        // The record: equal, a changed verdict, a missing row, a date that the gate does not look at, and a new date after the last row.
        let rec = |rows: &str| format!("# our own words\n{GATE_RECORD_HEADER}\n{rows}");
        assert!(gate_differences(&days, &rec("2026-09-18,PASS\n2026-09-19,PASS\n2026-09-20,PASS\n2026-09-21,BREACH\n")).unwrap().is_empty());
        assert!(gate_differences(&days, &rec("2026-09-18,PASS\n")).unwrap().is_empty(), "a later date is new");
        let diff = gate_differences(&days, &rec("2026-09-17,PASS\n2026-09-18,PASS\n2026-09-20,PASS\n2026-09-21,PASS\n")).unwrap();
        assert_eq!(diff.len(), 3, "{diff:?}");
        assert!(diff[0].starts_with("2026-09-17") && diff[1] == "2026-09-21: the record says PASS, the gate says BREACH" && diff[2].starts_with("2026-09-19"), "{diff:?}");
        for bad in ["", "date\n", "date,verdict\n", "date,verdict\nx,PASS\n", "date,verdict\n2026-09-18,PASS\n2026-09-18,PASS\n"] {
            assert!(gate_differences(&days, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_breach_blocks_the_start_until_the_cleared_file_is_on_main_and_an_unreadable_file_blocks_too() {
        let e = report_env();
        let mut d = rep_data();
        d.notices = vec!["2026-09-21".into()];
        let dates = scan_dates(&d);
        assert_eq!(dates.last().unwrap(), "2026-09-21");
        assert_eq!(dates[0], "2026-09-21", "the scan starts at the first order of ours (today in this data)");
        // A clean account: the file is never asked for.
        assert!(breach_gate(&rep_data(), &e, "spy-a", &scan_dates(&rep_data()), &mut |_| panic!("asked for a file")).is_ok());
        // A breach and no file: refused, and the text names the file.
        let mut asked = vec![];
        let err = breach_gate(&d, &e, "spy-a", &dates, &mut |f| {
            asked.push(f.to_string());
            Ok(false)
        })
        .unwrap_err();
        assert!(err.starts_with("RISK BREACH: ") && err.contains("trading/algo/CLEARED-2026-09-21") && err.contains("Quality and Risk"), "{err}");
        assert!(asked.iter().all(|f| f.starts_with("trading/algo/CLEARED-")));
        // The file is on main for each breaching date: the start may go.
        assert!(breach_gate(&d, &e, "spy-a", &dates, &mut |_| Ok(true)).is_ok());
        // A file that cannot be read: refused (fail closed).
        assert!(breach_gate(&d, &e, "spy-a", &dates, &mut |_| Err("git timed out".into())).unwrap_err().contains("git timed out"));
        // A breach does not age: one of 6, 10 and 40 days ago blocks the start too, until its own CLEARED file is on main.
        for (days_ago, date) in [(6, "2026-09-15"), (10, "2026-09-11"), (40, "2026-08-12")] {
            let mut old = rep_data();
            old.orders = (1..=11).map(|n| ReportOrder { date: date.into(), cid: format!("fa-{date}-demo-SPY-{n:04}"), ..rep_order(n, "SPY", Side::Buy, 1, 0, 0.0, 700.0, n as i64 * 100) }).collect();
            old.history.push((date.to_string(), 1_000_000.0));
            let dates = scan_dates(&old);
            assert_eq!(dates[0], date, "{days_ago} days ago: the scan starts at the first order");
            assert_eq!(dates.len(), days_ago + 1);
            let e1 = breach_gate(&old, &e, "spy-a", &dates, &mut |_| Ok(false)).unwrap_err();
            assert!(e1.contains(&format!("CLEARED-{date}")), "{days_ago} days ago: {e1}");
            // The file of another date does not clear it; its own file does.
            assert!(breach_gate(&old, &e, "spy-a", &dates, &mut |f| Ok(f != format!("trading/algo/CLEARED-{date}"))).is_err(), "{days_ago} days ago: the file of another date");
            assert!(breach_gate(&old, &e, "spy-a", &dates, &mut |f| Ok(f == format!("trading/algo/CLEARED-{date}"))).is_ok(), "{days_ago} days ago: its own file clears it");
        }
    }

    #[test]
    fn the_report_data_is_read_with_get_requests_only_and_our_orders_are_found() {
        struct Rec(Rc<RefCell<Vec<(Method, String)>>>);
        impl Transport for Rec {
            fn send(&mut self, m: Method, u: &str, _b: Option<&str>) -> Result<Reply, String> {
                self.0.borrow_mut().push((m, u.to_string()));
                let p = u.strip_prefix(PAPER_HOST).unwrap();
                let body = if p == "/v2/account" {
                    json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000", "cash": "90000", "last_equity": "100200"})
                } else if p.starts_with("/v2/account/portfolio") {
                    json!({"timestamp": [1_790_000_000 - 86_400 * 3], "equity": [100_200.0]})
                } else if p.starts_with("/v2/orders") {
                    json!([{"client_order_id": "fa-2026-09-21-demo-SPYOPT-0001", "symbol": OSYM, "side": "buy", "status": "filled", "type": "limit", "time_in_force": "day", "qty": "1", "filled_qty": "1", "filled_avg_price": "10.4", "limit_price": "10.4", "submitted_at": "2026-09-21T14:13:20Z"},
                           {"client_order_id": "someone-else", "symbol": "AAPL", "side": "buy", "status": "filled"}])
                } else {
                    json!([])
                };
                Ok(Reply { status: 200, body: body.to_string() })
            }
        }
        let calls = Rc::new(RefCell::new(vec![]));
        let mut t = GetOnly(Box::new(Rec(calls.clone())));
        let mut get = |path: &str| -> Result<Value, String> { serde_json::from_str(&t.send(Method::Get, &paper_url(path)?, None)?.body).map_err(|e| e.to_string()) };
        let d = fetch_report_data(&mut get, T0 / 1000).unwrap();
        assert_eq!((d.orders.len(), d.orders[0].symbol.as_str(), d.last_equity, d.history.len()), (1, OSYM, Some(100_200.0), 1), "{d:?}");
        assert!(d.prices.spy_raw.is_empty());
        assert!(calls.borrow().iter().all(|(m, _)| *m == Method::Get));
        assert!(parse_report_orders(&Value::Array(vec![json!({"client_order_id": "x"}); MAX_ORDER_LIST])).is_err(), "a full page may be cut");
    }

    #[test]
    fn the_client_id_carries_the_sleeve_and_the_old_id_of_step_a_still_counts() {
        let mut r = orig("b-sleeve-id");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let b: Value = serde_json::from_str(oposts(&r)[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["client_order_id"], "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001");
        // The ids of the code: the old form (the sleeve spy-a) and the form with the sleeve are ours; another sleeve, strategy or tag is not.
        assert!(is_our_id("fa-2026-09-21-demo-SPY-0003", "demo", "SPY"), "the old id of step A");
        assert!(is_our_id("fa-2026-09-21-spy-a-demo-SPY-0003", "demo", "SPY"));
        assert!(is_our_id("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0003", "demo", "SPYOPT"));
        assert!(!is_our_id("fa-2026-09-21-spy-opt-b-demo-SPY-0003", "demo", "SPY"), "the sleeve of the option tag is not the stock sleeve");
        assert!(!is_our_id("fa-2026-09-21-dcf-stocks-demo-SPY-0003", "demo", "SPY"));
        assert!(!is_our_id("fa-2026-09-21-spy-a-other-SPY-0003", "demo", "SPY"));
        assert_eq!((sleeve_for(Instrument::Stock), sleeve_for(Instrument::Option)), ("spy-a", "spy-opt-b"));
        // A step A run with the sleeve counts today's orders of the old id: the cap of 10 holds across the two forms.
        let w = world();
        for n in 1..=5 {
            w.borrow_mut().orders.push(Ord1 { id: format!("o-{n}"), cid: format!("fa-2026-09-21-demo-SPY-{n:04}"), side: "buy".into(), qty: 1, limit: "100.00".into(), status: "canceled".into() });
        }
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp("a-sleeve-old"));
        let mut h = PaperHook::new(Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]), "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 600).with_sleeve(SLEEVE_STOCK);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(log.borrow().iter().all(|q| q.method != Method::Post), "the 11th order of the day is refused");
        assert!(buf.text().contains("10 orders today"));
    }

    #[test]
    fn the_report_names_the_sleeve_of_each_id_and_prints_the_scorecard_and_the_reads() {
        let e = report_env();
        for (cid, want) in [("fa-2026-09-21-demo-SPY-0001", Some("spy-a")), ("fa-2026-09-21-spy-a-demo-SPY-0001", Some("spy-a")), ("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", Some("spy-opt-b")), ("fa-2026-09-21-dcf-stocks-x-0001", Some("dcf-stocks")), ("fa-2026-09-21-who-0001", None), ("x", None)] {
            assert_eq!(sleeve_of_cid(cid, &e).as_deref(), want, "{cid}");
        }
        let mut d = rep_data();
        let day = |k: i64| crate::trading::calendar::iso(crate::trading::calendar::parse_iso("2026-09-21").unwrap() + k as i32);
        d.prices = scorecard::Prices { spy_raw: vec![(day(0), 700.0)], spy_total: vec![(day(0), 700.0)], option_close: vec![(OSYM.to_string(), day(0), 10.0)], stock_close: vec![] };
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        let t = r.lines.join("\n");
        // The option sleeve: bought at 10.40, sold at 11.00 on the same day: closed, 60 USD up on 5,000 USD (5% of the account: the start equity is the history point 1,002,000 -> 50,100).
        assert!(t.contains("scorecard spy-opt-b: start 2026-09-21, start capital 50100.00 USD, 1 market days, 2 fills, 1 closed trades") && t.contains("trading days since the start 1, closed trades 1") && t.contains("safety read not due") && t.contains("decision read not due"), "{t}");
        assert!(t.contains("scorecard spy-a: no fill yet") && t.contains("sleeves with a record so far: 1") && t.contains("SPY total return"), "{t}");
        assert!(t.contains("sleeve spy-opt-b: 2 order(s)"), "{t}");
    }

    #[test]
    fn the_report_breaches_when_a_call_is_held_at_the_end_of_a_day_inside_its_close_window() {
        let e = report_env();
        // The call SPY261012C00700000 expires on Monday 2026-10-12: T = Friday 10-09, T-1 = Thursday 10-08.
        let cal = option::MarketCalendar::parse(&serde_json::Value::Array(plain_calendar().iter().map(|(d, c)| json!({"date": d, "close": c})).collect())).unwrap();
        let buy = ReportOrder { date: "2026-10-01".into(), cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, -86_400 * 20) };
        let mut d = rep_data();
        d.orders = vec![buy.clone()];
        d.calendar = cal.clone();
        let has = |d: &ReportData, date: &str| evaluate_report(d, date, &e, None).breaches.iter().any(|b| b.starts_with("6 e: the call SPY261012C00700000 is still held at the end of"));
        assert!(!has(&d, "2026-10-07"), "the day before T-1: not in the window");
        assert!(has(&d, "2026-10-08") && has(&d, "2026-10-09") && has(&d, "2026-10-11"), "from T-1 on, while the call is held");
        let b = evaluate_report(&d, "2026-10-08", &e, None).breaches.into_iter().find(|b| b.starts_with("6 e:")).unwrap();
        assert!(b.contains("is still held at the end of 2026-10-08, inside its close window (expiry 2026-10-12): close it before the expiry") && b.contains("2026-10-08 14:30"), "{b}");
        // Closed on T-1 (a sell with the date of T-1): no breach on that date; the day before is not a case either.
        let sell = ReportOrder { date: "2026-10-08".into(), cid: "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0000".into(), ..rep_order(2, OSYM, Side::Sell, 1, 1, 12.0, 12.0, 0) };
        let mut closed = d.clone();
        closed.orders.push(sell);
        assert!(!has(&closed, "2026-10-08") && !has(&closed, "2026-10-09"));
        // The expiry event on the expiry day takes the call out of the ledger: held until 10-11, gone at the end of 10-12.
        let mut expired = d.clone();
        expired.events = vec![OptEvent { kind: "OPEXP".into(), date: "2026-10-12".into(), symbol: OSYM.into(), qty: 1 }];
        assert!(has(&expired, "2026-10-11") && !has(&expired, "2026-10-12"));
        // A call of another sleeve (the old id of step A has no call) and a stock position are not a case; no call held: none.
        let mut none = rep_data();
        none.calendar = cal;
        assert!(!has(&none, "2026-10-09"));
        // The calendar was not read: the window starts 7 days before the expiry (fail closed), and the text says so.
        let mut nocal = d.clone();
        nocal.calendar = Default::default();
        assert!(!has(&nocal, "2026-10-04") && has(&nocal, "2026-10-05"));
        assert!(evaluate_report(&nocal, "2026-10-05", &e, None).breaches.iter().any(|b| b.contains("calendar was not read")));
        // The held call at the end of the date is known for a past date, not only for today: the function reads the ledger up to the date.
        assert_eq!(held_options_at_end(&d, SLEEVE_OPTION, "2026-10-05"), vec![(OSYM.to_string(), UNITS_PER_SHARE)]);
        assert!(held_options_at_end(&d, SLEEVE_OPTION, "2026-09-30").is_empty());
    }

    #[test]
    fn the_5_pct_limit_of_a_past_order_day_uses_the_close_before_the_day_not_the_close_of_the_day() {
        // Invented, the form of 2026-12-08: the run sizes each dcf buy at 5% of 20% of `last_equity` (the close before the order day). The close of
        // the order day comes after the orders: a report of that date on a later day must not measure the orders against it (a false breach).
        let on = |n: usize, qty: i64, limit: f64| ReportOrder { cid: format!("fa-2027-03-22-dcf-stocks-targets-T{n}-{n:04}"), date: "2027-03-22".into(), status: "filled".into(), filled_units: qty * UNITS_PER_SHARE, ..rep_order(n, &format!("T{n}"), Side::Buy, qty, qty, limit, limit, 120 * n as i64) };
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 10, 0) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.history = vec![("2027-03-19".into(), 100_000.0), ("2027-03-22".into(), 99_990.0)];
        let over = |d: &ReportData| evaluate_report(d, "2027-03-22", &report_env(), None).breaches.into_iter().filter(|b| b.contains("over 5% of the sleeve capital")).collect::<Vec<_>>();
        // 10 x 100.00 = 1000.00 USD = 5% of 20% of 100000 (the close of 03-19): no breach, also after the close of 03-22 (99990: 999.90 USD) is known.
        d.orders = vec![on(1, 10, 100.0)];
        assert!(over(&d).is_empty(), "{:?}", over(&d));
        // The same report on the order day itself, before its close is in the history: the same answer.
        let mut today = d.clone();
        today.history.pop();
        today.now_secs = ny_ms("2027-03-22", 15, 0) / 1000;
        assert!(over(&today).is_empty(), "{:?}", over(&today));
        // One cent above the limit of the close before the day: a BREACH, measured against 20000.00 USD.
        d.orders = vec![on(2, 10, 100.001)];
        assert!(over(&d).iter().any(|b| b.contains("the sleeve capital 20000.00 USD")), "{:?}", over(&d));
        // No point before the date: the capital of the day (the point of the date), as before.
        d.history = vec![("2027-03-22".into(), 99_990.0)];
        d.orders = vec![on(1, 10, 100.0)];
        assert!(over(&d).iter().any(|b| b.contains("the sleeve capital 19998.00 USD")), "{:?}", over(&d));
    }

    #[test]
    fn the_report_shows_a_targets_file_that_no_run_used_once_and_scores_the_used_file() {
        // Invented: the file of 2027-03-19 (CCC) had no order and the file of 2027-03-22 (AAA) replaced it on its next market day.
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-19".into(), vec!["CCC".into()]), ("2027-03-22".into(), vec!["AAA".into()])];
        d.history = vec![("2027-03-19".into(), 100_000.0), ("2027-03-22".into(), 100_000.0)];
        d.orders = vec![ReportOrder { cid: "fa-2027-03-22-dcf-stocks-targets-AAA-0001".into(), date: "2027-03-22".into(), ..rep_order(1, "AAA", Side::Buy, 1, 1, 100.0, 100.0, 0) }];
        d.prices.spy_total = vec![("2027-03-19".into(), 700.0), ("2027-03-22".into(), 700.0), ("2027-03-23".into(), 700.0)];
        let text = |d: &ReportData, date: &str| evaluate_report(d, date, &report_env(), None).lines.join("\n");
        let l = text(&d, "2027-03-23");
        assert!(l.contains("the targets file of 2027-03-19 was not used (no order of the rule; the file of 2027-03-22 replaced it)"), "{l}");
        assert!(l.contains("dcf-stocks first build 2027-03-22, day 0 (2027-03-22): 0 name(s) not filled"), "{l}");
        assert!(!l.contains("build 2027-03-19") && !l.contains("(CCC)") && !l.contains("rebalance 2027-03-22, day"), "{l}");
        // Before the first build of the order task there is no scorecard.
        let l = text(&d, "2027-03-19");
        assert!(l.contains("the first build of the order task is 2027-03-22, after this date: no scorecard") && !l.contains("first build 2027-03-19"), "{l}");
        // Fail closed: another first build than the one of the order task, or a date that is not known, gives no scorecard and says why.
        d.first_build_date = None;
        assert!(text(&d, "2027-03-23").contains("NO SCORECARD: the first build of the report is 2027-03-22, and first_build_date of the order task is not set"));
        d.first_build_date = Some("2027-03-19".into());
        let l = text(&d, "2027-03-23");
        assert!(l.contains("NO SCORECARD: the first build of the report is 2027-03-22, and first_build_date of the order task is 2027-03-19") && !l.contains("first build 2027-03-22, day 0"), "{l}");
        // With no newer file on or before the date, the file stays: its names are not filled.
        let l = text(&d, "2027-03-19");
        assert!(l.contains("first build 2027-03-19, day 0 (2027-03-19): 1 name(s) not filled (CCC)") && !l.contains("was not used"), "{l}");
    }

    #[test]
    fn a_targets_file_with_an_order_of_its_own_or_replaced_after_its_order_days_is_used() {
        use crate::trading::algo::targets::used_targets;
        let f = |d: &str| (d.to_string(), vec!["AAA".to_string()]);
        let files = [f("2027-03-22"), f("2027-05-20")];
        // No order at all, but the next file is two months later: the build was missed, so it stays.
        assert_eq!(used_targets(&files, &[], "2027-05-20").0.len(), 2);
        // An order of the file before the newer file.
        let near = [f("2027-03-22"), f("2027-03-24")];
        assert_eq!(used_targets(&near, &["2027-03-23".into()], "2027-03-24").0.len(), 2);
        // An order on the date of the newer file belongs to the newer file.
        assert_eq!(used_targets(&near, &["2027-03-24".into()], "2027-03-24").1, vec![("2027-03-22".to_string(), "2027-03-24".to_string())]);
    }

    #[test]
    fn the_report_applies_the_cap_of_a_persons_close_of_the_run_on_an_order_day() {
        // Invented: the targets of 2027-03-22; on the extra day 2027-03-23 one name is left (the cap of the rule is 2 x 1 + 4 = 6). The rule buys
        // BBB once, and a person closes 7 names (`fa algo close --all`): 8 orders, inside max(6, 10) = 10 of the run (`dcf_person_cap`).
        let on = |n: usize, sym: &str, date: &str, t: i64, status: &str| ReportOrder { cid: format!("fa-{date}-dcf-stocks-targets-{sym}-{n:04}"), date: date.into(), status: status.into(), ..rep_order(n, sym, Side::Buy, 1, 0, 0.0, 100.0, t) };
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.history.push(("2027-03-22".into(), 1_000_000.0));
        let mut fill = on(1, "AAA", "2027-03-22", 120, "filled");
        fill.filled_units = UNITS_PER_SHARE;
        d.orders = vec![fill, on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "BBB", "2027-03-23", 86_400, "canceled")];
        assert_eq!(dcf_cap_of_day(&d, "2027-03-23"), Ok(6));
        let close = |n: usize, sym: &str| ReportOrder { cid: format!("fa-2027-03-23-dcf-stocks-close-{sym}-{n:04}"), date: "2027-03-23".into(), side: Side::Sell, ..on(n, sym, "2027-03-23", 86_400 + 120 * n as i64, "filled") };
        let base = d.orders.clone();
        d.orders = base.clone();
        d.orders.extend((4..11).map(|k| close(k, &format!("C{k}"))));
        let caps = |d: &ReportData| evaluate_report(d, "2027-03-23", &report_env(), None).breaches.into_iter().filter(|b| b.contains("the cap is") || b.contains("the cap of the order day")).collect::<Vec<_>>();
        assert!(caps(&d).is_empty(), "{:?}", caps(&d));
        assert_eq!(dcf_person_cap(Some(6)), 10);
        assert_eq!(dcf_person_cap(None), 10);
        assert_eq!(dcf_person_cap(Some(44)), 44);
        // Above the cap of the person's close: a BREACH (10 closes + the rule order and its cancel = 12 > 10).
        d.orders = base.clone();
        d.orders.extend((4..14).map(|k| close(k, &format!("C{k}"))));
        assert!(caps(&d).iter().any(|b| b.contains("the cap is 10")), "{:?}", caps(&d));
        // The orders of the rule alone stay inside the cap of the rule (6), also on a day with a close.
        d.orders = base;
        d.orders.extend((20..24).map(|k| on(k, "BBB", "2027-03-23", 86_400 + 60 * k as i64, "canceled")));
        d.orders.push(close(30, "C30"));
        assert!(caps(&d).iter().any(|b| b.contains("the cap of the order day is 6")), "{:?}", caps(&d));
    }

    #[test]
    fn the_report_uses_the_6g_cap_for_dcf_stocks_and_no_new_order_on_another_day() {
        // Invented: a targets file of 2027-03-22. 6 g: n = the names whose target is not the held position: on the order day, the names with an order
        // of the rule (gate cycle 1). AAA, BBB and CCC got orders: the cap is 2 x 3 + 4 = 10.
        let on = |n: usize, sym: &str, date: &str, t: i64, status: &str| ReportOrder { cid: format!("fa-{date}-dcf-stocks-targets-{sym}-{n:04}"), date: date.into(), status: status.into(), ..rep_order(n, sym, Side::Buy, 1, 0, 0.0, 100.0, t) };
        let o = |n: usize, date: &str, t: i64, status: &str| on(n, "AAA", date, t, status);
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.orders = vec![on(1, "AAA", "2027-03-22", 120, "canceled"), on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "CCC", "2027-03-22", 360, "canceled")];
        d.positions = vec![];
        d.history.push(("2027-03-22".into(), 1_000_000.0));
        let r = evaluate_report(&d, "2027-03-22", &report_env(), None);
        assert!(r.breaches.iter().all(|b| !b.contains("the cap is") && !b.contains("not an order day")), "{:?}", r.breaches);
        // A 20-name file with 18 names at target: 2 names got orders: the cap is 2 x 2 + 4 = 8, not 2 x 20 + 4 (the names of the file).
        d.orders = vec![on(1, "AAA", "2027-03-22", 120, "canceled"), on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "AAA", "2027-03-22", 360, "canceled"), on(4, "BBB", "2027-03-22", 480, "canceled"), on(5, "AAA", "2027-03-22", 600, "canceled")];
        assert!(evaluate_report(&d, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("the cap is 8")), "{:?}", evaluate_report(&d, "2027-03-22", &report_env(), None).breaches);
        // An extra day: n = the names of the order day not filled before it (the run counts the same, `dcf_remaining`).
        let mut fill = on(1, "AAA", "2027-03-22", 120, "filled");
        fill.filled_units = UNITS_PER_SHARE;
        let rest = vec![fill, on(2, "BBB", "2027-03-22", 240, "canceled")];
        assert_eq!(dcf_remaining(&rest, "2027-03-22", "2027-03-23").into_iter().collect::<Vec<_>>(), vec![("BBB".to_string(), (Side::Buy, UNITS_PER_SHARE))]);
        d.orders = rest;
        assert_eq!(dcf_cap_of_day(&d, "2027-03-23"), Ok(6), "1 name left: 2 x 1 + 4");
        // Another day (the 5th market day): an order of the rule is a BREACH; a close by a person is not.
        let mut d2 = rep_data();
        d2.now_secs = ny_ms("2027-03-29", 16, 30) / 1000;
        d2.targets = d.targets.clone();
        d2.orders = vec![o(1, "2027-03-29", 60, "canceled")];
        assert!(evaluate_report(&d2, "2027-03-29", &report_env(), None).breaches.iter().any(|b| b.contains("not an order day")));
        d2.orders = vec![ReportOrder { cid: "fa-2027-03-29-dcf-stocks-close-AAA-0001".into(), side: Side::Sell, ..o(1, "2027-03-29", 60, "canceled") }];
        assert!(evaluate_report(&d2, "2027-03-29", &report_env(), None).breaches.iter().all(|b| !b.contains("not an order day")));
        // The one market order of the controls: the sell of a part below one share, with its id; another market order is a BREACH.
        let mut d3 = d.clone();
        d3.orders = vec![ReportOrder { cid: "fa-2027-03-22-dcf-stocks-mpart-AAA-0001".into(), side: Side::Sell, kind: "market".into(), qty_units: 4_567, limit: None, ..o(1, "2027-03-22", 60, "filled") }];
        assert!(evaluate_report(&d3, "2027-03-22", &report_env(), None).breaches.iter().all(|b| !b.contains("has the type")), "a market part is allowed");
        d3.orders[0].qty_units = UNITS_PER_SHARE;
        assert!(evaluate_report(&d3, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("has the type 'market'")));
        // One order a name a day; the exception: a fractional order that the broker rejected and the whole-share order of the same name.
        let mut d4 = d.clone();
        d4.orders = vec![o(1, "2027-03-22", 60, "filled"), o(2, "2027-03-22", 120, "filled")];
        assert!(evaluate_report(&d4, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("2 orders for AAA")));
        d4.orders[0].status = "rejected".into();
        d4.orders[0].qty_units = 99_950;
        assert!(evaluate_report(&d4, "2027-03-22", &report_env(), None).breaches.iter().all(|b| !b.contains("orders for AAA")), "the rejected fractional order and its whole-share order");
    }
