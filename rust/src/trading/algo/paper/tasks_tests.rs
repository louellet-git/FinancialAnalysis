use super::*;
use super::test_support::*;

    // ---- the cloud order task: what permits --send in a session

    const TASKS: &str = r#"
[[task]]
name = "paper-spy-step-a"
owner_word = "2026-11-30"
end = "2026-12-31"
strategy = "demo"
symbol = "SPY"
broker = "alpaca-paper"
latest_until = "11:55"
poll_secs = 5
sleeve = "spy-a"
"#;

    fn task_req<'a>() -> TaskRequest<'a> {
        TaskRequest { name: "paper-spy-step-a", strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "11:55", instrument: Instrument::Stock, sleeve: "spy-a" }
    }

    fn read_tasks(_: &Path) -> Result<String, String> {
        Ok(TASKS.to_string())
    }

    #[test]
    fn the_contract_list_host_of_the_data_module_is_the_paper_host_of_the_order_code() {
        // The data module never calls the order code (the score of the portfolio reaches market/alpaca.rs), so the
        // two constants are separate: this test keeps them equal.
        assert_eq!(crate::market::alpaca::TRADING_BASE, PAPER_HOST);
        assert_eq!(exact_host("https://paper-api.alpaca.markets/v2/orders"), Some("paper-api.alpaca.markets"));
        assert_eq!(exact_host("https://paper-api.alpaca.markets@evil.example/v2"), None);
    }

    #[test]
    fn the_committed_order_task_file_has_the_three_approved_entries() {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ORDER_TASKS_FILE)).unwrap();
        let want = OrderTask { name: "paper-spy-step-a".into(), owner_word: "2026-11-30".into(), end: "2026-12-31".into(), strategy: "demo".into(), symbol: "SPY".into(), broker: "alpaca-paper".into(), latest_until: Some("15:55".into()), window_reason: None, flat_at_close: false, poll_secs: 5.0, instrument: "stock".into(), sleeve: "spy-a".into(), first_build_date: None, report: None };
        let b = OrderTask { name: "paper-spy-option-b".into(), instrument: "option".into(), sleeve: "spy-opt-b".into(), ..want.clone() };
        let c = OrderTask { name: "paper-dcf-stocks".into(), end: "2027-03-02".into(), strategy: STRATEGY_TARGETS.into(), symbol: String::new(), sleeve: SLEEVE_DCF.into(), first_build_date: Some("2026-12-08".into()), ..want.clone() };
        assert_eq!(parse_order_tasks(&text).unwrap(), vec![want, b, c]);
        assert!(parse_order_tasks("task = 5").is_err());
        assert!(parse_order_tasks("").unwrap().is_empty());
    }

    #[test]
    fn a_session_send_is_refused_without_the_task_name_or_with_other_arguments_or_after_the_end_date() {
        let (mut env, repo) = host_env("task-session", None, &["PATH", "CLAUDECODE"]);
        env.entrypoint = Some("remote_trigger".into());
        let check = |r: &TaskRequest, today: &str| check_send_permission(&env, &repo, Some(r), read_tasks, today);
        // Refused without the task name (also with CCR_* alone).
        let e = check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").unwrap_err();
        assert!(e.starts_with(SESSION_REFUSAL) && e.contains("--order-task"), "{e}");
        let (mut ccr, repo2) = host_env("task-ccr", None, &["PATH", "CCR_SESSION_PROFILE"]);
        ccr.entrypoint = Some("remote_trigger".into());
        assert!(check_send_permission(&ccr, &repo2, None, read_tasks, "2026-11-30").is_err());
        // Refused with another name, symbol, strategy, broker, poll time or end time.
        let other = |f: &dyn Fn(&mut TaskRequest)| {
            let mut r = task_req();
            f(&mut r);
            check(&r, "2026-11-30").unwrap_err()
        };
        assert!(other(&|r| r.name = "paper-qqq").contains("no such task"));
        assert!(other(&|r| r.symbol = "QQQ").contains("--symbol is QQQ"));
        assert!(other(&|r| r.strategy = "other").contains("--strategy is other"));
        assert!(other(&|r| r.broker = None).contains("--broker is not set"));
        assert!(other(&|r| r.broker = Some("alpaca-live")).contains("--broker"));
        assert!(other(&|r| r.poll_secs = 1.0).contains("--poll-secs is 1"));
        assert!(other(&|r| r.until = "11:56").contains("--until is 11:56, the task allows at most 11:55"));
        assert!(other(&|r| r.until = "15:55").contains("--until"), "the default --until is too late");
        assert!(other(&|r| r.until = "late").contains("--until"));
        // Refused after the end date (and before the owner word).
        let e = check(&task_req(), "2027-01-01").unwrap_err();
        assert!(e.contains("ended on 2026-12-31"), "{e}");
        assert!(check(&task_req(), "2026-11-29").unwrap_err().contains("after today"));
        // The file is unreadable or has no such entry: refused.
        assert!(check_send_permission(&env, &repo, Some(&task_req()), |_| Err("missing".into()), "2026-11-30").is_err());
        assert!(check_send_permission(&env, &repo, Some(&task_req()), |_| Ok(String::new()), "2026-11-30").unwrap_err().contains("no such task"));
        // The exact command is accepted in a session (no host file is needed), also on the last day.
        assert!(check(&task_req(), "2026-11-30").is_ok());
        assert!(check(&task_req(), "2026-12-31").is_ok());
        assert!(check(&TaskRequest { until: "10:30", ..task_req() }, "2026-12-01").is_ok(), "an earlier end time is allowed");
    }

    #[test]
    fn on_the_laptop_the_order_host_file_rule_stays_with_or_without_the_task() {
        let (env, repo) = host_env("task-laptop-nofile", None, &["PATH"]);
        let e = check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").unwrap_err();
        assert!(e.contains("mkdir"), "{e}");
        let e = check_send_permission(&env, &repo, Some(&task_req()), read_tasks, "2026-11-30").unwrap_err();
        assert!(e.contains("mkdir"), "a valid task name does not replace the host file: {e}");
        let (env, repo) = host_env("task-laptop-file", Some("laptop-7\n"), &["PATH"]);
        assert!(check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").is_ok());
        // A task name that is given must be right on the laptop too.
        assert!(check_send_permission(&env, &repo, Some(&TaskRequest { symbol: "QQQ", ..task_req() }), read_tasks, "2026-11-30").is_err());
        assert!(check_send_permission(&env, &repo, Some(&task_req()), read_tasks, "2027-02-01").is_err());
    }

    #[test]
    fn the_approved_task_in_a_session_reaches_the_account_check_and_other_commands_make_no_request() {
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut env, _) = host_env("task-plan", None, &["PATH", "CLAUDECODE", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let exact = "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send --order-task paper-spy-step-a";
        let (w, log, dir) = (world(), Rc::new(RefCell::new(vec![])), tmp("task-plan"));
        let (log2, w2) = (log.clone(), w.clone());
        let mode = plan_mode(&opts(exact), &repo, &env, "2026-11-30", || Some(PaperKeys::new(KEY, SECRET)), move |_k| Box::new(Mock { log: log2, w: w2 })).unwrap().unwrap();
        assert!(log.borrow().is_empty(), "choosing the mode makes no request");
        // Then the account check runs (a mock transport): the first request is the account.
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        assert_eq!((h.paper_check.as_str(), log.borrow()[0].url.as_str()), ("yes", "https://paper-api.alpaca.markets/v2/account"));
        // The same command without the task name, with another poll time, with a late end time or after the end date: refused, no key read, no transport.
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        for (cmd, day, word) in [
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send", "2026-11-30", "--order-task"),
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 2 --until 11:55 --send --order-task paper-spy-step-a", "2026-11-30", "--poll-secs"),
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 15:56 --send --order-task paper-spy-step-a", "2026-11-30", "--until"),
            (exact, "2027-01-01", "ended on"),
        ] {
            let e = plan_mode(&opts(cmd), &repo, &env, day, no_keys, boom).err().unwrap_or_else(|| panic!("not refused: {cmd}"));
            assert!(e.contains(word), "{cmd}: {e}");
        }
        // Without --send the run is a rehearsal: the same task check (an ended task is refused), and no key and no transport.
        let e = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2027-01-01", no_keys, boom).err().unwrap();
        assert!(e.contains("ended on"), "{e}");
        let m = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2026-11-30", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }

    #[test]
    fn the_firing_command_of_the_dcf_task_passes_the_task_check_only_with_the_task_poll_time() {
        // 2026-12-07: the three dcf-stocks firings ran without --poll-secs 5; the default 2 s is not the task value, so the run stopped
        // with exit 64 before any request. The firing text must carry --poll-secs 5.
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut env, _) = host_env("dcf-cmd", None, &["PATH", "CLAUDECODE", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        let old = "--strategy targets --broker alpaca-paper --send --order-task paper-dcf-stocks --until 11:48";
        let e = plan_mode(&opts(old), &repo, &env, "2026-12-08", no_keys, boom).err().expect("the old firing command is refused");
        assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
        let fixed = "--strategy targets --broker alpaca-paper --poll-secs 5 --send --order-task paper-dcf-stocks --until 11:48";
        // The fixed command passes the task check and reaches the key read (no keys here: refused at that step, no transport).
        let e = plan_mode(&opts(fixed), &repo, &env, "2026-12-08", || None, boom).err().expect("no keys: refused");
        assert!(e.starts_with("--send needs ALPACA_PAPER_KEY_ID"), "{e}");
        // The dry run is a rehearsal: the same commands without --send give the same task check, in any session, with no key and no transport.
        let (mut cli, _) = host_env("dcf-cmd-dry", None, &["PATH", "CLAUDECODE"]);
        cli.entrypoint = Some("cli".into());
        let e = plan_mode(&opts(&old.replace(" --send", "")), &repo, &cli, "2026-12-08", no_keys, boom).err().expect("the dry run of the old command is refused");
        assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
        let m = plan_mode(&opts(&fixed.replace(" --send", "")), &repo, &cli, "2026-12-08", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }

    #[test]
    fn the_order_task_sends_only_from_a_scheduled_firing() {
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let exact = "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send --order-task paper-spy-step-a";
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        for entry in [None, Some(""), Some("remote"), Some("cli")] {
            let (mut env, _) = host_env("task-entry", None, &["PATH", "CLAUDECODE"]);
            env.entrypoint = entry.map(String::from);
            let e = plan_mode(&opts(exact), &repo, &env, "2026-11-30", no_keys, boom).err().unwrap_or_else(|| panic!("not refused: {entry:?}"));
            assert_eq!(e, "the order task sends only from a scheduled firing (CLAUDE_CODE_ENTRYPOINT=remote_trigger); this session is not one", "{entry:?}");
        }
        // remote_trigger: accepted, the account check follows (mock).
        let (mut env, _) = host_env("task-entry-ok", None, &["PATH", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let (w, log, dir) = (world(), Rc::new(RefCell::new(vec![])), tmp("task-entry-ok"));
        let (log2, w2) = (log.clone(), w.clone());
        let mode = plan_mode(&opts(exact), &repo, &env, "2026-11-30", || Some(PaperKeys::new(KEY, SECRET)), move |_k| Box::new(Mock { log: log2, w: w2 })).unwrap().unwrap();
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        assert_eq!(log.borrow()[0].url.as_str(), "https://paper-api.alpaca.markets/v2/account");
        // A dry run with the task name and no entry point stays a dry run.
        let (env, _) = host_env("task-entry-dry", None, &["PATH", "CLAUDECODE"]);
        let m = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2026-11-30", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }
