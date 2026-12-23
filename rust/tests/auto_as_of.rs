//! `fa dcf auto` and `fa dcf screen` with a past `--as-of`, end to end: the real `fa` program, synthetic company facts, no network.
//! Ticket `T-20261222-auto-as-of-facts`: a fact that was filed after the date and a close after the date must not get in.

use std::path::{Path, PathBuf};
use std::process::Command;

const AS_OF: &str = "2024-06-30";

/// The company LIVE: a 10-K for each fiscal year 2020 to 2025 (filed on 15 February of the next year), revenue 1e9 that grows
/// 10% each year. A filing after `AS_OF` (FY2024, FY2025) has absurd numbers: revenue 1000 times, shares 7 times. With
/// `later = false` the two later filings are not in the facts at all (the truncated cache).
fn facts(later: bool) -> String {
    let years: Vec<i32> = (0..if later { 6 } else { 4 }).collect();
    let revenue = |k: i32| 1e9 * 1.1f64.powi(k) * if k >= 4 { 1000.0 } else { 1.0 };
    let shares = |k: i32| if k >= 4 { 7e8 } else { 1e8 };
    let row = |k: i32, start: bool, v: f64| {
        let y = 2020 + k;
        let start = if start { format!(r#""start":"{y}-01-01","#) } else { String::new() };
        format!(r#"{{{start}"end":"{y}-12-31","val":{v},"form":"10-K","filed":"{}-02-15","fy":{y},"fp":"FY"}}"#, y + 1)
    };
    let tag = |name: &str, unit: &str, start: bool, v: &dyn Fn(i32) -> f64| {
        let rows: Vec<String> = years.iter().map(|&k| row(k, start, v(k))).collect();
        format!(r#""{name}":{{"units":{{"{unit}":[{}]}}}}"#, rows.join(","))
    };
    let all = [
        tag("Revenues", "USD", true, &revenue),
        tag("NetCashProvidedByUsedInOperatingActivities", "USD", true, &|k| 0.2 * revenue(k)),
        tag("PaymentsToAcquirePropertyPlantAndEquipment", "USD", true, &|k| 0.05 * revenue(k)),
        tag("ShareBasedCompensation", "USD", true, &|k| 0.03 * revenue(k)),
        tag("CashAndCashEquivalentsAtCarryingValue", "USD", false, &|_| 5e7),
        tag("LongTermDebt", "USD", false, &|_| 2e8),
        tag("Assets", "USD", false, &|_| 2e9),
        tag("CommonStockSharesOutstanding", "shares", false, &shares),
        tag("WeightedAverageNumberOfDilutedSharesOutstanding", "shares", true, &shares),
    ];
    format!(r#"{{"entityName":"Live Co","facts":{{"us-gaap":{{{}}}}}}}"#, all.join(","))
}

/// A cache with the ticker LIVE. The price file has a close of 20 on the last day of trade before `AS_OF`; with `later` also a
/// close of 999 after it.
fn cache(name: &str, later: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa-as-of-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIVE")).unwrap();
    std::fs::write(dir.join("LIVE").join("company_facts.json"), facts(later)).unwrap();
    let close = |d: &str, c: f64| format!(r#"{{"date":"{d}","open":{c},"high":{c},"low":{c},"close":{c},"volume":1}}"#);
    let mut rows = vec![close("2024-06-27", 19.0), close("2024-06-28", 20.0)];
    if later {
        rows.push(close("2026-11-19", 999.0));
    }
    std::fs::write(dir.join("LIVE").join("prices.json"), format!("[{}]", rows.join(","))).unwrap();
    dir
}

/// Run `fa` with the repo of this crate (for the parameter table). Returns (stdout without the lines of the run time, stderr).
fn fa(args: &[&str]) -> (String, String) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let o = Command::new(env!("CARGO_BIN_EXE_fa")).args(args).env("FA_REPO", repo).env("FA_CACHE_ONLY", "1").output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).to_string();
    let (out, err) = (text(&o.stdout), text(&o.stderr));
    assert!(o.status.success(), "{args:?}: {out}\n{err}");
    (out.lines().filter(|l| !l.contains("model time:") && !l.starts_with("TIME ")).collect::<Vec<_>>().join("\n"), err)
}

/// The CSV row of LIVE of `fa dcf screen`, and stderr.
fn screen(cache: &Path, as_of: Option<&str>) -> (Vec<String>, String) {
    let out = cache.join("screen.csv");
    let mut args = vec!["dcf", "screen", "LIVE", "--cache", cache.to_str().unwrap(), "--out", out.to_str().unwrap(), "--sims", "200"];
    if let Some(d) = as_of {
        args.extend(["--as-of", d]);
    }
    let (_, err) = fa(&args);
    let text = std::fs::read_to_string(&out).unwrap();
    (text.lines().nth(1).unwrap().split(',').map(str::to_string).collect(), err)
}

#[test]
fn a_past_as_of_reads_no_later_filing_and_no_later_close() {
    let (full, cut) = (cache("full", true), cache("cut", false));

    // `screen`: the poisoned later filings and the later close change nothing (the row is that of the truncated cache)
    let (row, err) = screen(&full, Some(AS_OF));
    assert_eq!(row[4], "1331000000", "base revenue: {row:?}"); // FY2023 = 1e9 x 1.1^3
    assert_eq!(row[12], "20.00", "price: {row:?}"); // the close of 2024-06-28
    assert_eq!(row[24], "100000000", "shares: {row:?}");
    assert_eq!(row, screen(&cut, Some(AS_OF)).0);
    // the inputs that stay as they are today are in one line
    let note: Vec<&str> = err.lines().filter(|l| l.contains("Not cut")).collect();
    assert_eq!(note.len(), 1, "{err}");
    assert!(note[0].contains("process_priors") && note[0].contains("split table"), "{err}");

    // `auto`: the same output as on the truncated cache, and the close of the date
    let auto = |c: &Path| fa(&["dcf", "auto", "LIVE", "--cache", c.to_str().unwrap(), "--as-of", AS_OF, "--explain", "--no-attribution", "--sims", "200"]);
    let (a, err) = auto(&full);
    assert_eq!(a, auto(&cut).0);
    assert!(a.contains("4 fiscal years") && a.contains("WHAT THE PRICE $20.00 IMPLIES"), "{a}");
    assert_eq!(err.lines().filter(|l| l.contains("Not cut")).count(), 1, "{err}");

    // `assumptions --effect`: the screen part is that of the truncated cache (its point-in-time part compares with later years by design)
    let effect = |c: &Path| {
        let list = c.join("list.txt");
        std::fs::write(&list, "LIVE\n").unwrap();
        let (out, _) = fa(&["dcf", "assumptions", "--effect", "long_run=off", "--tickers-file", list.to_str().unwrap(), "--cache", c.to_str().unwrap(), "--as-of", AS_OF, "--sims", "200", "--paths", "200"]);
        out.split("SCREEN").nth(1).unwrap().split("POINT-IN-TIME").next().unwrap().to_string()
    };
    let text = effect(&full);
    let priced = text.lines().find(|l| l.contains("a value and a price")).unwrap();
    assert!(priced.trim_end().ends_with("1          1"), "{text}");
    assert_eq!(text, effect(&cut));

    // without `--as-of` nothing is cut and no line is printed
    let (today, err) = screen(&full, None);
    assert_eq!(today[12], "999.00", "{today:?}");
    assert_eq!(today[24], "700000000", "{today:?}");
    assert!(!err.contains("Not cut"), "{err}");

    for d in [full, cut] {
        let _ = std::fs::remove_dir_all(d);
    }
}
