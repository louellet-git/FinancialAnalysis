use super::*;

// ---------------------------------------------------------------- account and positions (parsers)

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub equity: f64,
    pub cash: f64,
    /// The equity at the close of the day before (`last_equity`): the base of the account daily loss stop. `None`: not in the reply.
    pub last_equity: Option<f64>,
}

/// The sleeves that run (`RUNNING_SLEEVES`) and the sum of their capital shares, percent of the account equity (15 + 5 + 20 = 40 since S3).
/// S3 (Quality and Risk, gate cycle 1): the 3 sleeves run: 15 + 5 + 20 = 40% of the account.
pub const RUNNING_SLEEVES: [&str; 3] = [SLEEVE_STOCK, SLEEVE_OPTION, SLEEVE_DCF];

pub const RUNNING_SHARE_PCT: f64 = SLEEVE_STOCK_SHARE_PCT + SLEEVE_OPTION_SHARE_PCT + SLEEVE_DCF_SHARE_PCT;

/// The most that all positions of the account may be worth after a buy: the smaller of the account equity and the sum of the capitals of the
/// sleeves that run (Quality and Risk, 2026-12-22). Each sleeve is inside its own capital, so this limit catches a position of no sleeve.
pub fn account_gross_limit(equity: f64) -> f64 {
    equity * (RUNNING_SHARE_PCT / 100.0).min(1.0)
}

/// The account daily loss stop (on the sum of the sleeves, section 8 control 4 and G5; decision of Quality and Risk, 2026-11-30): its base is the SUM
/// of the capitals of the sleeves that run (20% of the equity of the day before), so the stop is a loss of more than 2% of that sum (0.4% of the
/// equity of the day before). `Some(reason)` at the stop. `None` when it is not, and also when the base is not known (the start refuses that case).
pub fn account_loss_stop(a: &Account) -> Option<String> {
    let last = a.last_equity.filter(|b| *b > 0.0)?;
    let base = last * RUNNING_SHARE_PCT / 100.0;
    let loss = last - a.equity;
    (loss > base * LIMITS.day_loss_pct / 100.0).then(|| format!("the account daily loss stop: the equity {:.2} USD is {loss:.2} USD below {last:.2} USD of the day before, more than {}% of {base:.2} USD, the sum of the capitals of the sleeves that run ({RUNNING_SHARE_PCT}% of {last:.2}) (all sleeves stop)", a.equity, LIMITS.day_loss_pct))
}

pub(super) fn num(v: &Value) -> Option<f64> {
    v.as_str().and_then(|s| s.trim().parse::<f64>().ok()).or_else(|| v.as_f64()).filter(|x| x.is_finite())
}

/// The account check. It keeps no account number: only the equity and the cash leave this function.
pub fn parse_paper_account(v: &Value) -> Result<Account, String> {
    let status = v["status"].as_str().unwrap_or("");
    if !matches!(status, "ACTIVE" | "PAPER_ONLY") {
        return Err(format!("the account status is '{status}', not ACTIVE or PAPER_ONLY"));
    }
    if v["trading_blocked"].as_bool() != Some(false) || v["account_blocked"].as_bool() != Some(false) {
        return Err("the account is blocked, or the block flags are missing".into());
    }
    if let Some(c) = v["currency"].as_str() {
        if c != "USD" {
            return Err(format!("the account currency is {c}, not USD"));
        }
    }
    let (Some(equity), Some(cash)) = (num(&v["equity"]), num(&v["cash"])) else {
        return Err("the account has no readable equity and cash".into());
    };
    if equity <= 0.0 {
        return Err("the account equity is not positive".into());
    }
    Ok(Account { equity, cash, last_equity: num(&v["last_equity"]).filter(|x| *x > 0.0) })
}

/// `(quantity of the symbol, gross exposure of all positions)` from `GET /v2/positions`.
pub fn parse_positions(v: &Value, symbol: &str) -> Result<(i64, f64), String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let (mut qty, mut gross) = (0i64, 0.0);
    for p in list {
        let mv = num(&p["market_value"]).ok_or("a position has no readable market value")?;
        gross += mv.abs();
        if p["symbol"].as_str() == Some(symbol) {
            let q = num(&p["qty"]).ok_or("the position has no readable quantity")?;
            if q.fract() != 0.0 {
                return Err("a fractional position is not handled".into());
            }
            qty = q as i64;
        }
    }
    Ok((qty, gross))
}

/// The gross exposure of ONE sleeve: `own` is its ledger, `(symbol, units)`, and each position counts at its share of the broker's market value
/// (of an option, the value has the 100 shares already). An error (fail closed) when the broker holds less of a symbol than the ledger, or the
/// ledger is short.
pub fn sleeve_gross(v: &Value, own: &[(String, i64)]) -> Result<f64, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let mut gross = 0.0;
    for (sym, units) in own.iter().filter(|(_, u)| *u != 0) {
        let p = list.iter().find(|p| p["symbol"].as_str() == Some(sym.as_str())).ok_or_else(|| format!("the account has no position in {sym}, which the ledger of the sleeve holds"))?;
        let total = units_of(&p["qty"]).map_err(|e| format!("the position of {sym}: {e}"))?;
        if *units < 0 || total < *units {
            return Err(format!("{sym}: the ledger of the sleeve holds {} and the account {}", fmt_units(*units), fmt_units(total)));
        }
        let mv = num(&p["market_value"]).ok_or("a position has no readable market value")?;
        gross += mv.abs() * *units as f64 / total as f64;
    }
    Ok(gross)
}

/// `(quantity of the symbol or of the held contract, gross exposure of the account, the number of option positions in step B, the sleeve's own
/// gross exposure)`.
pub(super) type PositionsRead = (i64, f64, Option<usize>, Result<f64, String>);

/// The average entry price of the symbol from `GET /v2/positions`.
pub(super) fn avg_entry(v: &Value, symbol: &str) -> Option<f64> {
    v.as_array()?.iter().find(|p| p["symbol"].as_str() == Some(symbol)).and_then(|p| num(&p["avg_entry_price"]))
}

/// The 20-day average daily dollar volume from daily bars `(close, volume)`, oldest first. Needs 20 bars.
pub fn adv_dollars(bars: &[(f64, f64)]) -> Result<f64, String> {
    if bars.len() < 20 {
        return Err(format!("only {} daily bars, need 20", bars.len()));
    }
    let last = &bars[bars.len() - 20..];
    if last.iter().any(|(c, v)| !(c.is_finite() && v.is_finite() && *c > 0.0 && *v >= 0.0)) {
        return Err("a daily bar is not valid".into());
    }
    Ok(last.iter().map(|(c, v)| c * v).sum::<f64>() / 20.0)
}

/// The sleeve stop: no run starts 10% below the peak of the account equity. The peak is the largest of: the equity now, the
/// largest equity of the broker history (`broker_peak`: a new container has this source and no file) and the peak that the local
/// file keeps (a second record, for a machine that stays).
/// The account is read for the account daily loss stop at most this often (ms).
pub const ACCOUNT_READ_EVERY_MS: i64 = 30_000;

/// The local file of the peak of a sleeve's P&L, next to the account peak file.
pub fn sleeve_peak_path(account_peak_file: &Path, sleeve: &str) -> PathBuf {
    account_peak_file.with_file_name(format!("paper-sleeve-{sleeve}-pnl-peak.json"))
}

/// The peak of a sleeve's P&L: the largest of 0 (the start of the sleeve), the local file and the P&L now. The file is written back. A file that
/// cannot be read is an error (no start until a person checks it). A new container has no file: its peak is the larger of 0 and the P&L now.
pub fn sleeve_pnl_peak(path: &Path, pnl: f64) -> Result<f64, String> {
    let old = match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str::<Value>(&t).ok().and_then(|v| v["peak_pnl"].as_f64()).filter(|x| x.is_finite()).ok_or_else(|| format!("{} is not readable: remove it only after a person checks the sleeve", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0.0,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let peak = old.max(pnl).max(0.0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, serde_json::to_string(&json!({"peak_pnl": peak})).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(peak)
}

pub fn sleeve_peak(path: &Path, equity: f64, broker_peak: f64) -> Result<f64, String> {
    let old = match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str::<Value>(&t).ok().and_then(|v| v["peak_equity"].as_f64()).filter(|x| x.is_finite() && *x > 0.0).ok_or_else(|| format!("{} is not readable: remove it only after a person checks the sleeve", path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0.0,
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let peak = old.max(equity).max(broker_peak);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, serde_json::to_string(&json!({"peak_equity": peak})).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    if equity <= peak * (1.0 - LIMITS.sleeve_stop_pct / 100.0) {
        return Err(format!("the sleeve stop: equity {equity:.2} USD is {}% or more below the peak {peak:.2} USD", LIMITS.sleeve_stop_pct));
    }
    Ok(peak)
}
