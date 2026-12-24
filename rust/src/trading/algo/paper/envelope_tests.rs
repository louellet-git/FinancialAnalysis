use super::*;
use super::test_support::*;

    #[test]
    fn every_committed_task_is_admitted_by_the_committed_envelope() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let tasks = parse_order_tasks(&tasks_text()).unwrap();
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["paper-spy-step-a", "paper-spy-option-b", "paper-dcf-stocks"]);
        for t in &tasks {
            admit(t, &env, "2026-11-30").unwrap_or_else(|e| panic!("{e}"));
        }
        // The same through the start check and the report of `fa algo admit`.
        let read = |p: &Path| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(p.strip_prefix("/x").unwrap())).map_err(|e| e.to_string());
        admit_send(Path::new("/x"), Some("paper-spy-option-b"), "2026-11-30", &read).unwrap();
        let (lines, all) = admit_report(Path::new("."), &envelope_text(), &tasks_text(), "2026-11-30", &mut |f| panic!("no task names a report: {f}")).unwrap();
        assert!(all && lines.len() == 4 && lines[3].contains("paper-dcf-stocks") && lines[3].ends_with("admitted"), "{lines:?}");
    }

    #[test]
    fn a_task_outside_the_envelope_is_refused_for_each_field() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let base = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        let bad = |t: OrderTask, today: &str, word: &str| {
            let e = admit(&t, &env, today).unwrap_err();
            assert!(e.contains("NOT admitted") && e.contains(word), "{word}: {e}");
        };
        bad(OrderTask { broker: "alpaca-live".into(), ..base.clone() }, "2026-11-30", "broker");
        bad(OrderTask { symbol: "QQQ".into(), ..base.clone() }, "2026-11-30", "underlying QQQ");
        let step_a = parse_order_tasks(&tasks_text()).unwrap().remove(0);
        bad(OrderTask { symbol: "QQQ".into(), ..step_a.clone() }, "2026-11-30", "symbol QQQ");
        // The sleeve: unknown, a sleeve that is not built (its fields cannot be checked), and an instrument that the sleeve does not allow.
        bad(OrderTask { sleeve: "nope".into(), ..base.clone() }, "2026-11-30", "sleeve 'nope' is not in the envelope");
        bad(OrderTask { sleeve: "dcf-stocks".into(), ..step_a.clone() }, "2026-11-30", "the strategy targets runs the sleeve dcf-stocks only");
        bad(OrderTask { sleeve: "dcf-stocks".into(), instrument: "option".into(), ..step_a.clone() }, "2026-11-30", "instrument option is not in the instruments");
        bad(OrderTask { sleeve: "spy-a".into(), ..base.clone() }, "2026-11-30", "instrument option is not in the instruments");
        bad(OrderTask { sleeve: "spy-opt-b".into(), ..step_a.clone() }, "2026-11-30", "instrument stock is not in the instruments");
        bad(OrderTask { instrument: "future".into(), ..base.clone() }, "2026-11-30", "instrument");
        bad(OrderTask { latest_until: Some("15:56".into()), ..base.clone() }, "2026-11-30", "latest_until");
        assert!(admit(&OrderTask { latest_until: Some("15:55".into()), ..base.clone() }, &env, "2026-11-30").is_ok());
        bad(base.clone(), "2027-01-01", "in the past");
        assert!(admit(&base, &env, "2026-12-31").is_ok(), "the end day itself is inside");
        assert!(admit(&OrderTask { end: "2027-03-01".into(), ..base.clone() }, &env, "2026-11-30").is_ok());
        bad(OrderTask { end: "2027-03-03".into(), ..base.clone() }, "2026-11-30", "lives 93 days");
        assert!(admit(&OrderTask { end: "2027-03-02".into(), ..base.clone() }, &env, "2026-11-30").is_ok(), "92 days is the longest life");
        bad(OrderTask { end: "2026-11-29".into(), ..base.clone() }, "2026-11-28", "before the owner word");
        bad(OrderTask { owner_word: "nonsense".into(), ..base.clone() }, "2026-11-30", "not a date");
        bad(OrderTask { poll_secs: 0.0, ..base.clone() }, "2026-11-30", "poll_secs");
        let no_options = envelope_text().replace("allowed = true", "allowed = false");
        assert!(admit(&base, &parse_envelope(&no_options).unwrap(), "2026-11-30").unwrap_err().contains("options are not allowed"));
    }

    #[test]
    fn the_code_refuses_to_start_when_a_limit_of_the_envelope_and_of_the_code_differ() {
        let text = envelope_text();
        assert!(check_envelope_constants(&parse_envelope(&text).unwrap()).is_ok(), "the committed envelope equals the constants");
        let changes: [(&str, &str, &str); 34] = [
            ("host = \"https://paper-api.alpaca.markets\"", "host = \"https://example.com\"", "account.host"),
            ("version = 3", "version = 2", "version"),
            ("paper_only = true", "paper_only = false", "account.paper_only"),
            ("max_life_days = 92", "max_life_days = 93", "task.max_life_days"),
            ("latest_until_new_york = \"15:55\"", "latest_until_new_york = \"15:45\"", "task.latest_until_new_york"),
            ("earliest_new_york = \"09:35\"", "earliest_new_york = \"09:30\"", "task.earliest_new_york"),
            ("no_new_position_after_new_york = \"15:45\"", "no_new_position_after_new_york = \"15:50\"", "task.no_new_position_after_new_york"),
            ("order_types = [\"limit\"]", "order_types = [\"limit\", \"market\"]", "task.order_types"),
            ("time_in_force = [\"day\"]", "time_in_force = [\"day\", \"gtc\"]", "task.time_in_force"),
            ("brokers = [\"alpaca-paper\"]", "brokers = [\"alpaca-paper\", \"x\"]", "task.brokers"),
            ("symbols = [\"SPY\"]", "symbols = [\"SPY\", \"QQQ\"]", "sleeve spy-a symbols"),
            ("max_qty = 1 ", "max_qty = 2 ", "sleeve spy-a max_qty"),
            ("long_only = true              # control 8", "long_only = false             # control 8", "stock.long_only"),
            ("max_orders_per_day = 10", "max_orders_per_day = 11", "caps.max_orders_per_day"),
            ("max_orders_per_minute = 6", "max_orders_per_minute = 7", "caps.max_orders_per_minute"),
            ("max_requests_per_minute_per_sleeve = 60 ", "max_requests_per_minute_per_sleeve = 70 ", "caps.max_requests_per_minute_per_sleeve"),
            ("max_order_pct_of_sleeve = 5.0", "max_order_pct_of_sleeve = 6.0", "caps.max_order_pct_of_sleeve"),
            ("margin = false", "margin = true", "caps.margin"),
            ("daily_loss_pct = 2.0", "daily_loss_pct = 3.0", "stops.daily_loss_pct"),
            ("sleeve_drawdown_pct = 10.0", "sleeve_drawdown_pct = 12.0", "stops.sleeve_drawdown_pct"),
            ("max_api_errors = 3", "max_api_errors = 4", "stops.max_api_errors"),
            ("underlyings = [\"SPY\"]", "underlyings = [\"SPY\", \"QQQ\"]", "options.underlyings"),
            ("max_contracts = 1", "max_contracts = 2", "options.max_contracts"),
            ("max_open_positions = 1 ", "max_open_positions = 2 ", "options.max_open_positions"),
            ("multi_leg = false", "multi_leg = true", "options.multi_leg"),
            ("exercise_by_program = false", "exercise_by_program = true", "options.exercise_by_program"),
            ("limit_at_most_ask = true", "limit_at_most_ask = false", "options.limit_at_most_ask"),
            ("max_quote_age_secs = 15", "max_quote_age_secs = 30", "options.max_quote_age_secs"),
            ("max_spread_pct_of_mid = 10.0", "max_spread_pct_of_mid = 20.0", "options.max_spread_pct_of_mid"),
            ("min_open_interest = 500", "min_open_interest = 100", "options.min_open_interest"),
            ("min_days_to_expiry = 7 ", "min_days_to_expiry = 1 ", "options.min_days_to_expiry"),
            ("max_days_to_expiry = 45", "max_days_to_expiry = 90", "options.max_days_to_expiry"),
            ("close_before_new_york = \"15:00\"", "close_before_new_york = \"15:30\"", "options.close_before_new_york"),
            ("alert_last_trading_days = 2 ", "alert_last_trading_days = 1 ", "options.alert_last_trading_days"),
        ];
        for (from, to, name) in changes {
            assert!(text.contains(from), "the fixture text '{from}' is not in the envelope");
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name) && e.contains("no run starts"), "{name}: {e}");
        }
        // Control 6 g: the keys of the sleeve dcf-stocks (each once in the envelope).
        for (from, to, name) in [
            ("order_day_cap_per_name = 2", "order_day_cap_per_name = 3", "order_day_cap_per_name"),
            ("order_day_cap_extra = 4", "order_day_cap_extra = 5", "order_day_cap_extra"),
            ("order_day_cap_max = 44", "order_day_cap_max = 45", "order_day_cap_max"),
            ("order_day_extra_market_days = 3", "order_day_extra_market_days = 4", "order_day_extra_market_days"),
            ("rebalance_spread_max_market_days = 4", "rebalance_spread_max_market_days = 5", "rebalance_spread_max_market_days"),
            ("fraction_decimals = 4", "fraction_decimals = 6", "fraction_decimals"),
            ("max_names = 20", "max_names = 25", "max_names"),
            ("max_name_pct_at_rebalance = 5.0", "max_name_pct_at_rebalance = 6.0", "max_name_pct_at_rebalance"),
        ] {
            assert_eq!(text.matches(from).count(), 1, "{from}");
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        // The sleeve values (the second occurrence of a key is the sleeve spy-opt-b).
        let at = text.find("name = \"spy-opt-b\"").unwrap();
        let (head, tail) = text.split_at(at);
        for (from, to, name) in [("underlyings = [\"SPY\"]", "underlyings = [\"SPY\", \"QQQ\"]", "sleeve spy-opt-b underlyings"), ("capital_share_pct = 5.0", "capital_share_pct = 6.0", "sleeve spy-opt-b capital_share_pct"), ("instruments = [\"option\"]", "instruments = [\"option\", \"stock\"]", "sleeve spy-opt-b instruments")] {
            let e = check_envelope_constants(&parse_envelope(&format!("{head}{}", tail.replacen(from, to, 1))).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        for (from, to, name) in [("capital_share_pct = 15.0", "capital_share_pct = 7.0", "sleeve spy-a capital_share_pct"), ("instruments = [\"stock\"]", "instruments = [\"stock\", \"option\"]", "sleeve spy-a instruments")] {
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        // The shares together are at most the account; a sleeve of the code that is missing, or a name twice, is refused.
        let e = check_envelope_constants(&parse_envelope(&text.replace("capital_share_pct = 20.0", "capital_share_pct = 95.0")).unwrap()).unwrap_err();
        assert!(e.contains("the sum of the sleeve shares"), "{e}");
        let e = check_envelope_constants(&parse_envelope(&text.replacen("name = \"dcf-stocks\"", "name = \"spy-a\"", 1)).unwrap()).unwrap_err();
        assert!(e.contains("sleeve names"), "{e}");
        let e = check_envelope_constants(&parse_envelope(&text.replacen("name = \"spy-opt-b\"", "name = \"spy-opt-c\"", 1)).unwrap()).unwrap_err();
        assert!(e.contains("sleeve spy-opt-b: envelope missing"), "{e}");
        // The two flags that must stay true.
        for (from, to, name) in [("allowed = true", "allowed = false", "options.allowed"), ("max_loss_is_debit_x100 = true", "max_loss_is_debit_x100 = false", "options.max_loss_is_debit_x100")] {
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        assert!(parse_envelope("version = 1").is_err());
    }

    // ---- MAJ 6: the admission is strict

    #[test]
    fn the_task_file_and_the_envelope_refuse_an_unknown_field() {
        let good = tasks_text();
        assert!(parse_order_tasks(&good).is_ok());
        // A field of a task that the code does not know (max_qty = 50) and a key of the file (live = true).
        let with_qty = good.replacen("poll_secs = 5", "poll_secs = 5\nmax_qty = 50", 1);
        let e = parse_order_tasks(&with_qty).unwrap_err();
        assert!(e.contains("unknown field") && e.contains("max_qty"), "{e}");
        let with_live = format!("live = true\n{good}");
        let e = parse_order_tasks(&with_live).unwrap_err();
        assert!(e.contains("unknown field") && e.contains("live"), "{e}");
        assert!(parse_order_tasks(&good.replacen("poll_secs = 5", "poll_secs = 5\nlive = true", 1)).is_err());
        // The envelope: a top-level key, and a key inside a table.
        let env = envelope_text();
        assert!(parse_envelope(&env).is_ok());
        assert!(parse_envelope(&format!("max_qty = 50\n{env}")).unwrap_err().contains("unknown field"));
        for (from, to) in [("margin = false", "margin = false\nmax_qty = 50"), ("allowed = true", "allowed = true\nlive = true"), ("paper_only = true", "paper_only = true\nlive = true"), ("daily_loss_pct = 2.0", "daily_loss_pct = 2.0\nx = 1")] {
            let e = parse_envelope(&env.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains("unknown field"), "{from}: {e}");
        }
        // The same through the report of `fa algo admit`.
        assert!(admit_report(Path::new("."), &env, &with_qty, "2026-11-30", &mut |f| panic!("no task names a report: {f}")).is_err());
    }

    #[test]
    fn a_task_with_a_future_owner_word_an_unknown_strategy_or_no_task_is_not_admitted() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let base = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        let e = admit(&OrderTask { owner_word: "2026-12-01".into(), ..base.clone() }, &env, "2026-11-30").unwrap_err();
        assert!(e.contains("owner word is dated 2026-12-01, after today"), "{e}");
        assert!(admit(&OrderTask { owner_word: "2026-11-30".into(), ..base.clone() }, &env, "2026-11-30").is_ok(), "the day of the word is fine");
        let e = admit(&OrderTask { strategy: "momentum".into(), ..base.clone() }, &env, "2026-11-30").unwrap_err();
        assert!(e.contains("strategy 'momentum' is not a strategy of the code"), "{e}");
        let (lines, all) = admit_report(Path::new("."), &envelope_text(), "", "2026-11-30", &mut |f| panic!("no task names a report: {f}")).unwrap();
        assert!(!all && lines.iter().any(|l| l.contains("the file has no task")), "{lines:?}");
    }

    #[test]
    fn a_dcf_stocks_task_is_admitted_with_the_sleeve_history_and_its_send_needs_the_first_build_date() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let tasks = parse_order_tasks(&tasks_text()).unwrap();
        let committed = tasks.iter().find(|t| t.sleeve == SLEEVE_DCF).expect("the task is back with the scorecard (phase 3)").clone();
        // The first build is admitted (PR 477, Quality and Risk, 2026-12-04). The rest of the task equals the example; the checks below
        // use the task without the date.
        assert_eq!(committed.first_build_date.as_deref(), Some("2026-12-08"));
        let dcf = OrderTask { first_build_date: None, ..committed };
        assert_eq!(dcf, parse_order_tasks(DCF_TASK_EXAMPLE).unwrap().remove(0));
        admit(&dcf, &env, "2026-12-01").unwrap();
        // Another strategy on the sleeve, the strategy targets on another sleeve, or a symbol in the task: refused.
        for (t, want) in [
            (OrderTask { strategy: "demo".into(), ..dcf.clone() }, "the strategy targets runs the sleeve dcf-stocks only"),
            (OrderTask { sleeve: "spy-a".into(), ..dcf.clone() }, "the strategy targets runs the sleeve dcf-stocks only"),
            (OrderTask { symbol: "SPY".into(), ..dcf.clone() }, "the task names no symbol"),
            (OrderTask { end: "2027-03-31".into(), ..dcf.clone() }, "the envelope allows 92"),
        ] {
            let e = admit(&t, &env, "2026-12-01").unwrap_err();
            assert!(e.contains(want), "{want}: {e}");
        }
        let tasks = vec![dcf.clone()];
        // --send of the task is refused while first_build_date is not set; with it, the task check goes on.
        let req = TaskRequest { name: "paper-dcf-stocks", strategy: "targets", symbol: "", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "15:55", instrument: Instrument::Stock, sleeve: "dcf-stocks" };
        assert!(check_order_task(&req, &tasks, "2026-12-01").unwrap_err().contains("first_build_date is not set"));
        let with = vec![OrderTask { first_build_date: Some("2026-12-02".into()), ..dcf.clone() }];
        assert!(check_order_task(&req, &with, "2026-12-01").is_ok());
    }
