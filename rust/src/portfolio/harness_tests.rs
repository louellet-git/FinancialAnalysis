//! The tests of `harness.rs`.

use super::*;
use crate::portfolio::strategies::{vintages_of, Vintages};
use crate::portfolio::{run, Prices, Rebalance, Series};
use mapcheck::registry::Registry;

const GOOD: &str = r#"
id = "value-rank-sp500-v1"
date = "2026-11-21"
hypothesis = "The top quintile by model value over price beats the equal-weight line."
strategy = "value-rank"
universe = "rust/mapcheck/universe/sp500.txt"
oos_start = "2023-01-01"
prior_variants = 4
[params]
paths = 300
seed = 7
rebalance = "monthly"
cost_bp = 10
"#;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn scratch(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("fa-harness-{name}-{}-{}", std::process::id(), now_secs()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("rust")).unwrap();
    std::fs::write(p.join(RECORD_LIST), "").unwrap();
    p
}

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

#[test]
fn the_hypothesis_file_is_parsed_and_checked() {
    let h = Hypothesis::parse(GOOD).unwrap();
    assert_eq!((h.id.as_str(), h.strategy.as_str(), h.oos_start.as_str(), h.parent.clone(), h.prior_variants), ("value-rank-sp500-v1", "value-rank", "2023-01-01", None, Some(4)));
    assert!(!h.oos_prior_exposure);
    assert_eq!(h.params["paths"].as_integer(), Some(300));
    assert!(Hypothesis::parse(&GOOD.replace("2023-01-01", "2023-13-45")).is_err());
    assert!(Hypothesis::parse(&GOOD.replace("value-rank-sp500-v1", "../x")).is_err());
    assert!(Hypothesis::parse(&GOOD.replace("strategy = \"value-rank\"", "strategy = \"magic\"")).is_err());
    assert_eq!(Hypothesis::parse(&GOOD.replace("strategy = \"value-rank\"", "strategy = \"value-rank-weekly\"")).unwrap().strategy, "value-rank-weekly");
    assert!(Hypothesis::parse(&GOOD.replace("paths = 300", "pathz = 300")).is_err());
    assert!(Hypothesis::parse(&format!("{GOOD}\nextra = 1")).is_err());
    assert!(Hypothesis::parse(GOOD).unwrap().power_note().is_none(), "an exempt id (a file on main before 2026-12-22) needs no entry");
    assert!(Hypothesis::parse(&GOOD.replace("oos_start = \"2023-01-01\"", "")).is_err());
    // prior_variants is needed
    assert!(Hypothesis::parse(&GOOD.replace("prior_variants = 4", "")).unwrap_err().contains("prior_variants"));
    // oos_inherits must name the parent
    assert!(Hypothesis::parse(&GOOD.replace("prior_variants = 4", "prior_variants = 4\noos_inherits = \"x\"")).is_err());
    assert!(Hypothesis::parse(&GOOD.replace("prior_variants = 4", "prior_variants = 4\nstart = \"2018-13-01\"")).is_err());
}

#[test]
fn a_value_of_the_command_that_conflicts_with_the_file_is_an_error() {
    let h = Hypothesis::parse(GOOD).unwrap();
    let repo = Path::new("/repo");
    let e = h.merge_args(&args(&["--strategy", "momentum", "--start", "2018-01-01"]), repo).unwrap_err();
    assert!(e.contains("conflicts") && e.contains("--strategy"), "{e}");
    assert!(h.merge_args(&args(&["--paths", "500"]), repo).unwrap_err().contains("--paths"));
    assert!(h.merge_args(&args(&["--cost-bp", "20"]), repo).is_err());
    assert!(h.merge_args(&args(&["--tickers-file", "other.txt"]), repo).is_err());
    // the same value (10 and 10.0) is no conflict; the file fills the rest
    let m = h.merge_args(&args(&["--start", "2018-01-01", "--cost-bp", "10.0", "--strategy", "value-rank"]), repo).unwrap();
    let get = |n: &str| m.iter().position(|a| a == n).map(|i| m[i + 1].clone());
    assert_eq!(get("--paths").as_deref(), Some("300"));
    assert_eq!(get("--seed").as_deref(), Some("7"));
    assert_eq!(get("--rebalance").as_deref(), Some("monthly"));
    assert_eq!(get("--tickers-file").as_deref(), Some("/repo/rust/mapcheck/universe/sp500.txt"));
    // hold is a registered parameter (true/false); a command value that differs is an error
    let hh = Hypothesis::parse(&GOOD.replace("cost_bp = 10", "cost_bp = 10\nhold = true")).unwrap();
    let m = hh.merge_args(&args(&["--start", "2018-01-01", "--strategy", "value-rank"]), repo).unwrap();
    assert_eq!(m.iter().position(|a| a == "--hold").map(|i| m[i + 1].as_str()), Some("true"));
    assert!(hh.merge_args(&args(&["--start", "2018-01-01", "--strategy", "value-rank", "--hold", "false"]), repo).is_err());
    // start and end from the file
    let h2 = Hypothesis::parse(&GOOD.replace("prior_variants = 4", "prior_variants = 4\nstart = \"2018-01-01\"\nend = \"2024-12-31\"\nsuccess = \"x\"")).unwrap();
    let m = h2.merge_args(&[], repo).unwrap();
    assert!(m.windows(2).any(|w| w == ["--start", "2018-01-01"]) && m.windows(2).any(|w| w == ["--end", "2024-12-31"]));
    assert!(h2.merge_args(&args(&["--end", "2025-01-01"]), repo).is_err());
}

#[test]
fn sha256_known_answers() {
    assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(sha256_hex(&[b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
}

#[test]
fn the_stamp_is_utc_and_sorts_by_time() {
    assert_eq!(utc_stamp(1_700_000_000), "20231114T221320Z");
    assert_eq!(utc_stamp(0), "19700101T000000Z");
}

#[test]
fn the_oos_flag_is_set_when_the_end_is_on_or_after_the_start_of_the_window() {
    assert!(!oos_read(d("2022-12-30"), d("2023-01-01")));
    assert!(oos_read(d("2023-01-01"), d("2023-01-01"))); // the series of the run has a point on this day
    assert!(oos_read(d("2023-01-02"), d("2023-01-01")));
}

#[test]
fn an_ancestor_without_prior_variants_is_readable_and_counts_as_zero() {
    let old = GOOD.replace("prior_variants = 4\n", "");
    assert!(Hypothesis::parse(&old).is_err());
    assert_eq!(Hypothesis::parse_lenient(&old).unwrap().prior_variants, None);
}

#[test]
fn the_window_and_the_family_come_from_the_oldest_ancestor() {
    let repo = scratch("anc");
    std::fs::create_dir_all(hypotheses_dir(&repo)).unwrap();
    let put = |id: &str, extra: &str, oos: &str| {
        let t = GOOD.replace("value-rank-sp500-v1", id).replace("2023-01-01", oos).replace("prior_variants = 4", &format!("prior_variants = 4\n{extra}"));
        std::fs::write(hypotheses_dir(&repo).join(format!("{id}.toml")), format!("{t}{ENTRY}")).unwrap();
    };
    put("a", "family = \"vr\"", "2023-01-01");
    put("b", "parent = \"a\"\noos_inherits = \"a\"", "2025-06-01");
    put("c", "parent = \"b\"", "2026-01-01");
    let load = |id: &str| Hypothesis::parse(&std::fs::read_to_string(hypotheses_dir(&repo).join(format!("{id}.toml"))).unwrap()).unwrap();
    let r = resolve(&repo, &load("c")).unwrap();
    assert_eq!((r.family.as_str(), r.window_start, r.window_id.as_str(), r.chain.len()), ("vr", d("2023-01-01"), "a", 3));
    let a = resolve(&repo, &load("a")).unwrap();
    assert_eq!((a.family.as_str(), a.window_id.as_str(), a.chain.len()), ("vr", "a", 1));
    // no family in the file or in the ancestors: the strategy name
    std::fs::write(hypotheses_dir(&repo).join("z.toml"), format!("{}{ENTRY}", GOOD.replace("value-rank-sp500-v1", "z"))).unwrap();
    assert_eq!(resolve(&repo, &load("z")).unwrap().family, "value-rank");
    // a loop is an error
    put("p", "parent = \"q\"", "2023-01-01");
    put("q", "parent = \"p\"", "2023-01-01");
    assert!(resolve(&repo, &load("p")).is_err());
    // the clean flag: an inherited window is not clean; a prior exposure is not clean; an earlier read is not clean
    let (ok, why) = oos_clean(&load("c"), &r.window_id, &[], &[], false);
    assert!(!ok && why.len() == 1, "{why:?}");
    let (ok, _) = oos_clean(&load("a"), "a", &[], &[], false);
    assert!(ok);
    let h = Hypothesis::parse(&GOOD.replace("prior_variants = 4", "prior_variants = 4\noos_prior_exposure = true")).unwrap();
    assert!(!oos_clean(&h, &h.id, &[], &[], false).0);
    assert!(!oos_clean(&load("a"), "a", &["trading/runs/a/x.json".to_string()], &[], false).0);
    assert!(!oos_clean(&load("a"), "a", &[], &[], true).0);
    let _ = std::fs::remove_dir_all(&repo);
}

fn git_in(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"]).args(args).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

fn started(strategy: &str, end: &str) -> Value {
    json!({ "status": "started", "strategy": strategy, "config": { "end": end } })
}

#[test]
fn a_run_log_is_never_overwritten_and_the_counts_include_the_files_in_the_git_history() {
    let repo = scratch("runs");
    git_in(&repo, &["init", "-q"]);
    std::fs::create_dir_all(hypotheses_dir(&repo)).unwrap();
    let h = Hypothesis::parse(GOOD).unwrap();
    std::fs::write(hypotheses_dir(&repo).join("value-rank-sp500-v1.toml"), GOOD).unwrap();
    let r = resolve(&repo, &h).unwrap();
    let c = count_runs(&repo, &h, &r);
    assert_eq!((c.n_id, c.n_family, c.variants_id(), c.variants_family()), (1, 1, 5, 5)); // 4 prior + this run
    let p1 = write_started(&repo, &h.id, "20261121T100000Z", &started("value-rank", "2022-12-31")).unwrap();
    assert!(p1.ends_with("value-rank-sp500-v1/20261121T100000Z.json"));
    // the same name: refused, and the first file keeps its text
    let before = std::fs::read_to_string(&p1).unwrap();
    assert!(write_started(&repo, &h.id, "20261121T100000Z", &json!({ "status": "started", "n": 99 })).is_err());
    assert_eq!(std::fs::read_to_string(&p1).unwrap(), before);
    // the count of the id and of the family grows; the run ended before the window: no read
    let c = count_runs(&repo, &h, &r);
    assert_eq!((c.n_id, c.n_family, c.variants_id(), c.earlier_reads.len()), (2, 2, 6, 0));
    // another run of the same family under another id, and one of another strategy
    write_started(&repo, "other", "20261121T100001Z", &started("value-rank", "2026-01-01")).unwrap();
    write_started(&repo, "mom", "20261121T100002Z", &started("momentum", "2026-01-01")).unwrap();
    let c = count_runs(&repo, &h, &r);
    assert_eq!((c.n_id, c.n_family), (2, 3)); // the unknown id 'other' counts through its strategy field; momentum does not
    assert_eq!(c.earlier_reads, ["trading/runs/other/20261121T100001Z.json"]); // it read the window (end 2026 >= 2023)
    // the final record replaces a 'started' record once; a finished log is never changed
    finalize(&p1, &json!({ "status": "done", "strategy": "value-rank" })).unwrap();
    assert!(std::fs::read_to_string(&p1).unwrap().contains("done"));
    assert!(finalize(&p1, &json!({ "status": "done", "strategy": "value-rank", "x": 1 })).is_err());
    assert!(!std::fs::read_to_string(&p1).unwrap().contains("\"x\""));
    // a deleted file that was committed is still counted
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "runs"]);
    std::fs::remove_file(&p1).unwrap();
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "delete a run"]);
    assert!(!p1.exists());
    let c = count_runs(&repo, &h, &r);
    assert_eq!((c.n_id, c.n_family), (2, 3), "the deleted run file is a hidden variant: it stays in the count");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn an_incomplete_git_history_is_found() {
    // no git repository
    let plain = scratch("nogit");
    assert!(history_state(&plain).is_some());
    // a complete repository
    let src = scratch("hist");
    git_in(&src, &["init", "-q"]);
    std::fs::write(src.join("a"), "1").unwrap();
    git_in(&src, &["add", "-A"]);
    git_in(&src, &["commit", "-q", "-m", "one"]);
    std::fs::write(src.join("a"), "2").unwrap();
    git_in(&src, &["commit", "-q", "-am", "two"]);
    assert_eq!(history_state(&src), None);
    // a shallow clone: the history is not complete
    let shallow = scratch("shallow");
    let _ = std::fs::remove_dir_all(&shallow);
    let ok = Command::new("git").args(["clone", "-q", "--depth", "1", &format!("file://{}", src.display())]).arg(&shallow).output().unwrap().status.success();
    assert!(ok);
    let why = history_state(&shallow).expect("a shallow clone must be reported");
    assert!(why.starts_with("the clone is shallow") && why.contains("--unshallow"), "{why}");
    for d in [plain, src, shallow] {
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn a_child_must_stay_in_the_family_of_its_parent() {
    let repo = scratch("fam");
    std::fs::create_dir_all(hypotheses_dir(&repo)).unwrap();
    let put = |id: &str, extra: &str| {
        let t = GOOD.replace("value-rank-sp500-v1", id).replace("prior_variants = 4", &format!("prior_variants = 4\n{extra}"));
        std::fs::write(hypotheses_dir(&repo).join(format!("{id}.toml")), format!("{t}{ENTRY}")).unwrap();
    };
    put("a", "family = \"one\"");
    put("b", "parent = \"a\"\nfamily = \"two\"");
    put("c", "parent = \"a\"\nfamily = \"one\"");
    let load = |id: &str| Hypothesis::parse(&std::fs::read_to_string(hypotheses_dir(&repo).join(format!("{id}.toml"))).unwrap()).unwrap();
    assert!(resolve(&repo, &load("b")).unwrap_err().contains("differs"));
    assert_eq!(resolve(&repo, &load("c")).unwrap().family, "one");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn an_exploratory_read_is_a_record_that_makes_the_window_not_clean_and_is_not_a_variant() {
    let repo = scratch("wread");
    git_in(&repo, &["init", "-q"]);
    std::fs::create_dir_all(hypotheses_dir(&repo)).unwrap();
    std::fs::write(hypotheses_dir(&repo).join("value-rank-sp500-v1.toml"), GOOD).unwrap();
    let h = Hypothesis::parse(GOOD).unwrap();
    let r = resolve(&repo, &h).unwrap();
    let c0 = count_runs(&repo, &h, &r);
    assert!(c0.exploratory_dates.is_empty() && oos_clean(&h, &h.id, &c0.earlier_reads, &c0.exploratory_dates, false).0);
    let read = registered_windows(&repo).unwrap().remove(0);
    let rec = json!({ "kind": "window-read", "run_time_utc": "20261121T050000Z", "window": { "owner": read.window_id } });
    let p = write_window_read(&repo, &read, "20261121T050000Z", &rec).unwrap();
    assert!(p.ends_with("value-rank-sp500-v1/window-read-20261121T050000Z.json"));
    // never replaced
    let before = std::fs::read_to_string(&p).unwrap();
    assert!(write_window_read(&repo, &read, "20261121T050000Z", &json!({ "kind": "other" })).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
    // not a variant: the counts are as before; it is a read: the window is not clean, with the reason
    let c1 = count_runs(&repo, &h, &r);
    assert_eq!((c1.n_id, c1.n_family, c1.variants_id(), c1.variants_family()), (c0.n_id, c0.n_family, c0.variants_id(), c0.variants_family()));
    assert!(list_runs(&repo).is_empty() && list_window_reads(&repo).len() == 1);
    assert_eq!(c1.exploratory_dates, ["2026-11-21"]);
    let (clean, why) = oos_clean(&h, &h.id, &c1.earlier_reads, &c1.exploratory_dates, false);
    assert!(!clean && why == ["not clean (exploratory read on 2026-11-21)"], "{why:?}");
    // a deleted window-read file is still found in the git history
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "w"]);
    std::fs::remove_file(&p).unwrap();
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "-q", "-m", "delete"]);
    assert_eq!(count_runs(&repo, &h, &r).exploratory_dates, ["2026-11-21"]);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn paths_in_the_log_are_relative_and_the_store_has_no_path() {
    let repo = scratch("rel");
    std::fs::create_dir_all(repo.join("trading")).unwrap();
    let inside = repo.join("trading").join("x.toml");
    std::fs::write(&inside, "").unwrap();
    let a = args(&["--hypothesis", &inside.to_string_lossy(), "--cache", "/home/user/fa-data", "--trades", "/tmp/t.csv", "--start", "2018-01-01"]);
    let l = log_args(&repo, &a);
    assert_eq!(l, ["--hypothesis", "trading/x.toml", "--cache", "<store>", "--trades", "<path outside the repository>", "--start", "2018-01-01"]);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn a_hypothesis_file_that_is_not_committed_or_not_equal_to_head_is_refused() {
    let repo = scratch("git");
    git_in(&repo, &["init", "-q"]);
    let f = repo.join("h.toml");
    std::fs::write(&f, GOOD).unwrap();
    assert!(prove_committed(&repo, &f).unwrap_err().contains("not committed"));
    git_in(&repo, &["add", "h.toml"]);
    assert!(prove_committed(&repo, &f).unwrap_err().contains("not committed")); // added, not committed
    git_in(&repo, &["commit", "-q", "-m", "x"]);
    let p = prove_committed(&repo, &f).unwrap();
    assert_eq!((p.path.as_str(), p.sha256.as_str(), p.text.as_str()), ("h.toml", sha256_hex(GOOD.as_bytes()).as_str(), GOOD));
    assert_eq!(p.commit.len(), 40);
    assert!(p.commit_time.contains('T'));
    std::fs::write(&f, format!("{GOOD}\n# changed")).unwrap();
    assert!(prove_committed(&repo, &f).unwrap_err().contains("change"));
    // skip-worktree hides the change from `git status`: the bytes of HEAD are compared all the same
    git_in(&repo, &["update-index", "--skip-worktree", "h.toml"]);
    assert!(prove_committed(&repo, &f).unwrap_err().contains("change"));
    let _ = std::fs::remove_dir_all(&repo);
}

// ---- the cost levels on a fixture ----

fn series(n: i64, f: impl Fn(i64) -> f64) -> Series {
    let d0 = d("2020-01-27");
    (0..n).map(|i| (d0 + i, f(i))).collect()
}

/// Alternates between A and B on each rebalance.
struct Switch(std::sync::atomic::AtomicUsize);
impl Strategy for Switch {
    fn name(&self) -> &str {
        "switch"
    }
    fn weights(&self, _: &View, _: &[String]) -> Result<Vec<(String, f64)>, String> {
        let i = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(vec![(if i.is_multiple_of(2) { "A" } else { "B" }.to_string(), 1.0)])
    }
}

fn fixture() -> (Prices, Vec<String>, Config) {
    let items = vec![("SPY", series(200, |_| 50.0)), ("A", series(200, |i| 100.0 + i as f64)), ("B", series(200, |i| 100.0 + 0.5 * i as f64))];
    let d0 = d("2020-01-27");
    (Prices(items.into_iter().map(|(t, s)| (t.to_string(), s)).collect()), vec!["A".into(), "B".into()], Config { start: d0, end: d0 + 199, rebalance: Rebalance::Monthly, cost_bp: 50.0 })
}

#[test]
fn the_return_falls_as_the_cost_rises() {
    let (p, u, cfg) = fixture();
    let one = run(&p, &u, &Switch(Default::default()), &cfg).unwrap();
    let (zero, two) = cost_levels(&p, &u, &one, &cfg, false).unwrap();
    assert!(one.trades.len() > 4);
    assert!(zero.fund.annual > one.fund.annual, "{} {}", zero.fund.annual, one.fund.annual);
    assert!(one.fund.annual > two.fund.annual, "{} {}", one.fund.annual, two.fund.annual);
    assert_eq!((zero.cost_total, zero.dates.clone()), (0.0, one.dates.clone()));
    assert_eq!(two.dates, one.dates);
    assert!((two.cost_total - 2.0 * one.cost_total).abs() < 0.2 * one.cost_total); // about twice
    assert_eq!(zero.targets, one.targets);
    let note = cost_note(&zero, &one, one.fund.annual - 0.01);
    assert!(note.starts_with("cost note: turnover") && note.contains("x the cost"), "{note}");
}

#[test]
fn the_trade_list_has_the_weights_the_price_and_the_labels() {
    let (p, u, cfg) = fixture();
    let one = run(&p, &u, &Switch(Default::default()), &cfg).unwrap();
    let csv = trades_csv(&one.trades, None);
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("# universe: names of today (survivor bias); prices: market prices (closes), not a model price"));
    assert_eq!(lines.next(), Some("date,ticker,action,weight_before,weight_after,price,signal,filing_accession"));
    assert_eq!(lines.next(), Some("2020-01-27,A,buy,0.000000,0.999975,100.0000,,"));
    // the switch to B: A is sold, B is bought
    assert!(csv.contains(",A,sell,") && csv.contains(",B,buy,"));
    assert!(trades_csv(&one.trades, Some(cfg.start)).lines().count() == 2);
}

// ---- the poison check ----

/// A strategy that reads the close `offset` days from the rebalance day in the whole series (a look-ahead if the offset is 0
/// or more; honest at -1): it holds the ticker with the highest close on that day.
struct Peek<'a>(&'a BTreeMap<String, Vec<(String, f64)>>, i64);
impl Strategy for Peek<'_> {
    fn name(&self) -> &str {
        "peek"
    }
    fn weights(&self, v: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let day = mapcheck::dates::format(v.date() + self.1);
        let at = |t: &String| self.0[t].iter().find(|(d, _)| *d == day).map_or(0.0, |x| x.1);
        let best = universe.iter().max_by(|a, b| at(a).total_cmp(&at(b))).unwrap();
        Ok(vec![(best.clone(), 1.0)])
    }
}

#[test]
fn the_poison_check_fails_for_a_look_ahead_of_one_day_and_of_twenty_days_and_passes_for_an_honest_strategy() {
    let raw: BTreeMap<String, Vec<(String, f64)>> = [("SPY", 50.0, 0.0), ("A", 100.0, 1.0), ("B", 100.0, 0.7), ("C", 100.0, 0.4), ("D", 100.0, 0.1)]
        .iter()
        .map(|(t, base, slope)| (t.to_string(), series(200, |i| base + slope * i as f64).iter().map(|(d, c)| (mapcheck::dates::format(*d), *c)).collect()))
        .collect();
    let day = "2020-04-01"; // a rebalance day (the first day of the month)
    let through = d(day);
    let poisoned: BTreeMap<String, Vec<(String, f64)>> = raw.iter().map(|(t, s)| (t.clone(), poison_series(s, day, t))).collect();
    let u: Vec<String> = ["A", "B", "C", "D"].iter().map(|s| s.to_string()).collect();
    let cfg = Config { start: d("2020-01-27"), end: through, rebalance: Rebalance::Monthly, cost_bp: 10.0 };
    // the offset -1 is the last close before the day: honest. 0 is the close of the day, 1 the day after, 20 twenty days after.
    for (offset, ok) in [(-1, true), (0, false), (1, false), (20, false)] {
        let a = run(&Prices::from_raw(&raw), &u, &Peek(&raw, offset), &cfg).unwrap();
        let b = run(&Prices::from_raw(&poisoned), &u, &Peek(&poisoned, offset), &cfg).unwrap();
        let r = poison_compare(&a, &b, through);
        assert_eq!(r.is_ok(), ok, "offset {offset}: {r:?}");
        if ok {
            assert_eq!(r, Ok(4)); // Jan 27, Feb 1, Mar 1, Apr 1: the day itself is compared
        } else {
            assert!(r.unwrap_err().contains("target weight"), "offset {offset}");
        }
    }
    // a poison day that is not a rebalance day is an error, not a pass
    let a = run(&Prices::from_raw(&raw), &u, &Peek(&raw, -1), &cfg).unwrap();
    assert!(poison_compare(&a, &a, through + 1).is_err());
}

/// Holds the ticker with the highest revenue of the latest fiscal year in the vintage known `offset` days from the day.
struct FactPeek(BTreeMap<String, Vintages>, i64);
impl Strategy for FactPeek {
    fn name(&self) -> &str {
        "fact-peek"
    }
    fn weights(&self, v: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let rev = |t: &String| self.0[t].known(v.date() + self.1).last().and_then(|y| y.revenue).unwrap_or(0.0);
        Ok(vec![(universe.iter().max_by(|a, b| rev(a).total_cmp(&rev(b))).unwrap().clone(), 1.0)])
    }
}

/// Holds A always; the signal of a ticker is its close `offset` days from the rebalance day (the score moves with no rank change).
struct Scored<'a>(&'a BTreeMap<String, Vec<(String, f64)>>, i64);
impl Strategy for Scored<'_> {
    fn name(&self) -> &str {
        "scored"
    }
    fn weights(&self, _: &View, _: &[String]) -> Result<Vec<(String, f64)>, String> {
        Ok(vec![("A".to_string(), 1.0)])
    }
    fn signal(&self, v: &View, t: &str) -> Option<(f64, String)> {
        let day = mapcheck::dates::format(v.date() + self.1);
        self.0[t].iter().find(|(d, _)| *d == day).map(|x| (x.1, String::new()))
    }
}

#[test]
fn the_poison_check_sees_a_look_ahead_in_a_signal_that_changes_no_weight_and_no_trade() {
    let raw: BTreeMap<String, Vec<(String, f64)>> = [("SPY", 50.0, 0.0), ("A", 100.0, 1.0), ("B", 100.0, 0.7)]
        .iter()
        .map(|(t, base, slope)| (t.to_string(), series(200, |i| base + slope * i as f64).iter().map(|(d, c)| (mapcheck::dates::format(*d), *c)).collect()))
        .collect();
    let day = "2020-04-01";
    let through = d(day);
    let poisoned: BTreeMap<String, Vec<(String, f64)>> = raw.iter().map(|(t, s)| (t.clone(), poison_series(s, day, t))).collect();
    let u: Vec<String> = ["A", "B"].iter().map(|s| s.to_string()).collect();
    let cfg = Config { start: d("2020-01-27"), end: through, rebalance: Rebalance::Monthly, cost_bp: 10.0 };
    for (offset, ok) in [(-1, true), (0, false), (3, false)] {
        let a = run(&Prices::from_raw(&raw), &u, &Scored(&raw, offset), &cfg).unwrap();
        let b = run(&Prices::from_raw(&poisoned), &u, &Scored(&poisoned, offset), &cfg).unwrap();
        let r = poison_compare(&a, &b, through);
        assert_eq!(r.is_ok(), ok, "offset {offset}: {r:?}");
        if !ok {
            assert!(r.unwrap_err().contains("the signal of"), "offset {offset}");
        }
    }
}

#[test]
fn the_poison_check_fails_for_a_look_ahead_in_the_facts_of_twenty_days() {
    let reg = Registry::embedded().unwrap();
    let day = "2021-02-01"; // a rebalance day; the 10-K of 2020 is filed on 2021-02-19, 18 days later
    let mut names: Vec<String> = (0..8).map(|i| format!("N{i}")).collect();
    names.sort_by(|a, b| fact_factor(b).total_cmp(&fact_factor(a)));
    let (hi, lo) = (fact_factor(&names[0]), fact_factor(&names[7]));
    assert!(hi > 1.2 * lo, "the test needs different factors: {hi} {lo}");
    // revenue of 2020: the ticker with the highest factor has the lowest revenue; the poisoned ranking is the factor ranking
    let json = |i: usize| {
        format!(
            r#"{{"facts":{{"us-gaap":{{"Revenues":{{"units":{{"USD":[
            {{"start":"2019-01-01","end":"2019-12-31","val":100,"form":"10-K","filed":"2020-02-20"}},
            {{"start":"2020-01-01","end":"2020-12-31","val":{},"form":"10-K","filed":"2021-02-19"}}]}}}}}}}}}}"#,
            100 + i
        )
    };
    let years = |poison: bool| -> BTreeMap<String, Vintages> {
        names
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut facts: CompanyFacts = serde_json::from_str(&json(i)).unwrap();
                if poison {
                    poison_facts(&mut facts, day, fact_factor(t));
                }
                (t.clone(), vintages_of(&reg, t, &facts, 0, &[], "2026-11-21").unwrap().1)
            })
            .collect()
    };
    let items: Vec<(String, Series)> = names.iter().map(|t| (t.clone(), series(150, |_| 10.0))).chain([("SPY".to_string(), series(150, |_| 50.0))]).collect();
    let shift = |s: Series| -> Series { s.into_iter().map(|(x, c)| (x - d("2020-01-27") + d("2020-12-01"), c)).collect() };
    let prices = Prices(items.into_iter().map(|(t, s)| (t, shift(s))).collect());
    let cfg = Config { start: d("2020-12-01"), end: d(day), rebalance: Rebalance::Monthly, cost_bp: 10.0 };
    for (offset, ok) in [(0, true), (20, false)] {
        let a = run(&prices, &names, &FactPeek(years(false), offset), &cfg).unwrap();
        let b = run(&prices, &names, &FactPeek(years(true), offset), &cfg).unwrap();
        let r = poison_compare(&a, &b, d(day));
        assert_eq!(r.is_ok(), ok, "offset {offset}: {r:?}");
    }
}

#[test]
fn poison_factors_differ_by_ticker_and_poison_the_day_itself_and_later() {
    let f: BTreeSet<u64> = ["AAPL", "IBM", "JNJ", "MSFT", "XOM", "KO", "PG", "T"].iter().map(|t| fact_factor(t).to_bits()).collect();
    assert!(f.len() >= 5);
    let s = vec![("2020-03-31".to_string(), 10.0), ("2020-04-01".to_string(), 10.0), ("2020-04-02".to_string(), 10.0)];
    let p = poison_series(&s, "2020-04-01", "IBM");
    assert_eq!(p[0].1, 10.0);
    assert_eq!((p[1].1, p[2].1), (10.0 * price_factor("IBM"), 10.0 * price_factor("IBM")));
    assert!(price_factor("IBM") > 1.0);
    let mut facts: CompanyFacts = serde_json::from_str(
        r#"{"facts":{"us-gaap":{"Revenues":{"units":{"USD":[
            {"end":"2019-12-31","val":100,"form":"10-K","filed":"2020-02-20"},
            {"end":"2020-12-31","val":120,"form":"10-K","filed":"2020-12-31"},
            {"end":"2020-12-31","val":130,"form":"10-K","filed":"2021-02-19"},
            {"end":"2020-12-31","val":140,"form":"10-K"}]}}}}}"#,
    )
    .unwrap();
    poison_facts(&mut facts, "2020-12-31", 1000.0);
    let v: Vec<Option<f64>> = facts.facts["us-gaap"]["Revenues"].units["USD"].iter().map(|f| f.val).collect();
    assert_eq!(v, [Some(100.0), Some(120_000.0), Some(130_000.0), Some(140.0)]);
}

const ENTRY: &str = r#"
[entry]
edge_reason = "a constraint of other traders"
who_pays = "funds that must rebalance at the month end"
target_edge = "2% a year net, from the decision rule"
power = "n 480, sd 1.5%, d 0.15%, 5% two-sided"
power_value = 0.81
cost_usd = 40
prior_real = 0.3
value_if_real = 4000
"#;

/// A NEW file (id not exempt) with the given date and entry text.
fn dated(date: &str, entry: &str) -> String {
    format!("{}{entry}", GOOD.replace("date = \"2026-11-21\"", &format!("date = \"{date}\"")).replace("id = \"value-rank-sp500-v1\"", "id = \"new-idea-v1\""))
}

#[test]
fn a_new_file_without_its_entry_or_its_power_line_is_refused_whatever_its_date() {
    let e = Hypothesis::parse(&dated("2026-12-22", "")).unwrap_err();
    assert!(e.contains("[entry]") && e.contains("value-rank-sp500-v1"), "{e}");
    assert!(Hypothesis::parse(&dated("2026-12-21", "")).unwrap_err().contains("[entry]"), "an old date typed in a new file does not exempt it");
    assert!(Hypothesis::parse(&dated("2020-01-01", "")).is_err());
    for id in ENTRY_EXEMPT {
        assert!(Hypothesis::parse(&GOOD.replace("value-rank-sp500-v1", id)).is_ok(), "{id} is exempt");
    }
    let no_power = ENTRY.lines().filter(|l| !l.starts_with("power ")).collect::<Vec<_>>().join("\n");
    assert!(Hypothesis::parse(&dated("2026-12-22", &no_power)).unwrap_err().contains("power"), "no power line: refused");
    let empty = ENTRY.replace("power = \"n 480, sd 1.5%, d 0.15%, 5% two-sided\"", "power = \" \"");
    assert!(Hypothesis::parse(&dated("2026-12-22", &empty)).unwrap_err().contains("power is empty"));
    assert!(Hypothesis::parse(&dated("2026-12-22", &format!("{ENTRY}extra = 1\n"))).is_err(), "an unknown entry field is refused");
    // Parts 5 and 6 of the entry are read; an empty live record and an unknown class are refused.
    for (add, want) in [("live_record = \"none found: two search engines\"\nevidence_class = \"c\"\n", None), ("live_record = \" \"\n", Some("live_record is empty")), ("evidence_class = \"d\"\n", Some("is not a, b or c"))] {
        let got = Hypothesis::parse(&dated("2026-12-22", &format!("{ENTRY}{add}")));
        match want {
            None => assert_eq!(got.unwrap().entry.unwrap().evidence_class.as_deref(), Some("c")),
            Some(w) => assert!(got.unwrap_err().contains(w), "{add}"),
        }
    }
}

#[test]
fn the_power_of_the_entry_refuses_below_one_half_and_warns_below_0_8() {
    let h = Hypothesis::parse(&dated("2026-12-22", ENTRY)).unwrap();
    let note = h.power_note().unwrap();
    assert!(note.starts_with("power 0.81") && note.contains("value per USD 24.3"), "{note}");
    let low = Hypothesis::parse(&dated("2026-12-22", &ENTRY.replace("0.81", "0.62"))).unwrap();
    assert!(low.power_note().unwrap().starts_with("WARNING: low power 0.62"));
    let e = Hypothesis::parse(&dated("2026-12-22", &ENTRY.replace("0.81", "0.49"))).unwrap_err();
    assert!(e.contains("power 0.49 is below 0.5") && e.contains("refused"), "{e}");
    for bad in [("0.81", "1.2"), ("prior_real = 0.3", "prior_real = -0.1"), ("cost_usd = 40", "cost_usd = 0"), ("value_if_real = 4000", "value_if_real = -1")] {
        assert!(Hypothesis::parse(&dated("2026-12-22", &ENTRY.replace(bad.0, bad.1))).is_err(), "{bad:?}");
    }
    assert!(Hypothesis::parse(&format!("{GOOD}{}", ENTRY.replace("0.81", "0.49"))).is_err(), "an entry that is there is checked also in an exempt file");
}
