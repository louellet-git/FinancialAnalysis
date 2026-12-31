use super::*;
use super::test_support::*;

    #[test]
    fn the_account_daily_loss_stop_is_2_percent_of_the_sum_of_the_capitals_of_the_running_sleeves() {
        // The 3 sleeves that run hold 15% + 5% + 20% = 40% of the account (gate cycle 1): the stop is 2% of 40 000 = 800 USD on 100 000 (invented).
        let pct = default_running_pct().unwrap();
        assert_eq!(pct, 40.0);
        let a = |eq: f64| Account { equity: eq, cash: eq, last_equity: Some(100_000.0) };
        assert!(account_loss_stop(&a(99_100.0), pct).unwrap().contains("the sum of the capitals of the sleeves that run"), "0.9% is a stop");
        assert!(account_loss_stop(&a(99_300.0), pct).is_none(), "0.7% is not (it was a stop on the base of 2 sleeves)");
        let w = world();
        {
            let mut x = w.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 99_100.0;
        }
        assert!(started(&mut rig_on("m2-start", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        // The report has the same base (40% of the envelope sleeves).
        let mut d = rep_data();
        d.equity = Some(990_000.0);
        d.last_equity = Some(1_002_000.0);
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("the sum of the capitals of the sleeves that run")));
    }

    #[test]
    fn the_gross_of_a_sleeve_is_its_own_positions_and_not_those_of_another_sleeve() {
        // Invented numbers: dcf-stocks holds 17,500 USD (25 SPY at 700), the capital of spy-a is 15,000 USD (15% of 100,000), a buy of 690.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders[0].qty = 25;
        {
            let mut x = w.borrow_mut();
            x.pos = 25;
            x.value_per_share = 700.0;
            x.equity = 100_000.0;
        }
        let mut r = rig_on("own-gross", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.facts.gross, Some(0.0), "spy-a holds nothing");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!((r.h.facts.account_gross, r.h.facts.gross), (Some(17_500.0), Some(0.0)));
        let buy = OrderReq { instrument: Instrument::Stock, symbol: "SPY".into(), side: Side::Buy, qty: 1, limit: 690.0 };
        let f = Facts { capital: Some(15_000.0), gross: Some(0.0), account_gross: Some(17_500.0), account_equity: Some(100_000.0), ..good_facts() };
        assert_eq!(check_order(&buy, &f, true).0, Vec::<String>::new());
        // The sleeve limit is exact: its own 14,310 plus 690 is 15,000.
        assert!(check_order(&buy, &Facts { gross: Some(14_310.0), ..f.clone() }, true).0.is_empty());
        let no = check_order(&buy, &Facts { gross: Some(14_310.01), ..f.clone() }, true).0;
        assert_eq!(no, vec!["gross exposure 14310.01 USD plus 690.00 USD is over 100% of the capital".to_string()]);
        // The account limit: 40% of the equity (15 + 5 + 20) is 40,000 USD, less than the equity. 39,310 plus 690 is 40,000.
        assert!(check_order(&buy, &Facts { account_gross: Some(39_310.0), ..f.clone() }, true).0.is_empty());
        let no = check_order(&buy, &Facts { account_gross: Some(39_310.01), ..f.clone() }, true).0;
        assert_eq!(no, vec!["account gross exposure 39310.01 USD plus 690.00 USD is over 40000.00 USD, the smaller of the account equity 100000.00 USD and the capital of the sleeves that run 40000.00 USD".to_string()]);
        for (unknown, word) in [(Facts { gross: None, ..f.clone() }, "the gross exposure is not known"), (Facts { account_gross: None, ..f.clone() }, "the gross exposure of the account is not known"), (Facts { account_equity: None, ..f.clone() }, "the account equity is not known")] {
            assert!(check_order(&buy, &unknown, true).0.iter().any(|m| m.contains(word)), "{word}");
        }
        // The option order counts 100 times: 18,960 plus 10.40 x 100 is 20,000.
        let call = OrderReq { instrument: Instrument::Option, symbol: OSYM.into(), side: Side::Buy, qty: 1, limit: 10.4 };
        let f = Facts { capital: Some(20_800.0), gross: Some(19_760.0), option_positions: Some(0), ..good_facts() };
        assert!(check_order(&call, &f, true).0.is_empty());
        assert!(check_order(&call, &Facts { gross: Some(19_761.0), ..f }, true).0.iter().any(|m| m.starts_with("gross exposure 19761.00 USD plus 1040.00")));
    }

    #[test]
    fn the_account_gross_limit_still_refuses_a_buy_of_a_sleeve_that_holds_nothing() {
        // dcf-stocks holds 56 SPY at 700 = 39,200 USD of an account of 99,000 USD: 39,200 + 700.10 is over 39,600, the capital of the sleeves that run.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders[0].qty = 56;
        w.borrow_mut().pos = 56;
        w.borrow_mut().equity = 99_000.0;
        let mut r = rig_on("account-gross", &w, Some("spy-a"));
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("account gross exposure 39200.00 USD plus"), "{}", r.buf.text());
    }

    #[test]
    fn a_sleeve_counts_its_share_of_a_position_and_an_unknown_ledger_refuses() {
        let v = json!([{"symbol": "SPY", "qty": "4", "market_value": "2800"}, {"symbol": "AAA", "qty": "10.5", "market_value": "1050"}, {"symbol": OSYM, "qty": "1", "market_value": "1040"}]);
        let u = UNITS_PER_SHARE;
        // 1 of 4 SPY (700) and the call (its broker value has the 100 shares); AAA is of another sleeve.
        assert_eq!(sleeve_gross(&v, &[("SPY".into(), u), (OSYM.into(), u)]).unwrap(), 1_740.0);
        assert_eq!(sleeve_gross(&v, &[]).unwrap(), 0.0);
        assert!(sleeve_gross(&v, &[("SPY".into(), 5 * u)]).unwrap_err().contains("holds 5"));
        assert!(sleeve_gross(&v, &[("BBB".into(), u)]).unwrap_err().contains("no position in BBB"));
        assert!(sleeve_gross(&v, &[("SPY".into(), -u)]).is_err());
        // A hook that has not read the ledger does not know the number.
        let mut r = rig_on("own-unknown", &world(), Some("spy-a"));
        assert!(r.h.own_gross(&v).unwrap_err().contains("not known"));
        started(&mut r).unwrap();
        assert_eq!(r.h.own_gross(&v).unwrap(), 0.0);
    }

    #[test]
    fn the_shares_in_the_option_sleeve_ledger_count_in_its_gross_and_a_ledger_that_the_broker_does_not_hold_refuses() {
        // spy-opt-b exercised a call on 09-02 (older than the notice window): it holds 100 SPY, 70,000 USD, against a capital of 50,000 USD.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.orders.push(OOrd { id: "ord-1".into(), cid: "fa-2026-09-01-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "filled".into(), avg: None });
            x.notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-02", "symbol": OSYM, "qty": "-1"}));
            x.extra_positions.push(("SPY".into(), 100));
        }
        let (mut r, s) = orig_with("own-shares", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        assert_eq!(r.h.facts.gross, Some(70_000.0));
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("gross exposure 70000.00 USD plus 1040.00"), "{}", refusal_text(&r));
        // The broker now holds less than the ledger: the number is not known, so the buy is refused.
        w.borrow_mut().extra_positions[0].1 = 50;
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1_000));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("cannot check: the gross exposure is not known"), "{}", refusal_text(&r));
    }

    #[test]
    fn spy_a_and_spy_opt_b_buy_at_the_same_time_against_the_cash_and_the_gross_of_one_account() {
        // One account, the two sleeves that run. Invented values: cash 1,500 USD; A buys 1 SPY at 700.10, then B's call costs 10.40 x 100 = 1,040.
        let make_a = |name: &str, w: &Rc<RefCell<OWorld>>| {
            let (log, dir) = (Rc::new(RefCell::new(vec![])), tmp(name));
            let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
            let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 90).with_sleeve(SLEEVE_STOCK);
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
            (h, log)
        };
        let w = oworld();
        w.borrow_mut().cash = 1_500.0;
        let (mut a, alog) = make_a("both-a", &w);
        let (mut b, s) = orig_with("both-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(alog.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0 + 500));
        assert!(oposts(&b).is_empty(), "B sees the cash after A's buy");
        assert!(refusal_text(&b).contains("no margin"), "{}", refusal_text(&b));
        assert!(b.h.facts.account_gross.is_some_and(|g| g >= 700.0), "the account gross holds A's share: {:?}", b.h.facts.account_gross);
        assert_eq!(b.h.facts.gross, Some(0.0), "B's own gross does not");
        // With enough cash both buy, and each sleeve's ledger holds its own; a new start of each reconciles.
        let w = oworld();
        w.borrow_mut().cash = 5_000.0;
        let (mut a, _) = make_a("both-a2", &w);
        let (mut b, s) = orig_with("both-b2", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0 + 500));
        assert_eq!(oposts(&b).len(), 1, "{}", refusal_text(&b));
        assert_eq!((a.broker_pos, b.h.broker_pos), (1, 1));
        let (a2, _) = make_a("both-a3", &w);
        let (b2, s) = orig_with("both-b3", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        assert_eq!((a2.broker_pos, b2.h.broker_pos), (1, 1));
    }
