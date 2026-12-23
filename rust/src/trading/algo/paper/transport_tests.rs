use super::*;
use super::test_support::*;

    // ---- control 1: endpoint

    #[test]
    fn host_is_compared_exactly_and_the_url_is_built_from_the_constant() {
        assert_eq!(PAPER_HOST, "https://paper-api.alpaca.markets");
        assert!(host_is_paper("https://paper-api.alpaca.markets/v2/account"));
        assert!(host_is_paper("https://paper-api.alpaca.markets"));
        let live = live_host();
        for bad in [
            format!("{live}/v2/account"),
            "https://paper-api.alpaca.markets.evil.com/v2/account".to_string(),
            "https://paper-api.alpaca-markets.com/v2/account".to_string(),
            "https://paper-api.alpaca.markets@evil.com/v2/account".to_string(),
            "https://evil.com/paper-api.alpaca.markets".to_string(),
            "http://paper-api.alpaca.markets/v2/account".to_string(),
            "https://paper-api.alpaca.markets:8443/v2/account".to_string(),
            "https://PAPER-API.alpaca.markets/v2/account".to_string(),
            "https://paper-api.alpaca.markets\\@evil.com/".to_string(),
            "https://paper-api.alpaca.markets /v2".to_string(),
            "//paper-api.alpaca.markets/v2".to_string(),
        ] {
            assert!(!host_is_paper(&bad), "{bad}");
        }
        assert_eq!(paper_url("/v2/account").unwrap(), "https://paper-api.alpaca.markets/v2/account");
        for bad in ["//evil.com/v2/x", "/v1/x", "https://evil.com/v2/x", "/v2/x://evil", "v2/account", "/v2/a b"] {
            assert!(paper_url(bad).is_err(), "{bad}");
        }
        // The real transport refuses any other host before it makes a call (no network here).
        let mut t = RealTransport::new(PaperKeys { id: KEY.into(), secret: SECRET.into() });
        assert!(t.send(Method::Get, &format!("{live}/v2/account"), None).unwrap_err().contains("not on the paper host"));
    }

    #[test]
    fn a_base_url_setting_never_changes_the_order_host() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let var = crate::market::alpaca::TRADING_BASE_ENV;
        let old = std::env::var(var).ok();
        for (k, setting) in [("live", live_host()), ("lookalike", "https://paper-api.alpaca-markets.com".to_string())] {
            std::env::set_var(var, &setting);
            let mut r = rig(&format!("env-{k}"));
            decide(&mut r.h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
            let log = r.log.borrow();
            assert!(!log.is_empty() && log.iter().any(|q| q.method == Method::Post), "the order is sent");
            assert!(log.iter().all(|q| q.url.starts_with("https://paper-api.alpaca.markets/v2/")), "{log:?}");
            assert!(log.iter().all(|q| !q.url.contains(&setting) && !q.url.contains("evil")), "{log:?}");
        }
        match old {
            Some(v) => std::env::set_var(var, v),
            None => std::env::remove_var(var),
        }
    }

    #[test]
    fn a_redirect_is_not_followed_and_the_order_is_not_sent_again() {
        let mut r = rig("redirect");
        r.w.borrow_mut().post_override = Some(Ok((307, String::new())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "one POST only");
        assert!(r.log.borrow().iter().all(|q| q.url.starts_with(PAPER_HOST)));
        let l = r.buf.lines();
        assert!(l.iter().any(|v| v["kind"] == "paper_error" && v["error"].as_str().unwrap().contains("307")), "{l:?}");
        assert!(l.iter().any(|v| v["kind"] == "paper_refused"));
    }

    // ---- control 2: keys

    #[test]
    fn only_the_paper_variables_are_read() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp("keys");
        let (a, b) = (std::env::var(KEY_ID_VAR).ok(), std::env::var(SECRET_VAR).ok());
        std::env::remove_var(KEY_ID_VAR);
        std::env::remove_var(SECRET_VAR);
        // The data key variables (the cloud proxy key of a person) may be set: they are not used.
        assert!(PaperKeys::read(&dir).is_none());
        std::env::set_var(KEY_ID_VAR, "x-id-1234");
        assert!(PaperKeys::read(&dir).is_none(), "one variable is not enough");
        std::env::set_var(SECRET_VAR, "x-secret-1234");
        assert!(PaperKeys::read(&dir).is_some());
        for (k, v) in [(KEY_ID_VAR, a), (SECRET_VAR, b)] {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }

    #[test]
    fn without_send_or_without_keys_no_request_is_possible() {
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        // No --send: the keys are not used, the mode has no transport.
        let m = choose_mode(false, Some(PaperKeys { id: KEY.into(), secret: SECRET.into() }), boom).unwrap();
        assert!(matches!(m, Mode::DryRun));
        // --send without the keys: refused, no transport.
        let e = choose_mode(true, None, boom).err().unwrap();
        assert!(e.contains(KEY_ID_VAR) && e.contains("No request was made"), "{e}");
        // A dry run over decisions and a stop: no transport, so no request; the order is journaled as "would send".
        let buf = Buf::default();
        let dir = tmp("dry");
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60);
        assert!(!h.is_send());
        assert!(h.start_dry()[0].contains("DRY RUN"));
        decide(&mut h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
        h.stop(Stop::Until, &inp(T0 + 5000, 100.2, 100.3), None);
        h.finish();
        let l = buf.lines();
        assert!(l.iter().any(|v| v["kind"] == "paper_would_send" && v["request"]["limit_price"] == "100.10" && v["request"]["qty"] == "1"));
        assert!(l.iter().filter(|v| v["kind"] == "paper_intent").all(|v| v["dry_run"] == true));
        assert!(l.iter().any(|v| v["kind"] == "paper_stop" && v["dry_run"] == true && v["position_kept_qty"] == 1), "the stop keeps the position");
        assert_eq!(l.iter().filter(|v| v["kind"] == "paper_would_send").count(), 1, "no close order");
        assert!(!buf.text().contains(PAPER_HOST) || buf.text().contains("\"host\""), "only the host note");
    }

    #[test]
    fn a_send_run_with_the_kill_file_makes_no_post() {
        let mut r = rig("kill-no-post");
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_refused" && v["reasons"][0].as_str().unwrap().contains("kill file")));
    }

    #[test]
    fn the_account_check_refuses_a_bad_account_before_any_order() {
        for status in ["ACCOUNT_CLOSED", "SUBMITTED", ""] {
            let mut r = rig_with("acct-bad", "", 60, false);
            r.w.borrow_mut().status = Box::leak(status.to_string().into_boxed_str());
            let e = r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err();
            assert!(e.contains("paper: no"), "{e}");
            assert_eq!(r.h.paper_check, "no");
            assert!(posts(&r).is_empty());
        }
        // The account must also answer: an API error is "paper: no".
        let mut r = rig_with("acct-down", "", 60, false);
        r.w.borrow_mut().fail_all = true;
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).is_err());
        assert_eq!(r.h.paper_check, "no");
        // A good account: yes, and no account number or key in the lines, the journal or the peak file.
        let mut r = rig_with("acct-ok", "", 60, false);
        let lines = r.h.start(T0, Ok(2e9), &r.dir.join("peak.json")).unwrap();
        assert_eq!(r.h.paper_check, "yes");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.finish();
        let all = format!("{}{}{}", lines.join("\n"), r.buf.text(), std::fs::read_to_string(r.dir.join("peak.json")).unwrap());
        for secret in [ACCOUNT_NUMBER, KEY, SECRET] {
            assert!(!all.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn a_secret_in_an_error_text_is_taken_out() {
        let mut r = rig("scrub");
        r.w.borrow_mut().post_override = Some(Err(format!("connection reset (headers {KEY} {SECRET})")));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        let t = r.buf.text();
        assert!(t.contains("paper_error") && t.contains("***"));
        assert!(!t.contains(KEY) && !t.contains(SECRET));
    }
