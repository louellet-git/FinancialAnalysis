use super::*;
use super::test_support::*;

    #[test]
    fn the_stop_markers_are_read_from_the_watchlists_and_a_bad_marker_fails_closed() {
        // 15:49:16 UTC on 2026-12-10 is 10:49:16 New York (EST).
        let v = json!([marker("Primary Watchlist", "2026-12-01T10:00:00Z"), marker("fa-stop-dcf-stocks-2026-12-10", "2026-12-10T15:49:16.5Z"), marker("fa-stop-account-2026-12-11", "2026-12-11T20:59:00Z")]);
        let m = parse_stop_markers(&v).unwrap();
        assert_eq!(m.iter().map(|x| (x.scope.as_str(), x.date.as_str(), x.second)).collect::<Vec<_>>(), vec![("dcf-stocks", "2026-12-10", 10 * 3600 + 49 * 60 + 16), ("account", "2026-12-11", 15 * 3600 + 59 * 60)], "another watchlist is not ours and is skipped");
        for bad in [json!({}), json!([marker("fa-stop-mystery-2026-12-10", "2026-12-10T15:49:16Z")]), json!([marker("fa-stop-dcf-stocks-2026-13-40", "2026-12-10T15:49:16Z")]), json!([marker("fa-stop-dcf-stocks-2026-12-10", "2026-12-11T15:49:16Z")]), json!([{"name": "fa-stop-dcf-stocks-2026-12-10"}]), json!([{"created_at": "2026-12-10T15:49:16Z"}])] {
            assert!(parse_stop_markers(&bad).is_err(), "{bad}");
        }
        assert_eq!(stop_marker_name("spy-a", "2026-12-10"), "fa-stop-spy-a-2026-12-10");
        // A sleeve is held by its own marker and by an account marker of the day, not by the marker of another sleeve or of another day.
        let held = |name: &str, sleeve: &str, day: &str| stop_mark_refusal(&parse_stop_markers(&json!([marker(name, "2026-12-10T15:49:16Z")])).unwrap(), sleeve, day).is_some();
        assert!(held("fa-stop-dcf-stocks-2026-12-10", "dcf-stocks", "2026-12-10"));
        assert!(held("fa-stop-account-2026-12-10", "spy-a", "2026-12-10") && held("fa-stop-account-2026-12-10", "spy-opt-b", "2026-12-10"));
        assert!(!held("fa-stop-spy-a-2026-12-10", "dcf-stocks", "2026-12-10"));
        assert!(!held("fa-stop-dcf-stocks-2026-12-10", "dcf-stocks", "2026-12-11"), "the next New York day starts clean");
    }

    #[test]
    fn the_committed_stops_file_has_the_stop_of_2026_12_10_and_a_bad_file_fails_closed() {
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(STOPS_FILE)).unwrap();
        let m = parse_stops_file(&committed).unwrap();
        assert_eq!(m, vec![StopMark { scope: "dcf-stocks".into(), date: "2026-12-10".into(), second: 11 * 3600 + 49 * 60, source: STOPS_FILE.into() }]);
        let row = |extra: &str, time: &str, sleeve: &str| format!("[[stop]]\ndate = \"2026-12-10\"\nsleeve = \"{sleeve}\"\ntime = \"{time}\"\nreason = \"r\"\nby_whom = \"louellet-git\"\n{extra}");
        assert_eq!(parse_stops_file(&row("", "09:35:07", "account")).unwrap()[0].second, 9 * 3600 + 35 * 60 + 7);
        assert!(parse_stops_file(&row("price = 1.0\n", "11:49", "dcf-stocks")).unwrap_err().contains("unknown field"));
        for (time, sleeve) in [("11:60", "dcf-stocks"), ("1149", "dcf-stocks"), ("11:49:5", "dcf-stocks"), ("11:49", "mystery")] {
            assert!(parse_stops_file(&row("", time, sleeve)).is_err(), "{time} {sleeve}");
        }
        assert!(parse_stops_file("[[stop]]\ndate = \"2026-12-10\"\nsleeve = \"spy-a\"\ntime = \"11:49\"\nreason = \" \"\nby_whom = \"louellet-git\"\n").is_err());
        assert_eq!(parse_stops_file("").unwrap(), vec![]);
    }

    #[test]
    fn a_marker_write_is_confirmed_by_a_read_a_used_name_counts_as_written_and_a_failed_write_is_tried_three_times() {
        let mut m = super::marker_mock::Markers::default();
        let call = |m: &mut super::marker_mock::Markers, method: Method, p: &str, b: Option<&str>| -> Result<Value, String> {
            let r = m.reply(method, p, b).unwrap();
            if (200..300).contains(&r.status) { Ok(serde_json::from_str(&r.body).unwrap()) } else { Err(format!("HTTP {}: {}", r.status, r.body)) }
        };
        write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "spy-a", "2026-09-21").unwrap();
        assert_eq!((m.posts, m.list.len()), (1, 1));
        // A second firing of the same day: the broker refuses the used name (HTTP 422); the list shows the marker: written.
        write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "spy-a", "2026-09-21").unwrap();
        assert_eq!((m.posts, m.list.len()), (2, 1));
        // The write fails each time: three tries, then an error (the run stays stopped and writes the ALERT line).
        m.post_fails = true;
        let e = write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "account", "2026-09-21").unwrap_err();
        assert_eq!(m.posts, 2 + STOP_MARKER_TRIES);
        assert!(e.contains("HTTP 500"), "{e}");
        assert!(stop_marker_alert("account", T0 / 1000, &e).starts_with("ALERT STOP MARKER NOT WRITTEN account 2026-09-21 10:13:20 New York: HTTP 500"));
    }

    #[test]
    fn a_sleeve_stop_in_one_container_holds_the_sleeve_in_a_fresh_container_and_writes_its_marker_on_the_paper_host() {
        // Invented: spy-a holds 1 SPY (close before 699). Container 1: SPY falls to 398, the daily loss stop of spy-a; the stop writes the marker.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("i2-c1", &w, Some("spy-a"));
        started(&mut a).unwrap();
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        assert!(a.h.stop_request().unwrap().contains("daily loss stop of sleeve spy-a"));
        a.h.stop(Stop::Broker, &inp(T0 + 5_000, 398.0, 398.1), None);
        assert_eq!(w.borrow().markers.list.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["fa-stop-spy-a-2026-09-21"]);
        assert!(a.log.borrow().iter().any(|q| q.method == Method::Post && q.url == "https://paper-api.alpaca.markets/v2/watchlists" && q.body.as_deref() == Some("{\"name\":\"fa-stop-spy-a-2026-09-21\"}")), "{:?}", a.log.borrow());
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_stop_marker"));
        // Container 2 (a new process, no journal, no peak file), the quotes back: the marker refuses the start; nothing is sent.
        let mut a2 = rig_on("i2-c2", &w, Some("spy-a"));
        let e = started(&mut a2).unwrap_err();
        assert!(e.contains("holds sleeve spy-a") && e.contains("fa-stop-spy-a-2026-09-21"), "{e}");
        assert!(a2.log.borrow().iter().all(|q| q.method == Method::Get), "{:?}", a2.log.borrow());
        // Another sleeve is not held by the marker of spy-a.
        assert!(started(&mut rig_on("i2-c2-dcf", &w, Some("dcf-stocks"))).is_ok());
        // The markers not readable: no start.
        w.borrow_mut().markers.get_fails = true;
        assert!(started(&mut rig_on("i2-c3", &w, Some("dcf-stocks"))).unwrap_err().contains("stop markers are not readable"));
        w.borrow_mut().markers.get_fails = false;
        // An account marker holds every sleeve.
        w.borrow_mut().markers.list = vec![("fa-stop-account-2026-09-21".into(), "2026-09-21T14:00:00Z".into())];
        for sl in KNOWN_SLEEVES {
            let e = started(&mut rig_on(&format!("i2-acct-{sl}"), &w, Some(sl))).unwrap_err();
            assert!(e.contains(&format!("a stop of account at 10:00:00 New York today (marker fa-stop-account-2026-09-21) holds sleeve {sl}")), "{e}");
        }
    }

    #[test]
    fn a_failed_marker_write_gives_the_alert_line_and_the_run_stays_stopped() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("i2-alert", &w, Some("spy-a"));
        started(&mut a).unwrap();
        w.borrow_mut().markers.post_fails = true;
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        a.h.stop(Stop::Broker, &inp(T0 + 5_000, 398.0, 398.1), None);
        assert_eq!(w.borrow().markers.posts, STOP_MARKER_TRIES);
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_alert" && v["alert"].as_str().unwrap().starts_with("ALERT STOP MARKER NOT WRITTEN spy-a 2026-09-21 10:13:25")), "{}", a.buf.text());
        assert!(a.h.stop_request().is_some() && a.h.stopped);
        let n = a.log.borrow().iter().filter(|q| q.url.ends_with("/v2/orders") && q.method == Method::Post).count();
        decide(&mut a.h, 0, Side::Buy, 1, &inp(T0 + 6_000, 699.0, 699.1));
        assert_eq!(a.log.borrow().iter().filter(|q| q.url.ends_with("/v2/orders") && q.method == Method::Post).count(), n, "no order after the stop");
    }

    #[test]
    fn the_marker_write_goes_to_the_paper_host_whatever_the_base_url_setting() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let var = crate::market::alpaca::TRADING_BASE_ENV;
        let old = std::env::var(var).ok();
        for (k, setting) in [("live", live_host()), ("lookalike", "https://paper-api.alpaca-markets.com".to_string())] {
            std::env::set_var(var, &setting);
            let mut r = rig(&format!("i2-env-{k}"));
            r.h.record_stop(ACCOUNT_SCOPE);
            let log = r.log.borrow();
            assert!(log.iter().any(|q| q.method == Method::Post && q.url.ends_with("/v2/watchlists")), "{log:?}");
            assert!(log.iter().all(|q| q.url.starts_with("https://paper-api.alpaca.markets/v2/") && !q.url.contains(&setting)), "{log:?}");
        }
        match old {
            Some(v) => std::env::set_var(var, v),
            None => std::env::remove_var(var),
        }
    }

    #[test]
    fn a_sleeve_stop_on_a_market_move_is_a_stop_of_that_sleeve_and_not_a_breach() {
        // Invented: an account of 10,000 USD; spy-a has 15% (1,500 USD) and holds 1 SPY bought at 700 on 09-18 (close 700); SPY closes at 650 on
        // 09-21: a daily loss of 50 USD, over 2% of 1,500 (30). No order on 09-21.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 10_000.0), ("2026-09-18".into(), 10_000.0)];
        d.equity = Some(9_950.0);
        d.last_equity = Some(10_000.0);
        let px = vec![("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 650.0)];
        d.prices = scorecard::Prices { spy_raw: px.clone(), spy_total: px, ..Default::default() };
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert_eq!(r.stops, vec!["sleeve spy-a: the daily loss 50.00 USD is over 2% of its value at the previous close 1500.00 USD".to_string()]);
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        // The start gate of the other sleeves passes on this date (no CLEARED file is asked for).
        let gate = breach_gate(&d, &report_env(), "spy-a", &["2026-09-21".to_string()], &mut |f| Err(format!("no file is read: {f}")));
        assert!(gate.is_ok(), "{gate:?}");
        // A fall of 10% at the previous close holds the next date: a buy of spy-a on 09-21 is an order after its stop. The close of 09-17 was 900
        // (a peak value of 1,700) and of 09-18 700 (1,500: 11.8% below the peak).
        let mut d2 = d.clone();
        d2.orders[0] = ReportOrder { cid: "fa-2026-09-17-spy-a-demo-SPY-0001".into(), date: "2026-09-17".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 4) };
        d2.orders.push(rep_order(2, "SPY", Side::Buy, 1, 0, 0.0, 650.0, 0));
        d2.history.insert(0, ("2026-09-16".into(), 10_000.0));
        let px = vec![("2026-09-17".to_string(), 900.0), ("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 700.0)];
        d2.prices = scorecard::Prices { spy_raw: px.clone(), spy_total: px, ..Default::default() };
        let r2 = evaluate_report(&d2, "2026-09-21", &report_env(), None);
        assert!(r2.breaches.iter().any(|b| b.starts_with("sleeve spy-a: order fa-2026-09-21-spy-a-demo-SPY-0002 on 2026-09-21 after its sleeve stop")), "{:?}", r2.breaches);
        assert!(r2.stops.iter().any(|x| x.contains("below its peak 1700.00")), "{:?}", r2.stops);
    }

    #[test]
    fn an_order_submitted_after_a_stop_of_its_day_is_a_breach_and_one_before_it_is_not() {
        // The order of rep_data is a buy of spy-opt-b at 10:13:20 New York on 2026-09-21.
        let base = rep_data();
        let after = |marks: Vec<StopMark>| {
            let mut d = base.clone();
            d.stop_marks = marks;
            evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.into_iter().filter(|b| b.contains("after the stop")).collect::<Vec<_>>()
        };
        let mark = |scope: &str, date: &str, second: i64| StopMark { scope: scope.into(), date: date.into(), second, source: "marker x".into() };
        assert_eq!(after(vec![mark("spy-opt-b", "2026-09-21", 10 * 3600)]), vec!["sleeve spy-opt-b: order fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001 submitted at 10:13:20 New York on 2026-09-21, after the stop of spy-opt-b at 10:00:00 (marker x): no order opens or adds after a stop on its day".to_string()]);
        assert_eq!(after(vec![mark("account", "2026-09-21", 10 * 3600)]).len(), 1, "an account stop holds every sleeve");
        assert!(after(vec![mark("spy-opt-b", "2026-09-21", 10 * 3600 + 13 * 60 + 21)]).is_empty(), "an order before the stop");
        assert!(after(vec![mark("spy-a", "2026-09-21", 10 * 3600)]).is_empty(), "the stop of another sleeve");
        assert!(after(vec![mark("spy-opt-b", "2026-09-18", 10 * 3600)]).is_empty(), "a stop of another day");
        // A sell (a close) after the stop is not a breach.
        let mut d = base.clone();
        d.orders.iter_mut().for_each(|o| o.side = Side::Sell);
        d.stop_marks = vec![mark("spy-opt-b", "2026-09-21", 10 * 3600)];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().all(|b| !b.contains("after the stop")));
    }

    #[test]
    fn the_report_of_2026_12_10_finds_the_vnom_order_after_the_stop_of_11_49() {
        // The order of firing C of 2026-12-10: submitted 18:49:16 UTC (13:49:16 New York). The stop of firing B: 11:49 (trading/algo/stops.toml).
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(STOPS_FILE)).unwrap();
        let t = crate::market::alpaca::parse_rfc3339("2026-12-10T18:49:16Z").unwrap();
        let mut d = ReportData { now_secs: t + 7_200, ..rep_data() };
        d.orders = vec![ReportOrder { cid: "fa-2026-12-10-dcf-stocks-targets-VNOM-0001".into(), date: "2026-12-10".into(), symbol: "VNOM".into(), submitted_secs: Some(t), ..rep_order(1, "VNOM", Side::Buy, 23, 23, 41.78, 41.82, 0) }];
        let without = evaluate_report(&d, "2026-12-10", &report_env(), None);
        assert!(without.breaches.iter().all(|b| !b.contains("after the stop")));
        d.stop_marks = parse_stops_file(&committed).unwrap();
        let r = evaluate_report(&d, "2026-12-10", &report_env(), None);
        assert!(r.breaches.contains(&"sleeve dcf-stocks: order fa-2026-12-10-dcf-stocks-targets-VNOM-0001 submitted at 13:49:16 New York on 2026-12-10, after the stop of dcf-stocks at 11:49:00 (trading/algo/stops.toml): no order opens or adds after a stop on its day".to_string()), "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l == "  stop of dcf-stocks on 2026-12-10 at 11:49:00 New York (trading/algo/stops.toml)"));
    }
