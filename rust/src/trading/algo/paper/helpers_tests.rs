use super::*;
use super::test_support::*;

    // ---- the clock gate

    #[test]
    fn the_market_clock_gate_open_closed_and_failed() {
        let mk = |open: bool| {
            let r = rig_with("clock", "", 60, false);
            r.w.borrow_mut().clock_open = open;
            (Mock { log: r.log.clone(), w: r.w.clone() }, r)
        };
        let (mut t, r) = mk(true);
        assert_eq!(market_gate(&mut t).unwrap(), None);
        assert_eq!(r.log.borrow().len(), 1);
        assert_eq!(r.log.borrow()[0].url, "https://paper-api.alpaca.markets/v2/clock");
        assert_eq!(r.log.borrow()[0].method, Method::Get);
        let (mut t, _r) = mk(false);
        assert_eq!(market_gate(&mut t).unwrap().unwrap(), "market closed (Alpaca clock): next open 2026-09-22T09:30:00-04:00");
        // A failing call, an HTTP error and a reply with no is_open all refuse (fail closed).
        let (mut t, r) = mk(true);
        r.w.borrow_mut().fail_all = true;
        assert!(market_gate(&mut t).unwrap_err().contains("clock call failed"));
        struct Fixed(u16, &'static str);
        impl Transport for Fixed {
            fn send(&mut self, _m: Method, _u: &str, _b: Option<&str>) -> Result<Reply, String> {
                Ok(Reply { status: self.0, body: self.1.into() })
            }
        }
        assert!(market_gate(&mut Fixed(401, "{}")).unwrap_err().contains("HTTP 401"));
        assert!(market_gate(&mut Fixed(200, "{\"next_open\": \"x\"}")).unwrap_err().contains("no is_open"));
        assert!(market_gate(&mut Fixed(200, "not json")).is_err());
    }

    #[test]
    fn the_journal_tee_takes_out_a_key_and_an_account_number_itself() {
        let (inner, out) = (Buf::default(), Buf::default());
        let mut tee = JournalTee::new(Box::new(inner.clone()), Box::new(out.clone()), vec![KEY.into(), SECRET.into()]);
        // A line that arrives in two writes, and a second line in the same write as the end of the first.
        write!(tee, "{{\"a\":\"{KEY}\",\"account_number\":\"{ACCOUNT_NUMBER}\",").unwrap();
        write!(tee, "\"b\":\"{SECRET}\"}}\n{{\"c\":1}}\n").unwrap();
        tee.flush().unwrap();
        let printed = out.text();
        assert_eq!(printed.lines().count(), 2, "{printed}");
        assert!(printed.lines().all(|l| l.starts_with(JOURNAL_PREFIX)));
        for secret in [KEY, SECRET, ACCOUNT_NUMBER] {
            assert!(!printed.contains(secret), "{secret} leaked: {printed}");
        }
        assert!(printed.contains("\"account_number\":\"***\""), "{printed}");
        // The inner journal keeps the line as it was written.
        assert!(inner.text().contains(KEY) && inner.text().contains(ACCOUNT_NUMBER));
    }

    // ---- the kill file on main

    #[test]
    fn the_committed_kill_file_refuses_an_order_and_stops_a_run_at_its_next_input() {
        struct Once;
        impl Strategy for Once {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 + 1000 { vec![Intent { side: Side::Buy, qty: 1, limit: None }] } else { vec![] }
            }
        }
        let mut r = rig_with("kill-main", "", 60, false);
        r.w.borrow_mut().fill = false; // the entry stays open
        started(&mut r).unwrap();
        let kill = r.dir.join("repo").join("trading").join("algo").join("KILL");
        std::fs::create_dir_all(kill.parent().unwrap()).unwrap();
        let (w, log, buf) = (r.w.clone(), r.log.clone(), r.buf.clone());
        let hook = r.h.with_kill_file(kill.clone());
        let cfg = Config { max_pos: 1, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: r.dir.join("STOP"), kill_file: Some(kill.clone()), feed: "test".into() };
        let mut e = Engine::new(cfg, Once, None).with_hook(Box::new(hook));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1000, 100.0, 100.1)), "the entry is sent");
        assert_eq!(log.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        std::fs::write(&kill, "stop").unwrap();
        assert!(!e.on_input(&inp(T0 + 2000, 100.0, 100.1)), "the run stops at its next input");
        let s = e.finish();
        std::fs::remove_file(&kill).unwrap();
        assert_eq!(s.stop.label(), "kill file");
        assert!(log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")), "our open order is cancelled");
        assert_eq!(log.borrow().iter().filter(|q| q.method == Method::Post).count(), 1, "no new order after the kill file");
        assert_eq!(w.borrow().orders[0].status, "canceled");
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["reason"] == "kill file"));
        // The hook alone refuses an order while the file exists.
        let mut r = rig_with("kill-main-hook", "", 60, false);
        let kill = r.dir.join("KILL");
        started(&mut r).unwrap();
        let (log, buf) = (r.log.clone(), r.buf.clone());
        let mut h = r.h.with_kill_file(kill.clone());
        std::fs::write(&kill, "stop").unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(log.borrow().iter().all(|q| q.method != Method::Post));
        assert!(buf.text().contains("the kill file") && buf.text().contains("KILL"));
    }

    // ---- the log of the firing on stdout

    #[test]
    fn each_journal_line_is_also_printed_with_the_prefix_and_without_a_key_or_an_account_number() {
        let (w, log, buf, out, dir) = (world(), Rc::new(RefCell::new(vec![])), Buf::default(), Buf::default(), tmp("tee"));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let sink = JournalTee::new(Box::new(buf.clone()), Box::new(out.clone()), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(sink), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        // A failed send whose error text holds a key and an account number: it is taken out of the printed line.
        w.borrow_mut().post_override = Some(Ok((403, format!("{{\"message\":\"no\",\"account_number\":\"{ACCOUNT_NUMBER}\",\"key\":\"{KEY}\"}}"))));
        decide(&mut h, 1, Side::Sell, 1, &inp(T0 + 2000, 100.2, 100.3));
        h.stop(Stop::Until, &inp(T0 + 3000, 100.2, 100.3), None);
        h.finish();
        let printed = out.text();
        let lines: Vec<&str> = printed.lines().collect();
        assert!(lines.len() >= 6, "{printed}");
        assert!(lines.iter().all(|l| l.starts_with("JOURNAL {")), "{printed}");
        for kind in ["paper_start", "paper_intent", "paper_order", "paper_error", "paper_stop", "paper_end"] {
            assert!(lines.iter().any(|l| l.contains(&format!("\"kind\":\"{kind}\""))), "{kind} was not printed: {printed}");
        }
        for secret in [ACCOUNT_NUMBER, KEY, SECRET] {
            assert!(!printed.contains(secret), "{secret} leaked to stdout");
        }
        // The same lines as in the journal (without the prefix), and each printed line is valid JSON.
        assert_eq!(lines.len(), buf.text().lines().count());
        for l in &lines {
            serde_json::from_str::<Value>(l.strip_prefix(JOURNAL_PREFIX).unwrap()).unwrap();
        }
        // The simulator lines of the engine (decision, fill, stop) go through the same writer.
        let eout = Buf::default();
        let tee = JournalTee::new(Box::new(Buf::default()), Box::new(eout.clone()), vec![KEY.into()]);
        let cfg = Config { max_pos: 100, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: dir.join("STOP"), kill_file: None, feed: "test".into() };
        struct Buy;
        impl Strategy for Buy {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 { vec![Intent { side: Side::Buy, qty: 1, limit: None }] } else { vec![] }
            }
        }
        let mut e = Engine::new(cfg, Buy, Some(Box::new(tee)));
        e.on_input(&inp(T0, 100.0, 100.1));
        e.on_input(&inp(T0 + 1000, 100.0, 100.1));
        e.finish();
        let t = eout.text();
        for kind in ["decision", "fill", "stop"] {
            assert!(t.lines().any(|l| l.starts_with("JOURNAL {") && l.contains(&format!("\"kind\":\"{kind}\""))), "{kind}: {t}");
        }
        assert_eq!(strip_account_numbers("{\"account_number\":\"PA123XYZ\",\"x\":1}"), "{\"account_number\":\"***\",\"x\":1}");
        assert_eq!(strip_account_numbers("no number here"), "no number here");
        assert_eq!(strip_account_numbers("a account_number: null, b"), "a account_number: ***, b");
    }
