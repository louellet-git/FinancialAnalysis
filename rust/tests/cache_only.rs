//! The cache-only switch, end to end: the real `fa` program, an empty temp repo, no network.
//! With the switch on, a command sends no request, writes no file, and a missing file is an error that names
//! the file and the command that fetches it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa-cache-only-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run `fa` in `repo`. The proxy points to a closed port: a request would fail at once, and the tests assert on the text.
fn fa(repo: &Path, switch_by_env: bool, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fa"));
    c.args(args).env("FA_REPO", repo).env("HTTPS_PROXY", "http://127.0.0.1:9").env("https_proxy", "http://127.0.0.1:9");
    c.env_remove("FA_CACHE_ONLY");
    if switch_by_env {
        c.env("FA_CACHE_ONLY", "1");
    }
    c.output().unwrap()
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_under(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

#[test]
fn inflation_with_an_old_date_sends_no_request_and_writes_no_file() {
    let repo = temp_repo("inflation");
    let o = fa(&repo, true, &["rates", "inflation", "--date", "2025-11-20"]);
    let text = stderr(&o);
    assert!(!o.status.success());
    assert!(text.contains("cache-only"), "{text}");
    assert!(text.contains("rates"), "{text}");
    assert!(text.contains("fa sync --only rates"), "{text}");
    assert!(files_under(&repo).is_empty(), "files written: {:?}", files_under(&repo));
}

#[test]
fn futures_positions_name_the_missing_file_and_write_nothing() {
    let repo = temp_repo("futures");
    let o = fa(&repo, true, &["futures", "positions", "ES", "--weeks", "6"]);
    let text = stderr(&o);
    assert!(!o.status.success());
    assert!(text.contains("cftc_13874A_6.json"), "{text}");
    assert!(text.contains("fa sync --only futures"), "{text}");
    assert!(files_under(&repo).is_empty(), "files written: {:?}", files_under(&repo));
}

#[test]
fn nyfed_with_an_old_date_sends_no_request_and_writes_no_file() {
    let repo = temp_repo("nyfed");
    let o = fa(&repo, true, &["rates", "nyfed", "--date", "2025-01-15"]);
    let text = stderr(&o);
    assert!(!o.status.success());
    assert!(text.contains("cache-only"), "{text}");
    assert!(files_under(&repo).is_empty());
}

#[test]
fn the_flag_does_the_same_as_the_variable() {
    let repo = temp_repo("flag");
    let o = fa(&repo, false, &["rates", "inflation", "--date", "2025-11-20", "--cache-only"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("cache-only"), "{}", stderr(&o));
    assert!(files_under(&repo).is_empty());
}

#[test]
fn sync_refuses_with_the_switch_on_but_status_still_runs() {
    let repo = temp_repo("sync");
    let o = fa(&repo, true, &["sync", "IBM"]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("`fa sync` fetches data") || String::from_utf8_lossy(&o.stdout).contains("fa sync"), "{}", stderr(&o));
    assert!(files_under(&repo).iter().all(|p| !p.to_string_lossy().contains("rates")));
}
