//! Tests of the run-time read of closes. Fixed inputs, invented prices, no network.

use super::*;
use crate::market::alpaca::{exact_host, parse_rfc3339};
use std::cell::RefCell;
use std::rc::Rc;

const TODAY: &str = "2026-12-22";
/// The store rows end here; the run-time read has days after it.
const STORE_DAYS: [&str; 5] = ["2026-12-10", "2026-12-11", "2026-12-14", "2026-12-15", "2026-12-16"];
const NEW_DAYS: [&str; 3] = ["2026-12-17", "2026-12-18", "2026-12-21"];

fn now() -> i64 {
    parse_rfc3339("2026-12-22T15:00:00Z").unwrap()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn point(date: &str, close: f64) -> PricePoint {
    PricePoint { date: date.into(), open: close, high: close, low: close, close, volume: 1000 }
}

fn write_store(cache: &Path, ticker: &str, rows: &[PricePoint]) {
    prices::write_cache(&prices::cache_path(cache, ticker), rows).unwrap();
}

fn store_rows(close: f64) -> Vec<PricePoint> {
    STORE_DAYS.iter().enumerate().map(|(i, d)| point(d, close + i as f64)).collect()
}

fn row(date: &str, close: f64) -> Row {
    Row { date: date.into(), open: close, high: close, low: close, close, volume: 1000, adj_close: None, dividend: None, split: None }
}

/// The run-time rows of a series that is `factor` times the store series of `store_rows(close)`, with 3 new days.
fn read_rows(close: f64, factor: f64) -> Vec<(String, f64)> {
    STORE_DAYS.iter().chain(NEW_DAYS.iter()).enumerate().map(|(i, d)| (d.to_string(), (close + i as f64) * factor)).collect()
}

type Urls = Rc<RefCell<Vec<String>>>;

/// A source that answers from `bars` (symbol, date, close). A request with the symbol `refused` gets HTTP 400.
fn source(bars: Vec<(String, Vec<(String, f64)>)>, refused: &'static str) -> (Alpaca, Urls) {
    let urls: Urls = Rc::new(RefCell::new(Vec::new()));
    let seen = urls.clone();
    let get: crate::market::price_source::Get = Box::new(move |url| {
        seen.borrow_mut().push(url.to_string());
        let symbols: Vec<&str> = url.split("symbols=").nth(1).unwrap().split('&').next().unwrap().split(',').collect();
        if symbols.contains(&refused) {
            return Err(format!("HTTP 400 for {url}"));
        }
        let mut out = serde_json::Map::new();
        for (s, rows) in bars.iter().filter(|(s, _)| symbols.contains(&s.as_str())) {
            let list: Vec<serde_json::Value> = rows.iter().map(|(d, c)| serde_json::json!({"t": format!("{d}T05:00:00Z"), "o": c, "h": c, "l": c, "c": c, "v": 500})).collect();
            out.insert(s.clone(), list.into());
        }
        Ok(serde_json::json!({ "bars": out, "next_page_token": null }).to_string().into_bytes())
    });
    let keys = Keys { id: "KEYIDVALUE".into(), secret: "SECRETVALUE99".into() };
    (Alpaca::new(Client::new(keys, get), FEED, now), urls)
}

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn why<'a>(s: &'a Summary, ticker: &str) -> Option<&'a str> {
    s.missing.iter().find(|m| m.0 == ticker).map(|m| m.1.as_str())
}

#[test]
fn an_equal_overlap_adds_the_rows_after_the_last_store_row_and_changes_no_file() {
    let cache = temp("equal");
    write_store(&cache, "BRK-B", &store_rows(100.0));
    let path = prices::cache_path(&cache, "BRK-B");
    let before = std::fs::read(&path).unwrap();
    // 0.4% off on each overlap day is inside the tolerance of 0.5%
    let (src, urls) = source(vec![("BRK.B".into(), read_rows(100.0, 1.004))], "");
    let s = read_from(&src, &cache, &names(&["brk-b"]), TODAY).unwrap();
    assert_eq!((s.newest.as_deref(), s.missing.len(), s.tickers, s.added), (Some("2026-12-21"), 0, 1, 1));
    let rows = prices::read_cache(&path).unwrap();
    assert_eq!(rows.len(), STORE_DAYS.len() + NEW_DAYS.len());
    assert_eq!(rows[..5], store_rows(100.0)[..], "the store rows are unchanged");
    assert_eq!(rows.last().unwrap().date, "2026-12-21");
    assert_eq!(std::fs::read(&path).unwrap(), before, "no file is written");
    // one request, to the data host, stock bars, split adjusted, the sip feed, ended one day back
    assert_eq!(urls.borrow().len(), 1);
    let url = urls.borrow()[0].clone();
    assert_eq!(exact_host(&url), Some("data.alpaca.markets"), "{url}");
    assert!(url.starts_with(&format!("{}/v2/stocks/bars?symbols=BRK.B&timeframe=1Day", alpaca::DATA_BASE)), "{url}");
    assert!(url.contains("&start=2026-12-06&end=2026-12-21T23:59:59Z&") && url.contains("&adjustment=split&feed=sip&"), "{url}");
    let text = s.text();
    assert!(text.contains("source Alpaca") && text.contains("newest date 2026-12-21") && text.contains("0 of 1 tickers"), "{text}");
    // the last close says that it is not a close of the file, and the share basis goes to the newest row
    let last = crate::market::price_cache::last_close(&cache, "BRK-B").unwrap();
    assert_eq!((last.date.as_str(), last.source.as_str()), ("2026-12-21", SOURCE_SHORT));
    assert_eq!(crate::dcf::share_basis::price_last_date(&cache, "BRK-B").as_deref(), Some("2026-12-21"));
    // a write of a file with run-time rows in memory is refused
    assert!(prices::write_cache(&path, &rows).unwrap_err().contains("never stored"));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_split_ratio_goes_to_the_store_rows_in_memory() {
    let cache = temp("split");
    write_store(&cache, "AAA", &store_rows(100.0));
    let (src, _) = source(vec![("AAA".into(), read_rows(100.0, 0.5))], "");
    let s = read_from(&src, &cache, &names(&["AAA"]), TODAY).unwrap();
    assert_eq!(s.ratios, vec![("AAA".to_string(), 0.5)]);
    let rows = prices::read_cache(&prices::cache_path(&cache, "AAA")).unwrap();
    assert_eq!((rows[0].close, rows[0].volume, rows.len()), (50.0, 2000, 8));
    assert_eq!(rows.last().unwrap().close, 53.5);
    // no split table: the value for each share can be wrong, and the run says it
    assert!(s.basis_warnings.len() == 1 && s.text().contains("LIVE CLOSES WARNING: AAA"), "{}", s.text());
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_spin_off_difference_gives_no_new_row_and_the_ticker_is_named() {
    let cache = temp("spin");
    write_store(&cache, "AAA", &store_rows(100.0));
    write_store(&cache, "SPY", &store_rows(600.0));
    let (src, _) = source(vec![("AAA".into(), read_rows(100.0, 1.033)), ("SPY".into(), read_rows(600.0, 1.0))], "");
    let s = read_from(&src, &cache, &names(&["AAA", "SPY"]), TODAY).unwrap();
    assert!(why(&s, "AAA").unwrap().contains("not by one split ratio"), "{:?}", s.missing);
    assert!(s.ratios.is_empty() && why(&s, "SPY").is_none());
    assert_eq!(prices::read_cache(&prices::cache_path(&cache, "AAA")).unwrap(), store_rows(100.0), "no new row, no ratio");
    assert!(s.text().contains("1 of 2 tickers") && s.text().contains("): AAA"), "{}", s.text());
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_ticker_with_no_rows_is_named_and_a_refused_symbol_does_not_stop_the_others() {
    let cache = temp("missing");
    for t in ["AAA", "BAD", "GONE", "LATE"] {
        write_store(&cache, t, &store_rows(10.0));
    }
    // FRESH has the newest date in the store: it is not "without it", with no row from the read
    let mut fresh = store_rows(10.0);
    fresh.push(point("2026-12-21", 15.0));
    write_store(&cache, "FRESH", &fresh);
    // LATE ends one day before the newest date of the others
    let mut late = read_rows(10.0, 1.0);
    late.pop();
    let (src, _) = source(vec![("AAA".into(), read_rows(10.0, 1.0)), ("LATE".into(), late)], "BAD");
    let s = read_from(&src, &cache, &names(&["AAA", "BAD", "FRESH", "GONE", "LATE", "NOFILE"]), TODAY).unwrap();
    assert_eq!(s.newest.as_deref(), Some("2026-12-21"));
    assert_eq!(s.missing_names(), "BAD,GONE,LATE,NOFILE");
    assert!(why(&s, "BAD").unwrap().contains("refuses the symbol"));
    assert!(why(&s, "GONE").unwrap().contains("its newest row is 2026-12-16"));
    assert_eq!((why(&s, "FRESH"), s.added), (None, 2), "AAA and LATE got rows");
    assert!(why(&s, "LATE").unwrap().contains("its newest row is 2026-12-18"));
    assert!(why(&s, "NOFILE").unwrap().contains("no price file"));
    assert_eq!(prices::read_cache(&prices::cache_path(&cache, "AAA")).unwrap().len(), 8);
    // another error than HTTP 400 stops the run
    let get: crate::market::price_source::Get = Box::new(|u| Err(format!("HTTP 403 for {u}")));
    let src = Alpaca::new(Client::new(Keys { id: "KEYIDVALUE".into(), secret: "SECRETVALUE99".into() }, get), FEED, now);
    let cache2 = temp("blocked");
    write_store(&cache2, "AAA", &store_rows(10.0));
    let e = read_from(&src, &cache2, &names(&["AAA"]), TODAY).unwrap_err();
    assert!(e.contains("the run stops") && e.contains("HTTP 403"), "{e}");
    let _ = std::fs::remove_dir_all(&cache);
    let _ = std::fs::remove_dir_all(&cache2);
}

#[test]
fn join_needs_overlap_days_and_takes_only_one_split_ratio() {
    let store = store_rows(100.0);
    let read: Vec<Row> = [("2026-12-16", 104.0), ("2026-12-17", 105.0)].iter().map(|(d, c)| row(d, *c)).collect();
    assert!(join(&store, &read).unwrap_err().contains("1 overlap day(s)"));
    // no day after the store: no row and no ratio, whatever the overlap says
    let old = join(&store, &[row("2026-12-16", 52.0)]).unwrap();
    assert_eq!((old.ratio, old.rows.len()), (1.0, 0));
    // one day of the overlap with another ratio: not one split ratio
    let mut mixed: Vec<Row> = read_rows(100.0, 0.5).iter().map(|(d, c)| row(d, *c)).collect();
    mixed[1].close *= 1.02;
    assert!(join(&store, &mixed).is_err());
    assert_eq!(split_ratio(0.5004), Some(0.5));
    assert_eq!(split_ratio(10.0), Some(10.0));
    assert_eq!(split_ratio(1.0 / 1.5), Some(1.0 / 1.5));
    assert_eq!(split_ratio(1.033), None);
}

#[test]
fn no_key_stops_with_that_reason() {
    let e = need_keys(None).map(|_| ()).unwrap_err();
    assert!(e.contains("APCA_API_KEY_ID") && e.contains("before any calculation"), "{e}");
}

#[test]
fn with_the_option_off_the_arguments_and_the_files_read_the_same() {
    let args = names(&["--start", "2026-01-02", "--tickers-file", "x.txt"]);
    assert_eq!(take_flag(&args), (args.clone(), false));
    let mut on = args.clone();
    on.insert(2, FLAG.to_string());
    assert_eq!(take_flag(&on), (args, true));
    // a file with no run-time rows reads as it is, also after another file got rows
    let cache = temp("off");
    write_store(&cache, "OFF", &store_rows(10.0));
    write_store(&cache, "ON", &store_rows(10.0));
    let (src, _) = source(vec![("ON".into(), read_rows(10.0, 1.0))], "");
    read_from(&src, &cache, &names(&["ON"]), TODAY).unwrap();
    let path = prices::cache_path(&cache, "OFF");
    assert_eq!(prices::live(&path), None);
    assert_eq!(prices::read_cache(&path).unwrap(), store_rows(10.0));
    assert_eq!(crate::market::price_cache::last_close(&cache, "OFF").unwrap().source, "cache (no source record)");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn the_closes_column_of_the_premium_values_is_empty_and_the_header_says_why() {
    use crate::dcf::auto_premium::{ValueRow, HEADER, HEADER_LIVE, VALUES_HEADER, VALUES_HEADER_LIVE};
    let v = ValueRow { ticker: "AAA".into(), close: 123.45, value_ours: 150.0, value_s1: Some(120.0), sector: "Other".into() };
    assert_eq!(v.csv_line("2026-12-25", "2026-12-24"), "2026-12-25,2026-12-24,AAA,123.45,150,120,Other");
    assert_eq!(v.without_close().csv_line("2026-12-25", "2026-12-24"), "2026-12-25,2026-12-24,AAA,,150,120,Other");
    assert_eq!(VALUES_HEADER_LIVE.split(',').count(), VALUES_HEADER.split(',').count());
    assert!(VALUES_HEADER_LIVE.split(',').nth(3).unwrap().contains("empty_no_stored_alpaca_close"));
    assert_eq!(HEADER_LIVE, format!("{HEADER},live_closes"), "the columns of the store series keep their places");
}

/// The price moves of single tickers must not go into a file, and no output of the run can land in the store or in git. Both
/// refusals come before the read: the test has no key and makes no request, and the error is not the error of the key.
#[test]
fn the_premium_series_refuses_a_file_of_ticker_moves_and_a_tracked_output_before_the_read() {
    let root = temp("premium-out");
    let (cache, repo) = (root.join("cache"), root.join("repo"));
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::create_dir_all(&repo).unwrap();
    assert!(std::process::Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap().success());
    std::fs::write(root.join("t.txt"), "AAA\n").unwrap();
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let run = |extra: &[(&str, PathBuf)], bridge: bool| {
        let mut a = names(&["--start", "2026-12-18", "--end", "2026-12-18", "--live-closes"]);
        a.extend(["--cache".into(), text(cache.clone()), "--tickers-file".into(), text(root.join("t.txt"))]);
        if !extra.iter().any(|x| x.0 == "--out") {
            a.extend(["--out".into(), text(root.join("out.csv"))]);
        }
        for (k, v) in extra {
            a.extend([k.to_string(), text(v.clone())]);
        }
        if bridge {
            a.push("--bridge".into());
        }
        crate::dcf::auto_premium::command_inner(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(), &a).unwrap_err().to_string()
    };
    let e = run(&[("--per-ticker", root.join("pt.csv"))], true);
    assert!(e.contains("give its price move"), "{e}");
    for key in ["--out", "--windows-out", "--values-out", "--less-out", "--solution-out"] {
        assert!(run(&[(key, repo.join("x.csv"))], false).contains("git work tree"), "{key}");
        assert!(run(&[(key, cache.join("x.csv"))], false).contains("data cache"), "{key}");
    }
    assert!(!root.join("out.csv").exists() && !root.join("pt.csv").exists(), "no file");
    // the panel: a given --out is checked before the read too
    let mut a = names(&["--start", "2026-01-02", "--live-closes", "--cache"]);
    a.extend([text(cache.clone()), "--tickers-file".into(), text(root.join("t.txt")), "--out".into(), text(cache.join("p.csv"))]);
    let e = crate::portfolio::panel::command(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(), &a).unwrap_err();
    assert!(e.contains("data cache"), "{e}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_with_closes_stays_out_of_the_cache_and_of_a_git_work_tree() {
    let root = temp("outputs");
    let (cache, outside, repo) = (root.join("cache"), root.join("outside"), root.join("repo"));
    for d in [&cache, &outside, &repo.join("data/processed")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let git = std::process::Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap();
    assert!(git.success());
    std::fs::write(repo.join(".gitignore"), "data/processed/\n").unwrap();
    let ok = |f: PathBuf| refuse_tracked_output(&cache, &[&f.to_string_lossy()]);
    assert!(ok(outside.join("panel.csv")).is_ok());
    assert!(ok(repo.join("data/processed/panel.csv")).is_ok(), "git ignores it");
    assert!(ok(repo.join("data/processed/new/panel.csv")).is_ok(), "a folder that does not exist yet");
    assert!(ok(repo.join("panel.csv")).unwrap_err().contains("git work tree"));
    assert!(ok(cache.join("panel.csv")).unwrap_err().contains("data cache"));
    assert!(refuse_tracked_output(&cache, &[]).is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

/// The guard refuses when git gives no clear answer: no git program, a repo of another owner, a broken `.git`.
#[test]
fn the_guard_refuses_when_git_gives_no_clear_answer() {
    use std::process::Command;
    let (repo, plain) = (git_folder("guard"), temp("guard-plain"));
    std::fs::create_dir_all(&plain).unwrap();
    let file = repo.join("SPY/prices.json");
    assert_eq!(git_takes(&file), Ok(true));
    assert_eq!(git_takes(&plain.join("SPY/prices.json")), Ok(false), "no git repo: permitted");

    let e = git_takes_with(&file, &|| Command::new("a-git-that-does-not-exist")).unwrap_err();
    assert!(e.contains("git does not start"), "{e}");
    // git itself has this test switch for a repo of another owner ("dubious ownership")
    let other_owner = || {
        let mut c = Command::new("git");
        // no setting of the machine: a CI machine can trust each folder (`safe.directory = *`)
        c.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", plain.join("no-config"));
        c
    };
    let e = git_takes_with(&file, &other_owner).unwrap_err();
    assert!(e.contains("dubious ownership"), "{e}");
    // a variable that names a different or a missing repo changes nothing
    let bad_dir = || {
        let mut c = Command::new("git");
        c.env("GIT_DIR", "/does/not/exist");
        c
    };
    assert_eq!(git_takes_with(&file, &bad_dir), Ok(true));

    // a `.git` in a parent folder that git does not accept: a folder, and a file (a worktree whose repo is gone)
    for file_form in [false, true] {
        let broken = plain.join(if file_form { "b" } else { "a" });
        std::fs::create_dir_all(broken.join("sub")).unwrap();
        if file_form {
            std::fs::write(broken.join(".git"), "gitdir: /does/not/exist\n").unwrap();
        } else {
            std::fs::create_dir_all(broken.join(".git")).unwrap();
        }
        let e = refuse_price_file(&broken.join("sub/prices.json")).unwrap_err();
        assert!(e.contains("git gives an error"), "{e}");
    }
    for d in [repo, plain] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A file outside git that is a symbolic link into a work tree, and a linked folder.
#[cfg(unix)]
#[test]
fn the_guard_sees_a_link_into_a_work_tree() {
    use std::os::unix::fs::symlink;
    let (repo, plain) = (git_folder("link"), temp("link-plain"));
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(repo.join("prices.json"), "[]").unwrap();
    symlink(repo.join("prices.json"), plain.join("prices.json")).unwrap();
    symlink(&repo, plain.join("SPY")).unwrap();
    symlink(repo.join("gone.json"), plain.join("gone.json")).unwrap();
    assert_eq!(git_takes(&plain.join("prices.json")), Ok(true), "a linked file");
    assert_eq!(git_takes(&plain.join("SPY/new.json")), Ok(true), "a linked folder");
    assert!(git_takes(&plain.join("gone.json")).unwrap_err().contains("target of the link"));
    for d in [repo, plain] {
        let _ = std::fs::remove_dir_all(d);
    }
}
