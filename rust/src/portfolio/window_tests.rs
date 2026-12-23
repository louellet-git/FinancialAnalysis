//! Tests of the guard of the registered windows (`guard_windows`) and of the commands that call it. Temporary folders, made-up
//! prices, no network. A test of a refusal fails when the guard is off.

use super::*;
use crate::market::prices::{cache_path, write_cache, PricePoint};
use crate::portfolio::cli::{backtest, calibrate};
use crate::portfolio::panel::{rows_csv, Header, PanelRow, Provenance};
use crate::portfolio::trades::{command as trades, Meta, TRADE_COLUMNS};
use std::process::Command;

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// A temporary repository folder, removed at the end of the test.
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    fn new(name: &str) -> Repo {
        let p = std::env::temp_dir().join(format!("fa-window-{name}-{}-{}", std::process::id(), now_secs()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(hypotheses_dir(&p)).unwrap();
        std::fs::create_dir_all(p.join("rust")).unwrap();
        std::fs::write(p.join(RECORD_LIST), "").unwrap();
        Repo(p)
    }

    fn path(&self, rel: &str) -> String {
        self.0.join(rel).to_string_lossy().into_owned()
    }

    fn file(&self, name: &str, text: &str) {
        std::fs::write(hypotheses_dir(&self.0).join(name), text).unwrap();
    }

    fn hypothesis(&self, id: &str, strategy: &str, oos_start: &str, extra: &str) {
        self.file(&format!("{id}.toml"), &format!("id = \"{id}\"\ndate = \"2026-01-01\"\nhypothesis = \"text\"\nstrategy = \"{strategy}\"\nuniverse = \"tickers.txt\"\noos_start = \"{oos_start}\"\nprior_variants = 0\n{extra}"));
    }

    /// Made-up closes of each weekday of 2020 to 2024 for SPY and 25 tickers (more than the minimum of a momentum run), and the
    /// tickers file.
    fn prices(&self) {
        let cache = self.0.join("data").join("raw");
        let tickers: Vec<String> = (b'A'..=b'Y').map(|c| format!("T{}", c as char)).collect();
        for (k, t) in std::iter::once("SPY").chain(tickers.iter().map(String::as_str)).enumerate() {
            let points: Vec<PricePoint> = (d("2020-01-01")..=d("2024-12-31"))
                .filter(|day| !matches!(day.rem_euclid(7), 2 | 3)) // day 0 is a Thursday
                .map(|day| {
                    let c = 100.0 + (day - d("2020-01-01")) as f64 * 0.01 * k as f64;
                    PricePoint { date: mapcheck::dates::format(day), open: c, high: c, low: c, close: c, volume: 1000 }
                })
                .collect();
            let file = cache_path(&cache, t);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            write_cache(&file, &points).unwrap();
        }
        std::fs::write(self.0.join("tickers.txt"), format!("{}\n", tickers.join("\n"))).unwrap();
    }

    /// Two momentum windows, from 2023 (`win-a`) and from 2024 (`win-b`), and the made-up prices.
    fn momentum(name: &str) -> Repo {
        let r = Repo::new(name);
        r.hypothesis("win-a", "momentum", "2023-01-01", "");
        r.hypothesis("win-b", "momentum", "2024-01-01", "");
        r.prices();
        r
    }

    /// `fa portfolio backtest --strategy momentum` with a daily-value file `out.csv`, plus `more`.
    fn run(&self, more: &[&str]) -> Result<(), String> {
        let (tickers, out) = (self.path("tickers.txt"), self.path("out.csv"));
        let mut a = args(&["--strategy", "momentum", "--start", "2021-02-01", "--tickers-file", &tickers, "--out", &out]);
        a.extend(args(more));
        backtest(&self.0, &a)
    }

    fn last_day_of_out(&self) -> String {
        let text = std::fs::read_to_string(self.0.join("out.csv")).unwrap();
        text.lines().last().unwrap().split(',').next().unwrap().to_string()
    }

    /// Nothing was written: no run folder and no output file.
    fn assert_nothing_written(&self) {
        assert!(!self.0.join("trading/runs").exists(), "a record was written");
        assert!(!self.0.join("out.csv").exists(), "the output file was written");
    }

    /// Each record file has its row in the list, with the sha256 of its text now. The count of the rows.
    fn assert_rows_match(&self) -> usize {
        let rows = run_records::parse_rows(&std::fs::read_to_string(self.0.join(RECORD_LIST)).unwrap()).unwrap();
        for (path, sha) in &rows {
            assert_eq!(&run_records::record_sha(&std::fs::read(self.0.join(path)).unwrap()), sha, "{path}");
        }
        let records = list_runs(&self.0).len() + list_window_reads(&self.0).len();
        assert_eq!(rows.len(), records);
        records
    }

    fn records(&self) -> Vec<Value> {
        list_window_reads(&self.0).into_iter().map(|r| r.value.unwrap()).collect()
    }
}

const REASON: [&str; 2] = ["--read-reason", "final test of the rule"];

#[test]
fn a_run_that_reaches_a_window_is_refused_before_any_price_is_read_and_writes_nothing() {
    let r = Repo::momentum("refuse");
    let e = r.run(&["--end", "2024-12-31"]).unwrap_err();
    assert!(e.starts_with("refused:") && e.contains("2 registered out-of-sample window(s)"), "{e}");
    for text in ["window of 'win-a' (owner 'win-a', from 2023-01-01): --read-window win-a", "window of 'win-b' (owner 'win-b', from 2024-01-01): --read-window win-b"] {
        assert!(e.contains(text), "{e}");
    }
    assert!(e.contains("--read-window win-a --read-window win-b --read-reason \"TEXT\"") && e.contains("--end 2022-12-31"), "{e}");
    r.assert_nothing_written();
    // no price is read: with a cache that does not exist, the answer is the same refusal, not a missing price file
    let none = r.path("no-such-cache");
    assert_eq!(r.run(&["--end", "2024-12-31", "--cache", &none]).unwrap_err(), e);
    // the day of the window start is inside the window; the day before it is not
    assert!(r.run(&["--end", "2023-01-01"]).unwrap_err().contains("1 registered"));
    r.assert_nothing_written();
    r.run(&["--end", "2022-12-31"]).unwrap();
    assert!(!r.0.join("trading/runs").exists() && r.last_day_of_out() == "2022-12-30");
}

#[test]
fn a_run_with_all_windows_named_runs_and_writes_one_record_for_each_with_the_reason() {
    let r = Repo::momentum("named");
    let mut a = vec!["--end", "2024-06-28", "--read-window", "win-b", "--read-window", "win-a"];
    a.extend(REASON);
    r.run(&a).unwrap();
    assert_eq!(r.last_day_of_out(), "2024-06-28");
    let records = r.records();
    let ids: Vec<&str> = records.iter().map(|v| v["window"]["read_hypothesis"].as_str().unwrap()).collect();
    assert_eq!(ids, ["win-a", "win-b"]);
    for v in &records {
        assert_eq!((v["kind"].as_str(), v["reason"].as_str(), v["run"]["end"].as_str()), (Some("window-read"), Some("final test of the rule"), Some("2024-06-28")));
        assert_eq!(v["strategy"].as_str(), Some("momentum"));
    }
    assert_eq!(r.assert_rows_match(), 2);
}

#[test]
fn a_run_whose_row_cannot_be_written_is_refused_before_a_price_is_read_and_makes_no_record() {
    let r = Repo::momentum("no-list");
    r.hypothesis(
        "reg-mom",
        "momentum",
        "2023-01-01",
        "[entry]\nedge_reason = \"a\"\nwho_pays = \"b\"\ntarget_edge = \"c\"\npower = \"n 480\"\npower_value = 0.81\ncost_usd = 40\nprior_real = 0.3\nvalue_if_real = 4000\n",
    );
    git_in(&r.0, &["init", "-q"]);
    git_in(&r.0, &["add", "trading", "tickers.txt"]);
    git_in(&r.0, &["commit", "-q", "-m", "register"]);
    let (none, h) = (r.path("no-such-cache"), r.path("trading/hypotheses/reg-mom.toml"));
    let mut named = vec!["--end", "2023-06-30", "--cache", none.as_str(), "--read-window", "win-a", "--read-window", "reg-mom"];
    named.extend(REASON);
    let registered = ["--hypothesis", h.as_str(), "--start", "2021-02-01", "--cache", none.as_str()];
    // no list, then a folder in its place
    std::fs::remove_file(r.0.join(RECORD_LIST)).unwrap();
    for folder in [false, true] {
        if folder {
            std::fs::create_dir(r.0.join(RECORD_LIST)).unwrap();
        }
        for e in [r.run(&named).unwrap_err(), backtest(&r.0, &args(&registered)).unwrap_err()] {
            assert!(e.contains("rust/run_records.txt") && !e.contains("price file"), "{e}");
        }
        r.assert_nothing_written();
    }
}

#[test]
fn one_of_two_windows_named_is_refused() {
    let r = Repo::momentum("half");
    let mut a = vec!["--end", "2024-12-31", "--read-window", "win-a"];
    a.extend(REASON);
    let e = r.run(&a).unwrap_err();
    assert!(e.contains("1 registered") && e.contains("--read-window win-b") && !e.contains("--read-window win-a"), "{e}");
    r.assert_nothing_written();
}

#[test]
fn an_unknown_id_an_unreached_id_and_a_missing_reason_are_errors() {
    let r = Repo::momentum("ids");
    r.hypothesis("other-strategy", "value-rank", "2022-01-01", "");
    let with = |end: &str, ids: &[&str], reason: &[&str]| {
        let mut a = vec!["--end", end];
        for id in ids {
            a.extend(["--read-window", id]);
        }
        a.extend(reason);
        r.run(&a).unwrap_err()
    };
    assert!(with("2022-06-30", &["no-such-id"], &REASON).contains("no file in trading/hypotheses has this id"));
    // a window that exists and that the run does not reach (too late; a different strategy)
    assert!(with("2023-06-30", &["win-a", "win-b"], &REASON).contains("--read-window win-b: this run does not reach"));
    assert!(with("2022-06-30", &["other-strategy"], &REASON).contains("--read-window other-strategy: this run does not reach"));
    assert!(with("2023-06-30", &["win-a"], &[]).contains("--read-window needs --read-reason"));
    assert!(with("2023-06-30", &["win-a"], &["--read-reason", "  "]).contains("--read-window needs --read-reason"));
    assert!(with("2022-06-30", &[], &REASON).contains("--read-reason is given only with --read-window"));
    r.assert_nothing_written();
}

#[test]
fn with_no_end_the_run_ends_the_day_before_the_first_window_that_is_not_named() {
    let r = Repo::momentum("default");
    r.run(&[]).unwrap();
    assert_eq!(r.last_day_of_out(), "2022-12-30");
    assert!(!r.0.join("trading/runs").exists());
    // one window named: the run reads it and ends before the next one
    std::fs::remove_file(r.0.join("out.csv")).unwrap();
    let mut a = vec!["--read-window", "win-a"];
    a.extend(REASON);
    r.run(&a).unwrap();
    assert_eq!(r.last_day_of_out(), "2023-12-29");
    let records = r.records();
    assert_eq!((records.len(), records[0]["run"]["end"].as_str()), (1, Some("2023-12-31")));
    // the line of the output
    let p = guard_windows(&r.0, &["momentum"], d("2021-02-01"), LastDay::Open, &[]).unwrap();
    let (end, line) = p.open_end(d("2024-12-31"));
    assert_eq!(end, d("2022-12-31"));
    assert_eq!(line.unwrap(), "no --end: the run ends on 2022-12-31, the day before the out-of-sample window of 'win-a' (owner 'win-a', from 2023-01-01)");
    // data that end before the window: no cut and no line
    assert_eq!(p.open_end(d("2022-06-30")), (d("2022-06-30"), None));
}

#[test]
fn with_no_end_a_named_window_behind_an_unnamed_one_or_after_today_is_an_error() {
    let r = Repo::momentum("behind");
    let mut a = vec!["--read-window", "win-b"];
    a.extend(REASON);
    let e = r.run(&a).unwrap_err();
    assert!(e.contains("--read-window win-b: this run does not reach") && e.contains("the window of 'win-a', which is not named"), "{e}");
    // no data go past today: a named window that starts later is not reached
    r.hypothesis("win-late", "momentum", "2999-01-01", "");
    let mut a = vec!["--read-window", "win-a", "--read-window", "win-b", "--read-window", "win-late"];
    a.extend(REASON);
    let e = r.run(&a).unwrap_err();
    assert!(e.contains("--read-window win-late") && e.contains("it starts after the last day of the run"), "{e}");
    r.assert_nothing_written();
}

#[test]
fn the_record_of_a_named_window_is_written_before_the_first_price_is_read_and_stays_when_the_run_fails() {
    let r = Repo::momentum("first");
    r.hypothesis("weekly", "value-rank-weekly", "2023-01-01", "");
    let (none, tickers) = (r.path("no-such-cache"), r.path("tickers.txt"));
    // each run fails at its first read of data: the record is there all the same
    let mut a = vec!["--end", "2023-06-30", "--cache", none.as_str(), "--read-window", "win-a"];
    a.extend(REASON);
    assert!(r.run(&a).unwrap_err().contains("no price file of SPY"));
    let mut a = args(&["--start", "2021-01-01", "--cache", &none, "--tickers-file", &tickers, "--read-window", "weekly"]);
    a.extend(args(&REASON));
    assert!(calibrate(&r.0, &a).unwrap_err().contains("no price file of SPY"));
    std::fs::remove_file(hypotheses_dir(&r.0).join("weekly.toml")).unwrap();
    r.hypothesis("sleeve", "value-rank", "2026-12-01", "family = \"dcf-sleeve\"\n");
    let mut a = args(&["--strategy", "dcf-sleeve", "--panel", &none, "--rule", &none, "--cache", &none, "--start", "2021-01-01", "--end", "2026-12-15", "--read-window", "sleeve"]);
    a.extend(args(&REASON));
    assert!(backtest(&r.0, &a).unwrap_err().contains("no-such-cache"));
    let records = r.records();
    let got: Vec<(&str, &str, &str)> = records.iter().map(|v| (v["window"]["read_hypothesis"].as_str().unwrap(), v["run"]["end"].as_str().unwrap_or("open"), v["reason"].as_str().unwrap())).collect();
    assert_eq!(got, [("sleeve", "2026-12-15", "final test of the rule"), ("weekly", "open", "final test of the rule"), ("win-a", "2023-06-30", "final test of the rule")]);
    assert!(!r.0.join("out.csv").exists());
    assert_eq!(r.assert_rows_match(), 3);
}

#[test]
fn a_new_row_in_the_list_is_not_a_change_of_the_code() {
    let r = Repo::new("dirty");
    git_in(&r.0, &["init", "-q"]);
    git_in(&r.0, &["add", "rust"]);
    git_in(&r.0, &["commit", "-q", "-m", "list"]);
    assert!(!code_state(&r.0).1);
    std::fs::write(r.0.join(RECORD_LIST), "# a row\n").unwrap();
    assert!(!code_state(&r.0).1, "the list");
    std::fs::write(r.0.join("rust/code.rs"), "").unwrap();
    assert!(code_state(&r.0).1, "a different file under rust/");
}

#[test]
fn a_default_end_before_the_start_is_refused_with_the_reason() {
    let r = Repo::momentum("before");
    let none = r.path("no-such-cache");
    let (tickers, out) = (r.path("tickers.txt"), r.path("out.csv"));
    let e = backtest(&r.0, &args(&["--strategy", "momentum", "--start", "2023-06-01", "--tickers-file", &tickers, "--out", &out, "--cache", &none])).unwrap_err();
    assert!(e.contains("With no --end the run would end on 2022-12-31") && e.contains("before the start 2023-06-01"), "{e}");
    assert!(e.contains("--read-window win-a --read-window win-b") && !e.contains("Or end the run"), "{e}");
    r.assert_nothing_written();
}

#[test]
fn a_hypothesis_file_that_cannot_be_parsed_or_resolved_refuses_the_run_and_is_named() {
    let r = Repo::new("broken");
    r.prices();
    let file = |name: &str| format!("trading/hypotheses/{name} cannot be used");
    let good = "date = \"2026-01-01\"\nhypothesis = \"t\"\nuniverse = \"tickers.txt\"\n";
    let cases = [
        ("broken.toml", "id = \"broken\n".to_string()),
        ("no-window.toml", "id = \"no-window\"\nstrategy = \"momentum\"\n".to_string()),
        ("bad-date.toml", format!("id = \"bad-date\"\nstrategy = \"momentum\"\noos_start = \"2023\"\n{good}")),
        ("unknown-key.toml", format!("id = \"unknown-key\"\nstrategy = \"momentum\"\noos_start = \"2030-01-01\"\nextra = 1\n{good}")),
        ("typo.toml", format!("id = \"typo\"\nstrategy = \"momentun\"\noos_start = \"2023-01-01\"\n{good}")),
        ("orphan.toml", format!("id = \"orphan\"\nstrategy = \"momentum\"\nparent = \"gone\"\noos_start = \"2030-01-01\"\n{good}")),
        ("orphan-other.toml", "id = \"orphan-other\"\nstrategy = \"insurer-put-spread\"\nparent = \"gone\"\noos_start = \"2030-01-01\"\n".to_string()),
        ("name.toml", format!("id = \"another-name\"\nstrategy = \"momentum\"\noos_start = \"2030-01-01\"\n{good}")),
    ];
    for (name, text) in cases {
        r.file(name, &text);
        let e = r.run(&["--end", "2022-06-30"]).unwrap_err();
        assert!(e.contains(&file(name)), "{name}: {e}");
        r.assert_nothing_written();
        std::fs::remove_file(hypotheses_dir(&r.0).join(name)).unwrap();
    }
    r.run(&["--end", "2022-06-30"]).unwrap();
}

#[test]
fn a_file_of_a_different_command_gives_its_window_through_its_parents() {
    let r = Repo::new("other");
    r.file("ins-v1.toml", "id = \"ins-v1\"\nfamily = \"ins\"\nstrategy = \"insurer-put-spread\"\noos_start = \"2024-02-01\"\n[policy]\nx = 1\n");
    r.file("ins-v2.toml", "id = \"ins-v2\"\nparent = \"ins-v1\"\nstrategy = \"insurer-put-spread\"\noos_start = \"2025-01-01\"\n");
    r.file("README.md", "not a hypothesis file");
    let w = registered_windows(&r.0).unwrap();
    let got: Vec<(&str, &str, i64, &str)> = w.iter().map(|w| (w.id.as_str(), w.window_id.as_str(), w.window_start, w.family.as_str())).collect();
    assert_eq!(got, [("ins-v1", "ins-v1", d("2024-02-01"), "ins"), ("ins-v2", "ins-v1", d("2024-02-01"), "ins")]);
}

#[test]
fn a_wrong_spelling_is_an_error_and_a_new_strategy_name_does_not_stop_a_run() {
    for (name, known) in [("value_rank", "value-rank"), ("Value-Rnk", "value-rank"), ("value-rank-week", "value-rank-weekly"), ("momentm", "momentum"), ("trade-walk-forward", "trade-walkforward")] {
        assert_eq!(near_name(name), Some(known), "{name}");
    }
    for name in ["low-net-issues", "e7-signal-b", "insurer-put-spread", "dcf-sleeve", "momentum-low-vol", ""] {
        assert_eq!(near_name(name), None, "{name}");
    }
    // an idea of today with a window in the days of the run: a run of another strategy works, and its own window still counts
    let r = Repo::momentum("new-idea");
    r.file("idea.toml", "id = \"idea\"\nstrategy = \"low-net-issues\"\noos_start = \"2009-01-01\"\n");
    let e = r.run(&["--end", "2024-06-30"]).unwrap_err();
    assert!(e.contains("--read-window win-a"), "{e}");
    r.run(&["--end", "2022-06-30"]).unwrap();
}

#[test]
fn a_run_with_live_closes_is_refused_before_the_run_time_read() {
    // the run-time read needs a key: the refusal of the window comes first, so no key is asked for and no price is read
    let r = Repo::momentum("live");
    let e = r.run(&["--end", "2024-06-30", "--live-closes"]).unwrap_err();
    assert!(e.starts_with("refused: a run with no hypothesis file") && !e.contains("APCA"), "{e}");
    r.assert_nothing_written();
}

#[test]
fn each_committed_hypothesis_file_passes_the_guard() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let files = std::fs::read_dir(hypotheses_dir(&repo)).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "toml")).count();
    let w = registered_windows(&repo).unwrap();
    assert!(files > 0 && w.len() == files);
}

fn git_in(dir: &Path, a: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"]).args(a).output().unwrap().status.success();
    assert!(ok, "git {a:?}");
}

#[test]
fn a_registered_run_reads_its_window_as_before_and_takes_no_read_option() {
    let r = Repo::momentum("registered");
    r.hypothesis(
        "reg-mom",
        "momentum",
        "2023-01-01",
        "[entry]\nedge_reason = \"a\"\nwho_pays = \"b\"\ntarget_edge = \"c\"\npower = \"n 480\"\npower_value = 0.81\ncost_usd = 40\nprior_real = 0.3\nvalue_if_real = 4000\n",
    );
    git_in(&r.0, &["init", "-q"]);
    git_in(&r.0, &["add", "trading", "tickers.txt"]);
    git_in(&r.0, &["commit", "-q", "-m", "register"]);
    let (h, out) = (r.path("trading/hypotheses/reg-mom.toml"), r.path("out.csv"));
    let base = ["--hypothesis", h.as_str(), "--start", "2021-02-01", "--out", out.as_str()];
    for extra in [["--read-window", "win-a"], ["--read-reason", "x"]] {
        let mut a = args(&base);
        a.extend(args(&extra));
        assert!(backtest(&r.0, &a).unwrap_err().contains("is for a run with no hypothesis file"));
    }
    assert!(!r.0.join("trading/runs").exists());
    backtest(&r.0, &args(&base)).unwrap();
    assert_eq!(r.last_day_of_out(), "2024-12-31", "no default cut in a hypothesis run");
    let runs = list_runs(&r.0);
    let v = runs[0].value.as_ref().unwrap();
    assert_eq!((runs.len(), runs[0].id.as_str(), v["status"].as_str(), v["oos_read"].as_bool()), (1, "reg-mom", Some("done"), Some(true)));
    assert!(list_window_reads(&r.0).is_empty());
    // the row has the sha256 of the final record, not of the record "started"
    assert_eq!(r.assert_rows_match(), 1);
}

#[test]
fn the_calibration_of_the_weekly_rule_and_the_sleeve_report_refuse_their_windows() {
    let r = Repo::new("others");
    r.hypothesis("weekly", "value-rank-weekly", "2023-01-01", "");
    r.hypothesis("sleeve", "value-rank", "2026-12-01", "family = \"dcf-sleeve\"\n");
    r.hypothesis("rank", "value-rank", "2023-01-01", "");
    let none = r.path("no-such");
    let ranks = r.path("out.csv");
    let cal = |more: &[&str]| {
        let mut a = args(&["--start", "2021-01-01", "--cache", &none, "--ranks-out", &ranks]);
        a.extend(args(more));
        calibrate(&r.0, &a).unwrap_err()
    };
    let e = cal(&["--end", "2024-01-01"]);
    assert!(e.contains("--read-window rank --read-window weekly"), "{e}");
    let e = calibrate(&r.0, &args(&["--start", "2023-06-01", "--cache", &none])).unwrap_err();
    assert!(e.contains("before the start") && e.contains("--read-window weekly"), "{e}");
    let sleeve = |more: &[&str]| {
        let mut a = args(&["--strategy", "dcf-sleeve", "--panel", &none, "--rule", &none, "--cache", &none, "--page", &ranks]);
        a.extend(args(more));
        backtest(&r.0, &a).unwrap_err()
    };
    // a window belongs to the signal: the report of the sleeve ranks by the P50 over the price, so the window of `rank` stops it too
    let e = sleeve(&["--start", "2021-01-01", "--end", "2026-12-31"]);
    assert!(e.contains("--read-window rank --read-window weekly --read-window sleeve"), "{e}");
    // and the backtest of value-rank: the window of the weekly rule stops it
    let e = backtest(&r.0, &args(&["--strategy", "value-rank", "--start", "2021-01-01", "--end", "2023-06-30", "--cache", &none])).unwrap_err();
    assert!(e.contains("--read-window rank --read-window weekly"), "{e}");
    for more in [&["--start", "2023-06-01"][..], &["--start", "2021-01-01", "--end", "2023-01-01"][..]] {
        let e = sleeve(more);
        assert!(e.starts_with("refused:") && e.contains("--read-window rank"), "{e}");
    }
    r.assert_nothing_written();
    // before the first window the next error is the missing rule file
    assert!(sleeve(&["--start", "2021-01-01", "--end", "2022-12-31"]).contains("no-such"));
}

/// A panel of the ticker TA on each Friday from 2022-11-04 to 2023-03-31 (close 100, value far above it), of the current code and of the
/// store `cache` (a git repository with the made-up bars), and a rules file with one long rule of 4 weeks.
fn panel_and_rules(r: &Repo) -> (String, String, String) {
    r.prices();
    let cache = r.0.join("data").join("raw");
    git_in(&cache, &["init", "-q"]);
    git_in(&cache, &["add", "."]);
    git_in(&cache, &["commit", "-q", "-m", "store"]);
    let mut h = Header::default();
    Provenance::current(&cache).put(&mut h);
    let rows: Vec<PanelRow> = (d("2022-11-04")..=d("2023-03-31"))
        .step_by(7)
        .map(|day| PanelRow {
            date: day,
            ticker: "TA".into(),
            close_day: day - 1,
            close: 100.0,
            p50: 1000.0,
            score: 10.0,
            accession: String::new(),
            fcf_yield: None,
            earnings_yield: None,
            book_to_price: None,
            p10: Some(900.0),
            p25: Some(950.0),
            p75: Some(1100.0),
            p90: Some(1200.0),
            mean: Some(1000.0),
            base_revenue: None,
            dollar_volume_med20: None,
        })
        .collect();
    for (k, v) in [("tickers_sha256", "t"), ("table_sha256", "u"), ("paths", "300"), ("seed", "7"), ("start", "2022-11-01"), ("end", "2023-03-31"), ("n_rows", &rows.len().to_string())] {
        h.0.insert(k.into(), v.into());
    }
    let (panel, rules) = (r.path("panel.csv"), r.path("rules.toml"));
    std::fs::write(&panel, format!("{}\n{}", h.line(), rows_csv(&rows))).unwrap();
    std::fs::write(&rules, "[[rule]]\nid = \"A\"\nside = \"long\"\nentry_long_q = \"P50\"\ntarget = \"p50\"\nmax_weeks = 4\ncost_bp = 10\n").unwrap();
    (panel, rules, cache.to_string_lossy().into_owned())
}

#[test]
fn the_trades_refuse_the_windows_of_their_walk_forward_and_of_the_signal_and_stop_before_them() {
    let r = Repo::new("trades");
    r.hypothesis("wf-v1", "trade-walkforward", "2024-02-01", "");
    r.hypothesis("rank", "value-rank", "2023-01-01", "");
    let (panel, rules, cache) = panel_and_rules(&r);
    let out = r.path("out.csv");
    let run = |cache: &str, more: &[&str]| {
        let mut a = args(&["--panel", &panel, "--rules", &rules, "--cache", cache, "--out", &out]);
        a.extend(args(more));
        trades(&r.0, &a)
    };
    // no bar is read before the refusal: a cache that does not exist gives the same text
    let e = run(&cache, &["--end", "2024-06-30"]).unwrap_err();
    assert!(e.starts_with("refused:") && e.contains("--read-window rank --read-window wf-v1"), "{e}");
    assert_eq!(run(&r.path("no-such"), &["--end", "2024-06-30"]).unwrap_err(), e);
    r.assert_nothing_written();
    // with no --end nothing after 2022-12-31 is used: no signal, no entry and no exit, and the header has the day
    run(&cache, &[]).unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    let days = |text: &str| -> Vec<String> { text.lines().filter(|l| l.starts_with("A,")).flat_map(|l| l.split(',').filter(|c| c.len() == 10 && c.starts_with("202")).map(str::to_string).collect::<Vec<_>>()).collect() };
    assert!(text.lines().next().unwrap().contains("trades_end=2022-12-31"), "{text}");
    assert!(!days(&text).is_empty() && days(&text).iter().all(|x| x.as_str() <= "2022-12-31"), "{text}");
    assert!(!r.0.join("trading/runs").exists());
    std::fs::remove_file(&out).unwrap();
    // the named window gives the trades of 2023 and one record
    let mut a = vec!["--end", "2023-12-31", "--read-window", "rank"];
    a.extend(REASON);
    run(&cache, &a).unwrap();
    assert!(days(&std::fs::read_to_string(&out).unwrap()).iter().any(|x| x.as_str() > "2023-01-01"));
    assert_eq!(r.records().iter().map(|v| v["window"]["read_hypothesis"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["rank"]);
    assert_eq!(r.assert_rows_match(), 1);
}

/// A trades file of the current code and store: the signal of 2022-12-02 leaves on 2023-01-13.
fn trades_file(r: &Repo) -> (String, String) {
    let cache = r.0.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("a"), "1").unwrap();
    git_in(&cache, &["init", "-q"]);
    git_in(&cache, &["add", "a"]);
    git_in(&cache, &["commit", "-q", "-m", "store"]);
    let mut h = Header::default();
    Provenance::current(&cache).put(&mut h);
    let mut meta = Meta(h.0);
    for (k, v) in [("panel_start", "2022-01-07"), ("panel_end", "2022-12-30"), ("panel_paths", "300"), ("panel_seed", "7"), ("panel_tickers_sha256", "t"), ("panel_table_sha256", "u"), ("shuffle", "none"), ("rules_sha256", "r")] {
        meta.0.insert(k.to_string(), v.to_string());
    }
    let file = r.path("trades.csv");
    let row = "A,X,long,2022-12-02,2022-12-05,100,2023-01-13,110,target,30,0.09,0.01,0.08";
    std::fs::write(&file, format!("{}\n# rule_ids A\n# rule_cost_borrow_bp 10:50\n{TRADE_COLUMNS}\n{row}\n# end n_trades=1\n", meta.line())).unwrap();
    (file, cache.to_string_lossy().into_owned())
}

#[test]
fn the_walk_forward_refuses_a_window_that_an_exit_of_a_trade_reaches() {
    let r = Repo::new("wf");
    r.hypothesis("wf-v1", "trade-walkforward", "2023-01-01", "");
    r.hypothesis("rank", "value-rank", "2023-01-10", "");
    let (trades, cache) = trades_file(&r);
    let out = r.path("out.csv");
    let run = |more: &[&str]| {
        let mut a = args(&["--trades", &trades, "--cache", &cache, "--out", &out]);
        a.extend(args(more));
        crate::portfolio::walkforward::command(&r.0, &a)
    };
    let e = run(&[]).unwrap_err();
    assert!(e.contains("--read-window wf-v1 --read-window rank") && !e.contains("--end"), "{e}");
    r.assert_nothing_written();
    std::fs::remove_file(hypotheses_dir(&r.0).join("rank.toml")).unwrap();
    r.assert_nothing_written();
    assert!(run(&["--read-window", "wf-v1"]).unwrap_err().contains("needs --read-reason"));
    assert!(run(&["--hypothesis", "no-such.toml", "--read-window", "wf-v1"]).unwrap_err().contains("is for a run with no hypothesis file"));
    r.assert_nothing_written();
    let mut a = vec!["--read-window", "wf-v1"];
    a.extend(REASON);
    run(&a).unwrap();
    let records = r.records();
    assert_eq!(records.len(), 1);
    assert_eq!((records[0]["reason"].as_str(), records[0]["run"]["end"].as_str(), records[0]["window"]["owner"].as_str()), (Some("final test of the rule"), Some("2023-01-13"), Some("wf-v1")));
    assert!(r.0.join("out.csv").exists());
}

#[test]
fn the_walk_forward_writes_the_record_before_it_reads_a_price_file_also_if_the_run_fails() {
    let r = Repo::new("wf-fail");
    r.hypothesis("wf-v1", "trade-walkforward", "2023-01-01", "");
    let (trades, _) = trades_file(&r);
    // a cache that is not the store of the trades file: the run fails after the guard and before any price file
    let (none, out) = (r.path("no-such-cache"), r.path("out.csv"));
    let mut a = args(&["--trades", &trades, "--cache", &none, "--out", &out, "--read-window", "wf-v1"]);
    a.extend(args(&REASON));
    assert!(crate::portfolio::walkforward::command(&r.0, &a).unwrap_err().contains("does not match"));
    assert_eq!((r.records().len(), r.0.join("out.csv").exists()), (1, false));
}
