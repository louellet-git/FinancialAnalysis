//! Embeds the commit and the state of the code at the build time: the run log of `fa portfolio backtest` names them, so a
//! run with an old binary shows. No dependency.
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn main() {
    let root = git(&["rev-parse", "--show-toplevel"]).unwrap_or_else(|| "..".to_string());
    let in_root = |args: &[&str]| -> Option<String> {
        let mut a = vec!["-C", root.as_str()];
        a.extend_from_slice(args);
        git(&a)
    };
    let commit = in_root(&["rev-parse", "HEAD"]).unwrap_or_default();
    // The same rule as the run: the whole repository, but not the run logs and their list (a record is not code).
    let dirty = in_root(&["status", "--porcelain", "--", ".", ":(exclude)trading/runs", ":(exclude)rust/run_records.txt"]).is_none_or(|s| !s.is_empty());
    println!("cargo:rustc-env=FA_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=FA_BUILD_DIRTY={dirty}");
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    println!("cargo:rustc-env=FA_SCORE_CODE_KEY={}", score_code_key(&manifest));
    println!("cargo:rustc-env=FA_RUSTC_VERSION={}", rustc_version());
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=score_key.rs");
    println!("cargo:rerun-if-changed=../financial_analysis");
    for p in ["HEAD", "logs/HEAD"] {
        if let Some(path) = in_root(&["rev-parse", "--git-path", p]) {
            let path = if std::path::Path::new(&path).is_absolute() { path } else { format!("{root}/{path}") };
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

// The key functions (`fnv_pair`, `source_files`, `score_code_key`): one copy, also used by the test of the key.
include!("score_key.rs");

/// The version line of the compiler (`rustc -V`), with '_' for each space.
fn rustc_version() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    Command::new(rustc).arg("-V").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().replace(' ', "_")).unwrap_or_else(|| "unknown".into())
}
