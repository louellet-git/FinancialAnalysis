use super::*;
use super::test_support::*;

    // ---- the read-only dry-run state

    #[test]
    fn a_dry_run_reads_the_state_with_get_only_and_prints_a_summary_without_the_account_number() {
        let (w, log) = (world(), Rc::new(RefCell::new(vec![])));
        our_order(&w, "2026-09-21", 1, "buy", "filled");
        our_order(&w, "2026-09-21", 2, "sell", "filled");
        let mut t = GetOnly(Box::new(Mock { log: log.clone(), w: w.clone() }));
        let lines = dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).unwrap();
        let text = lines.join("\n");
        assert!(text.contains("paper: yes, equity 100000.00 USD") && text.contains("SPY position: flat") && text.contains("our orders of today at the broker: 2 (net filled 0, largest counter 2)"), "{text}");
        assert!(text.contains("sleeve peak 100000.00 USD"), "{text}");
        assert!(!text.contains(ACCOUNT_NUMBER));
        assert!(log.borrow().iter().all(|q| q.method == Method::Get && q.url.starts_with(PAPER_HOST)));
        // A position that is not ours is reported, not refused (a dry run).
        w.borrow_mut().pos = 1;
        let text = dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).unwrap().join("\n");
        assert!(text.contains("NOT OURS") && text.contains("position not ours: tell the Head of Staff"), "{text}");
        // The read-only transport refuses a POST and a DELETE before they leave.
        for m in [Method::Post, Method::Delete] {
            let before = log.borrow().len();
            assert!(t.send(m, "https://paper-api.alpaca.markets/v2/orders", Some("{}")).unwrap_err().contains("GET only"));
            assert_eq!(log.borrow().len(), before, "nothing went to the inner transport");
        }
        // A history that cannot be read: the report says so.
        w.borrow_mut().history = (500, "{}".into());
        assert!(dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).is_err());
    }

    // ---- small parts

    #[test]
    fn parsers_and_helpers_fixed_answers() {
        let acct = json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000.5", "cash": "90000"});
        assert_eq!(parse_paper_account(&acct).unwrap(), Account { equity: 100000.5, cash: 90000.0, last_equity: None });
        let with_base = json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000", "cash": "90000", "last_equity": "102100"});
        let a = parse_paper_account(&with_base).unwrap();
        assert_eq!(a.last_equity, Some(102100.0));
        assert!(account_loss_stop(&a, 40.0).unwrap().contains("account daily loss stop"), "2,100 USD is over 2% of 20% of 102,100 (408.40)");
        assert!(account_loss_stop(&Account { last_equity: Some(100_400.0), ..a.clone() }, 40.0).is_none(), "400 USD is below 2% of 20% of 100,400 (401.60)");
        assert!(parse_paper_account(&json!({"status": "ACTIVE", "equity": "1", "cash": "1"})).is_err(), "no block flags");
        assert!(parse_paper_account(&json!({"status": "ACTIVE", "trading_blocked": true, "account_blocked": false, "equity": "1", "cash": "1"})).is_err());
        let pos = json!([{"symbol": "SPY", "qty": "2", "market_value": "1400"}, {"symbol": "QQQ", "qty": "-1", "market_value": "-500"}]);
        assert_eq!(parse_positions(&pos, "SPY").unwrap(), (2, 1900.0));
        assert!(parse_positions(&json!({"x": 1}), "SPY").is_err());
        let bars: Vec<(f64, f64)> = (0..25).map(|i| (100.0 + i as f64, 1000.0)).collect();
        // The last 20 closes are 105..=124: mean 114.5, times 1000.
        assert!((adv_dollars(&bars).unwrap() - 114_500.0).abs() < 1e-6);
        assert!(adv_dollars(&bars[..19]).is_err());
        assert!(!host_name().is_empty());
        assert_eq!(cents(100.104), 100.1);
    }
