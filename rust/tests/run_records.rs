//! The run records of `trading/runs/` are append-only. `rust/run_records.txt` has one row for each record. This test fails when a
//! record of the list is missing or changed, when a record that is in git has no row, and when a row of the list of the base
//! (the main branch) is missing or different here.
//!
//! The two logs of `ROW_LOGS` get a row at each write, so a sha256 cannot protect them. Their text on the base must be the start of
//! their text here: only rows at the end are new.
//!
//! The base: with `GITHUB_ACTIONS` set, the checkout is shallow, and its commit is the merge of main and the branch (or a commit of
//! main). The base is the first parent of that commit: main as it was when the check started, so a merge to main during the check
//! does not fail it. The test fetches that commit (a fetch that fails is a failure). Else it uses the commit where the branch left `origin/main`, so a branch that is
//! older than main does not fail; a clone with no `origin/main` has no base check.
//! Limit: the first parent is main only for the two triggers of `tests.yml` (a pull request, and a push to main). For a push to a
//! different branch, it is a commit of that branch, and the base is too weak.
//! Do not set `GITHUB_ACTIONS` in a normal clone: the fetch with depth 1 cuts its history (repair: `git fetch --unshallow`).

use financial_analysis::portfolio::run_records::{parse_rows, record_sha, row, RECORD_LIST};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The logs that get a row at each write (ticket T-20261223-row-logs-append-only).
const ROW_LOGS: [&str; 2] = ["analysis/priors/blind_read_log.tsv", "trading/runs/dcf-sleeve-paper-v1/data_checks.csv"];

/// The problem of a log against its text on the base: the first row that is missing or different here. A row that is added at the
/// end is not a problem; a row that is added before the end is one.
fn log_against_base(path: &str, base: &str, here: &str) -> Option<String> {
    let mut rows = here.lines();
    for (i, old) in base.lines().enumerate() {
        match rows.next() {
            Some(new) if new == old => {}
            Some(new) => return Some(format!("row {} of {path} is \"{new}\" and \"{old}\" on the base: a new row goes at the end, and an old row is never changed", i + 1)),
            None => return Some(format!("row {} of {path} is on the base and not here: a row is never removed", i + 1)),
        }
    }
    None
}

/// The problems of the logs of the repository `root` against the commit `base`. A log that the base does not have is new.
fn logs_against_base(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for path in ROW_LOGS {
        let Some(old) = text_at(root, base, path)? else { continue };
        match std::fs::read_to_string(root.join(path)) {
            Ok(here) => problems.extend(log_against_base(path, &old, &here)),
            Err(e) => problems.push(format!("{path} is on the base and cannot be read here ({e}): a log is never removed")),
        }
    }
    Ok(problems)
}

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

/// The commit of the base. None: this clone has no base.
fn base_commit(root: &Path, on_github: bool) -> Result<Option<String>, String> {
    let id = |name: &str| git(root, &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")]).map(|sha| sha.trim().to_string());
    if on_github {
        // from the commit object: in a shallow clone `HEAD^1` has no answer
        let head = git(root, &["cat-file", "commit", "HEAD"])?;
        let parent = head.lines().take_while(|l| !l.is_empty()).find_map(|l| l.strip_prefix("parent ")).unwrap_or("main");
        git(root, &["fetch", "--depth=1", "origin", parent]).map_err(|e| format!("the run records cannot be compared with main: {e}"))?;
        return id("FETCH_HEAD").map(Some);
    }
    if let Ok(sha) = git(root, &["merge-base", "HEAD", "origin/main"]) {
        return Ok(Some(sha.trim().to_string()));
    }
    let base = id("origin/main").ok();
    if base.is_none() {
        eprintln!("run records: this clone has no origin/main: the rows are not compared with the main branch");
    }
    Ok(base)
}

/// The text of a file at a commit. None: the commit does not have the file.
fn text_at(root: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    if git(root, &["ls-tree", "--name-only", commit, "--", path])?.trim().is_empty() {
        eprintln!("run records: {commit} has no {path} yet");
        return Ok(None);
    }
    git(root, &["show", &format!("{commit}:{path}")]).map(Some)
}

#[test]
fn no_run_record_is_removed_or_changed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let list = std::fs::read_to_string(root.join(RECORD_LIST)).unwrap_or_else(|e| panic!("{RECORD_LIST}: {e}"));
    let tracked: Vec<String> = git(&root, &["-c", "core.quotepath=false", "ls-files", "--", "trading/runs"]).unwrap().lines().map(str::to_string).collect();
    let mut problems = against_files(&root, &list, &tracked).unwrap();
    // one base for the list and the logs: two fetches at the same time in one clone can stop each other
    if let Some(base) = base_commit(&root, std::env::var_os("GITHUB_ACTIONS").is_some()).unwrap() {
        let mut gone = logs_against_base(&root, &base).unwrap();
        if let Some(old) = text_at(&root, &base, RECORD_LIST).unwrap() {
            gone.extend(against_base(&old, &list).unwrap());
        }
        if !gone.is_empty() {
            problems.extend(gone);
            problems.push("If no person removed or changed a record, your branch is older than main: merge main.".to_string());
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
fn a_log_takes_a_new_row_at_the_end_only() {
    let check = |here: &str| log_against_base("x.csv", "date,n\n2026-12-01,1\n2026-12-02,2\n", here);
    assert_eq!(check("date,n\n2026-12-01,1\n2026-12-02,2\n"), None);
    assert_eq!(check("date,n\r\n2026-12-01,1\r\n2026-12-02,2\r\n2026-12-03,3\r\n"), None, "an added row, a checkout with CRLF");
    assert!(check("date,n\n2026-12-01,1\n").unwrap().contains("row 3 of x.csv is on the base and not here"));
    assert!(check("date,n\n2026-12-02,2\n").unwrap().contains("row 2 of x.csv is"), "a row removed in the middle");
    assert!(check("date,n\n2026-12-01,9\n2026-12-02,2\n").unwrap().contains("an old row is never changed"));
    assert!(check("date,n\n2026-11-30,0\n2026-12-01,1\n2026-12-02,2\n").unwrap().contains("a new row goes at the end"));
    // a last row with no line end: the next row must not join it
    assert_eq!(log_against_base("x.csv", "a\nb", "a\nb\nc\n"), None);
    assert!(log_against_base("x.csv", "a\nb", "a\nbc\n").is_some());
}

/// The check of the logs with real commits: it reads the base from git and the text here from the work tree.
#[test]
fn a_log_of_the_repository_is_compared_with_the_commit_of_the_base() {
    let root = std::env::temp_dir().join(format!("fa-row-logs-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let path = root.join(ROW_LOGS[1]);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "h\n1\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]).unwrap();
    git(&root, &["add", "."]).unwrap();
    git(&root, &["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "x"]).unwrap();
    std::fs::write(&path, "h\n1\n2\n").unwrap();
    assert!(logs_against_base(&root, "HEAD").unwrap().is_empty(), "the other log is not on the base: it is new");
    std::fs::write(&path, "h\n2\n").unwrap();
    assert!(logs_against_base(&root, "HEAD").unwrap()[0].contains("an old row is never changed"));
    std::fs::remove_file(&path).unwrap();
    assert!(logs_against_base(&root, "HEAD").unwrap()[0].contains("a log is never removed"));
    let _ = std::fs::remove_dir_all(&root);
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
fn on_github_the_base_is_main_at_the_start_of_the_check_and_a_fetch_that_fails_is_a_failure() {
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
    let base_list = |on_github: bool| match base_commit(&clone, on_github)? {
        Some(base) => text_at(&clone, &base, RECORD_LIST),
        None => Ok::<_, String>(None),
    };
    git(&origin, &["init", "-q", "-b", "main"]).unwrap();
    git(&origin, &["config", "uploadpack.allowAnySHA1InWant", "true"]).unwrap(); // as GitHub
    commit("# first\n");
    commit("# main at the start\n");
    // the merge commit that GitHub makes for a pull request: parent 1 is main, parent 2 is the branch (here it removed the rows)
    git(&origin, &["checkout", "-q", "-b", "branch", "HEAD^"]).unwrap();
    commit("# removed\n");
    git(&origin, &["checkout", "-q", "-b", "merge", "main"]).unwrap();
    git(&origin, &["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "merge", "-q", "-X", "theirs", "-m", "m", "branch"]).unwrap();
    // a shallow clone of one commit, as the checkout of GitHub; main gets a new list after it
    git(&dir, &["clone", "-q", "--depth=1", "-b", "merge", &format!("file://{}", origin.display()), "clone"]).unwrap();
    git(&origin, &["checkout", "-q", "main"]).unwrap();
    commit("# main later\n");
    assert_eq!(std::fs::read_to_string(clone.join(RECORD_LIST)).unwrap(), "# removed\n");
    assert_eq!(base_list(true).unwrap().as_deref(), Some("# main at the start\n"), "not the later main, and not the branch");
    git(&clone, &["fetch", "-q", "--depth=1", "origin", "main:refs/remotes/origin/main"]).unwrap();
    git(&clone, &["remote", "set-url", "origin", &format!("file://{}/gone", dir.display())]).unwrap();
    assert!(base_list(true).unwrap_err().starts_with("the run records cannot be compared with main:"));
    // not on GitHub: origin/main of the clone, as the last fetch left it; no request is made
    commit("# third\n");
    assert_eq!(base_list(false).unwrap().as_deref(), Some("# main later\n"));
    git(&clone, &["update-ref", "-d", "refs/remotes/origin/main"]).unwrap();
    assert_eq!(base_list(false).unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}
