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
    // The same rule as the run: the whole repository, but not the run logs (a run log is not code).
    let dirty = in_root(&["status", "--porcelain", "--", ".", ":(exclude)trading/runs"]).is_none_or(|s| !s.is_empty());
    println!("cargo:rustc-env=FA_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=FA_BUILD_DIRTY={dirty}");
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    println!("cargo:rustc-env=FA_SCORE_CODE_KEY={}", score_code_key(&manifest));
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../financial_analysis");
    for p in ["HEAD", "logs/HEAD"] {
        if let Some(path) = in_root(&["rev-parse", "--git-path", p]) {
            let path = if std::path::Path::new(&path).is_absolute() { path } else { format!("{root}/{path}") };
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// FNV-1a, 64 bit, two offsets: a change key (not a security hash) for the source of the value-rank score.
fn fnv_pair(bytes: &[u8]) -> String {
    let (mut a, mut b) = (0xcbf2_9ce4_8422_2325_u64, 0x8422_2325_cbf2_9ce4_u64);
    for &x in bytes {
        a = (a ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
        b = (b ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(5);
    }
    format!("{a:016x}{b:016x}")
}

/// The files under `dir` (or `dir` itself, a file) with the extensions, in path order; test files are skipped.
fn source_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if dir.is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if p.is_dir() {
            if name != "tests" && name != "target" {
                source_files(&p, out);
            }
        } else if (name.ends_with(".rs") && !name.contains("tests")) || name.ends_with(".csv") || name.ends_with(".toml") || name.ends_with(".txt") {
            out.push(p);
        }
    }
}

/// The key of the source that makes the score of `fa portfolio panel`: the models (`dcf`), the splits and the prices
/// (`market/splits*`, `market/prices.rs`), the curves, the scorer (`portfolio/strategies.rs`, `portfolio/panel.rs`) and its loaders
/// (`portfolio/cli.rs`), the SEC mapping (`mapcheck/src`) and the variable list. A change in any other file (the harness, the risk
/// output, ...) does not change it.
fn score_code_key(manifest: &std::path::Path) -> String {
    let parts = [
        "src/dcf", "src/market/splits.rs", "src/market/splits_rules.rs", "src/market/splits_corrections.csv", "src/market/prices.rs", "src/forwards.rs",
        "src/portfolio/strategies.rs", "src/portfolio/panel.rs", "src/portfolio/cli.rs", "mapcheck/src", "../financial_analysis/standard_variables.toml",
    ];
    let mut files = Vec::new();
    for p in parts {
        println!("cargo:rerun-if-changed={p}");
        source_files(&manifest.join(p), &mut files);
    }
    files.sort();
    let mut all = Vec::new();
    for f in files {
        // the path from the manifest folder, with '/', so the key is the same on each machine
        let rel = f.strip_prefix(manifest).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        all.extend_from_slice(rel.as_bytes());
        all.push(0);
        // a line ending does not change the key
        let bytes = std::fs::read(&f).unwrap_or_default();
        all.extend(bytes.into_iter().filter(|c| *c != b'\r'));
        all.push(0);
    }
    fnv_pair(&all)
}
