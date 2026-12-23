//! The refusal of a run over a registered window comes before any result: the full output of the `fa` program (stdout and
//! stderr) has no total, return, Sharpe ratio or drawdown. A temporary repository with made-up prices; no network.

use financial_analysis::market::prices::{cache_path, write_cache, PricePoint};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The words of a result figure (lower case).
const FIGURES: [&str; 5] = ["total", "return", "sharpe", "drawdown", "gate:"];

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa-window-guard-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/hypotheses")).unwrap();
    std::fs::create_dir_all(dir.join("rust")).unwrap();
    std::fs::write(dir.join("rust/run_records.txt"), "").unwrap();
    std::fs::write(dir.join("trading/hypotheses/win.toml"), "id = \"win\"\ndate = \"2026-01-01\"\nhypothesis = \"t\"\nstrategy = \"momentum\"\nuniverse = \"tickers.txt\"\noos_start = \"2023-01-01\"\n").unwrap();
    let tickers: Vec<String> = (b'A'..=b'Y').map(|c| format!("T{}", c as char)).collect();
    std::fs::write(dir.join("tickers.txt"), format!("{}\n", tickers.join("\n"))).unwrap();
    let (first, last) = (mapcheck::dates::parse("2020-01-01").unwrap(), mapcheck::dates::parse("2024-12-31").unwrap());
    for (k, t) in std::iter::once("SPY").chain(tickers.iter().map(String::as_str)).enumerate() {
        let points: Vec<PricePoint> = (first..=last)
            .filter(|day| !matches!(day.rem_euclid(7), 2 | 3)) // day 0 is a Thursday
            .map(|day| {
                let c = 100.0 + (day - first) as f64 * 0.01 * k as f64;
                PricePoint { date: mapcheck::dates::format(day), open: c, high: c, low: c, close: c, volume: 1000 }
            })
            .collect();
        let file = cache_path(&dir.join("data").join("raw"), t);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        write_cache(&file, &points).unwrap();
    }
    dir
}

/// The exit code and the full output (stdout, then stderr) of `fa portfolio backtest` in `repo`.
fn run(repo: &Path, more: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fa"))
        .env("FA_REPO", repo)
        .args(["portfolio", "backtest", "--strategy", "momentum", "--tickers-file"])
        .arg(repo.join("tickers.txt"))
        .args(more)
        .output()
        .unwrap();
    (o.status.code(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

#[test]
fn a_refused_run_prints_no_result_figure() {
    let dir = repo();
    // an end inside the window, and a default end before the start
    for more in [&["--start", "2021-02-01", "--end", "2024-12-31"][..], &["--start", "2023-06-01"][..]] {
        let (code, text) = run(&dir, more);
        assert_eq!(code, Some(2), "{text}");
        assert!(text.starts_with("fa: refused:") && text.contains("--read-window win"), "{text}");
        let lower = text.to_lowercase();
        for word in FIGURES {
            assert!(!lower.contains(word), "a refused run prints '{word}': {text}");
        }
        assert!(!dir.join("trading/runs").exists(), "a refused run writes nothing");
    }
    // the control: with the window named the same run prints each of these words, so the check above can fail
    let (code, text) = run(&dir, &["--start", "2021-02-01", "--end", "2024-12-31", "--read-window", "win", "--read-reason", "test of the guard"]);
    assert_eq!(code, Some(0), "{text}");
    let lower = text.to_lowercase();
    for word in FIGURES {
        assert!(lower.contains(word), "'{word}' is not in the output of a run: {text}");
    }
    assert!(lower.contains("registered_window_read"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
