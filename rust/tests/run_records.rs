//! The run records of `trading/runs/` are append-only. `rust/run_records.txt` has one row for each record. This test fails when a
//! record of the list is missing or changed, when a record that is in git has no row, and when a row of the list of the base
//! (the main branch) is missing or different here.
//!
//! The base: with `GITHUB_ACTIONS` set, the checkout is shallow, so the test runs `git fetch --depth=1 origin main` and uses
//! `FETCH_HEAD` (a fetch that fails is a failure). Else it uses the commit where the branch left `origin/main`, so a branch that is
//! older than main does not fail; a clone with no `origin/main` has no base check.

use financial_analysis::portfolio::run_records::{parse_rows, record_sha, row, RECORD_LIST};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The problems of the list against the list of the base: a row that is missing or different. A new row is not a problem.
fn against_base(base: &str, here: &str) -> Result<Vec<String>, String> {
    let (base, here) = (parse_rows(base)?, parse_rows(here)?);
    Ok(base
        .iter()
        .filter_map(|(path, sha)| match here.get(path) {
            None => Some(format!("the row of {path} is on the base and not here: a record is never removed")),
            Some(s) if s != sha => Some(format!("the row of {path} has another sha256 than on the base: a record is never changed")),
            Some(_) => None,
        })
        .collect())
}

/// The problems of the records of the repository `root`: each row against its file, and each record that is in git (`tracked`)
/// against the rows.
fn against_files(root: &Path, list: &str, tracked: &[String]) -> Result<Vec<String>, String> {
    let rows = parse_rows(list)?;
    let file = |path: &str| std::fs::read(path.split('/').fold(root.to_path_buf(), |p, part| p.join(part)));
    let mut problems = Vec::new();
    for (path, sha) in &rows {
        match file(path) {
            Err(e) => problems.push(format!("{path} is in {RECORD_LIST} and cannot be read ({e}): a record is never removed")),
            Ok(text) if record_sha(&text) != *sha => problems.push(format!("{path} has another sha256 than its row: a record is never changed")),
            Ok(_) => {}
        }
    }
    let record = |p: &&String| p.starts_with("trading/runs/") && p.ends_with(".json") && p.matches('/').count() == 3;
    for path in tracked.iter().filter(record).filter(|p| !rows.contains_key(*p)) {
        let add = file(path).map(|text| row(path, &record_sha(&text))).map_err(|e| format!("{path}: {e}"))?;
        problems.push(format!("{path} is in git with no row. Add this row to {RECORD_LIST}:\n{add}"));
    }
    Ok(problems)
}

/// The output of a git command in `root`.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| format!("git {args:?}: {e}"))?;
    if !o.status.success() {
        return Err(format!("git {args:?} failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The text of the list of the base. None: no base in this clone, or the base has no list yet.
fn base_list(root: &Path, on_github: bool) -> Result<Option<String>, String> {
    let fork: String;
    let base = if on_github {
        git(root, &["fetch", "--depth=1", "origin", "main"]).map_err(|e| format!("the list of the run records cannot be compared with main: {e}"))?;
        "FETCH_HEAD"
    } else if let Ok(sha) = git(root, &["merge-base", "HEAD", "origin/main"]) {
        fork = sha.trim().to_string();
        &fork
    } else if git(root, &["rev-parse", "--verify", "--quiet", "origin/main^{commit}"]).is_ok() {
        "origin/main"
    } else {
        eprintln!("run records: this clone has no origin/main: the rows are not compared with the main branch");
        return Ok(None);
    };
    if git(root, &["ls-tree", "--name-only", base, "--", RECORD_LIST])?.trim().is_empty() {
        eprintln!("run records: {base} has no {RECORD_LIST} yet");
        return Ok(None);
    }
    git(root, &["show", &format!("{base}:{RECORD_LIST}")]).map(Some)
}

#[test]
fn no_run_record_is_removed_or_changed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let list = std::fs::read_to_string(root.join(RECORD_LIST)).unwrap_or_else(|e| panic!("{RECORD_LIST}: {e}"));
    let tracked: Vec<String> = git(&root, &["-c", "core.quotepath=false", "ls-files", "--", "trading/runs"]).unwrap().lines().map(str::to_string).collect();
    let mut problems = against_files(&root, &list, &tracked).unwrap();
    if let Some(base) = base_list(&root, std::env::var_os("GITHUB_ACTIONS").is_some()).unwrap() {
        let gone = against_base(&base, &list).unwrap();
        if !gone.is_empty() {
            problems.extend(gone);
            problems.push("If no person removed or changed a record, your branch is older than the list of main: merge main.".to_string());
        }
    }
    assert!(problems.is_empty(), "the run records are append-only:\n{}", problems.join("\n"));
}

#[test]
fn a_removed_row_and_a_changed_row_fail_and_an_added_row_does_not() {
    let (a, b) = (record_sha(b"a"), record_sha(b"b"));
    let base = format!("# the list\n{}\n{}\n", row("trading/runs/x/1.json", &a), row("trading/runs/x/2.json", &b));
    assert!(against_base(&base, &base).unwrap().is_empty());
    let removed = against_base(&base, &format!("{}\n", row("trading/runs/x/1.json", &a))).unwrap();
    assert!(removed.len() == 1 && removed[0].contains("x/2.json is on the base and not here"), "{removed:?}");
    let changed = against_base(&base, &base.replace(&b, &a)).unwrap();
    assert!(changed.len() == 1 && changed[0].contains("x/2.json has another sha256 than on the base"), "{changed:?}");
    let added = format!("{base}{}\n", row("trading/runs/x/3.json", &a));
    assert!(against_base(&base, &added).unwrap().is_empty());
}

#[test]
fn a_missing_file_a_changed_file_and_a_record_with_no_row_fail() {
    let root: PathBuf = std::env::temp_dir().join(format!("fa-run-records-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("trading/runs/x")).unwrap();
    std::fs::write(root.join("trading/runs/x/1.json"), "{}\r\n").unwrap(); // a checkout with CRLF
    let tracked: Vec<String> = ["trading/runs/x/1.json", "trading/runs/x/NOTES.md", "trading/runs/README.md"].iter().map(|s| s.to_string()).collect();
    let good = format!("{}\n", row("trading/runs/x/1.json", &record_sha(b"{}\n")));
    assert!(against_files(&root, &good, &tracked).unwrap().is_empty());
    let none = against_files(&root, "", &tracked).unwrap();
    assert!(none.len() == 1 && none[0].contains("no row") && none[0].contains(good.trim_end()), "{none:?}");
    std::fs::write(root.join("trading/runs/x/1.json"), "{ }\n").unwrap();
    assert!(against_files(&root, &good, &tracked).unwrap()[0].contains("another sha256 than its row"));
    std::fs::remove_file(root.join("trading/runs/x/1.json")).unwrap();
    assert!(against_files(&root, &good, &[]).unwrap()[0].contains("cannot be read"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn on_github_the_base_is_the_fetched_main_and_a_fetch_that_fails_is_a_failure() {
    let dir = std::env::temp_dir().join(format!("fa-run-records-base-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (origin, clone) = (dir.join("origin"), dir.join("clone"));
    std::fs::create_dir_all(origin.join("rust")).unwrap();
    let commit = |text: &str| {
        std::fs::write(origin.join(RECORD_LIST), text).unwrap();
        for args in [&["add", "."][..], &["commit", "-q", "-m", "x"][..]] {
            git(&origin, &[&["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"][..], args].concat()).unwrap();
        }
    };
    git(&origin, &["init", "-q", "-b", "main"]).unwrap();
    commit("# first\n");
    // a shallow clone of one commit, as the checkout of GitHub; main gets a new list after it
    git(&dir, &["clone", "-q", "--depth=1", &format!("file://{}", origin.display()), "clone"]).unwrap();
    commit("# second\n");
    assert_eq!(base_list(&clone, true).unwrap().as_deref(), Some("# second\n"));
    git(&clone, &["remote", "set-url", "origin", &format!("file://{}/gone", dir.display())]).unwrap();
    assert!(base_list(&clone, true).unwrap_err().starts_with("the list of the run records cannot be compared with main:"));
    // not on GitHub: origin/main of the clone, as the last fetch left it; no request is made
    commit("# third\n");
    assert_eq!(base_list(&clone, false).unwrap().as_deref(), Some("# second\n"));
    git(&clone, &["update-ref", "-d", "refs/remotes/origin/main"]).unwrap();
    assert_eq!(base_list(&clone, false).unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}
