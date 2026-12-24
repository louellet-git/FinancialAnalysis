//! The tests of `cli.rs`.

use super::*;
use crate::trading::algo::source::Replay;
use crate::trading::algo::Input;

const TODAY: &str = "2026-11-30";

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

#[test]
fn the_daily_closes_ask_alpaca_for_the_dot_form_and_keep_each_close_under_each_name() {
    // 2026-12-08: BF-B and MOG-A of the benchmark list made two chunks HTTP 400 ("invalid symbol: BF-B"), and the held ADT, CAG and MGM had no close.
    let names: Vec<String> = ["ADT", "BF-B", "BF.B", "MOG-A"].iter().map(|s| s.to_string()).collect();
    let m = alpaca_symbols_of(&names);
    assert_eq!(m.keys().cloned().collect::<Vec<_>>(), ["ADT", "BF.B", "MOG.A"]);
    assert!(m.keys().all(|k| !k.contains('-')));
    assert_eq!(m["BF.B"], ["BF-B", "BF.B"]);
    assert_eq!(m["MOG.A"], ["MOG-A"]);
    assert_eq!(m["ADT"], ["ADT"]);
}

#[test]
fn the_simulator_files_of_a_day_carry_the_sleeve_and_the_stop_file_stays_one() {
    let dir = Path::new("/r/data/processed/algo/2026-12-01");
    let a = sim_file(dir, "demo", paper::sleeve_for(Instrument::Stock), "inputs.jsonl");
    let b = sim_file(dir, "demo", paper::sleeve_for(Instrument::Option), "inputs.jsonl");
    assert_eq!(a, Path::new("/r/data/processed/algo/2026-12-01/demo-spy-a-inputs.jsonl"));
    assert_eq!(b, Path::new("/r/data/processed/algo/2026-12-01/demo-spy-opt-b-inputs.jsonl"));
    assert_ne!(sim_file(dir, "demo", "spy-a", "journal.jsonl"), sim_file(dir, "demo", "spy-opt-b", "journal.jsonl"));
    assert_ne!(sim_file(dir, "demo", "spy-a", "summary.json"), sim_file(dir, "demo", "spy-opt-b", "summary.json"));
    // One STOP file for the machine: both sleeves read the same path.
    let o1 = opts("--strategy demo --broker alpaca-paper");
    let o2 = opts("--strategy demo --broker alpaca-paper --instrument option");
    assert_eq!(config(&o1, Path::new("/r"), "x").unwrap().stop_file, config(&o2, Path::new("/r"), "x").unwrap().stop_file);
}

#[test]
fn poll_rate_is_limited() {
    assert!((requests_per_min(DEFAULT_POLL_SECS, 1) - 30.0).abs() < 1e-9);
    assert!(parse_opts(&args("--strategy demo")).is_ok());
    assert!(parse_opts(&args("--strategy demo --poll-secs 1")).is_ok()); // 60 a minute: the whole 60 of one sleeve (S3)
    assert!(parse_opts(&args("--strategy demo --poll-secs 0.75")).unwrap_err().contains("80 requests"));
    assert!(parse_opts(&args("--strategy demo --poll-secs 0.5")).unwrap_err().contains("120 requests"));
    let e = parse_opts(&args("--strategy demo --poll-secs 0.4")).unwrap_err();
    assert!(e.contains("150 requests"), "{e}");
    assert!(parse_opts(&args("--strategy other")).is_err());
    assert!(parse_opts(&args("--strategy demo --until 25:00")).is_err());
}

// ---- the mode choice and the start gate (the mutant `send = true` must fail here)

struct Nop(std::rc::Rc<std::cell::Cell<usize>>, String);
impl paper::Transport for Nop {
    fn send(&mut self, _m: paper::Method, _u: &str, _b: Option<&str>) -> Result<paper::Reply, String> {
        self.0.set(self.0.get() + 1);
        Ok(paper::Reply { status: 200, body: self.1.clone() })
    }
}

fn opts(s: &str) -> Opts {
    parse_opts(&args(s)).unwrap()
}

#[test]
fn the_close_only_flag_needs_the_option_sleeve_send_and_an_order_task() {
    let base = "--strategy demo --symbol SPY --broker alpaca-paper --instrument option --poll-secs 5 --until 15:55";
    let o = opts(&format!("{base} --send --order-task paper-spy-option-b --close-only"));
    assert!(o.close_only && o.send && o.instrument == Instrument::Option);
    assert!(!opts(&format!("{base} --send --order-task paper-spy-option-b")).close_only);
    // Each missing part refuses: no --send (a dry close-only is not built), no order task, the stock instrument.
    for bad in [format!("{base} --order-task paper-spy-option-b --close-only"), format!("{base} --send --close-only"), "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --send --order-task paper-spy-step-a --close-only".to_string()] {
        let e = parse_opts(&args(&bad)).unwrap_err();
        assert!(e.contains("--close-only needs"), "{bad}: {e}");
    }
    assert!(USAGE.contains("--close-only") && USAGE.contains("CLOSE FILLED"));
}

fn host_env(name: &str, text: Option<&str>, vars: &[&str]) -> paper::OrderEnv {
    let dir = std::env::temp_dir().join(format!("fa-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("order-host");
    if let Some(t) = text {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, t).unwrap();
    }
    paper::OrderEnv { vars: vars.iter().map(|s| s.to_string()).collect(), host_file: Some(file), hostname: "box-1".into(), windows: false, entrypoint: None }
}

fn make(count: &std::rc::Rc<std::cell::Cell<usize>>) -> impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport> {
    let c = count.clone();
    move |_k| Box::new(Nop(c, "{}".into()))
}

#[test]
fn without_send_the_mode_is_a_dry_run_even_when_the_paper_keys_are_set() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let repo = Path::new("/repo");
    // Even a good host file and set keys: no --send is a dry run, the keys are never read, no transport is made.
    let env = host_env("dry-keys", Some("box-1\n"), &["PATH"]);
    let keys = || -> Option<paper::PaperKeys> { panic!("the keys were read without --send") };
    let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made without --send") };
    let m = plan_mode(&opts("--strategy demo --broker alpaca-paper"), repo, &env, TODAY, keys, boom).unwrap();
    assert!(matches!(m, Some(paper::Mode::DryRun)));
    // Keys that are set do not change it.
    let m = plan_mode(&opts("--strategy demo --broker alpaca-paper"), repo, &env, TODAY, || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).unwrap();
    assert!(matches!(m, Some(paper::Mode::DryRun)));
    assert_eq!(count.get(), 0);
    // No broker: no mode at all.
    assert!(plan_mode(&opts("--strategy demo"), repo, &env, TODAY, || None, make(&count)).unwrap().is_none());
}

#[test]
fn send_without_a_broker_is_an_error_and_a_foreign_broker_is_refused() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let env = host_env("nobroker", Some("box-1\n"), &["PATH"]);
    let mut o = opts("--strategy demo");
    o.send = true; // parse_opts refuses this form; the mode choice refuses it too
    assert!(plan_mode(&o, Path::new("/repo"), &env, TODAY, || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).is_err());
    assert!(parse_opts(&args("--strategy demo --send")).is_err());
    assert!(parse_opts(&args("--strategy demo --broker alpaca-live --send")).is_err());
    assert_eq!(count.get(), 0);
}

#[test]
fn send_makes_a_transport_only_on_an_order_host_with_keys() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let o = opts("--strategy demo --broker alpaca-paper --send");
    let keys = || Some(paper::PaperKeys::new("k-1234", "s-1234"));
    // The good machine: the mode is Send, and no request was made by choosing it.
    let env = host_env("send-ok", Some("box-1\n"), &["PATH"]);
    assert!(matches!(plan_mode(&o, Path::new("/repo"), &env, TODAY, keys, make(&count)).unwrap(), Some(paper::Mode::Send(..))));
    assert_eq!(count.get(), 0);
    // A cloud session, a missing file, another host name: refused, and the keys are not even read.
    let no_keys = || -> Option<paper::PaperKeys> { panic!("the keys were read before the machine check") };
    let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
    for (name, text, vars, word) in [("cloud", Some("box-1\n"), vec!["CLAUDECODE"], "Claude Code or cloud session"), ("missing", None, vec!["PATH"], "mkdir"), ("other", Some("else\n"), vec!["PATH"], "not the host name")] {
        let env = host_env(&format!("send-{name}"), text, &vars);
        let e = plan_mode(&o, Path::new("/repo"), &env, TODAY, no_keys, boom).err().unwrap_or_else(|| panic!("{name} was not refused"));
        assert!(e.contains(word), "{name}: {e}");
    }
    // --send on the good machine without the paper keys: refused.
    let e = plan_mode(&o, Path::new("/repo"), &env, TODAY, || None, make(&count)).err().unwrap();
    assert!(e.contains("ALPACA_PAPER_KEY_ID") && e.contains("No request was made"), "{e}");
}

#[test]
fn the_start_gate_without_paper_keys_makes_no_request_and_with_keys_reads_the_clock_once() {
    let monday = 1_790_000_000i64; // 10:13:20 New York
    let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made without the paper keys") };
    assert_eq!(clock_gate(None, monday, boom).unwrap(), None);
    let closed = clock_gate(None, monday + 5 * 86_400, boom).unwrap().unwrap();
    assert!(closed.contains("New York hours rule") && closed.contains("holidays are not known"), "{closed}");
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let c = count.clone();
    let open = clock_gate(Some(paper::PaperKeys::new("k-1234", "s-1234")), monday, move |_| Box::new(Nop(c, "{\"is_open\": false, \"next_open\": \"2026-09-22T09:30:00-04:00\"}".into()))).unwrap();
    assert_eq!(open.unwrap(), "market closed (Alpaca clock): next open 2026-09-22T09:30:00-04:00");
    assert_eq!(count.get(), 1, "one clock read");
    // An unreadable clock refuses to start.
    let c = count.clone();
    let e = clock_gate(Some(paper::PaperKeys::new("k-1234", "s-1234")), monday, move |_| Box::new(Nop(c, "nonsense".into()))).unwrap_err();
    assert!(e.contains("fail closed"), "{e}");
}

#[test]
fn order_task_options_and_the_kill_file_of_the_repo() {
    let o = opts("--strategy demo --broker alpaca-paper --order-task paper-spy-step-a");
    assert_eq!(o.order_task.as_deref(), Some("paper-spy-step-a"));
    assert!(parse_opts(&args("--strategy demo --order-task x")).is_err(), "a task needs the broker");
    assert!(parse_opts(&args("--strategy demo --broker alpaca-paper --order-task")).is_err());
    assert!(opts("--strategy demo").order_task.is_none());
    let dir = std::env::temp_dir().join(format!("fa-cli-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading").join("algo")).unwrap();
    assert!(check_kill_file(&dir).is_ok());
    std::fs::write(dir.join("trading").join("algo").join("KILL"), "stop\n").unwrap();
    let e = check_kill_file(&dir).unwrap_err();
    assert!(e.contains("kill file") && e.contains("KILL") && e.contains("no run starts"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
    // The replay does not read it (a replay changes nothing at a broker).
    assert!(config(&opts("--strategy demo"), &dir, "x").unwrap().kill_file.is_none());
}

#[test]
fn the_kill_file_on_origin_main_stops_a_run_and_any_error_stops_it_too() {
    let run = |script: Vec<Result<(i32, String), String>>| {
        let mut it = script.into_iter();
        let mut calls: Vec<String> = vec![];
        let r = check_remote_kill(&mut |a: &[&str]| {
            calls.push(a.join(" "));
            it.next().unwrap_or(Err("no more answers".into()))
        });
        (r, calls)
    };
    let ok = || Ok((0, String::new()));
    let missing = || Ok((128, "fatal: path 'trading/algo/KILL' does not exist in 'origin/main'".to_string()));
    // Clean: fetched, readable, no file.
    let (r, calls) = run(vec![ok(), ok(), missing()]);
    assert!(r.is_ok());
    assert_eq!(calls, vec!["fetch origin main", "rev-parse --verify --quiet origin/main^{commit}", "cat-file -e origin/main:trading/algo/KILL"]);
    // The file exists: stop.
    assert!(run(vec![ok(), ok(), ok()]).0.unwrap_err().contains("exists on origin/main"));
    // Each error stops (fail closed): the fetch, the ref, the read, a timeout, an unknown message.
    for (name, script) in [
        ("fetch code", vec![Ok((1, "could not resolve host".to_string()))]),
        ("fetch error", vec![Err("git timed out after 60 s".to_string())]),
        ("no ref", vec![ok(), Ok((1, String::new()))]),
        ("read error", vec![ok(), ok(), Err("git did not start".to_string())]),
        ("unknown message", vec![ok(), ok(), Ok((128, "fatal: unable to read tree".to_string()))]),
    ] {
        let e = run(script).0.unwrap_err();
        assert!(e.contains("fail closed"), "{name}: {e}");
    }
}

#[test]
fn the_real_git_runner_sees_a_kill_file_committed_to_main_and_a_missing_origin() {
    let dir = std::env::temp_dir().join(format!("fa-cli-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |wd: &Path, a: &[&str]| {
        let st = std::process::Command::new("git").arg("-C").arg(wd).args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "init.defaultBranch=main"]).args(a).output().unwrap();
        assert!(st.status.success(), "{a:?}: {}", String::from_utf8_lossy(&st.stderr));
    };
    let (origin, work) = (dir.join("origin.git"), dir.join("work"));
    std::fs::create_dir_all(&origin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    git(&origin, &["init", "--bare"]);
    git(&work, &["init"]);
    git(&work, &["remote", "add", "origin", origin.to_str().unwrap()]);
    std::fs::write(work.join("README"), "x").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "-m", "one"]);
    git(&work, &["branch", "-M", "main"]);
    git(&work, &["push", "origin", "main"]);
    assert!(check_remote_kill(&mut git_runner(work.clone(), 60)).is_ok(), "no file on main: the run may go");
    std::fs::create_dir_all(work.join("trading").join("algo")).unwrap();
    std::fs::write(work.join("trading").join("algo").join("KILL"), "stop").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "-m", "kill"]);
    git(&work, &["push", "origin", "main"]);
    // A second checkout that does not have the file in its working tree still sees it on origin.
    let other = dir.join("other");
    git(&dir, &["clone", origin.to_str().unwrap(), other.to_str().unwrap()]);
    git(&other, &["reset", "--hard", "HEAD~1"]);
    assert!(!other.join("trading").join("algo").join("KILL").exists());
    assert!(check_remote_kill(&mut git_runner(other.clone(), 60)).unwrap_err().contains("exists on origin/main"));
    // The origin is gone: the fetch fails, and the run is stopped.
    git(&work, &["remote", "set-url", "origin", dir.join("nowhere.git").to_str().unwrap()]);
    assert!(check_remote_kill(&mut git_runner(work.clone(), 60)).unwrap_err().contains("fail closed"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_untracked_report_form_is_refused_and_the_same_form_on_main_is_admitted() {
    let dir = std::env::temp_dir().join(format!("fa-cli-report-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let git = |wd: &Path, a: &[&str]| {
        let st = std::process::Command::new("git").arg("-C").arg(wd).args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "init.defaultBranch=main"]).args(a).output().unwrap();
        assert!(st.status.success(), "{a:?}: {}", String::from_utf8_lossy(&st.stderr));
    };
    let (origin, work) = (dir.join("origin.git"), dir.join("work"));
    std::fs::create_dir_all(&origin).unwrap();
    std::fs::create_dir_all(work.join("trading/algo")).unwrap();
    std::fs::create_dir_all(work.join("reports")).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    std::fs::copy(root.join(paper::ENVELOPE_FILE), work.join(paper::ENVELOPE_FILE)).unwrap();
    let tasks = std::fs::read_to_string(root.join(paper::ORDER_TASKS_FILE)).unwrap().replacen("name = \"paper-spy-step-a\"\n", "name = \"paper-spy-step-a\"\nreport = \"reports/r.json\"\n", 1);
    std::fs::write(work.join(paper::ORDER_TASKS_FILE), tasks).unwrap();
    git(&origin, &["init", "--bare"]);
    git(&work, &["init"]);
    git(&work, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&work, &["add", "trading"]);
    git(&work, &["commit", "-m", "one"]);
    git(&work, &["branch", "-M", "main"]);
    git(&work, &["push", "origin", "main"]);
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
    let open = || admission(&work, false, Some("paper-spy-step-a"), TODAY, &read);
    // The form is good and has the verdict pass, but nobody reviewed it: it is not on main.
    let form = super::super::report_form::tests::sample();
    std::fs::write(work.join("reports/r.json"), form.to_json().unwrap()).unwrap();
    assert!(open().unwrap_err().contains("not on origin/main"));
    // A local commit is not main.
    git(&work, &["add", "reports"]);
    git(&work, &["commit", "-m", "form"]);
    assert!(open().unwrap_err().contains("not on origin/main"));
    git(&work, &["push", "origin", "main"]);
    assert_eq!(open(), Ok(()));
    // An edit of the checkout after the review.
    let mut edited = form;
    edited.trades = Some(9999);
    std::fs::write(work.join("reports/r.json"), edited.to_json().unwrap()).unwrap();
    assert!(open().unwrap_err().contains("different from the one on origin/main"));
    // A close never reads it, also when the origin is gone.
    git(&work, &["remote", "set-url", "origin", dir.join("nowhere.git").to_str().unwrap()]);
    assert!(open().unwrap_err().contains("fail closed"));
    assert_eq!(admission(&work, true, Some("paper-spy-step-a"), TODAY, &read), Ok(()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_kill_file_that_cannot_be_checked_counts_as_present() {
    let dir = std::env::temp_dir().join(format!("fa-cli-marker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!super::super::marker_present(&dir.join("none")));
    std::fs::write(dir.join("file"), "x").unwrap();
    assert!(super::super::marker_present(&dir.join("file")));
    // A parent that is a file: the error is not "not found" (ENOTDIR), so it counts as a stop.
    #[cfg(unix)]
    assert!(super::super::marker_present(&dir.join("file").join("KILL")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_order_task_run_refuses_each_free_option() {
    let base = "--strategy demo --broker alpaca-paper --order-task paper-spy-step-a";
    for flag in ["--stale-secs 100", "--max-pos 5", "--max-loss 9", "--spread-share 0.5", "--latency-ms 1", "--fee 0.1", "--date 2026-11-30"] {
        let e = parse_opts(&args(&format!("{base} {flag}"))).unwrap_err();
        assert!(e.contains(flag.split_whitespace().next().unwrap()) && e.contains("not allowed with --order-task"), "{flag}: {e}");
        // Without the task the same option is fine (a simulator run).
        assert!(parse_opts(&args(&format!("--strategy demo {flag}"))).is_ok(), "{flag}");
    }
    assert!(parse_opts(&args(&format!("{base} --symbol SPY --poll-secs 5 --until 11:55 --send"))).is_ok());
}

#[test]
fn the_instrument_option_is_parsed_and_the_task_pins_it() {
    assert_eq!(opts("--strategy demo").instrument, Instrument::Stock);
    assert_eq!(opts("--strategy demo --broker alpaca-paper --instrument option").instrument, Instrument::Option);
    assert!(parse_opts(&args("--strategy demo --instrument option")).unwrap_err().contains("needs --broker"));
    assert!(parse_opts(&args("--strategy demo --broker alpaca-paper --instrument future")).is_err());
    let tasks = paper::parse_order_tasks(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(paper::ORDER_TASKS_FILE)).unwrap()).unwrap();
    let req = |name, instrument| paper::TaskRequest { name, strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "09:45", instrument, sleeve: paper::sleeve_for(instrument) };
    assert!(paper::check_order_task(&req("paper-spy-option-b", Instrument::Option), &tasks, TODAY).is_ok());
    assert!(paper::check_order_task(&req("paper-spy-option-b", Instrument::Stock), &tasks, TODAY).unwrap_err().contains("--instrument"));
    assert!(paper::check_order_task(&req("paper-spy-step-a", Instrument::Option), &tasks, TODAY).unwrap_err().contains("--instrument"));
    assert!(paper::check_order_task(&req("paper-spy-step-a", Instrument::Stock), &tasks, TODAY).is_ok());
}

#[test]
fn a_failed_warm_up_stops_a_broker_run_and_never_leaves_a_start_price_of_the_premium() {
    let ok = warm_up_outcome(Ok(("warm-up: x".into(), 700.5)), true).unwrap();
    assert_eq!(ok, ("warm-up: x".to_string(), Some(700.5)));
    let e = warm_up_outcome(Err("no bars".into()), true).unwrap_err();
    assert!(e.contains("no run starts") && e.contains("no bars"), "{e}");
    // Without a broker the run goes on with an empty window and no start price.
    let (text, last) = warm_up_outcome(Err("no bars".into()), false).unwrap();
    assert!(text.contains("the window fills") && last.is_none());
}

#[test]
fn an_order_task_is_admitted_in_a_dry_run_too_before_any_key_is_read() {
    let keys_never = || -> Option<paper::PaperKeys> { panic!("the keys were read before the admission") };
    let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
    let env = host_env("admit-dry", Some("box-1\n"), &["PATH"]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dry_task = opts("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --order-task paper-spy-step-a");
    let e = plan_mode_with(&dry_task, &root, &env, TODAY, || Err("task x is NOT admitted".into()), keys_never, boom).err().unwrap();
    assert!(e.contains("NOT admitted"), "{e}");
    let ran = std::cell::Cell::new(false);
    let m = plan_mode_with(&dry_task, &root, &env, TODAY, || { ran.set(true); Ok(()) }, keys_never, boom).unwrap();
    assert!(matches!(m, Some(paper::Mode::DryRun)) && ran.get());
    // The dry run is a rehearsal: the task check of the --send run comes first (here the default poll time 2 s), before the admission.
    let other = opts("--strategy demo --symbol SPY --broker alpaca-paper --until 11:55 --order-task paper-spy-step-a");
    let e = plan_mode_with(&other, &root, &env, TODAY, || panic!("the admission ran before the task check"), keys_never, boom).err().unwrap();
    assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
    // The real admission: a task name that is not in the committed file is refused in a dry run before anything else.
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
    assert!(paper::admit_send(&root, Some("paper-spy-step-a"), TODAY, &read).is_ok());
    assert!(paper::admit_send(&root, Some("no-such-task"), TODAY, &read).unwrap_err().contains("no such task"));
    // A task whose report form is bad: a run that can open is refused, a close-only run is not.
    let bad = |p: &Path| read(p).map(|s| if p.ends_with(paper::ORDER_TASKS_FILE) { s.replacen("name = \"paper-spy-step-a\"\n", "name = \"paper-spy-step-a\"\nreport = \"no/such/report.json\"\n", 1) } else { s });
    assert!(admission(&root, false, Some("paper-spy-step-a"), TODAY, &bad).unwrap_err().contains("report no/such/report.json"));
    assert_eq!(admission(&root, true, Some("paper-spy-step-a"), TODAY, &bad), Ok(()));
    assert_eq!(admission(&root, false, Some("paper-spy-step-a"), TODAY, &read), Ok(()));
    assert!(paper::admit_send(&root, Some("paper-spy-step-a"), "2027-02-01", &read).unwrap_err().contains("NOT admitted"));
}

#[test]
fn the_admission_runs_after_the_guards_and_before_the_keys_are_read() {
    let o = opts("--strategy demo --broker alpaca-paper --send");
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let keys_never = || -> Option<paper::PaperKeys> { panic!("the keys were read before the admission") };
    let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
    let env = host_env("admit-order", Some("box-1\n"), &["PATH"]);
    let e = plan_mode_with(&o, Path::new("/repo"), &env, TODAY, || Err("task x is NOT admitted".into()), keys_never, boom).err().unwrap();
    assert!(e.contains("NOT admitted"), "{e}");
    // A guard that refuses comes first: the admission is not even called.
    let cloud = host_env("admit-cloud", Some("box-1\n"), &["CLAUDECODE"]);
    let e = plan_mode_with(&o, Path::new("/repo"), &cloud, TODAY, || panic!("the admission ran before the guard"), keys_never, boom).err().unwrap();
    assert!(e.contains("Claude Code or cloud session"), "{e}");
    // Admitted: the keys are read next.
    let m = plan_mode_with(&o, Path::new("/repo"), &env, TODAY, || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).unwrap();
    assert!(matches!(m, Some(paper::Mode::Send(..))));
    // Without --send no admission is needed and none runs.
    let dry = opts("--strategy demo --broker alpaca-paper");
    assert!(plan_mode_with(&dry, Path::new("/repo"), &env, TODAY, || panic!("admission in a dry run"), keys_never, boom).is_ok());
}

#[test]
fn fa_algo_admit_gives_the_exit_codes_0_1_and_64() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dir = std::env::temp_dir().join(format!("fa-cli-admit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading").join("algo")).unwrap();
    std::fs::copy(root.join(paper::ENVELOPE_FILE), dir.join(paper::ENVELOPE_FILE)).unwrap();
    let tasks = dir.join("tasks.toml");
    std::fs::copy(root.join(paper::ORDER_TASKS_FILE), &tasks).unwrap();
    let file = tasks.to_str().unwrap().to_string();
    let file2 = file.clone();
    // The committed file ends 2026-12-31: admitted until then (the test date is the real date, so only the end rule can change it).
    let code = admit_command(&dir, std::slice::from_ref(&file)).unwrap();
    let today = ny_day(now_utc()).0;
    assert!(code == 0 || today.as_str() > "2026-12-31" || today.as_str() < "2026-11-30", "the committed tasks are admitted between the owner word and the end");
    // A task outside the envelope: exit 1. A missing file: 1. Usage: 64.
    std::fs::write(&tasks, "[[task]]\nname = \"x\"\nowner_word = \"2026-11-30\"\nend = \"2030-01-01\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"11:55\"\npoll_secs = 5\n").unwrap();
    assert_eq!(admit_command(&dir, &[file]).unwrap(), 1);
    assert_eq!(admit_command(&dir, &["/no/such/file".to_string()]).unwrap(), 1);
    // A task of the sleeve dcf-stocks (blocked until its stops use its own value): exit 1; the committed tasks stay admitted.
    std::fs::write(&tasks, format!("{}\n[[task]]\nname = \"paper-dcf\"\nowner_word = \"2026-11-30\"\nend = \"2026-12-31\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"11:55\"\npoll_secs = 5\nsleeve = \"dcf-stocks\"\n", std::fs::read_to_string(root.join(paper::ORDER_TASKS_FILE)).unwrap())).unwrap();
    assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
    std::fs::copy(root.join(paper::ORDER_TASKS_FILE), &tasks).unwrap();
    let today = ny_day(now_utc()).0;
    assert!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap() == 0 || today.as_str() > "2026-12-31" || today.as_str() < "2026-11-30");
    // A file with no task admits nothing: exit 1. A file with an unknown field: exit 1.
    std::fs::write(&tasks, "# no task\n").unwrap();
    assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
    std::fs::write(&tasks, "live = true\n").unwrap();
    assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
    assert_eq!(admit_command(&dir, &[]).unwrap(), 64);
    assert_eq!(admit_command(&dir, &["a".to_string(), "b".to_string()]).unwrap(), 64);
    assert_eq!(report_command(&dir, &[]).unwrap(), 64);
    assert_eq!(gate_command(&dir, &["x".to_string()]).unwrap(), 64);
    assert_eq!(gate_command(&dir, &[]).unwrap(), 1, "no envelope: fail closed");
    assert_eq!(report_command(&dir, &["--date".to_string(), "bad".to_string()]).unwrap(), 64);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_cleared_file_is_read_from_origin_main_like_the_kill_file() {
    let run = |script: Vec<Result<(i32, String), String>>| {
        let mut it = script.into_iter();
        let mut calls: Vec<String> = vec![];
        let r = remote_file_exists(&mut |a: &[&str]| {
            calls.push(a.join(" "));
            it.next().unwrap_or(Err("no more answers".into()))
        }, "trading/algo/CLEARED-2026-11-30");
        (r, calls)
    };
    let ok = || Ok((0, String::new()));
    let (r, calls) = run(vec![ok(), ok(), ok()]);
    assert_eq!(r, Ok(true));
    assert_eq!(calls.last().unwrap(), "cat-file -e origin/main:trading/algo/CLEARED-2026-11-30");
    assert_eq!(run(vec![ok(), ok(), Ok((128, "fatal: path 'x' does not exist in 'origin/main'".into()))]).0, Ok(false));
    for (name, script) in [("fetch", vec![Ok((1, "no host".to_string()))]), ("ref", vec![ok(), Ok((1, String::new()))]), ("read", vec![ok(), ok(), Err("timed out".to_string())]), ("odd", vec![ok(), ok(), Ok((128, "fatal: unable to read tree".to_string()))])] {
        assert!(run(script).0.unwrap_err().contains("fail closed"), "{name}");
    }
}

/// The warm-up: 20 completed one-minute bars fill the window, so that the first minute change decides at once.
#[test]
fn a_warm_up_from_bars_lets_a_chunk_decide_at_the_first_minute_change() {
    let now = 1_790_000_030i64; // 14:13:50 UTC
    let minute = now - now.rem_euclid(60);
    // Newest first: the present minute (dropped), then a drop to 99.0 and 19 minutes at 100.00 and 100.02.
    let mut list = vec![];
    for k in 0..21i64 {
        let c = if k == 1 { 99.0 } else if k % 2 == 0 { 100.0 } else { 100.02 };
        list.push(serde_json::json!({"t": crate::usage::format_utc(minute - 60 * k), "c": c}));
    }
    let closes = crate::trading::algo::source::parse_minute_bars(&serde_json::json!({"bars": list}), now, 20).unwrap();
    assert_eq!((closes.len(), closes[19]), (20, 99.0));
    let mut demo = Demo::new();
    demo.warm_up(&closes);
    let tick = |ms: i64, mid: f64| Input { quote_ms: ms, read_ms: ms, symbol: "SPY".into(), bid: mid - 0.005, ask: mid + 0.005, kind: "quote".into() };
    assert!(demo.on_input(&tick(now * 1000, 99.0), 0).is_empty());
    let out = demo.on_input(&tick((minute + 60) * 1000, 99.0), 0);
    assert_eq!(out.len(), 1, "the first minute change decides");
    // Without the warm-up the same two inputs decide nothing.
    let mut cold = Demo::new();
    assert!(cold.on_input(&tick(now * 1000, 99.0), 0).is_empty() && cold.on_input(&tick((minute + 60) * 1000, 99.0), 0).is_empty());
}

/// A day of fixed inputs: a quiet random-like walk and then moves that make the demo trade.
fn fixture() -> Vec<Input> {
    let t0 = 1_790_000_000_000i64 - 13 * 60_000 - 20_000; // 10:00:00 New York
    (0..120)
        .flat_map(|m| {
            let px = 100.0 + if m < 40 { (m % 3) as f64 * 0.02 } else if m < 50 { -1.0 } else if m < 70 { 0.0 } else if m < 80 { 1.2 } else { (m % 3) as f64 * 0.02 };
            (0..3).map(move |k| {
                let ms = t0 + m * 60_000 + k * 20_000;
                Input { quote_ms: ms - 30, read_ms: ms + 10, symbol: "SPY".into(), bid: px - 0.01 + k as f64 * 0.001, ask: px + 0.01 + k as f64 * 0.001, kind: "quote".into() }
            })
        })
        .collect()
}

fn run_day(inputs: Vec<Input>) -> (Vec<super::super::engine::Decision>, Summary) {
    let c = Config { max_pos: 100, long_only: false, max_loss: 500.0, spread_share: 1.0, latency_ms: 250, fee: 0.005, until_secs: 15 * 3600 + 55 * 60, stop_file: std::env::temp_dir().join("fa-algo-no-such-stop"), kill_file: None, feed: "test".into() };
    let mut e = Engine::new(c, Demo::new(), None);
    let s = drive(&mut Replay::new(inputs), &mut e, None);
    (e.decisions().to_vec(), s)
}

#[test]
fn replay_of_a_recorded_file_gives_the_same_decisions() {
    let dir = std::env::temp_dir().join(format!("fa-algo-parity-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("demo-inputs.jsonl");
    // Record the fixture as the live run does, then read it back.
    let mut w: Vec<u8> = vec![];
    for i in fixture() {
        writeln!(w, "{}", serde_json::to_string(&i).unwrap()).unwrap();
    }
    std::fs::write(&path, w).unwrap();
    let back = read_recorded(&path).unwrap();
    assert_eq!(back, fixture());
    let (a, sa) = run_day(back.clone());
    let (b, sb) = run_day(back);
    assert!(!a.is_empty(), "the fixture must make the demo trade");
    assert_eq!(a, b);
    assert_eq!(a, run_day(fixture()).0);
    assert!((sa.pnl_net - sb.pnl_net).abs() < 1e-12);
    assert_eq!(sa.config["feed"], "test");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A signal uses data known at its time: the decisions on a prefix of the day equal the prefix of the decisions of the full day.
#[test]
fn truncation_gives_the_prefix_of_the_decisions() {
    let full = fixture();
    let (all, _) = run_day(full.clone());
    assert!(all.len() >= 2, "the fixture must make the demo trade");
    for cut in [full[full.len() / 3].read_ms, full[full.len() / 2].read_ms, full[full.len() * 2 / 3].read_ms] {
        let prefix: Vec<Input> = full.iter().filter(|i| i.read_ms <= cut).cloned().collect();
        let (got, _) = run_day(prefix);
        let want: Vec<_> = all.iter().filter(|d| d.decision_ms <= cut).cloned().collect();
        assert_eq!(got, want, "cut at {cut}");
    }
    // Every input of the fixture is known at its read time.
    assert!(full.iter().all(|i| i.check().is_ok()));
}

// ---- fa algo close and the adjustments from origin/main

fn scripted(script: Vec<Result<(i32, String), String>>) -> impl FnMut(&[&str]) -> Result<(i32, String), String> {
    let mut it = script.into_iter();
    move |_a: &[&str]| it.next().unwrap_or(Err("no more answers".into()))
}

#[test]
fn the_close_command_is_refused_from_a_scheduled_firing_and_its_send_from_a_session() {
    let repo = Path::new("/repo");
    // A scheduled firing: refused, also a dry run.
    let mut firing = host_env("close-firing", Some("box-1\n"), &["CLAUDECODE", "CCR_X"]);
    firing.entrypoint = Some("remote_trigger".into());
    for send in [false, true] {
        assert!(paper::check_close_permission(&firing, repo, send).unwrap_err().contains("never from a scheduled firing"), "send {send}");
    }
    // A Claude Code or cloud session: a dry run may read; --send is refused.
    let session = host_env("close-session", None, &["CLAUDECODE"]);
    assert!(paper::check_close_permission(&session, repo, false).is_ok());
    assert!(paper::check_close_permission(&session, repo, true).unwrap_err().contains("not from a Claude Code or cloud session"));
    // The laptop or the order host: --send needs the order host file.
    assert!(paper::check_close_permission(&host_env("close-laptop", Some("box-1\n"), &["PATH"]), repo, true).is_ok());
    assert!(paper::check_close_permission(&host_env("close-nofile", None, &["PATH"]), repo, true).unwrap_err().contains("order host file"));
    // The options.
    assert_eq!(parse_close_opts(&args("--order-task paper-spy-step-a --send --after-kill")).unwrap(), CloseOpts { task: "paper-spy-step-a".into(), send: true, after_kill: true, symbol: None, all: false });
    assert_eq!(parse_close_opts(&args("--order-task paper-dcf-stocks --symbol aaa")).unwrap().symbol.as_deref(), Some("AAA"));
    assert!(parse_close_opts(&args("--order-task paper-dcf-stocks --all")).unwrap().all);
    assert!(parse_close_opts(&args("--send")).unwrap_err().contains("needs --order-task"));
    assert!(parse_close_opts(&args("--order-task x --after-kill")).unwrap_err().contains("goes with --send"));
    assert!(parse_close_opts(&args("--order-task x --buy")).is_err());
}

#[test]
fn the_kill_gate_of_the_close_needs_after_kill() {
    let ok = || Ok((0, String::new()));
    let missing = || Ok((128, "fatal: path 'trading/algo/KILL' does not exist in 'origin/main'".to_string()));
    let dir = std::env::temp_dir().join(format!("fa-cli-close-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/algo")).unwrap();
    assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), missing()]), false).is_ok());
    assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), ok()]), false).unwrap_err().contains("needs --after-kill"), "KILL on main");
    assert!(close_kill_gate(&dir, &mut scripted(vec![Err("timeout".into())]), false).unwrap_err().contains("fail closed"));
    std::fs::write(dir.join(paper::KILL_FILE), "x").unwrap();
    assert!(close_kill_gate(&dir, &mut scripted(vec![]), false).unwrap_err().contains("needs --after-kill"), "KILL in the checkout");
    assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), ok()]), true).unwrap().contains("--after-kill"));
}

#[test]
fn the_adjustments_are_read_from_origin_main_and_any_error_stops() {
    let ok = || Ok((0, String::new()));
    let row = "[[adjustment]]\ndate = \"2026-12-01\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = 1\nreason = \"r\"\nby_whom = \"p\"\n";
    let mut calls: Vec<String> = vec![];
    let mut answers = vec![ok(), ok(), ok(), Ok((0, row.to_string()))].into_iter();
    let a = read_remote_adjustments(&mut |x: &[&str]| {
        calls.push(x.join(" "));
        answers.next().unwrap()
    })
    .unwrap();
    assert_eq!((a.len(), a[0].qty), (1, 1));
    assert_eq!(calls.last().unwrap(), "show origin/main:trading/algo/adjustments.toml");
    assert!(read_remote_adjustments(&mut scripted(vec![Ok((1, "no network".into()))])).unwrap_err().contains("fail closed"));
    assert!(read_remote_adjustments(&mut scripted(vec![ok(), ok(), Ok((128, "fatal: path 'x' does not exist in 'origin/main'".into()))])).unwrap_err().contains("not on origin/main"));
    assert!(read_remote_adjustments(&mut scripted(vec![ok(), ok(), ok(), Ok((0, format!("{row}price = 1.0\n")))])).is_err(), "a bad row stops");
}

#[test]
fn the_strategy_targets_needs_its_task_and_reads_the_latest_targets_file_of_main() {
    assert!(parse_opts(&args("--strategy targets")).unwrap_err().contains("--order-task"));
    assert!(parse_opts(&args("--strategy targets --order-task paper-dcf-stocks")).unwrap_err().contains("--broker alpaca-paper"));
    let o = parse_opts(&args("--strategy targets --broker alpaca-paper --order-task paper-dcf-stocks --poll-secs 5")).unwrap();
    assert_eq!((o.strategy.as_str(), o.symbol.as_str()), ("targets", ""));
    // The latest file on or before today on origin/main (git fetch, ls-tree, then the read of the file); any git error stops.
    let text = "rebalance_date,ticker,rank,weight,written_by\n2027-03-22,AAA,1,0.05,louellet-git\n";
    let ok = || Ok((0, String::new()));
    let list = || Ok((0, "trading/runs/dcf-sleeve-paper-v1/targets-2026-12-02.csv\ntrading/runs/dcf-sleeve-paper-v1/targets-2027-03-22.csv\ntrading/runs/dcf-sleeve-paper-v1/data_checks.csv\n".to_string()));
    let mut calls: Vec<String> = vec![];
    let mut answers = vec![ok(), list(), ok(), ok(), ok(), Ok((0, text.to_string()))].into_iter();
    let got = remote_targets(&mut |a: &[&str]| { calls.push(a.join(" ")); answers.next().unwrap() }, "2027-03-23").unwrap();
    assert_eq!(got, Some(("2027-03-22".to_string(), text.to_string())));
    assert!(calls.last().unwrap().ends_with("targets-2027-03-22.csv"));
    assert_eq!(remote_targets(&mut scripted(vec![ok(), list()]), "2026-12-01").unwrap(), None, "no file on or before the date");
    assert!(remote_targets(&mut scripted(vec![Ok((1, "no network".into()))]), "2027-03-23").unwrap_err().contains("fail closed"));
}

#[test]
fn the_send_of_the_dcf_task_goes_through_plan_mode_with_and_its_sleeve() {
    // A repo with the task of the sleeve dcf-stocks and its first_build_date; the laptop with the order host file. Before the fix the request had
    // the sleeve of the instrument (spy-a) and was always refused.
    let dir = std::env::temp_dir().join(format!("fa-cli-dcf-repo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/algo")).unwrap();
    std::fs::write(dir.join(paper::ORDER_TASKS_FILE), format!("{}first_build_date = \"2026-12-02\"\n", paper::DCF_TASK_EXAMPLE)).unwrap();
    let env = host_env("dcf-send", Some("box-1\n"), &["PATH"]);
    let o = opts("--strategy targets --broker alpaca-paper --order-task paper-dcf-stocks --poll-secs 5 --send");
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let m = plan_mode_with(&o, &dir, &env, "2026-12-01", || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count));
    assert!(matches!(m, Ok(Some(paper::Mode::Send(..)))), "{:?}", m.err());
    // Without first_build_date it stays refused.
    std::fs::write(dir.join(paper::ORDER_TASKS_FILE), paper::DCF_TASK_EXAMPLE).unwrap();
    let e = plan_mode_with(&o, &dir, &env, "2026-12-01", || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).err().unwrap();
    assert!(e.contains("first_build_date is not set"), "{e}");
}

/// A data client whose requests are recorded; a request with `refused` in its symbols gets HTTP 400, the others one bar for each symbol asked.
fn bars_client(refused: &'static str) -> (Client, std::rc::Rc<std::cell::RefCell<Vec<Vec<String>>>>) {
    let seen: std::rc::Rc<std::cell::RefCell<Vec<Vec<String>>>> = Default::default();
    let s = seen.clone();
    let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(move |url| {
        let list: Vec<String> = url.split("symbols=").nth(1).unwrap().split('&').next().unwrap().split(',').map(String::from).collect();
        s.borrow_mut().push(list.clone());
        // Alpaca refuses the dash form of a class share and an unknown symbol, for the whole request.
        if list.iter().any(|x| x == refused || x.contains('-')) {
            return Err(format!("HTTP 400 for {url}"));
        }
        let bars: serde_json::Map<String, serde_json::Value> = list.iter().map(|x| (x.clone(), serde_json::json!([{"t": "2027-03-22T04:00:00Z", "o": 1.0, "h": 1.0, "l": 1.0, "c": 7.5, "v": 1}]))).collect();
        Ok(serde_json::json!({"bars": bars}).to_string().into_bytes())
    }));
    (client, seen)
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn the_run_reads_the_daily_closes_of_a_class_share_in_the_dot_form_and_keeps_the_store_name() {
    let (client, seen) = bars_client("NONE");
    let got = read_daily_closes(&client, "iex", &strs(&["BF-B"]), "2027-03-19", "2027-03-22").unwrap();
    assert_eq!(*seen.borrow(), vec![strs(&["BF.B"])]);
    assert_eq!(got, vec![("BF-B".to_string(), "2027-03-22".to_string(), 7.5)]);
    // The run needs each close of its ledger: one refused symbol fails its read.
    let (client, _) = bars_client("GONE");
    assert!(read_daily_closes(&client, "iex", &strs(&["AAA", "GONE"]), "2027-03-19", "2027-03-22").unwrap_err().contains("HTTP 400"));
}

#[test]
fn the_asset_check_refuses_a_class_share_and_one_dash_name_does_not_fail_the_read_of_the_others() {
    let (client, seen) = bars_client("NONE");
    let mut paths = vec![];
    let mut get = |p: &str| {
        paths.push(p.to_string());
        Ok(serde_json::json!({"tradable": true, "fractionable": false}))
    };
    // The batch read asks the dot form, so BF-B does not fail the close of AAA. BF-B goes to the exclude list as a class share.
    let (bad, exclude) = check_names(&mut get, &client, "iex", "2027-03-22", &strs(&["AAA", "BF-B"]), 100_000.0).unwrap();
    assert_eq!(paths, ["/v2/assets/AAA"]);
    assert_eq!(*seen.borrow(), vec![strs(&["AAA", "BF.B"])]);
    assert_eq!(exclude, "BF-B");
    assert!(bad[0].1.contains("class share"), "{bad:?}");
}

#[test]
fn the_quote_of_a_class_share_is_asked_and_read_in_the_dot_form() {
    use crate::trading::algo::source::QuoteFeed;
    let seen: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let s = seen.clone();
    let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(move |url| {
        s.borrow_mut().push(url.to_string());
        Ok(br#"{"quotes":{"BF.B":{"t":"2027-03-22T14:00:00Z","bp":99.0,"ap":99.1}}}"#.to_vec())
    }));
    let q = AlpacaQuotes::new(DataClient::new(client), "BF-B", "iex").read().unwrap();
    assert_eq!((q.1, q.2), (99.0, 99.1));
    assert!(seen.borrow()[0].contains("symbols=BF.B&"), "{:?}", seen.borrow());
}

#[test]
fn a_refused_symbol_hides_only_its_own_close_and_a_benchmark_name_does_not_make_a_stop_uncheckable() {
    let names = strs(&["ADT", "BF-B", "CAG", "GONE", "MGM"]);
    let needed: std::collections::BTreeSet<String> = strs(&["ADT", "CAG", "MGM"]).into_iter().collect();
    let (client, _) = bars_client("GONE");
    let mut errors = vec![];
    let (closes, refused) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
    let mut got: Vec<&str> = closes.iter().map(|x| x.0.as_str()).collect();
    got.sort();
    assert_eq!(got, ["ADT", "BF-B", "CAG", "MGM"]);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(refused.len() == 1 && refused[0].contains("GONE..GONE"), "{refused:?}");
    // A refused name that the stop needs is a failed read.
    let (client, _) = bars_client("CAG");
    let (closes, refused) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
    assert_eq!(closes.len(), 4);
    assert!(refused.is_empty() && errors.len() == 1 && errors[0].contains("CAG..CAG"), "{errors:?}");
    // Another error is not split, and is a failed read.
    let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(|_| Err("HTTP 500 for x".into())));
    let mut errors = vec![];
    let (closes, _) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
    assert!(closes.is_empty() && errors.len() == 1 && client.requests() == 1, "{errors:?}");
}
