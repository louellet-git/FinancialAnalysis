//! `fa trade base-sleeve --limits REGISTRATION`: the base sleeve table for a registered list of limits (ruling of Quality
//! and Risk, 2026-12-24). One registered measurement: each row is printed, no row is marked, and no file of L is read or
//! written. The registration names the program and the data files, and the run writes a record in `trading/runs/<id>/`.

use super::*;
use crate::portfolio::harness;
use serde::Deserialize;
use serde_json::{json, Value};

/// The columns of a row. The registration has the same list.
pub const COLUMNS: [&str; 15] = [
    "L",
    "w",
    "largest fall, series 1",
    "largest fall, series 2",
    "return a year, series 1",
    "return a year, series 2",
    "cost vs 100%, series 1",
    "cost vs 100%, series 2",
    "worst 12 months, series 1",
    "worst 12 months, series 2",
    "longest below peak, months, series 1",
    "longest below peak, months, series 2",
    "trades, series 1",
    "trades, series 2",
    "largest fall, stress line",
];

/// The data files, from the cache folder: a prefix (the newest zip of `macro/french`) or a fixed path.
const FIXED_FILES: [&str; 2] = ["macro/shiller/shiller_monthly.csv", "macro/fred/TB3MS.csv"];

/// The fields of the registration that the program checks. The other fields are for the reader.
#[derive(Debug, Clone, Deserialize)]
pub struct Registration {
    pub id: String,
    /// In percent, in rising order.
    pub limits: Vec<f64>,
    pub columns: Vec<String>,
    /// The commit of the program. The build must come from it, with no change.
    pub code_commit: String,
    /// Path from the cache folder -> sha256.
    pub files: BTreeMap<String, String>,
}

pub fn parse(text: &str) -> Result<Registration, String> {
    let r: Registration = toml::from_str(text).map_err(|e| format!("registration: {e}"))?;
    if r.id.is_empty() || !r.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("registration: the id has letters, digits and '-' only".into());
    }
    if r.limits.is_empty() || r.limits.iter().any(|l| !(1.0..100.0).contains(l)) || r.limits.windows(2).any(|p| p[0] >= p[1]) {
        return Err("registration: the limits are in percent, from 1 to below 100, in rising order".into());
    }
    if r.columns != COLUMNS {
        return Err(format!("registration: the columns are not those of the program: {COLUMNS:?}"));
    }
    Ok(r)
}

/// Each data file that the program reads is in the registration, with the same bytes, and no other file is.
fn check_files(cache: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    let mut used: BTreeMap<String, String> = BTreeMap::new();
    let mut paths: Vec<PathBuf> = FIXED_FILES.iter().map(|f| cache.join(f)).collect();
    for prefix in [FRENCH_PREFIX, DAILY_PREFIX] {
        paths.push(newest_zip(&cache.join("macro/french"), prefix)?);
    }
    for p in paths {
        let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let rel = p.strip_prefix(cache).map_err(|e| e.to_string())?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        used.insert(rel, harness::sha256_hex(&bytes));
    }
    if used != *files {
        return Err(format!("the data files are not those of the registration. Files in use: {used:?}"));
    }
    Ok(())
}

/// The numbers of one row, with the falls and the returns as parts. `None` for each value of w: no share meets the limit.
fn row(l: f64, all: &[Vec<Stats>]) -> (Option<u32>, String, Value) {
    let falls = |k: usize| all[k].iter().map(|r| r.fall).collect::<Vec<_>>();
    let w = choose(l / 100.0, &falls(0), &falls(1));
    let Some(i) = w.and_then(|w| SHARES.iter().position(|x| *x == w)) else {
        return (None, format!("| {l}% | none |{}", " - |".repeat(COLUMNS.len() - 2)), json!({ "limit_percent": l, "w_percent": null }));
    };
    let mut cells = vec![format!("{l}%"), format!("{}%", SHARES[i])];
    let pair = |f: &dyn Fn(&Stats, &Stats) -> String| [f(&all[0][i], &all[0][0]), f(&all[1][i], &all[1][0])];
    cells.extend(pair(&|r, _| pct(r.fall)));
    cells.extend(pair(&|r, _| pct(r.annual)));
    cells.extend(pair(&|r, full| pct(full.annual - r.annual)));
    cells.extend(pair(&|r, _| r.worst_12m.map_or("-".into(), pct)));
    cells.extend(pair(&|r, _| format!("{:.0}{}", r.longest_months, if r.longest_open { " (not ended)" } else { "" })));
    cells.extend(pair(&|r, _| r.trades.to_string()));
    cells.push(pct(all[2][i].fall));
    (w, format!("| {} |", cells.join(" | ")), json!({ "limit_percent": l, "w_percent": SHARES[i] }))
}

/// The page: the tables for each w, then one row for each limit in the order of the registration. The second value is for the record.
pub fn page(series: &[Series; 3], limits: &[f64]) -> Result<(String, Vec<Value>), String> {
    let mut out = String::from("Base sleeve tables for a registered list of limits. Measurement of a fixed mix, no options, no order.\n");
    let (text, all) = tables(series)?;
    out.push_str(&text);
    let _ = writeln!(out, "\nOne row for each limit L: w is the largest share whose largest fall is not larger than L on both series 1 and series 2. No row is marked.");
    let _ = writeln!(out, "The stress line does not choose w. The past gives no upper limit of a fall.");
    let _ = writeln!(out, "| {} |\n|{}", COLUMNS.join(" | "), "---|".repeat(COLUMNS.len()));
    let mut rows = Vec::new();
    for l in limits {
        let (_, line, value) = row(*l, &all);
        let _ = writeln!(out, "{line}");
        rows.push(value);
    }
    Ok((out, rows))
}

fn stats_json(s: &Series, w: u32, r: &Stats) -> Value {
    json!({
        "w_percent": w, "return_a_year": r.annual, "volatility": r.vol, "largest_fall": r.fall, "worst_12_months": r.worst_12m,
        "peak": s.label(r.peak), "trough": s.label(r.trough), "back_at_peak": r.recovered.map(|i| s.label(i)),
        "longest_below_peak_months": r.longest_months, "longest_not_ended": r.longest_open, "trades": r.trades,
    })
}

/// The program is the build of the registered commit, with no change.
fn check_build(want: &str, commit: &str, dirty: bool) -> Result<(), String> {
    if commit.is_empty() || dirty || commit != want {
        return Err(format!("the program is a build of '{commit}'{}, not of the registered commit '{want}'", if dirty { " with changes" } else { "" }));
    }
    Ok(())
}

pub fn run(repo: &Path, cache: &Path, file: &Path) -> Result<String, String> {
    run_with(repo, cache, file, harness::BUILD_COMMIT, harness::BUILD_DIRTY)
}

fn run_with(repo: &Path, cache: &Path, file: &Path, build: &str, dirty: bool) -> Result<String, String> {
    let proof = harness::prove_committed(repo, file)?;
    let reg = parse(&proof.text)?;
    if proof.path != format!("trading/runs/{}/registration.toml", reg.id) {
        return Err(format!("{}: the registration of '{}' is trading/runs/{}/registration.toml", proof.path, reg.id, reg.id));
    }
    check_build(&reg.code_commit, build, dirty)?;
    check_files(cache, &reg.files)?;
    let stamp = harness::utc_stamp(harness::now_secs());
    // "strategy" and "family": without them the run counter of the harness counts this record in each family
    let mut record = json!({
        "status": "started", "kind": "measurement", "id": reg.id, "strategy": "base-sleeve", "family": "base-sleeve", "oos_read": false,
        "run_time_utc": stamp, "build": { "commit": build, "dirty": dirty }, "store": { "commit": harness::store_state(cache).0 },
        "registration": { "file": proof.path, "sha256": proof.sha256, "commit": proof.commit, "commit_time": proof.commit_time },
        "limits_percent": reg.limits, "files": reg.files,
    });
    let path = harness::write_started(repo, &reg.id, &stamp, &record)?;
    let result = load(cache).and_then(|series| {
        let (text, rows) = page(&series, &reg.limits)?;
        let mut by_w = Vec::new();
        for s in &series {
            by_w.push(SHARES.iter().map(|w| Ok(stats_json(s, *w, &stats(s, f64::from(*w) / 100.0)?))).collect::<Result<Vec<_>, String>>()?);
        }
        Ok((text, rows, by_w))
    });
    match result {
        Ok((text, rows, by_w)) => {
            record["status"] = json!("done");
            record["rows"] = json!(rows);
            record["series"] = json!(by_w);
            harness::finalize(&path, &record)?;
            Ok(format!("Registration {} ({}), run {stamp}\n{text}", proof.path, proof.commit))
        }
        Err(e) => {
            record["status"] = json!("failed");
            record["error"] = json!(e);
            harness::finalize(&path, &record)?;
            Err(e)
        }
    }
}

#[cfg(test)]
#[path = "base_sleeve_limits_tests.rs"]
mod tests;
