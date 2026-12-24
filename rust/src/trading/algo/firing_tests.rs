//! The firing texts of the order tasks (`trading/algo/firings/`): the command of each file passes the checks of a real start.
//!
//! 2026-12-07: the dcf-stocks firing text had no `--poll-secs 5`; each `--send` firing ended with exit 64. The command of each file goes
//! through `parse_opts` and `plan_mode_with` (the session check, `check_order_task` and the admission), as in a scheduled firing. No key is
//! read, no transport is made and no request is sent.

use super::cli::{parse_opts, plan_mode_with};
use super::paper;
use std::path::{Path, PathBuf};

/// A day inside the window of each task (fixed: the test does not depend on the date of the run). A renewal with a later owner word needs a
/// later day here.
const DAY: &str = "2026-12-22";
/// The start of the command in a file; the redirect of the output ends it.
const COMMAND: &str = "FA_REPO=$PWD rust/target/release/fa algo run ";
const FIRING_DIR: &str = "trading/algo/firings";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The task files need no text for a task that ends on or before this day (the two SPY tasks; their firings are off since 2026-12-22).
const NO_TEXT_UNTIL: &str = "2026-12-31";
/// The start time (New York) of each firing in the schedule; the end time is in the text.
const STARTS: [(&str, &str); 3] = [("paper-dcf-stocks-a", "09:35"), ("paper-dcf-stocks-b", "11:45"), ("paper-dcf-stocks-c", "13:45")];

struct Firing {
    name: String,
    start: String,
    end: String,
    /// The arguments of `fa algo run`, with `$U` for the end time of a chunk.
    args: Vec<String>,
}

fn firings() -> Vec<Firing> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(repo().join(FIRING_DIR)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.file_name().is_some_and(|n| n != "README.md")).collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(p).unwrap();
            let parts: Vec<&str> = text.split(COMMAND).collect();
            assert_eq!(parts.len(), 2, "{name}: one command");
            let (command, rest) = parts[1].split_once(" > /tmp/chunk.log 2>&1; ").unwrap_or_else(|| panic!("{name}: the output goes to a log"));
            // The `fa:` line is printed before the other lines: the usage text after it is long.
            assert!(rest.find("grep -m3 '^fa:' /tmp/chunk.log").unwrap() < rest.find("tail -80").unwrap(), "{name}");
            let end = &parts[0].rsplit_once("E=").unwrap_or_else(|| panic!("{name}: no end time")).1[..5];
            // The end time of the command is the end time of the words.
            assert_eq!(text.matches(end).count(), 6, "{name}: {end}");
            let start = STARTS.iter().find(|x| x.0 == name).unwrap_or_else(|| panic!("{name}: no start time in STARTS")).1;
            Firing { start: start.into(), end: end.into(), args: command.split_whitespace().map(String::from).collect(), name }
        })
        .collect()
}

fn with_until(args: &[String], until: &str) -> Vec<String> {
    args.iter().map(|a| if a == "$U" { until.to_string() } else { a.clone() }).collect()
}

/// The checks of a start. `Ok` for `--send`: each check passed and the code asked for the paper keys. `Ok` for a dry run: the mode is a dry
/// run. `Err`: the text of the refusal (`fa` prints it after `fa: ` and ends with exit 64).
fn start(args: &[String]) -> Result<(), String> {
    let o = parse_opts(args)?;
    // A scheduled firing: a cloud session with no order host file.
    let env = paper::OrderEnv { vars: vec!["CLAUDECODE".into()], host_file: None, hostname: "firing".into(), windows: false, entrypoint: Some("remote_trigger".into()) };
    let repo = repo();
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let asked = std::cell::Cell::new(false);
    let mode = plan_mode_with(
        &o,
        &repo,
        &env,
        DAY,
        || paper::admit_send(&repo, o.order_task.as_deref(), DAY, &read),
        || {
            asked.set(true);
            None
        },
        |_| panic!("a transport was made"),
    );
    match mode {
        Ok(Some(paper::Mode::DryRun)) if !o.send && !asked.get() => Ok(()),
        // No keys are given here: the refusal after the last check is the proof that each check passed.
        Err(_) if o.send && asked.get() => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err("not the expected mode".into()),
    }
}

/// The rehearsal of a command: without `--send`.
fn dry(args: &[String]) -> Vec<String> {
    args.iter().filter(|a| *a != "--send").cloned().collect()
}

fn without_poll_secs(args: &[String]) -> Vec<String> {
    let i = args.iter().position(|a| a == "--poll-secs").expect("--poll-secs");
    [&args[..i], &args[i + 2..]].concat()
}

#[test]
fn each_firing_command_passes_the_checks_of_a_send_start() {
    let all = firings();
    let names: Vec<&str> = all.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, STARTS.map(|x| x.0));
    // Each task of the committed file that still runs has a firing text.
    let tasks = paper::parse_order_tasks(&std::fs::read_to_string(repo().join(paper::ORDER_TASKS_FILE)).unwrap()).unwrap();
    for t in tasks.iter().filter(|t| t.end.as_str() > NO_TEXT_UNTIL) {
        assert!(names.iter().any(|n| n.starts_with(&t.name)), "no firing text of task {}", t.name);
    }
    for f in &all {
        let o = parse_opts(&with_until(&f.args, &f.end)).unwrap_or_else(|e| panic!("{}: {e}", f.name));
        let task = o.order_task.as_deref().unwrap_or_else(|| panic!("{}: no --order-task", f.name));
        assert!(o.send && f.name.starts_with(task), "{}", f.name);
        assert_eq!(f.args.iter().filter(|a| *a == "$U").count(), 1, "{}", f.name);
        // The first chunk and the last chunk of the window.
        let first = super::cli::until_secs(&f.start).unwrap() + 9 * 60;
        for until in [format!("{:02}:{:02}", first / 3600, first % 3600 / 60), f.end.clone()] {
            assert_eq!(start(&with_until(&f.args, &until)), Ok(()), "{} --until {until}", f.name);
        }
    }
}

#[test]
fn a_changed_option_is_refused_by_send_and_by_the_dry_run_with_the_same_text() {
    for f in firings() {
        let good = with_until(&f.args, &f.end);
        assert_eq!(start(&dry(&good)), Ok(()), "{}: dry run", f.name);
        // 2026-12-07: no `--poll-secs 5`, so the default of 2 s.
        let bad = without_poll_secs(&good);
        let want = format!("order task {}: the arguments are not the approved ones: --poll-secs is 2, the task allows 5", parse_opts(&good).unwrap().order_task.unwrap());
        assert_eq!(start(&bad), Err(want.clone()), "{}: --send", f.name);
        assert_eq!(start(&dry(&bad)), Err(want), "{}: dry run", f.name);
        // Two other changes: a pinned option (refused by the parse) and a later end time.
        let pinned = [good.clone(), vec!["--max-loss".into(), "9".into()]].concat();
        let late = with_until(&f.args, "15:56");
        for (changed, part) in [(pinned, "--max-loss is not allowed with --order-task"), (late, "--until is 15:56, the task allows at most 15:55")] {
            for args in [changed.clone(), dry(&changed)] {
                let e = start(&args).unwrap_err();
                assert!(e.contains(part), "{}: {e}", f.name);
            }
        }
    }
}

#[test]
fn a_dcf_stocks_text_has_the_stop_phrases_that_the_code_prints() {
    // Quality and Risk, gate of pull request 679: the text looked for "a stop of sleeve", and the refusal of a start prints "a stop of dcf-stocks".
    let mark = |scope: &str| paper::StopMark { scope: scope.into(), date: DAY.into(), second: 36_000, source: "a test".into() };
    for f in firings() {
        let text = std::fs::read_to_string(repo().join(FIRING_DIR).join(format!("{}.md", f.name))).unwrap();
        for scope in [paper::SLEEVE_DCF, paper::ACCOUNT_SCOPE] {
            let refusal = paper::stop_mark_refusal(&[mark(scope)], paper::SLEEVE_DCF, DAY).unwrap();
            let phrase = refusal.split(" at ").next().unwrap();
            assert!(text.contains(&format!("\"{phrase}\"")), "{}: {phrase}", f.name);
        }
    }
}
