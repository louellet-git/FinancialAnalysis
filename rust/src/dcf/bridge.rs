//! The net-debt bridge of a ticker, line by line: `analysis/<TICKER>/bridge.toml`, and the check of
//! rule R3 (`PLANNING/RULES.md`). The check reads files only. It changes no number of a model.
//!
//! A basket ticker has a hand model: `driver_model.toml`, `driver_model_paths.toml` or an entry in
//! `scenarios::CAPITAL_OVERRIDES`.

use super::scenarios::{capital_override, CAPITAL_OVERRIDES};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Component, Path};

/// The lines add up to the net debt, and the net debt is that of the model, inside this share of the
/// sum of the absolute amounts.
const TOLERANCE: f64 = 0.005;

const MODEL_FILES: [&str; 2] = ["driver_model.toml", "driver_model_paths.toml"];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bridge {
    /// The date of the balance sheet. Empty when no document of the repo gives it.
    #[serde(default)]
    balance_date: String,
    net_debt: f64,
    review: Review,
    #[serde(default)]
    review_record: String,
    #[serde(default)]
    lines: Vec<Line>,
    #[serde(default)]
    left_out: Vec<LeftOut>,
    /// What the documents of the repo do not give. An entry here is a FAIL.
    #[serde(default)]
    missing: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum Review {
    #[serde(rename = "reviewed")]
    Reviewed,
    #[serde(rename = "not reviewed")]
    NotReviewed,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    name: String,
    /// In dollars, 0 or more. `sign` says whether it raises or lowers the net debt.
    amount: f64,
    sign: Sign,
    #[serde(default)]
    source: String,
    #[serde(default)]
    reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum Sign {
    #[serde(rename = "+")]
    Plus,
    #[serde(rename = "-")]
    Minus,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct LeftOut {
    name: String,
    #[serde(default)]
    reason: String,
}

/// The result for one ticker. It passes when `failures` is empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub ticker: String,
    /// The net debt of the bridge file, when the file can be read.
    pub net_debt: Option<f64>,
    /// The signed sum of the lines.
    pub lines_sum: Option<f64>,
    pub lines: usize,
    pub failures: Vec<String>,
}

impl Check {
    pub fn passes(&self) -> bool {
        self.failures.is_empty()
    }
}

/// The text that each output with this ticker must show.
fn disclosure(ticker: &str) -> Option<&'static str> {
    (ticker == "ANT").then_some("ANT: Claude models made this model, and Anthropic makes Claude: read each judgment with that fact in mind.")
}

/// The basket tickers, sorted.
pub fn basket(repo: &Path) -> Vec<String> {
    let mut out: BTreeSet<String> = CAPITAL_OVERRIDES.iter().map(|(t, _, _)| t.to_string()).collect();
    if let Ok(entries) = std::fs::read_dir(repo.join("analysis")) {
        for entry in entries.flatten() {
            if MODEL_FILES.iter().any(|f| entry.path().join(f).is_file()) {
                out.insert(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    out.into_iter().collect()
}

/// Each net debt that the repo uses for the ticker: `(where it is, the number or why it cannot be read)`.
fn model_net_debts(repo: &Path, ticker: &str) -> Vec<(String, Result<f64, String>)> {
    let mut out = Vec::new();
    for file in MODEL_FILES {
        let path = repo.join("analysis").join(ticker).join(file);
        if !path.is_file() {
            continue;
        }
        let value = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| {
            let table: toml::Table = text.parse().map_err(|_| "the file is not TOML".to_string())?;
            let v = table.get("net_debt").ok_or("the file has no net_debt")?;
            v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).ok_or_else(|| "net_debt is not a number".to_string())
        });
        out.push((file.to_string(), value));
    }
    if let Some(o) = capital_override(ticker) {
        out.push(("CAPITAL_OVERRIDES".to_string(), Ok(o.net_debt)));
    }
    out
}

fn billions(v: f64) -> String {
    format!("{:.3}", v / 1e9)
}

/// Examine the bridge of one ticker.
pub fn check(repo: &Path, ticker: &str) -> Check {
    let ticker = ticker.to_uppercase();
    let mut c = Check { ticker: ticker.clone(), net_debt: None, lines_sum: None, lines: 0, failures: Vec::new() };
    let path = repo.join("analysis").join(&ticker).join("bridge.toml");
    if !path.is_file() {
        c.failures.push(format!("no file analysis/{ticker}/bridge.toml"));
        return c;
    }
    let bridge: Bridge = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.message().to_string())) {
        Ok(b) => b,
        Err(e) => {
            c.failures.push(format!("the bridge file cannot be read: {e}"));
            return c;
        }
    };
    c.net_debt = Some(bridge.net_debt);
    c.lines = bridge.lines.len();
    let sum: f64 = bridge.lines.iter().map(|l| if l.sign == Sign::Plus { l.amount } else { -l.amount }).sum();
    // With no line there is no sum (the sum of an empty list prints as -0.000).
    c.lines_sum = (!bridge.lines.is_empty()).then_some(sum);
    let tolerance = TOLERANCE * bridge.lines.iter().map(|l| l.amount.abs()).sum::<f64>();
    let differs = |a: f64, b: f64| !a.is_finite() || !b.is_finite() || (a - b).abs() > tolerance;

    for m in &bridge.missing {
        c.failures.push(format!("missing from the repo: {m}"));
    }
    if bridge.balance_date.trim().is_empty() {
        c.failures.push("no date of the balance sheet".into());
    }
    if bridge.lines.is_empty() {
        c.failures.push("no line".into());
    } else if differs(sum, bridge.net_debt) {
        c.failures.push(format!("the lines add up to {}B and the net debt of the file is {}B", billions(sum), billions(bridge.net_debt)));
    }
    for (place, value) in model_net_debts(repo, &ticker) {
        match value {
            Ok(v) if differs(bridge.net_debt, v) => {
                c.failures.push(format!("the net debt of the file is {}B and that of {place} is {}B", billions(bridge.net_debt), billions(v)))
            }
            Ok(_) => {}
            Err(e) => c.failures.push(format!("{place}: {e}")),
        }
    }
    for l in &bridge.lines {
        if !(l.amount.is_finite() && l.amount >= 0.0) {
            c.failures.push(format!("line '{}': the amount must be 0 or more (the sign is in `sign`)", l.name));
        }
        if l.name.trim().is_empty() {
            c.failures.push("a line has no name".into());
        }
        if l.source.trim().is_empty() {
            c.failures.push(format!("line '{}' has no source", l.name));
        }
        if l.reason.trim().is_empty() {
            c.failures.push(format!("line '{}' has no reason", l.name));
        }
    }
    for l in &bridge.left_out {
        if l.reason.trim().is_empty() {
            c.failures.push(format!("item left out '{}' has no reason", l.name));
        }
    }
    let record = bridge.review_record.trim();
    if bridge.review == Review::NotReviewed {
        c.failures.push("not reviewed".into());
    } else if !Path::new(record).components().all(|p| matches!(p, Component::Normal(_))) {
        c.failures.push(format!("the review record '{record}' is not a relative path inside the repo"));
    } else if record.is_empty() || !repo.join(record).is_file() {
        c.failures.push(format!("the review record '{record}' does not exist"));
    }
    c
}

/// The table of `fa dcf bridge`, with each reason of a FAIL below its row.
pub fn render(checks: &[Check]) -> String {
    let number = |v: Option<f64>| v.map_or_else(|| "-".to_string(), billions);
    let mut out = String::from("NET-DEBT BRIDGE (rule R3), $ billions\n  ticker   net debt  sum of lines  lines  result\n");
    for c in checks {
        out += &format!(
            "  {:<6} {:>10} {:>13} {:>6}  {}\n",
            c.ticker,
            number(c.net_debt),
            number(c.lines_sum),
            c.lines,
            if c.passes() { "PASS" } else { "FAIL" }
        );
        for f in &c.failures {
            out += &format!("           - {f}\n");
        }
    }
    out += &format!("{} of {} tickers fail.\n", checks.iter().filter(|c| !c.passes()).count(), checks.len());
    for d in checks.iter().filter_map(|c| disclosure(&c.ticker)) {
        out += &format!("{d}\n");
    }
    out
}

/// The one line that a command with a value shows for a ticker that fails. `None` when it passes, and for a ticker with no
/// hand model (the rule is for hand models). ANT shows its disclosure also when it passes.
pub fn warning(repo: &Path, ticker: &str) -> Option<String> {
    let c = check(repo, ticker);
    if c.passes() {
        return disclosure(&c.ticker).map(str::to_string);
    }
    if !basket(repo).contains(&c.ticker) {
        return None;
    }
    let t = &c.ticker;
    let mut line = format!(
        "fa: warning: {t}: the net debt has no reviewed bridge, and rule R3 does not permit the value for a decision (fa dcf bridge {t})."
    );
    if let Some(d) = disclosure(t) {
        line = format!("{line} {d}");
    }
    Some(line)
}

/// Print `warning` to stderr, so that the output of the command (also `--json`) does not change.
pub fn warn(repo: &Path, ticker: &str) {
    if let Some(line) = warning(repo, ticker) {
        eprintln!("{line}");
    }
}

/// `fa dcf bridge [TICKER ...]`. Exit code 0: all pass; 3: a ticker fails; 64: bad argument.
pub fn command(repo: &Path, rest: &[String]) -> u8 {
    const HELP: &str = "fa dcf bridge [TICKER ...] - examine analysis/<TICKER>/bridge.toml (rule R3, no network); with no ticker, each ticker with a hand model. Exit code 3 when a ticker fails.";
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return 0;
    }
    if let Some(bad) = rest.iter().find(|a| a.is_empty() || !a.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') || a.starts_with(['-', '.'])) {
        eprintln!("fa: not a ticker: '{bad}'\n{HELP}");
        return 64;
    }
    let tickers = if rest.is_empty() { basket(repo) } else { rest.to_vec() };
    let checks: Vec<Check> = tickers.iter().map(|t| check(repo, t)).collect();
    print!("{}", render(&checks));
    if checks.iter().all(Check::passes) {
        0
    } else {
        3
    }
}
