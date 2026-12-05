// The key of the score code (`FA_SCORE_CODE_KEY`). `build.rs` and the test of the key in `src/portfolio/panel.rs` include this
// file with `include!`, so the test runs the same code as the build. No dependency.

/// FNV-1a, 64 bit, two offsets: a change key (not a security hash) for the source of the value-rank score.
fn fnv_pair(bytes: &[u8]) -> String {
    let (mut a, mut b) = (0xcbf2_9ce4_8422_2325_u64, 0x8422_2325_cbf2_9ce4_u64);
    for &x in bytes {
        a = (a ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
        b = (b ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(5);
    }
    format!("{a:016x}{b:016x}")
}

/// The files under `dir` (or `dir` itself, a file), in path order. A file or a folder in `exclude` (paths from the manifest
/// folder, with '/') is skipped, and so are the test files (a name with "tests", or a folder `tests` or `target`).
fn source_files(dir: &std::path::Path, manifest: &std::path::Path, exclude: &[String], out: &mut Vec<std::path::PathBuf>) {
    let rel = dir.strip_prefix(manifest).unwrap_or(dir).to_string_lossy().replace('\\', "/");
    if exclude.contains(&rel) {
        return;
    }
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
                source_files(&p, manifest, exclude, out);
            }
        } else if !name.contains("tests") {
            let r = p.strip_prefix(manifest).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if !exclude.contains(&r) {
                out.push(p);
            }
        }
    }
}

/// The key of the source that makes the score of `fa portfolio panel`: ALL of `src` (the models, the random numbers, the curves,
/// the prices, the loaders), `mapcheck/src`, the variable list, the lock file and the two manifests (`Cargo.toml`, `mapcheck/Cargo.toml`), except the modules in
/// `score_key_exclude.txt` (a test in `portfolio/panel.rs` fails if the score reaches one of them by `use crate::`). A change in an
/// excluded module (the reports, the risk output, the volatility models, ...) does not change the key.
pub(crate) fn score_code_key(manifest: &std::path::Path) -> String {
    println!("cargo:rerun-if-changed=score_key_exclude.txt");
    let exclude_text = std::fs::read_to_string(manifest.join("score_key_exclude.txt")).unwrap_or_default();
    let exclude: Vec<String> = exclude_text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect();
    let parts = ["src", "mapcheck/src", "mapcheck/universe/earlier_registrants.txt", "../financial_analysis/standard_variables.toml", "Cargo.lock", "Cargo.toml", "mapcheck/Cargo.toml"];
    let mut files = Vec::new();
    for p in parts {
        println!("cargo:rerun-if-changed={p}");
        source_files(&manifest.join(p), manifest, &exclude, &mut files);
    }
    files.sort();
    let mut all = exclude_text.into_bytes();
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

