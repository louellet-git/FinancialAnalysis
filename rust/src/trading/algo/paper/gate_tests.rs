use super::*;
use super::test_support::*;

    #[test]
    fn an_account_move_without_a_sleeve_move_does_not_change_the_sleeve_numbers() {
        // Invented: spy-a bought 1 SPY at 700 on 2026-09-18 (start capital: 15% of the equity of that day, 1,000,000). The SPY closes do not move.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 1_000_000.0), ("2026-09-18".into(), 1_000_000.0)];
        let flat: Vec<(String, f64)> = ["2026-09-18", "2026-09-21"].iter().map(|x| (x.to_string(), 700.0)).collect();
        d.prices = scorecard::Prices { spy_raw: flat.clone(), spy_total: flat, ..Default::default() };
        let sleeve_lines = |r: &Report| r.lines.iter().filter(|l| l.contains("sleeve spy-a: its own P&L") || l.contains("scorecard spy-a") || l.trim_start().starts_with("2026-09-")).cloned().collect::<Vec<_>>();
        let a = evaluate_report(&d, "2026-09-21", &report_env(), None);
        // The account falls 3% (another sleeve or a person): the numbers of spy-a do not change; today's equity is never its start capital.
        let mut d2 = d.clone();
        d2.equity = Some(970_000.0);
        d2.last_equity = Some(1_000_000.0);
        d2.history.push(("2026-09-21".into(), 970_000.0));
        let b = evaluate_report(&d2, "2026-09-21", &report_env(), None);
        assert!(!sleeve_lines(&a).is_empty());
        assert_eq!(sleeve_lines(&a), sleeve_lines(&b));
        assert!(a.lines.iter().any(|l| l.contains("sleeve spy-a: its own P&L +0.00 USD") && l.contains("start capital of 150000.00 USD")), "{:?}", a.lines);
        assert!(b.breaches.iter().all(|x| !x.contains("sleeve spy-a")), "{:?}", b.breaches);
        // A sleeve move does: SPY falls to 400 on the date: the daily loss of spy-a is 300 USD (below 2% of 150,000: no breach), and its line moves.
        let mut d3 = d.clone();
        d3.prices.spy_raw[1].1 = 400.0;
        let c = evaluate_report(&d3, "2026-09-21", &report_env(), None);
        assert!(c.lines.iter().any(|l| l.contains("sleeve spy-a: its own P&L -300.00 USD")), "{:?}", c.lines);
        // No equity in the history on or before the start: the start capital is not known (a BREACH), never today's equity.
        let mut d4 = d.clone();
        d4.history = vec![];
        assert!(evaluate_report(&d4, "2026-09-21", &report_env(), None).breaches.iter().any(|x| x.contains("start capital is not known")));
    }

    #[test]
    fn the_run_and_the_report_give_the_same_stop_numbers_on_the_same_history() {
        // Invented: spy-a bought 1 SPY at 700 on 2026-09-18; the close of that day was 705; today (2026-09-21) its mark is 699.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 705.0)]) };
        let mut r = rig_build("one-basis", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        started(&mut r).unwrap();
        let run = r.h.stop_numbers().unwrap().clone();
        // The report of the same history: the same orders, the same equity points, the same closes (the close of today is the mark of the run).
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = parse_history_points(&serde_json::from_str(&w.borrow().history.1).unwrap());
        d.prices = scorecard::Prices { spy_raw: vec![("2026-09-18".into(), 705.0), ("2026-09-21".into(), 699.0)], ..Default::default() };
        let h = sleeve_history(&d, &report_env(), "spy-a", "2026-09-21").unwrap();
        let now = h.path.iter().find(|(x, _)| x == "2026-09-21").unwrap().1;
        let report = sleeve_stop_numbers(h.start_capital.unwrap(), &h.path, now, "2026-09-21", 0.0);
        assert_eq!(run, report, "one basis");
        assert_eq!((run.start_capital, run.value, run.prev_value, run.peak_value), (15_000.0, 14_999.0, 15_005.0, 15_005.0));
        assert!((run.day_limit - 300.1).abs() < 1e-9 && (run.drawdown_limit - 1_500.5).abs() < 1e-9, "2% of the value at the previous close, 10% of the peak value");
        let text = evaluate_report(&d, "2026-09-21", &report_env(), None).lines.join("\n");
        assert!(text.contains("its value 14999.00 USD (at the previous close 15005.00 USD; its peak 15005.00 USD) from a start capital of 15000.00 USD"), "{text}");
        // The run's limits come from the same numbers (no basis of the equity at the start of the run).
        assert_eq!(r.h.day_loss_limit(), run.day_limit);
    }

    #[test]
    fn a_held_name_with_no_close_makes_the_sleeve_stop_not_checkable_and_the_sleeve_does_not_start() {
        // spy-a holds 1 SPY; the price read of the report failed (no close on the date): NOT CHECKABLE, never a silent fill price.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.price_errors = vec!["SPY (raw): HTTP 500".into()];
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(r.stops.iter().any(|b| b.contains("sleeve spy-a: STOP NOT CHECKABLE") && b.contains("SPY (raw): HTTP 500")), "{:?}", r.stops);
        assert_eq!(r.not_checkable, vec!["spy-a"]);
        // So the next start of spy-a is refused (the breach gate).
        assert!(breach_gate(&d, &report_env(), "spy-a", &scan_dates(&d), &mut |_| Ok(false)).unwrap_err().contains("STOP NOT CHECKABLE"));
        // With the close of the date, it is checked.
        d.price_errors.clear();
        d.prices.spy_raw = vec![("2026-09-18".into(), 700.0), ("2026-09-21".into(), 700.0)];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).not_checkable.is_empty());
    }

    #[test]
    fn a_weekend_a_holiday_and_today_before_its_bar_are_not_a_stop_not_checkable() {
        // Invented: spy-a buys 1 SPY on Wednesday 2026-11-25; Thursday 2026-11-26 is Thanksgiving; today is Monday 2026-11-30 at 12:00 New York.
        let mut d = rep_data();
        d.now_secs = (crate::trading::calendar::parse_iso("2026-11-30").unwrap() as i64) * 86_400 + 17 * 3_600;
        d.orders = vec![ReportOrder { cid: "fa-2026-11-25-spy-a-demo-SPY-0001".into(), date: "2026-11-25".into(), submitted_secs: Some(d.now_secs - 5 * 86_400), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, 0) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        // The closes of the trading dates; Friday 2026-11-27 has no close of SPY.
        d.prices.spy_raw = vec![("2026-11-24".into(), 700.0), ("2026-11-25".into(), 700.0)];
        let nc = |d: &ReportData, date: &str| !evaluate_report(d, date, &report_env(), None).not_checkable.is_empty();
        for date in ["2026-11-26", "2026-11-28", "2026-11-29"] {
            assert!(!nc(&d, date), "{date}: a holiday or a weekend is not a trading date");
        }
        assert!(!nc(&d, "2026-11-30"), "today before its bar: not checked yet");
        assert!(nc(&d, "2026-11-27"), "a trading date with no close of SPY (no date in the source: the last-close rule does not hold)");
        // Over the scan of the breach gate, only 2026-11-27 is NOT CHECKABLE.
        let bad: Vec<String> = scan_dates(&d).into_iter().filter(|x| nc(&d, x)).collect();
        assert_eq!(bad, vec!["2026-11-27".to_string()]);
        // With the close of 2026-11-27, no date is NOT CHECKABLE; once today's bar exists, today is checked .
        d.prices.spy_raw.push(("2026-11-27".into(), 700.0));
        assert!(scan_dates(&d).iter().all(|x| !nc(&d, x)));
        assert!(!stop_checkable_on(&d, "2026-11-30"));
        d.prices.spy_raw.push(("2026-11-30".into(), 700.0));
        assert!(stop_checkable_on(&d, "2026-11-30") && !nc(&d, "2026-11-30"));
        // A failed price read keeps today checkable (fail closed).
        d.prices.spy_raw.pop();
        d.price_errors = vec!["SPY (raw): HTTP 500".into()];
        assert!(nc(&d, "2026-11-30") && !nc(&d, "2026-11-28"));
    }

    #[test]
    fn a_market_day_with_no_order_is_no_run_or_no_signal_and_counted_apart() {
        // Invented: spy-a buys 1 SPY on Monday 2026-11-23 and sells it on Wednesday 2026-11-25; Tuesday 2026-11-24 has no order (a firing refused by
        // the platform looks the same); Thursday 2026-11-26 is a holiday; Friday 2026-11-27 has no order.
        let mut d = rep_data();
        d.now_secs = (crate::trading::calendar::parse_iso("2026-11-27").unwrap() as i64) * 86_400 + 22 * 3_600;
        let o = |n: usize, date: &str, side: Side| ReportOrder { cid: format!("fa-{date}-spy-a-demo-SPY-{n:04}"), date: date.into(), ..rep_order(n, "SPY", side, 1, 1, 700.0, 700.0, 0) };
        d.orders = vec![o(1, "2026-11-23", Side::Buy), o(2, "2026-11-25", Side::Sell)];
        let (days, none) = run_evidence(&d, &report_env(), "spy-a", "2026-11-27").unwrap();
        assert_eq!(days, vec![("2026-11-23".to_string(), true), ("2026-11-24".to_string(), false), ("2026-11-25".to_string(), true), ("2026-11-27".to_string(), false)]);
        assert_eq!(none, 2);
        assert!(run_evidence(&d, &report_env(), "spy-opt-b", "2026-11-27").is_none(), "no start, no line");
        let t = evaluate_report(&d, "2026-11-27", &report_env(), None).lines.join("\n");
        assert!(t.contains("2026-11-24: no run or no signal (not distinguishable from the broker)") && t.contains("2026-11-25: run"), "{t}");
        assert!(t.contains("scorecard spy-a: 2 market day(s) with no evidence of a run (no order and no fill), counted apart from the scored days"), "{t}");
        assert!(!t.contains("2026-11-26:"), "a holiday is not a market day");
    }

    /// Invented: an account of 10,000 USD; dcf-stocks (20%: 2,000 USD) bought 2 AAA and 1 BBB at 100 on Friday 2026-09-18 (both close at 100). Today is
    /// Monday 2026-09-21, 10:13 New York: SPY and AAA (101) have their bar, the thin name BBB has none.
    fn thin_name_data() -> ReportData {
        let mut d = rep_data();
        let buy = |n: usize, sym: &str, qty: i64| ReportOrder { cid: format!("fa-2026-09-18-dcf-stocks-targets-{sym}-{n:04}"), date: "2026-09-18".into(), ..rep_order(n, sym, Side::Buy, qty, qty, 100.0, 100.0, -86_400 * 3) };
        d.orders = vec![buy(1, "AAA", 2), buy(2, "BBB", 1)];
        d.positions = vec![("AAA".into(), 2 * UNITS_PER_SHARE), ("BBB".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 10_000.0), ("2026-09-18".into(), 10_000.0)];
        (d.equity, d.last_equity) = (Some(10_002.0), Some(10_000.0));
        let spy = vec![("2026-09-17".to_string(), 700.0), ("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 700.0)];
        let c = |s: &str, dd: &str, x: f64| (s.to_string(), dd.to_string(), x);
        d.prices = scorecard::Prices { spy_raw: spy.clone(), spy_total: spy, stock_close: vec![c("AAA", "2026-09-18", 100.0), c("BBB", "2026-09-18", 100.0), c("AAA", "2026-09-21", 101.0)], ..Default::default() };
        d
    }

    const MONDAY: &str = "2026-09-21";

    #[test]
    fn a_held_stock_with_no_trade_yet_is_valued_at_the_close_of_the_session_before_and_every_sleeve_starts() {
        // The form of 2026-12-17, 09:38 New York (ADT, KNTK and NXST had no IEX trade yet, and every sleeve was refused).
        let d = thin_name_data();
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert_eq!((r.verdict().as_str(), r.stops.len(), r.not_checkable.len()), ("RISK PASS", 0, 0), "{:?} {:?}", r.breaches, r.stops);
        let text = r.lines.join("\n");
        assert!(text.contains("  sleeve dcf-stocks: BBB has no trade on 2026-09-21 in the price source: it is valued at its close of 2026-09-18, 100.00 USD"), "{text}");
        // 2,000 + 2 x (101 - 100) + 1 x (100 - 100) = 2,002.
        assert!(text.contains("sleeve dcf-stocks: its own P&L +2.00 USD, its value 2002.00 USD (at the previous close 2000.00 USD"), "{text}");
        for sleeve in KNOWN_SLEEVES {
            assert!(breach_gate(&d, &report_env(), sleeve, &[MONDAY.to_string()], &mut |f| panic!("asked for {f}")).is_ok(), "{sleeve}");
        }
        // The last close does not hide a stop: AAA at 79 is a loss of 42 USD, over 2% of 2,000 (40).
        let mut low = d.clone();
        low.prices.stock_close[2].2 = 79.0;
        assert_eq!(evaluate_report(&low, MONDAY, &report_env(), None).stops, vec!["sleeve dcf-stocks: the daily loss 42.00 USD is over 2% of its value at the previous close 2000.00 USD".to_string()]);
    }

    #[test]
    fn a_stop_that_is_not_checkable_holds_its_own_sleeve_only_until_the_close_or_the_cleared_file() {
        // The close of BBB of Friday is missing too: its last close is older than one session, so the rule does not hold.
        let mut d = thin_name_data();
        d.orders.iter_mut().for_each(|o| {
            o.date = "2026-09-17".into();
            o.cid = o.cid.replace("2026-09-18", "2026-09-17");
        });
        d.prices.stock_close[1].1 = "2026-09-17".into();
        d.prices.stock_close.push(("AAA".into(), "2026-09-17".into(), 100.0));
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert_eq!((r.verdict().as_str(), &r.not_checkable), ("RISK PASS", &vec!["dcf-stocks"]), "{:?}", r.breaches);
        assert_eq!(r.stops, vec!["sleeve dcf-stocks: STOP NOT CHECKABLE on 2026-09-21: no close for the held name(s) BBB".to_string()]);
        let day = [MONDAY.to_string()];
        for sleeve in ["spy-a", "spy-opt-b"] {
            assert!(breach_gate(&d, &report_env(), sleeve, &day, &mut |f| panic!("asked for {f}")).is_ok(), "{sleeve} starts");
        }
        let err = breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |_| Ok(false)).unwrap_err();
        assert_eq!(err, "sleeve dcf-stocks: STOP NOT CHECKABLE on 2026-09-21: no close for the held name(s) BBB: no run of sleeve dcf-stocks starts until the price is there or the file trading/algo/CLEARED-2026-09-21 is on origin/main (only Quality and Risk writes it); the other sleeves start");
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |f| Ok(f == "trading/algo/CLEARED-2026-09-21")).is_ok());
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |_| Err("git timed out".into())).is_err(), "fail closed");
        // Another breach of the date still blocks every sleeve.
        d.notices = vec![MONDAY.into()];
        assert!(breach_gate(&d, &report_env(), "spy-a", &day, &mut |_| Ok(false)).unwrap_err().contains("no run starts"));
    }

    #[test]
    fn a_failed_price_read_an_option_and_a_date_with_no_spy_bar_have_no_last_close_rule() {
        let nc = |d: &ReportData| evaluate_report(d, MONDAY, &report_env(), None).not_checkable;
        let mut d = thin_name_data();
        d.price_errors = vec!["the daily closes of AAA..BBB: HTTP 500".into()];
        assert_eq!(nc(&d), vec!["dcf-stocks"], "a failed read is not a name with no trade");
        // A past date with no SPY bar: the source does not have the date.
        let mut d = thin_name_data();
        d.now_secs += 86_400;
        d.prices.spy_raw.pop();
        assert_eq!(nc(&d), vec!["dcf-stocks"]);
        // An option of spy-opt-b with a close on Friday and no bar today.
        let mut d = thin_name_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), date: "2026-09-18".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 1.0, 1.0, -86_400 * 3) }];
        d.positions = vec![(OSYM.into(), UNITS_PER_SHARE)];
        d.prices.option_close = vec![(OSYM.to_string(), "2026-09-18".into(), 1.0)];
        assert_eq!(nc(&d), vec!["spy-opt-b"]);
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &[MONDAY.to_string()], &mut |f| panic!("asked for {f}")).is_ok());
    }

    #[test]
    fn a_stock_bought_today_with_no_bar_is_valued_at_its_fill_of_today() {
        // 1 more BBB bought today at 99 (inside 5% of 2,000 USD): 2 x 99 - 199 = -1, and AAA +2: the P&L is +1.
        let mut d = thin_name_data();
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-dcf-stocks-targets-BBB-0003".into(), ..rep_order(3, "BBB", Side::Buy, 1, 1, 99.0, 99.0, 0) });
        d.positions[1].1 = 2 * UNITS_PER_SHARE;
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert!(r.not_checkable.is_empty(), "{:?}", r.stops);
        let text = r.lines.join("\n");
        assert!(text.contains("BBB has no trade on 2026-09-21 in the price source: it is valued at its fill price of 2026-09-21, 99.00 USD"), "{text}");
        assert!(text.contains("sleeve dcf-stocks: its own P&L +1.00 USD, its value 2001.00 USD"), "{text}");
    }
