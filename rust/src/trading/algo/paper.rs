//! The paper broker of `fa algo`: LIMIT orders to the Alpaca PAPER account, and nothing else.
//!
//! This is the only file of the repo with order code (the tripwire `no_order_code_in_the_repo` checks it). The rules
//! are the controls 0 to 8 of `docs/QUALITY-STANDARDS.md` section 8:
//!
//! 1. Endpoint: `PAPER_HOST` is a constant. `paper_url` builds each URL from it, `host_is_paper` compares the parsed
//!    host exactly, and `RealTransport` follows no redirect. No variable and no option changes the host.
//! 2. Keys: only `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY`. The account check runs before the first order.
//!    The Alpaca documentation (account object, read 2026-11-25) has no field that says "paper". The check is the
//!    host constant (a live key does not work on the paper host) plus a successful account call whose status is
//!    `ACTIVE` or `PAPER_ONLY`, with no block. No key, token or account number goes to a file or the output.
//! 3. Limits: `LIMITS`. A limit that cannot be read or checked refuses the order (`check_order`).
//! 4. Stops: the kill file, the loss stops and the end time cancel all open orders, KEEP the position, write the log line and send no new order.
//!    A person closes a position. The simulator flattens its own position for its P&L only.
//! 5. `client_order_id`: unique, at most 128 characters, kept in the journal; an id of the journal is never sent again.
//! 6. Caps: day orders, limit orders, no margin, no option, at most `LIMITS.orders_per_min` orders a minute.
//! 7. The order journal holds the order, the broker reply and the simulator fill of the same decision.
//! 8. Long only in step A: a sell that would make the position negative is refused.
//!
//! Without `--send` the hook has NO transport (`Mode::DryRun`): it cannot make a request.

use super::engine::{DecisionCtx, OrderHook, Stop};
use super::option::{self, Instrument, OptionFeed};
use super::report_form::{ReportForm, VerdictResult};
use super::scorecard;
use super::{Input, Side};
use crate::market::keys::{read_key, scrub_all};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The order host. A constant: no variable, option or file changes it.
pub const PAPER_HOST: &str = "https://paper-api.alpaca.markets";
/// The only variables that the order code reads for the keys.
pub const KEY_ID_VAR: &str = "ALPACA_PAPER_KEY_ID";
pub const SECRET_VAR: &str = "ALPACA_PAPER_SECRET_KEY";
/// Step A: one symbol. Options are not allowed (control 6).
pub const SYMBOLS: [&str; 1] = ["SPY"];

/// The paper limits. Source: `chiefs/louellet-git/quality/proposal-sleeve-limits.md` (table "Proposed limits", the PAPER table, not the
/// live pilot), approved by the owner 2026-11-21; the order caps are `docs/QUALITY-STANDARDS.md` section 8 control 6 (5% and 10 orders
/// a day); the rate cap and the size cap of step A are set by the ticket `T-20261121-algo-paper-orders` (2026-11-25).
/// The capital of every percent limit is the SLEEVE capital: the capital share of the sleeve (`SLEEVE_STOCK_SHARE_PCT`, `SLEEVE_OPTION_SHARE_PCT`)
/// times the equity of the paper account, read before the run (decision of Quality and Risk, 2026-11-30, gate G3 of step B).
pub struct Limits {
    /// Gross exposure at most this percent (no leverage): the sleeve's own positions plus the order against the sleeve capital, and the positions
    /// of the whole account plus the order against the smaller of the account equity and the sum of the sleeve capitals (`account_gross_limit`).
    pub gross_pct: f64,
    /// One position at entry, percent of the capital.
    pub position_entry_pct: f64,
    /// One position at market, percent of the capital (the value that a held position can reach).
    pub position_market_pct: f64,
    /// One issuer in the whole book (one account: the account is the book).
    pub issuer_pct: f64,
    /// A position at most this percent of the 20-day average daily dollar volume.
    pub adv_pct: f64,
    /// The loss of one New York day, percent of the capital: the stop.
    pub day_loss_pct: f64,
    /// The fall from the peak of the sleeve, percent: no run starts below it.
    pub sleeve_stop_pct: f64,
    /// One order at most this percent of the capital.
    pub order_pct: f64,
    pub orders_per_day: usize,
    /// At most this many orders in 60 seconds. One order each 10 seconds is far above what a one-minute rule makes: a hit is a bug.
    pub orders_per_min: usize,
    /// Step A: at most this many shares in an order and in the position.
    pub max_qty: i64,
}

pub const LIMITS: Limits = Limits {
    gross_pct: 100.0,
    position_entry_pct: 10.0,
    position_market_pct: 15.0,
    issuer_pct: 15.0,
    adv_pct: 1.0,
    day_loss_pct: 2.0,
    sleeve_stop_pct: 10.0,
    order_pct: 5.0,
    orders_per_day: 10,
    orders_per_min: 6,
    max_qty: 1,
};

/// An order that is open this long (ms) is cancelled: a marketable limit fills at once; a stale order must not fill later.
pub const ORDER_TTL_MS: i64 = 30_000;
/// The pause between two reads of an open order (ms).
pub const POLL_EVERY_MS: i64 = 2_000;
/// API errors in a row that end the run (control 5).
pub const MAX_API_ERRORS: usize = 3;

// ---------------------------------------------------------------- transport

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
    /// The replacement of an open order (`PATCH /v2/orders/{id}`): only the limit of the working order of the program close of 6 e.
    Patch,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Delete => "DELETE",
            Method::Patch => "PATCH",
        }
    }
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// The HTTP calls of the broker. The real one is `RealTransport`; the tests use a mock. A transport gets a full URL, and the
/// keys are its own business: the broker never sees a key.
pub trait Transport {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String>;
}

// The exact host of a URL (no user part, no port, no backslash, no white space): one function, in the data module.
use crate::market::alpaca::exact_host;

/// Is the URL on the paper host? The parsed host must equal the host of `PAPER_HOST`, exactly.
pub fn host_is_paper(url: &str) -> bool {
    let want = PAPER_HOST.strip_prefix("https://").unwrap_or("");
    exact_host(url) == Some(want)
}

/// The URL of an API path. The host is the constant. The path must be a `/v2/` path with no second host in it.
pub fn paper_url(path: &str) -> Result<String, String> {
    if !path.starts_with("/v2/") || path.contains("://") || path.contains("//") || path.contains('\\') || path.chars().any(|c| c.is_whitespace()) {
        return Err(format!("refused: '{path}' is not a /v2/ path of the paper API"));
    }
    let url = format!("{PAPER_HOST}{path}");
    if !host_is_paper(&url) {
        return Err("refused: the URL is not on the paper host".into());
    }
    Ok(url)
}

/// The keys of the paper account. No `Debug`: a key never goes to a log by a format string.
pub struct PaperKeys {
    id: String,
    secret: String,
}

impl PaperKeys {
    /// Keys from values that a caller already has (a test).
    pub fn new(id: &str, secret: &str) -> PaperKeys {
        PaperKeys { id: id.to_string(), secret: secret.to_string() }
    }
    /// Reads `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY` (environment, else `<repo>/.env`). No other name.
    pub fn read(repo: &Path) -> Option<PaperKeys> {
        Some(PaperKeys { id: read_key(repo, KEY_ID_VAR)?, secret: read_key(repo, SECRET_VAR)? })
    }
    pub fn secrets(&self) -> Vec<String> {
        vec![self.id.clone(), self.secret.clone()]
    }
}

/// The real HTTPS transport: the paper host only, the keys in headers, no redirect.
pub struct RealTransport {
    keys: PaperKeys,
    client: mapcheck::http::Client,
}

impl RealTransport {
    pub fn new(keys: PaperKeys) -> RealTransport {
        RealTransport { keys, client: mapcheck::http::Client::no_redirect(crate::hostnet::USER_AGENT, 30) }
    }
}

impl Transport for RealTransport {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
        if !host_is_paper(url) {
            return Err("refused: the URL is not on the paper host".into());
        }
        let headers = [("APCA-API-KEY-ID", self.keys.id.as_str()), ("APCA-API-SECRET-KEY", self.keys.secret.as_str())];
        match self.client.request(method.name(), url, &headers, body) {
            Ok((status, bytes)) => Ok(Reply { status, body: String::from_utf8_lossy(&bytes).to_string() }),
            Err(e) => Err(scrub_all(&e.to_string(), &[&self.keys.id, &self.keys.secret])),
        }
    }
}

// ---------------------------------------------------------------- mode

pub enum Mode {
    /// No transport: the hook cannot make a request.
    DryRun,
    Send(Box<dyn Transport>, Vec<String>),
}

/// Choose the mode. Without `--send` the keys are not used and no transport is made. With `--send` and no keys the run is refused.
pub fn choose_mode(send: bool, keys: Option<PaperKeys>, make: impl FnOnce(PaperKeys) -> Box<dyn Transport>) -> Result<Mode, String> {
    if !send {
        return Ok(Mode::DryRun);
    }
    let keys = keys.ok_or_else(|| format!("--send needs {KEY_ID_VAR} and {SECRET_VAR} (the paper account keys; no other variable is used). No request was made"))?;
    let secrets = keys.secrets();
    Ok(Mode::Send(make(keys), secrets))
}

// ---------------------------------------------------------------- limits and checks

pub struct OrderReq {
    pub instrument: Instrument,
    pub symbol: String,
    pub side: Side,
    pub qty: i64,
    pub limit: f64,
}

/// The facts that the checks need. `None` is "could not read": the order is refused (fail closed) in a real run.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub capital: Option<f64>,
    pub cash: Option<f64>,
    /// The market value of the sleeve's OWN positions (its ledger at the broker's values, `sleeve_gross`). `None`: not known.
    pub gross: Option<f64>,
    /// The market value of all the positions of the account, and the equity of the account (the account limit).
    pub account_gross: Option<f64>,
    pub account_equity: Option<f64>,
    pub position_qty: Option<i64>,
    pub open_buy_qty: i64,
    pub open_sell_qty: i64,
    pub adv: Option<f64>,
    pub orders_today: usize,
    pub orders_last_min: usize,
    pub budget_left: usize,
    /// Step B: the number of option positions in the account (control 6 a: at most one). `None`: not known.
    pub option_positions: Option<usize>,
    /// S3: the sleeve's OWN cash: its capital share of `last_equity`, less its own positions at the mark, less its own open buy orders. A buy
    /// above it is refused (each sleeve, also when the account has cash; the account cash check stays as the second guard). `None`: not known.
    pub sleeve_cash: Option<f64>,
}

/// A stock symbol: capital letters and a dot only. An option symbol (the OCC form has digits) is not one.
pub fn is_stock_symbol(s: &str) -> bool {
    !s.is_empty() && s.len() <= 6 && s.chars().all(|c| c.is_ascii_uppercase() || c == '.')
}

/// The checks of one order. Returns `(refusals, not_evaluated)`. With `strict` (a real run) a missing fact is a refusal;
/// in a dry run it is listed as not evaluated.
pub fn check_order(req: &OrderReq, f: &Facts, strict: bool) -> (Vec<String>, Vec<String>) {
    let (mut no, mut skipped) = (vec![], vec![]);
    let mut need = |name: &str, missing: bool, no: &mut Vec<String>| {
        if missing {
            if strict {
                no.push(format!("cannot check: {name} is not known"));
            } else {
                skipped.push(name.to_string());
            }
        }
        missing
    };
    let is_option = req.instrument == Instrument::Option;
    if is_option {
        // Control 6 a: a long call of an allowed underlying, in the OCC form. No put, no index option.
        if !SYMBOLS.iter().any(|u| option::is_call_of(&req.symbol, u)) {
            no.push(format!("symbol '{}' is not a call of {} (control 6 a: a long SPY call only, no put, no index option)", req.symbol, SYMBOLS.join(", ")));
        }
    } else {
        if !is_stock_symbol(&req.symbol) {
            no.push(format!("symbol '{}' is not a stock symbol (no option in step A)", req.symbol));
        }
        if !SYMBOLS.contains(&req.symbol.as_str()) {
            no.push(format!("symbol '{}' is not allowed in step A (only {})", req.symbol, SYMBOLS.join(", ")));
        }
    }
    if req.qty < 1 || req.qty > LIMITS.max_qty {
        no.push(format!("quantity {} is outside 1..={} (the cap of step A and of control 6 a)", req.qty, LIMITS.max_qty));
    }
    if !(req.limit.is_finite() && req.limit > 0.0) {
        no.push(format!("limit price {} is not valid", req.limit));
    }
        // An order may need its own cancel later (the TTL cancel counts as an order too), so a new order goes only when both fit in the cap:
        // at 9 of 10 the next order could make 11.
        if f.orders_today + 2 > LIMITS.orders_per_day {
            no.push(format!("{} orders today: the cap is {} ({CAP_REACHED_TEXT})", f.orders_today, LIMITS.orders_per_day));
        }
        if f.orders_last_min >= LIMITS.orders_per_min {
            no.push(format!("{} orders in the last minute: the cap is {}", f.orders_last_min, LIMITS.orders_per_min));
        }
    if f.budget_left == 0 {
        no.push("the request budget of the minute is used".into());
    }
    // Control 6 b: the maximum loss of a long option is the debit times 100; it is the order value.
    let mult = if is_option { option::MULTIPLIER as f64 } else { 1.0 };
    let value = req.qty as f64 * req.limit * mult;
    match req.side {
        Side::Sell => {
            if !need("the position", f.position_qty.is_none(), &mut no) {
                let pos = f.position_qty.unwrap_or(0);
                if pos - f.open_sell_qty - req.qty < 0 {
                    no.push(format!("a sell of {} would make the position negative (position {pos}, open sells {}): long only in step A, no short", req.qty, f.open_sell_qty));
                }
            }
        }
        Side::Buy => {
            let pos = f.position_qty;
            if !need("the position", pos.is_none(), &mut no) {
                let after = pos.unwrap_or(0) + f.open_buy_qty + req.qty;
                if after > LIMITS.max_qty {
                    no.push(format!("the position would be {after} shares: the cap of step A is {}", LIMITS.max_qty));
                }
                let after_value = after as f64 * req.limit * mult;
                if is_option && !need("the number of option positions", f.option_positions.is_none(), &mut no) && f.option_positions.unwrap_or(0) > 0 {
                    no.push(format!("{} option position(s) are open: control 6 a allows at most one for the sleeve", f.option_positions.unwrap_or(0)));
                }
                if !need("the capital", f.capital.is_none(), &mut no) {
                    let cap = f.capital.unwrap_or(0.0);
                    let over = |name: &str, v: f64, pct: f64, no: &mut Vec<String>| {
                        if v > cap * pct / 100.0 {
                            no.push(format!("{name}: {v:.2} USD is over {pct}% of the capital {cap:.2} USD"));
                        }
                    };
                    over("one order", value, LIMITS.order_pct, &mut no);
                    over("one position at entry", after_value, LIMITS.position_entry_pct, &mut no);
                    over("one position at market", after_value * 1.0, LIMITS.position_market_pct, &mut no);
                    over("one issuer", after_value, LIMITS.issuer_pct, &mut no);
                    if !need("the gross exposure", f.gross.is_none(), &mut no) && f.gross.unwrap_or(0.0) + value > cap * LIMITS.gross_pct / 100.0 {
                        no.push(format!("gross exposure {:.2} USD plus {value:.2} USD is over {}% of the capital", f.gross.unwrap_or(0.0), LIMITS.gross_pct));
                    }
                }
                // The account limit: the positions of the whole account plus the order. It catches a position that is in no sleeve.
                if !need("the gross exposure of the account", f.account_gross.is_none(), &mut no) && !need("the account equity", f.account_equity.is_none(), &mut no) {
                    let (all, equity) = (f.account_gross.unwrap_or(0.0), f.account_equity.unwrap_or(0.0));
                    let limit = account_gross_limit(equity);
                    if all + value > limit {
                        no.push(format!("account gross exposure {all:.2} USD plus {value:.2} USD is over {limit:.2} USD, the smaller of the account equity {equity:.2} USD and the capital of the sleeves that run {:.2} USD", equity * RUNNING_SHARE_PCT / 100.0));
                    }
                }
                if !need("the 20-day dollar volume", f.adv.is_none(), &mut no) {
                    let adv = f.adv.unwrap_or(0.0);
                    if after_value > adv * LIMITS.adv_pct / 100.0 {
                        no.push(format!("liquidity: position {after_value:.2} USD is over {}% of the 20-day dollar volume {adv:.0} USD", LIMITS.adv_pct));
                    }
                }
            }
            // No margin: the order value must be inside the sleeve's own cash, and inside the cash of the account (the second guard). Both are a
            // refusal of the order, never a retry.
            if !need("the sleeve's own cash", f.sleeve_cash.is_none(), &mut no) && value > f.sleeve_cash.unwrap_or(0.0) + 1e-9 {
                no.push(format!("the sleeve's own cash: the order value {value:.2} USD is over the sleeve's own cash {:.2} USD (its capital share of last_equity less its positions and its open buys)", f.sleeve_cash.unwrap_or(0.0)));
            }
            if !need("the cash", f.cash.is_none(), &mut no) && value > f.cash.unwrap_or(0.0) {
                no.push(format!("no margin: the order value {value:.2} USD is over the cash {:.2} USD", f.cash.unwrap_or(0.0)));
            }
        }
    }
    (no, skipped)
}

// ---------------------------------------------------------------- the request budget

/// One Alpaca request budget for the process: the trading requests count inside it. `limit` is the share that the trading host
/// gets (the whole limit of `fa algo` minus the requests of the data poll).
pub struct Budget {
    limit: usize,
    times: VecDeque<i64>,
}

impl Budget {
    pub fn new(limit: usize) -> Budget {
        Budget { limit, times: VecDeque::new() }
    }
    fn prune(&mut self, now: i64) {
        while self.times.front().is_some_and(|t| *t <= now - 60_000) {
            self.times.pop_front();
        }
    }
    pub fn left(&mut self, now: i64) -> usize {
        self.prune(now);
        self.limit.saturating_sub(self.times.len())
    }
    /// A request that must go (a cancel at a stop): it is counted, also above the limit.
    pub fn force(&mut self, now: i64) {
        self.prune(now);
        self.times.push_back(now);
    }
    pub fn take(&mut self, now: i64) -> bool {
        if self.left(now) == 0 {
            return false;
        }
        self.times.push_back(now);
        true
    }
}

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

fn num(v: &Value) -> Option<f64> {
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
type PositionsRead = (i64, f64, Option<usize>, Result<f64, String>);

/// The average entry price of the symbol from `GET /v2/positions`.
fn avg_entry(v: &Value, symbol: &str) -> Option<f64> {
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

// ---------------------------------------------------------------- the state at the broker (read only)

/// The reply of a list of orders has at most this many entries (the documented maximum of `limit`). A full page means that the list may be
/// cut: the run is refused (fail closed).
pub const MAX_ORDER_LIST: usize = 500;

/// The position of the symbol in `GET /v2/positions`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldPosition {
    pub qty: i64,
    pub avg_entry: Option<f64>,
    /// `lastday_price` of the position object: the close of the day before, the base of the P&L of today.
    pub last_day_price: Option<f64>,
}

pub fn parse_held(v: &Value, symbol: &str) -> Result<HeldPosition, String> {
    let (qty, _) = parse_positions(v, symbol)?;
    let mine = v.as_array().and_then(|a| a.iter().find(|p| p["symbol"].as_str() == Some(symbol)));
    Ok(HeldPosition { qty, avg_entry: mine.and_then(|p| num(&p["avg_entry_price"])).filter(|x| *x > 0.0), last_day_price: mine.and_then(|p| num(&p["lastday_price"])).filter(|x| *x > 0.0) })
}

/// One order of ours at the broker, with its fills (the order object has the total filled quantity and the average fill price: the
/// Alpaca order object has no list of fills; a list of fills is the account activities).
#[derive(Debug, Clone, PartialEq)]
pub struct DayOrder {
    pub client_order_id: String,
    /// The symbol of the order (the stock, or the option contract).
    pub symbol: String,
    /// Shares for each unit: 1 for a stock, 100 for an option contract.
    pub mult: i64,
    pub side: Side,
    pub status: String,
    pub filled_qty: i64,
    pub filled_avg: f64,
    pub submitted_ms: Option<i64>,
    /// The number after the prefix (`...-0003` gives 3).
    pub counter: Option<usize>,
}

impl DayOrder {
    /// The cash that the fills moved: a buy is negative.
    pub fn cash_flow(&self) -> f64 {
        -(self.side.sign() as f64) * self.filled_qty as f64 * self.filled_avg * self.mult as f64
    }
}

/// The part of a client id after `fa-<date>`, when the date is a date.
fn id_tail(cid: &str) -> Option<&str> {
    let rest = cid.strip_prefix("fa-")?;
    rest.get(10..).filter(|_| rest.get(..10).is_some_and(|d| crate::trading::calendar::parse_iso(d).is_some()))
}

/// The known sleeve of a client id: `fa-<date>-<sleeve>-...` for a sleeve of `KNOWN_SLEEVES`, or the old form without the sleeve
/// (`fa-<date>-<strategy>-<tag>-NNNN`: the stock tag is the sleeve spy-a, the option tag the sleeve spy-opt-b). `None`: no known prefix.
pub fn known_sleeve_of(cid: &str) -> Option<&'static str> {
    let tail = id_tail(cid)?;
    if let Some(sl) = KNOWN_SLEEVES.iter().find(|sl| tail.starts_with(&format!("-{sl}-"))) {
        return Some(sl);
    }
    // The old form of step A and step B (before the sleeves were in the id) is of the strategy demo only.
    ["demo"].iter().find_map(|st| {
        let t = tail.strip_prefix(&format!("-{st}-"))?;
        SYMBOLS.iter().find_map(|u| if t.starts_with(&format!("{}-", option_tag(u))) { Some(SLEEVE_OPTION) } else if t.starts_with(&format!("{u}-")) { Some(SLEEVE_STOCK) } else { None })
    })
}

/// Is this a client id of the sleeve, the strategy and the tag (on any day)? `fa-<date>-<sleeve>-<strategy>-<tag>-NNNN`, or the old form of the
/// same sleeve.
pub fn is_sleeve_id(cid: &str, sleeve: &str, strategy: &str, tag: &str) -> bool {
    let Some(tail) = id_tail(cid) else { return false };
    tail.starts_with(&format!("-{sleeve}-{strategy}-{tag}-")) || (tail.starts_with(&format!("-{strategy}-{tag}-")) && known_sleeve_of(cid) == Some(sleeve))
}

/// The strategy part of the client id of a close by a person (`fa algo close`): `fa-<date>-<sleeve>-close-<tag>-NNNN`. It has the sleeve prefix, so
/// the ledger of the sleeve keeps it, and a run of the sleeve counts it (the cap, the next counter, the orders that it knows).
pub const CLOSE_ID: &str = "close";
/// The same for the one closing order of a day that `fa algo close` may send above the cap of the sleeve: `fa-<date>-<sleeve>-closecap-<tag>-NNNN`.
/// The report shows it as a note, not as a BREACH; a second one is refused.
pub const CLOSE_CAP_ID: &str = "closecap";

/// Is this the client id of a closing order above the cap of the sleeve (`fa-<date>-<sleeve>-closecap-...`)?
pub fn is_close_cap_id(cid: &str, sleeve: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{sleeve}-{CLOSE_CAP_ID}-")))
}

/// The id segment of the one market order of the controls (6 g): the sell of a part below one share in a close of the sleeve dcf-stocks.
pub const MARKET_PART_ID: &str = "mpart";

/// Is this the id of the market sell of a part below one share (`fa-<date>-dcf-stocks-mpart-...`)?
pub fn is_market_part_id(cid: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{SLEEVE_DCF}-{MARKET_PART_ID}-")))
}

/// The cap of a day of the sleeve dcf-stocks (6 g) in the report: the latest targets file on main on or before the date (`ReportData::targets`)
/// makes the date an order day or not; on an order day the cap is the formula of `targets::order_day_cap` on the names of the file and the names
/// that the sleeve held before the date (an upper bound of the names whose target is not the held position). `Err(reason)`: not an order day.
pub fn dcf_cap_of_day(d: &ReportData, date: &str) -> Result<usize, String> {
    let Some((tdate, _)) = d.targets.iter().filter(|(t, _)| t.as_str() <= date).max_by(|a, b| a.0.cmp(&b.0)) else {
        return Err("no targets file on main on or before it".into());
    };
    let k = super::targets::order_day(tdate, date).ok_or_else(|| format!("the targets of {tdate} allow their date and the next {} market days", super::targets::EXTRA_ORDER_DAYS))?;
    // 6 g: n = the names whose target is not the held position: on the order day, the names that got an order of the rule; on an extra day, the
    // names of the order day that are not filled before it (`dcf_remaining`, the same count as the run).
    let n = if k == 0 {
        d.orders.iter().filter(|o| o.date == date && is_dcf_rule_id(&o.cid)).map(|o| o.symbol.as_str()).collect::<std::collections::BTreeSet<_>>().len()
    } else {
        dcf_remaining(&d.orders, tdate, date).len()
    };
    Ok(super::targets::order_day_cap(n))
}

/// The cap of a day with a close by a person in dcf-stocks (control 6; gate cycle 2 NEW-2 and cycle 3 item 3): max(the order-day cap of 6 g, the
/// 10 of a day). A person's close never runs the plan, so the cap of the rule can be 0 (another day) or small (an extra day with few names). The
/// ONE function of the run (`TargetsRun::person_cap`) and of the report; the one closing order above it (`-closecap-`, and its cancel) is on top.
pub fn dcf_person_cap(order_day_cap: Option<usize>) -> usize {
    order_day_cap.unwrap_or(0).max(LIMITS.orders_per_day)
}

/// Is this the id of an order of the rule of dcf-stocks (`fa-<date>-dcf-stocks-targets-...`)?
pub fn is_dcf_rule_id(cid: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{SLEEVE_DCF}-targets-")))
}

/// 6 g, the extra days: the names of the order day `day0` that are not filled before `before`, each with its side and remaining units. The last
/// order of the rule of a name on `day0` gives its quantity (the order day's plan; after a rejected fractional order, its whole-share order); the
/// fills of the orders of the rule of that name on the same side from `day0` up to the day before `before` reduce it. The run (from the broker
/// history, so a new container has it) and the report use this one function.
pub fn dcf_remaining(orders: &[ReportOrder], day0: &str, before: &str) -> std::collections::BTreeMap<String, (Side, i64)> {
    let mut last: std::collections::BTreeMap<&str, &ReportOrder> = Default::default();
    for o in orders.iter().filter(|o| o.date == day0 && is_dcf_rule_id(&o.cid) && o.status != "rejected") {
        let e = last.entry(o.symbol.as_str()).or_insert(o);
        if (o.submitted_secs, &o.cid) >= (e.submitted_secs, &e.cid) {
            *e = o;
        }
    }
    let mut out = std::collections::BTreeMap::new();
    for (sym, o) in last {
        let filled: i64 = orders.iter().filter(|x| x.symbol == sym && is_dcf_rule_id(&x.cid) && x.side == o.side && x.date.as_str() >= day0 && x.date.as_str() < before).map(|x| x.filled_units).sum();
        let left = o.qty_units - filled;
        if left > 0 {
            out.insert(sym.to_string(), (o.side, left));
        }
    }
    out
}

/// Is this the client id of a close by a person (`fa algo close`: `-close-` or `-closecap-`) of the sleeve?
pub fn is_close_id(cid: &str, sleeve: &str) -> bool {
    id_tail(cid).is_some_and(|t| [CLOSE_ID, CLOSE_CAP_ID].iter().any(|c| t.starts_with(&format!("-{sleeve}-{c}-"))))
}

/// Is this a client id of the sleeve and the tag, made by the strategy or by `fa algo close` (on any day)?
pub fn is_sleeve_or_close_id(cid: &str, sleeve: &str, strategy: &str, tag: &str) -> bool {
    is_sleeve_id(cid, sleeve, strategy, tag) || [CLOSE_ID, CLOSE_CAP_ID].iter().any(|c| id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{sleeve}-{c}-{tag}-"))))
}

/// Is this client id one that this program makes for the strategy and the symbol tag, in the sleeve of that tag (`SPY`: spy-a, `SPYOPT`: spy-opt-b)?
pub fn is_our_id(cid: &str, strategy: &str, symbol: &str) -> bool {
    sleeve_for_tag(symbol).is_some_and(|sl| is_sleeve_id(cid, sl, strategy, symbol))
}

/// The sleeves of the code (`trading/algo/envelope.toml`, v2): the stock sleeve of step A and the option sleeve of step B.
pub const SLEEVE_STOCK: &str = "spy-a";
pub const SLEEVE_OPTION: &str = "spy-opt-b";
/// The third sleeve of the envelope: its rule is not built here (`admit` refuses its tasks), but its prefix is known to the ledger.
pub const SLEEVE_DCF: &str = "dcf-stocks";
/// Every sleeve whose client id prefix the ledger knows. The envelope must have exactly these sleeves (`check_envelope_constants`).
pub const KNOWN_SLEEVES: [&str; 3] = [SLEEVE_STOCK, SLEEVE_OPTION, SLEEVE_DCF];
pub const SLEEVE_DCF_SHARE_PCT: f64 = 20.0;
/// The capital of each of the two sleeves, percent of the paper account. It is the capital of every percent limit and the start capital of the scorecard.
/// The stock sleeve has 15% so that 1 SPY share is inside the 5% cap of one order (5% of 15% of 100,000 USD is 750 USD).
pub const SLEEVE_STOCK_SHARE_PCT: f64 = 15.0;
pub const SLEEVE_OPTION_SHARE_PCT: f64 = 5.0;

/// The capital share of a sleeve of the code, percent of the account equity.
pub fn sleeve_share_pct(sleeve: &str) -> Option<f64> {
    match sleeve {
        SLEEVE_STOCK => Some(SLEEVE_STOCK_SHARE_PCT),
        SLEEVE_OPTION => Some(SLEEVE_OPTION_SHARE_PCT),
        SLEEVE_DCF => Some(SLEEVE_DCF_SHARE_PCT),
        _ => None,
    }
}

/// The strategies of the code. A task of another name is not admitted.
pub const STRATEGIES: [&str; 2] = ["demo", STRATEGY_TARGETS];
/// S3: the strategy of the sleeve dcf-stocks: it trades toward the latest valid targets file (`targets.rs`).
pub const STRATEGY_TARGETS: &str = "targets";
/// The order task of the sleeve dcf-stocks, as it goes into `trading/algo/order-tasks.toml` with the sleeve-history scorecard (phase 3 of S3).
/// Not in the committed file now. `first_build_date` is set by a person.
pub const DCF_TASK_EXAMPLE: &str = r#"[[task]]
name = "paper-dcf-stocks"
owner_word = "2026-11-30"
end = "2027-03-02"
strategy = "targets"
broker = "alpaca-paper"
latest_until = "15:55"
poll_secs = 5
instrument = "stock"
sleeve = "dcf-stocks"
"#;

/// Do the sleeve stop and the daily loss line use the OWN value of a sleeve (its capital plus the cash flows of its fills plus the mark of its
/// positions)? The run: yes since G5 (`sleeve_pnl_path`). The report: yes since S3 phase 3 (`sleeve_history`: the same path, the start capital
/// of the sleeve, never today's equity). Only then is a task of `dcf-stocks` admitted (a condition of Quality and Risk, 2026-12-01).
pub const SLEEVE_OWN_VALUE_STOPS: bool = true;

pub fn sleeve_for(instrument: Instrument) -> &'static str {
    match instrument {
        Instrument::Stock => SLEEVE_STOCK,
        Instrument::Option => SLEEVE_OPTION,
    }
}

/// The sleeve of the symbol part of a client id: the stock symbol is the sleeve spy-a, the option tag is the sleeve spy-opt-b.
fn sleeve_for_tag(tag: &str) -> Option<&'static str> {
    SYMBOLS.iter().find_map(|u| if tag == *u { Some(SLEEVE_STOCK) } else if tag == option_tag(u) { Some(SLEEVE_OPTION) } else { None })
}

/// Our orders in a reply of `GET /v2/orders` (any status). `day` limits them to the ids of one New York date. A reply that is not a list, a
/// full page, or an order of ours that cannot be read is an error: the state is not known.
pub fn parse_our_orders(v: &Value, strategy: &str, symbol: &str, day: Option<&str>) -> Result<Vec<DayOrder>, String> {
    parse_orders_with(v, SLEEVE_STOCK, strategy, symbol, &|s| s == symbol, 1, day)
}

/// The same for a list that has orders of other symbols (step B: the list of all symbols). `tag` is the symbol part of the client id;
/// `symbol_ok` says which order symbols an order with our prefix may have (an order with our prefix and another symbol is an error).
pub fn parse_orders_with(v: &Value, sleeve: &str, strategy: &str, tag: &str, symbol_ok: &dyn Fn(&str) -> bool, mult: i64, day: Option<&str>) -> Result<Vec<DayOrder>, String> {
    let list = v.as_array().ok_or("the order list is not a list")?;
    if list.len() >= MAX_ORDER_LIST {
        return Err(format!("the order list has {} entries (the page limit): it may be cut, so the state is not known", list.len()));
    }
    parse_order_list(list, sleeve, strategy, tag, symbol_ok, mult, day)
}

/// The orders of the sleeve, the strategy and the tag in a list of any length (the paged history). The closing orders of `fa algo close` of the
/// sleeve and the tag are in it too.
pub fn parse_order_list(list: &[Value], sleeve: &str, strategy: &str, tag: &str, symbol_ok: &dyn Fn(&str) -> bool, mult: i64, day: Option<&str>) -> Result<Vec<DayOrder>, String> {
    let mut out = vec![];
    for o in list {
        let Some(cid) = o["client_order_id"].as_str() else { continue };
        if !is_sleeve_or_close_id(cid, sleeve, strategy, tag) || day.is_some_and(|d| !cid.starts_with(&format!("fa-{d}-"))) {
            continue;
        }
        let bad = |what: &str| format!("our order {cid}: {what}");
        let Some(osym) = o["symbol"].as_str().filter(|s| symbol_ok(s)) else {
            return Err(bad("the symbol is not the symbol of the id"));
        };
        let side = match o["side"].as_str() {
            Some("buy") => Side::Buy,
            Some("sell") => Side::Sell,
            _ => return Err(bad("no readable side")),
        };
        let fq = if o["filled_qty"].is_null() { 0.0 } else { num(&o["filled_qty"]).ok_or_else(|| bad("the filled quantity is not a number"))? };
        if fq < 0.0 || fq.fract() != 0.0 {
            return Err(bad("the filled quantity is negative or not a whole number"));
        }
        let filled_avg = if fq > 0.0 { num(&o["filled_avg_price"]).filter(|a| *a > 0.0).ok_or_else(|| bad("fills and no valid average price"))? } else { 0.0 };
        let prefix_len = cid.len() - cid.rsplit('-').next().map(str::len).unwrap_or(0);
        out.push(DayOrder {
            client_order_id: cid.to_string(),
            symbol: osym.to_string(),
            mult: if option::parse_occ(osym).is_some() { mult } else { 1 },
            side,
            status: o["status"].as_str().unwrap_or("unknown").to_string(),
            filled_qty: fq as i64,
            filled_avg,
            submitted_ms: o["submitted_at"].as_str().or(o["created_at"].as_str()).and_then(crate::market::alpaca::parse_rfc3339).map(|s| s * 1000),
            counter: cid[prefix_len..].parse::<usize>().ok(),
        });
    }
    Ok(out)
}

/// The orders of the day for the cap of control 6: each order, and each cancel (a cancel counts as an order; an order with the status `canceled` was
/// cancelled by a cancel request).
pub fn counted_orders(orders: &[DayOrder]) -> usize {
    orders.len() + orders.iter().filter(|o| o.status == "canceled").count()
}

/// The net filled quantity of orders (buys minus sells).
pub fn net_filled(orders: &[DayOrder]) -> i64 {
    orders.iter().map(|o| o.side.sign() * o.filled_qty).sum()
}

/// The stop numbers of a sleeve: ONE basis for the run and the report (Quality and Risk, S3 gate): the sleeve's own value is its start capital plus
/// its own P&L (its ledger and its marks, `sleeve_pnl_path`); the daily loss is against its value at the previous close; the drawdown against its
/// own peak value. The start capital counts only from the first-fill day (before any close of the sleeve, the previous value is the start capital).
#[derive(Debug, Clone, PartialEq)]
pub struct StopNumbers {
    pub start_capital: f64,
    /// The value now (the run) or at the close of the date (the report).
    pub value: f64,
    /// The value at the previous close (the start capital on the first-fill day).
    pub prev_value: f64,
    pub peak_value: f64,
    /// 2% of `prev_value`.
    pub day_limit: f64,
    /// 10% of `peak_value`.
    pub drawdown_limit: f64,
}

impl StopNumbers {
    pub fn day_stop(&self) -> bool {
        self.prev_value - self.value > self.day_limit
    }
    pub fn drawdown_stop(&self) -> bool {
        self.peak_value - self.value >= self.drawdown_limit
    }
}

/// The stop numbers of a sleeve on `today` from its P&L path (`(date, P&L)` at its daily closes), its P&L now, and an extra known peak of its P&L
/// (the local file of the run; 0 in the report).
pub fn sleeve_stop_numbers(start_capital: f64, path: &[(String, f64)], pnl_now: f64, today: &str, peak_pnl_extra: f64) -> StopNumbers {
    let prev_pnl = path.iter().rfind(|(d, _)| d.as_str() < today).map_or(0.0, |(_, x)| *x);
    let peak_pnl = path.iter().filter(|(d, _)| d.as_str() < today).map(|(_, x)| *x).fold(pnl_now.max(0.0).max(peak_pnl_extra), f64::max);
    let (value, prev_value, peak_value) = (start_capital + pnl_now, start_capital + prev_pnl, start_capital + peak_pnl);
    StopNumbers { start_capital, value, prev_value, peak_value, day_limit: prev_value * LIMITS.day_loss_pct / 100.0, drawdown_limit: peak_value * LIMITS.sleeve_stop_pct / 100.0 }
}

/// The start capital of a sleeve: its capital share of the account equity of the broker history on or before its first fill; with no fill yet,
/// of `last_equity` (today is then its first-fill day). `None`: a fill and no equity point on or before it (fail closed).
pub fn sleeve_start_capital(history: &[(String, f64)], first_fill: Option<&str>, share_pct: f64, last_equity: Option<f64>) -> Option<f64> {
    match first_fill {
        Some(f) => history.iter().rfind(|(h, _)| h.as_str() <= f).map(|(_, x)| *x * share_pct / 100.0),
        None => last_equity.map(|l| l * share_pct / 100.0),
    }
}

/// The equity points of `GET /v2/account/portfolio/history`: `(New York date, equity)` of each positive point.
pub fn parse_history_points(v: &Value) -> Vec<(String, f64)> {
    let (Some(ts), Some(eq)) = (v["timestamp"].as_array(), v["equity"].as_array()) else { return vec![] };
    ts.iter().zip(eq).filter_map(|(t, e)| Some((crate::market::alpaca::ny_day(t.as_i64()?).0, num(e).filter(|x| *x > 0.0)?))).collect()
}

/// The largest equity of `GET /v2/account/portfolio/history`. A point with no value (`null`) or zero is skipped: the real reply of a paper
/// account (read 2026-11-30) has `0.000000` for each day before the account had money, and the documentation does not say this. A negative
/// point or a point that is not a number is an error, and so is a reply with no positive point (the sleeve stop cannot be checked).
pub fn parse_history_peak(v: &Value) -> Result<f64, String> {
    let list = v["equity"].as_array().ok_or("the portfolio history has no equity list")?;
    let mut peak: Option<f64> = None;
    for p in list.iter().filter(|p| !p.is_null()) {
        let x = num(p).filter(|x| *x >= 0.0).ok_or("a point of the portfolio history is not a number from 0 up")?;
        if x > 0.0 {
            peak = Some(peak.map_or(x, |m: f64| m.max(x)));
        }
    }
    peak.ok_or_else(|| "the portfolio history has no positive equity point".to_string())
}

/// The check of a position at the start. Flat is always fine (the run starts flat). A position must be ours: 1..=`max_qty` shares and equal
/// to the net filled quantity of the orders with our prefix. Any other position, or any difference, is refused.
pub fn check_position_is_ours(held: i64, ours_net: i64, symbol: &str) -> Result<(), String> {
    if held == 0 {
        return Ok(());
    }
    if held < 0 || held > LIMITS.max_qty || held != ours_net {
        return Err(format!("the account holds {held} {symbol}; the net filled quantity of the orders with our prefix is {ours_net}: position not ours: tell the Head of Staff (the run keeps the position, cancels nothing and sends no order)"));
    }
    Ok(())
}

/// The facts of the broker at the start of a run, read with GET only.
#[derive(Debug, Clone)]
pub struct BrokerState {
    pub held: HeldPosition,
    /// The market value of all the positions of the account.
    pub gross: f64,
    /// The market value of this sleeve's own positions (its whole ledger, `sleeve_gross`).
    pub own_gross: f64,
    /// This sleeve's ledger outside the symbol of the run (for an option run: outside the options of the underlying), `(symbol, units)`.
    pub own_rest: Vec<(String, i64)>,
    /// Our orders of the New York day.
    pub today: Vec<DayOrder>,
    /// Our orders of all days (read only when a position is held: it must be ours).
    pub ours_net_all: Option<i64>,
    pub all_ids: Vec<String>,
    pub history_peak: f64,
    /// The equity points of the account history (the start capital of a sleeve: the equity of its first-fill day).
    pub history_points: Vec<(String, f64)>,
    /// Open orders of this sleeve (an earlier firing's order: no start).
    pub open_orders: usize,
    /// Open orders for the symbol (or its options) with no known sleeve prefix: no start for any sleeve.
    pub foreign_open: usize,
    /// The cash flow of all the fills of this sleeve's orders (the whole history), USD (an option contract is 100 shares).
    pub own_cash_all: f64,
    /// The broker mark of the held symbol (`current_price`, else `lastday_price`, else the average entry), for the sleeve stop. A start of the option
    /// sleeve marks at the bid instead (the same mark as in the run).
    pub mark_price: Option<f64>,
    /// The steps of this sleeve's P&L: its fills (all its orders, the whole history), its broker events and its adjustments.
    pub steps: Vec<PnlStep>,
    /// The net quantity of today's events and adjustments of this sleeve in the held symbols (no order of today has it).
    pub other_today_qty: i64,
    /// The orders of the replace chains, as the history gives them: the journal side of the day cash flow counts each fill of a chain once.
    pub chain_orders: Vec<Value>,
}

/// The New York midnight of the day of `now_secs`, as an RFC 3339 time in UTC (the `after` of the list of the orders of today). On the two days of
/// a time change it is off by one hour; an id of another date is dropped anyway (`parse_our_orders` with `day`), and no order is made at that hour.
pub fn ny_midnight(now_secs: i64) -> String {
    let (_, tod) = crate::market::alpaca::ny_day(now_secs);
    crate::usage::format_utc(now_secs - tod)
}

// ---------------------------------------------------------------- the sleeve ledger (G5: the sleeves run at the same time on one account)

/// The orders of the ledger are read from this time on, in pages: the whole history of the program's orders (the first paper order was after it).
pub const LEDGER_FROM: &str = "2026-11-01T00:00:00Z";
/// At most this many pages of the order history; more is an error (fail closed).
pub const MAX_HISTORY_PAGES: usize = 200;

/// Every order of the account from `from` on (any status, oldest first), read in pages of `MAX_ORDER_LIST`. A full page is followed by the next
/// one from one second before the last submission time (an order is kept once, by its id). Any read error, a page that is not a list, or a full
/// page that brings no new order is an error: the ledger is then not known.
pub fn read_order_history(get: &mut dyn FnMut(&str) -> Result<Value, String>, from: &str) -> Result<Vec<Value>, String> {
    let (mut all, mut seen, mut after) = (vec![], HashSet::new(), from.to_string());
    for _ in 0..MAX_HISTORY_PAGES {
        let page = get(&format!("/v2/orders?status=all&after={after}&direction=asc&limit={MAX_ORDER_LIST}")).map_err(|e| format!("the order history: {e}"))?;
        let list = page.as_array().ok_or("the order history: a page is not a list")?;
        let (mut new, mut last) = (0, None::<i64>);
        for (i, o) in list.iter().enumerate() {
            let key = o["id"].as_str().or(o["client_order_id"].as_str()).map(String::from).unwrap_or_else(|| format!("{after}#{i}"));
            let t = o["submitted_at"].as_str().or(o["created_at"].as_str()).and_then(crate::market::alpaca::parse_rfc3339);
            last = last.max(t);
            if seen.insert(key) {
                all.push(o.clone());
                new += 1;
            }
        }
        if list.len() < MAX_ORDER_LIST {
            return Ok(all);
        }
        let t = last.ok_or("the order history: a full page has no submission time")?;
        if new == 0 {
            return Err("the order history: a full page brought no new order, so the next page cannot be read".into());
        }
        after = crate::usage::format_utc(t - 1);
    }
    Err(format!("the order history has more than {MAX_HISTORY_PAGES} pages"))
}

/// The replace chains (Quality and Risk, 2026-11-30: "a cancel or a replacement counts as an order", and the ledger counts each fill once). A
/// replacement (`PATCH /v2/orders/{id}`) is a new order with a new id; its `replaces` field names the order that it replaces, whose `replaced_by`
/// names it back. The documentation does not say whether a replacement of a partly filled order carries the earlier fills in its `filled_qty`
/// (read 2026-11-30). The quantity says it: a chain of total `Q` whose fills before an order are `F` carries `max(0, F - (Q - qty))` of them into
/// it (0 when the replacement has the rest, `qty = Q - F`; all of them when it has the whole `Q`). This function rewrites `filled_qty` and
/// `filled_avg_price` of each order of a chain to its OWN fills, so that every reader (the ledger, the orders of a sleeve, the report) counts each
/// fill once. A `replaces` of an order of a known sleeve that is not in the list, or a chain whose two fields do not agree, is an error (fail closed).
pub fn follow_replace_chains(mut list: Vec<Value>) -> Result<Vec<Value>, String> {
    let index: std::collections::HashMap<String, usize> = list.iter().enumerate().filter_map(|(i, o)| Some((o["id"].as_str()?.to_string(), i))).collect();
    let mut pred: Vec<Option<usize>> = vec![None; list.len()];
    for (i, o) in list.iter().enumerate() {
        let Some(p) = o["replaces"].as_str().filter(|p| !p.is_empty()) else { continue };
        let cid = o["client_order_id"].as_str().unwrap_or("");
        match index.get(p) {
            Some(&j) => {
                if o["id"].as_str().is_some_and(|me| list[j]["replaced_by"].as_str().is_some_and(|b| !b.is_empty() && b != me)) {
                    return Err(format!("the order history: order {cid} replaces {p}, whose replaced_by names another order (fail closed)"));
                }
                pred[i] = Some(j);
            }
            None if known_sleeve_of(cid).is_some() => return Err(format!("the order history: our order {cid} replaces {p}, which is not in the history (fail closed)")),
            None => {}
        }
    }
    // (chain quantity Q, own fills of the chain up to and including the order, their value)
    let mut info: Vec<Option<(f64, f64, f64)>> = vec![None; list.len()];
    for start in 0..list.len() {
        let mut path = vec![start];
        while let Some(p) = pred[*path.last().unwrap_or(&start)].filter(|p| info[*p].is_none()) {
            if path.contains(&p) || path.len() > 100 {
                return Err("the order history: a replace chain loops or is too long (fail closed)".into());
            }
            path.push(p);
        }
        for &i in path.iter().rev() {
            if info[i].is_some() {
                continue;
            }
            let o = &list[i];
            let qty = num(&o["qty"]).unwrap_or(0.0);
            let fq = if o["filled_qty"].is_null() { 0.0 } else { num(&o["filled_qty"]).unwrap_or(0.0) };
            let avg = num(&o["filled_avg_price"]).unwrap_or(0.0);
            let (q, before, value) = match pred[i].and_then(|p| info[p]) {
                None => (qty, 0.0, 0.0),
                Some(x) => x,
            };
            let carried = (before - (q - qty)).max(0.0).min(fq);
            let own = fq - carried;
            let own_value = fq * avg - if before > 0.0 { carried * value / before } else { 0.0 };
            info[i] = Some((q, before + own, value + own_value));
            if pred[i].is_some() && carried > 0.0 {
                let o = &mut list[i];
                o["filled_qty"] = json!(format!("{own}"));
                o["filled_avg_price"] = if own > 0.0 { json!(format!("{}", own_value / own)) } else { Value::Null };
            }
        }
    }
    Ok(list)
}

// ---------------------------------------------------------------- the quantity unit of the ledger (S3: fractional shares, no float)

/// The ledger counts quantities in units of 1/10,000 of a share (or of a contract): 1 share = 10,000 units, 4 decimals as control 6 g says.
/// The sleeves of whole shares (spy-a, the option sleeve) hold multiples of it.
pub const UNITS_PER_SHARE: i64 = 10_000;

/// A quantity of the broker (a decimal text such as "1", "0.25", "-3.4567" or "1.250000000") to units, exactly. More than 4 decimals are accepted
/// only when the extra digits are zeros; else it is an error (fail closed): the ledger never rounds.
pub fn parse_units(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty() && frac.is_empty() || !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("the quantity '{text}' is not a decimal number"));
    }
    if frac.len() > 4 && frac[4..].chars().any(|c| c != '0') {
        return Err(format!("the quantity '{text}' has more than 4 decimals that are not zero: the ledger counts 1/10,000 of a share (fail closed)"));
    }
    let whole: i64 = if int.is_empty() { 0 } else { int.parse().map_err(|_| format!("the quantity '{text}' is too large"))? };
    let mut f4: String = frac.chars().take(4).collect();
    while f4.len() < 4 {
        f4.push('0');
    }
    let u = whole.checked_mul(UNITS_PER_SHARE).and_then(|w| w.checked_add(f4.parse::<i64>().unwrap_or(0))).ok_or_else(|| format!("the quantity '{text}' is too large"))?;
    Ok(if neg { -u } else { u })
}

/// A quantity field of a broker object (a text, or a JSON number by its text) to units. `null` is 0.
pub fn units_of(v: &Value) -> Result<i64, String> {
    match v {
        Value::Null => Ok(0),
        Value::String(s) => parse_units(s),
        Value::Number(n) => parse_units(&n.to_string()),
        _ => Err("the quantity is not a number".into()),
    }
}

/// Units as a decimal text (4 decimals when not whole).
pub fn fmt_units(u: i64) -> String {
    let (sign, a) = if u < 0 { ("-", -u) } else { ("", u) };
    if a % UNITS_PER_SHARE == 0 {
        format!("{sign}{}", a / UNITS_PER_SHARE)
    } else {
        format!("{sign}{}.{:04}", a / UNITS_PER_SHARE, a % UNITS_PER_SHARE)
    }
}

/// Units as whole shares for a sleeve of whole shares; a fraction is an error (fail closed).
pub fn whole_shares(u: i64, what: &str) -> Result<i64, String> {
    if u % UNITS_PER_SHARE != 0 {
        return Err(format!("{what}: {} is not a whole number of shares, and this run trades whole shares (fail closed)", fmt_units(u)));
    }
    Ok(u / UNITS_PER_SHARE)
}

/// One filled order of a known sleeve, as the ledger reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgerOrder {
    pub cid: String,
    pub sleeve: &'static str,
    pub symbol: String,
    pub side: Side,
    /// The filled quantity in units (`UNITS_PER_SHARE` a share).
    pub filled_units: i64,
}

/// The orders of the known sleeves in the history (by the client id prefix). An order of a known sleeve whose side or filled quantity cannot be
/// read is an error.
pub fn ledger_orders(list: &[Value]) -> Result<Vec<LedgerOrder>, String> {
    let mut out = vec![];
    for o in list {
        let Some(cid) = o["client_order_id"].as_str() else { continue };
        let Some(sleeve) = known_sleeve_of(cid) else { continue };
        let bad = |what: &str| format!("the ledger: order {cid}: {what}");
        let side = match o["side"].as_str() {
            Some("buy") => Side::Buy,
            Some("sell") => Side::Sell,
            _ => return Err(bad("no readable side")),
        };
        let fu = units_of(&o["filled_qty"]).map_err(|e| bad(&e))?;
        if fu < 0 {
            return Err(bad("the filled quantity is negative"));
        }
        let symbol = o["symbol"].as_str().ok_or_else(|| bad("no symbol"))?.to_string();
        out.push(LedgerOrder { cid: cid.to_string(), sleeve, symbol, side, filled_units: fu });
    }
    Ok(out)
}

/// The ledger: for each symbol, the net filled quantity of each sleeve, in units.
pub fn ledger_positions(orders: &[LedgerOrder]) -> std::collections::BTreeMap<String, std::collections::BTreeMap<&'static str, i64>> {
    let mut m: std::collections::BTreeMap<String, std::collections::BTreeMap<&'static str, i64>> = Default::default();
    for o in orders {
        *m.entry(o.symbol.clone()).or_default().entry(o.sleeve).or_insert(0) += o.side.sign() * o.filled_units;
    }
    m
}

/// The reconcile: for each symbol, the broker total equals the sum of the ledgers of all known sleeves, and no sleeve is short. `positions` are
/// in units. Any difference
/// (for example a position that a person made, with no prefix) is "position not ours": no sleeve starts, and the report has a BREACH.
pub fn reconcile(positions: &[(String, i64)], orders: &[LedgerOrder]) -> Result<(), String> {
    let led = ledger_positions(orders);
    let mut bad = vec![];
    let mut symbols: Vec<&str> = positions.iter().map(|(s, _)| s.as_str()).chain(led.keys().map(String::as_str)).collect();
    symbols.sort_unstable();
    symbols.dedup();
    for sym in symbols {
        let broker: i64 = positions.iter().filter(|(s, _)| s == sym).map(|(_, q)| q).sum();
        let sleeves = led.get(sym).cloned().unwrap_or_default();
        let sum: i64 = sleeves.values().sum();
        if broker != sum || sleeves.values().any(|q| *q < 0) {
            let parts: Vec<String> = sleeves.iter().filter(|(_, q)| **q != 0).map(|(k, q)| format!("{k} {}", fmt_units(*q))).collect();
            bad.push(format!("{sym}: the broker holds {}, the sleeve ledgers sum to {} ({})", fmt_units(broker), fmt_units(sum), if parts.is_empty() { "none".into() } else { parts.join(", ") }));
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("the sleeve ledgers and the broker differ: {}: position not ours: tell the Head of Staff (no sleeve starts until a person checks the account; the report has a BREACH until CLEARED-<date> is on main)", bad.join("; ")))
    }
}

// ---------------------------------------------------------------- the adjustments (a manual close outside the program) and the broker events

/// The committed file of the adjustments: one `[[adjustment]]` for each manual close that a person made outside the program. The rows are
/// append-only (no row changes or goes away), and only the Head of Quality and Risk merges a change to it. The code reads it from origin/main (git
/// fetch, like `KILL` and `CLEARED-<date>`; any error stops: fail closed), never from the checkout.
pub const ADJUSTMENTS_FILE: &str = "trading/algo/adjustments.toml";

/// One manual close outside the program: from `date` on, `qty` (shares, or contracts for an option) of `symbol` are no longer in the ledger of
/// `sleeve`. A row has no price and no broker id (decision of Quality and Risk, 2026-11-30): its P&L is the removed quantity at the close of its date.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustment {
    /// The New York date of the manual close (`YYYY-MM-DD`).
    pub date: String,
    pub sleeve: String,
    /// The stock symbol, or the OCC symbol of the option contract.
    pub symbol: String,
    /// Positive: the quantity that the close removed from the sleeve. An adjustment never adds a position.
    pub qty: i64,
    pub reason: String,
    pub by_whom: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AdjustmentFile {
    #[serde(default)]
    adjustment: Vec<Adjustment>,
}

/// The adjustments of the file. An unknown field, a date that is not a date, a sleeve that the code does not know, a quantity that is not positive,
/// or an empty symbol, reason or name is an error (fail closed: no run starts and the report has a BREACH).
pub fn parse_adjustments(text: &str) -> Result<Vec<Adjustment>, String> {
    let list = toml::from_str::<AdjustmentFile>(text).map_err(|e| format!("{ADJUSTMENTS_FILE}: {e}"))?.adjustment;
    for a in &list {
        let bad = |what: String| format!("{ADJUSTMENTS_FILE}: the adjustment of {} for {} {}: {what} (fail closed)", a.date, a.sleeve, a.symbol);
        if crate::trading::calendar::parse_iso(&a.date).is_none() {
            return Err(bad("the date is not YYYY-MM-DD".into()));
        }
        if !KNOWN_SLEEVES.contains(&a.sleeve.as_str()) {
            return Err(bad(format!("the sleeve is not one of {KNOWN_SLEEVES:?}")));
        }
        if a.qty <= 0 {
            return Err(bad(format!("the quantity {} is not positive: an adjustment only removes a position, it never adds one", a.qty)));
        }
        if a.symbol.trim().is_empty() || a.reason.trim().is_empty() || a.by_whom.trim().is_empty() {
            return Err(bad("the symbol, the reason and by_whom must not be empty".into()));
        }
    }
    Ok(list)
}

/// An option event of the broker (a non-trade activity): `OPEXP` (the contract expired), `OPEXC` (it was exercised) or `OPASN` (it was assigned).
/// No file row is needed for these: the ledger gives each to the sleeve that holds the contract.
#[derive(Debug, Clone, PartialEq)]
pub struct OptEvent {
    pub kind: String,
    /// The New York date of the event.
    pub date: String,
    /// The OCC symbol of the contract.
    pub symbol: String,
    /// The number of contracts (the size of the activity quantity).
    pub qty: i64,
}

/// The activity types of the option events (`GET /v2/account/activities`).
pub const OPTION_EVENT_TYPES: &str = "OPEXP,OPEXC,OPASN";
/// One page of the option events; a full page is an error (fail closed: more events than this program can have).
pub const MAX_EVENT_PAGE: usize = 100;

/// The option events of a reply. An event with no option symbol, no date or no whole quantity is an error: the ledger is then not known.
pub fn parse_option_events(v: &Value) -> Result<Vec<OptEvent>, String> {
    let list = v.as_array().ok_or("the option events: the reply is not a list")?;
    if list.len() >= MAX_EVENT_PAGE {
        return Err(format!("the option events: {} on one page (the page limit): they may be cut, so the ledger is not known", list.len()));
    }
    let mut out = vec![];
    for a in list {
        let kind = a["activity_type"].as_str().unwrap_or("").to_string();
        if !OPTION_EVENT_TYPES.split(',').any(|k| k == kind) {
            continue;
        }
        let bad = |what: &str| format!("the option event {kind}: {what} (the ledger is not known)");
        let symbol = a["symbol"].as_str().filter(|s| option::parse_occ(s).is_some()).ok_or_else(|| bad("no OCC symbol"))?.to_string();
        let date: String = a["date"].as_str().or(a["transaction_time"].as_str()).unwrap_or("").chars().take(10).collect();
        if crate::trading::calendar::parse_iso(&date).is_none() {
            return Err(bad("no date"));
        }
        let q = num(&a["qty"]).filter(|q| q.fract() == 0.0 && *q != 0.0).ok_or_else(|| bad("no whole quantity"))?;
        out.push(OptEvent { kind, date, symbol, qty: q.abs() as i64 });
    }
    Ok(out)
}

/// The option events of the whole history of the ledger (GET only).
pub fn read_option_events(get: &mut dyn FnMut(&str) -> Result<Value, String>) -> Result<Vec<OptEvent>, String> {
    let v = get(&format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={LEDGER_FROM}&direction=asc&page_size={MAX_EVENT_PAGE}")).map_err(|e| format!("the option events: {e}"))?;
    parse_option_events(&v)
}

/// The quantity of `symbol` that `sleeve` holds in `ledger` at the end of `date` (the date is in the id at 3..13: `fa-`, `ev-`, `aj-`).
fn held_at(ledger: &[LedgerOrder], sleeve: &str, symbol: &str, date: &str) -> i64 {
    ledger.iter().filter(|o| o.sleeve == sleeve && o.symbol == symbol && o.cid.get(3..13).is_some_and(|d| d <= date)).map(|o| o.side.sign() * o.filled_units).sum()
}

/// The ledger with the broker events and the adjustments, in date order (on one date the events first). An event goes to the one sleeve that holds
/// the contract at the end of its date: the contract leaves it, and an exercise of a call gives it 100 shares of the underlying for each contract.
/// An event of a contract that no sleeve holds is not ours (the reconcile then compares the broker total). Two sleeves that hold it is an error.
/// An adjustment must be at most the position of its sleeve at the end of its date: a larger one (it would make the sleeve short) or a negative one
/// is an error. Every error is fail closed.
pub fn build_ledger(orders: &[LedgerOrder], events: &[OptEvent], adjustments: &[Adjustment]) -> Result<Vec<LedgerOrder>, String> {
    enum Item<'a> {
        Ev(&'a OptEvent),
        Adj(&'a Adjustment),
    }
    let mut items: Vec<(&str, u8, Item)> = events.iter().map(|e| (e.date.as_str(), 0u8, Item::Ev(e))).chain(adjustments.iter().map(|a| (a.date.as_str(), 1u8, Item::Adj(a)))).collect();
    items.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut out = orders.to_vec();
    for (n, (_, _, item)) in items.into_iter().enumerate() {
        match item {
            Item::Ev(e) => {
                let holders: Vec<&'static str> = KNOWN_SLEEVES.iter().copied().filter(|sl| held_at(&out, sl, &e.symbol, &e.date) > 0).collect();
                let sleeve = match holders.as_slice() {
                    [] => continue,
                    [one] => *one,
                    _ => return Err(format!("the option event {} of {} {}: the sleeves {holders:?} all hold the contract, so its sleeve is not known (fail closed)", e.kind, e.date, e.symbol)),
                };
                let held = held_at(&out, sleeve, &e.symbol, &e.date);
                let qty = e.qty * UNITS_PER_SHARE;
                if qty > held {
                    return Err(format!("the option event {} of {} removes {} {} from sleeve {sleeve}, which holds {} (fail closed)", e.kind, e.date, e.qty, e.symbol, fmt_units(held)));
                }
                out.push(LedgerOrder { cid: format!("ev-{}-{}-{n}", e.date, e.kind), sleeve, symbol: e.symbol.clone(), side: Side::Sell, filled_units: qty });
                if e.kind == "OPEXC" {
                    if let Some(occ) = option::parse_occ(&e.symbol).filter(|o| o.call) {
                        out.push(LedgerOrder { cid: format!("ev-{}-{}-{n}-shares", e.date, e.kind), sleeve, symbol: occ.underlying, side: Side::Buy, filled_units: qty * option::MULTIPLIER });
                    }
                }
            }
            Item::Adj(a) => {
                let Some(sleeve) = KNOWN_SLEEVES.iter().copied().find(|s| *s == a.sleeve) else {
                    return Err(format!("{ADJUSTMENTS_FILE}: the sleeve {} of the adjustment of {} is not known (fail closed)", a.sleeve, a.date));
                };
                let held = held_at(&out, sleeve, &a.symbol, &a.date);
                let qty = a.qty * UNITS_PER_SHARE;
                if a.qty <= 0 || qty > held {
                    return Err(format!("{ADJUSTMENTS_FILE}: the adjustment of {} removes {} {} from sleeve {sleeve}, which holds {} at the end of that date: an adjustment only removes what the sleeve holds, it never makes a sleeve short (fail closed)", a.date, a.qty, a.symbol, fmt_units(held)));
                }
                out.push(LedgerOrder { cid: format!("aj-{}-{n}", a.date), sleeve, symbol: a.symbol.clone(), side: Side::Sell, filled_units: qty });
            }
        }
    }
    Ok(out)
}

/// One step of the P&L of a sleeve: a fill (with its cash), or a change of the position with no cash known (an adjustment: the close of its date
/// values it), or with a known cash (an expiry: 0; an exercise: the strike).
#[derive(Debug, Clone, PartialEq)]
pub struct PnlStep {
    pub date: String,
    /// UTC seconds (the order of the steps of one date); 0 when not known.
    pub t: i64,
    pub symbol: String,
    /// Signed quantity in units (`UNITS_PER_SHARE` a share): a buy is positive.
    pub qty: i64,
    /// Shares for each unit.
    pub mult: i64,
    /// The cash of the step, USD (a buy is negative). `None`: the quantity is valued at the last known price of the symbol.
    pub cash: Option<f64>,
    /// The price of a fill (it is the last known price of the symbol after the step).
    pub price: Option<f64>,
    /// `fill`, `event` or `adjustment`.
    pub kind: &'static str,
}

/// The P&L of a sleeve at the close of each date of `days` (sorted), from its steps and the daily closes `(symbol, date) -> close`. A held symbol
/// with no close on a date keeps its last known price (the last close or the last fill). Returns `(date, P&L)` for each date of `days` from the first
/// step, the cash of all the steps, the cash of the steps of `today` that are not fills, and the last known price of each symbol before `today`.
pub fn sleeve_pnl_path(steps: &[PnlStep], closes: &std::collections::BTreeMap<(String, String), f64>, days: &[String], today: &str) -> PnlPath {
    let mut steps: Vec<&PnlStep> = steps.iter().collect();
    steps.sort_by(|a, b| (a.date.as_str(), a.t).cmp(&(b.date.as_str(), b.t)));
    let (mut cash, mut other_today) = (0.0, 0.0);
    let (mut held, mut last) = (std::collections::BTreeMap::<String, (i64, i64)>::new(), std::collections::BTreeMap::<String, f64>::new());
    let mut i = 0;
    let mut out = vec![];
    let first = steps.first().map(|s| s.date.clone()).unwrap_or_else(|| "9999".into());
    let mut apply = |s: &PnlStep, cash: &mut f64, held: &mut std::collections::BTreeMap<String, (i64, i64)>, last: &mut std::collections::BTreeMap<String, f64>| {
        let c = s.cash.unwrap_or_else(|| {
            let p = closes.get(&(s.symbol.clone(), s.date.clone())).or(last.get(&s.symbol)).copied().unwrap_or(0.0);
            -(s.qty as f64 / UNITS_PER_SHARE as f64) * p * s.mult as f64
        });
        *cash += c;
        if s.kind != "fill" && s.date == today {
            other_today += c;
        }
        if let Some(p) = s.price {
            last.insert(s.symbol.clone(), p);
        }
        held.entry(s.symbol.clone()).or_insert((0, s.mult)).0 += s.qty;
    };
    for day in days.iter().filter(|d| d.as_str() >= first.as_str()) {
        while i < steps.len() && steps[i].date.as_str() <= day.as_str() {
            apply(steps[i], &mut cash, &mut held, &mut last);
            i += 1;
        }
        for sym in held.keys() {
            if let Some(c) = closes.get(&(sym.clone(), day.clone())) {
                last.insert(sym.clone(), *c);
            }
        }
        let value: f64 = held.iter().map(|(sym, (q, m))| *q as f64 / UNITS_PER_SHARE as f64 * last.get(sym).copied().unwrap_or(0.0) * *m as f64).sum();
        out.push((day.clone(), cash + value));
    }
    // The prices before today (the steps of earlier dates that no day of `days` took are taken first).
    while i < steps.len() && steps[i].date.as_str() < today {
        apply(steps[i], &mut cash, &mut held, &mut last);
        i += 1;
    }
    let before = last.clone();
    while i < steps.len() {
        apply(steps[i], &mut cash, &mut held, &mut last);
        i += 1;
    }
    (out, cash, other_today, before)
}

/// `(P&L at each daily close, cash of all steps, cash of today's steps that are not fills, last price of each symbol before today)`.
pub type PnlPath = (Vec<(String, f64)>, f64, f64, std::collections::BTreeMap<String, f64>);

/// The daily closes of symbols: `(symbols, first date, last date)` in, `(symbol, date, close)` out. The real one reads the data host (stock and
/// option daily bars); a test gives its own.
pub type DailyCloses = Box<dyn FnMut(&[String], &str, &str) -> Result<Vec<(String, String, f64)>, String>>;

/// One position of the account, with the prices that the start needs.
#[derive(Debug, Clone, PartialEq)]
pub struct AcctPos {
    pub symbol: String,
    /// The quantity in units (`UNITS_PER_SHARE` a share).
    pub units: i64,
    pub avg_entry: Option<f64>,
    pub last_day_price: Option<f64>,
    pub current_price: Option<f64>,
}

/// Every position of `GET /v2/positions`. A position that is not a whole number is an error.
pub fn parse_all_positions(v: &Value) -> Result<Vec<AcctPos>, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let mut out = vec![];
    for p in list {
        let sym = p["symbol"].as_str().ok_or("a position has no symbol")?;
        let units = units_of(&p["qty"]).map_err(|e| format!("the position of {sym}: {e}"))?;
        let price = |k: &str| num(&p[k]).filter(|x| *x > 0.0);
        out.push(AcctPos { symbol: sym.to_string(), units, avg_entry: price("avg_entry_price"), last_day_price: price("lastday_price"), current_price: price("current_price") });
    }
    Ok(out)
}

/// All reads of the start of a sleeve after the account check (GET only): the positions, the whole order history (the ledger of every known sleeve
/// and the reconcile with the broker total), this sleeve's position and orders, the open orders, and for an option run the exercise notices.
/// `underlying` is the symbol of the run; an option run holds options of it, found by the option symbol.
pub fn read_sleeve_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, sleeve: &str, underlying: &str, strategy: &str, option_run: bool, now_secs: i64, adjustments: &[Adjustment]) -> Result<(BrokerState, OptExtra), String> {
    let date = crate::market::alpaca::ny_day(now_secs).0;
    let (history, history_points) = history_peak(get)?;
    let pos_reply = get("/v2/positions").map_err(|e| format!("positions: {e}"))?;
    let (_, gross) = parse_positions(&pos_reply, "").map_err(|e| format!("positions: {e}"))?;
    let acct_pos = parse_all_positions(&pos_reply).map_err(|e| format!("positions: {e}"))?;
    let all = follow_replace_chains(read_order_history(get, LEDGER_FROM)?)?;
    let replaced: HashSet<&str> = all.iter().filter_map(|o| o["replaces"].as_str().filter(|p| !p.is_empty())).collect();
    let chain_orders: Vec<Value> = all.iter().filter(|o| o["replaces"].as_str().is_some_and(|p| !p.is_empty()) || o["id"].as_str().is_some_and(|id| replaced.contains(id))).cloned().collect();
    // The ledger: the orders of the known sleeves, the option events of the broker (expiry, exercise, assignment) and the adjustments of the file.
    let events = read_option_events(get)?;
    let ledger = build_ledger(&ledger_orders(&all)?, &events, adjustments)?;
    reconcile(&acct_pos.iter().map(|p| (p.symbol.clone(), p.units)).collect::<Vec<_>>(), &ledger)?;
    let led = ledger_positions(&ledger);
    let (tag, mult) = if option_run { (option_tag(underlying), option::MULTIPLIER) } else { (underlying.to_string(), 1) };
    let ok = |s: &str| if option_run { option::is_option_of(s, underlying) } else { s == underlying };
    // This sleeve's position: by the symbol (step A), or by the option symbol (step B: at most one).
    let own_rest: Vec<(String, i64)> = led.iter().filter(|(sym, _)| !ok(sym)).filter_map(|(sym, m)| m.get(sleeve).filter(|q| **q != 0).map(|q| (sym.clone(), *q))).collect();
    let own_all: Vec<(String, i64)> = led.iter().filter_map(|(sym, m)| m.get(sleeve).map(|q| (sym.clone(), *q))).collect();
    let own_gross = sleeve_gross(&pos_reply, &own_all).map_err(|e| format!("the gross exposure of sleeve {sleeve}: {e}"))?;
    // This run trades whole shares (or contracts): its own entries are converted from units; a fraction is an error (fail closed).
    let mine: Vec<(String, i64)> = led.iter().filter(|(sym, _)| ok(sym)).filter_map(|(sym, m)| m.get(sleeve).filter(|q| **q != 0).map(|q| whole_shares(*q, &format!("the ledger of sleeve {sleeve} in {sym}")).map(|w| (sym.clone(), w)))).collect::<Result<_, _>>()?;
    if mine.len() > 1 {
        return Err(format!("the ledger of sleeve {sleeve} holds {} option positions: position not ours: tell the Head of Staff (control 6 a allows one)", mine.len()));
    }
    let (held_symbol, qty) = mine.first().cloned().unwrap_or((underlying.to_string(), 0));
    let ap = acct_pos.iter().find(|p| p.symbol == held_symbol);
    let held = HeldPosition { qty, avg_entry: ap.and_then(|p| p.avg_entry), last_day_price: ap.and_then(|p| p.last_day_price) };
    let mark_price = ap.and_then(|p| p.current_price.or(p.last_day_price).or(p.avg_entry));
    // The orders of the sleeve: of its instrument, and (the option sleeve) a person's close of the shares that an exercise left (`fa algo close`).
    let own = parse_order_list(&all, sleeve, strategy, &tag, &|s: &str| sleeve_symbol_ok(option_run, underlying, s), mult, None).map_err(|e| format!("our orders: {e}"))?;
    let today: Vec<DayOrder> = own.iter().filter(|o| o.client_order_id.starts_with(&format!("fa-{date}-"))).cloned().collect();
    // The entries of this sleeve that are not orders: the broker events (`ev-`) and the adjustments (`aj-`).
    let synthetic: Vec<&LedgerOrder> = ledger.iter().filter(|o| o.sleeve == sleeve && !o.cid.starts_with("fa-")).collect();
    let synth_whole = |o: &LedgerOrder| whole_shares(o.side.sign() * o.filled_units, &format!("the ledger entry {}", o.cid));
    let ours_net = net_filled(&own.iter().filter(|o| o.symbol == held_symbol).cloned().collect::<Vec<_>>()) + synthetic.iter().filter(|o| o.symbol == held_symbol).map(|o| synth_whole(o)).sum::<Result<i64, String>>()?;
    let other_today_qty = synthetic.iter().filter(|o| ok(&o.symbol) && o.cid.get(3..13) == Some(date.as_str())).map(|o| synth_whole(o)).sum::<Result<i64, String>>()?;
    let all_ids = own.iter().map(|o| o.client_order_id.clone()).collect();
    let own_cash_all = own.iter().map(DayOrder::cash_flow).sum();
    let mut steps: Vec<PnlStep> = own
        .iter()
        .filter(|o| o.filled_qty > 0)
        .map(|o| PnlStep { date: o.client_order_id.get(3..13).unwrap_or("").to_string(), t: o.submitted_ms.unwrap_or(0) / 1000, symbol: o.symbol.clone(), qty: o.side.sign() * o.filled_qty * UNITS_PER_SHARE, mult: o.mult, cash: Some(o.cash_flow()), price: Some(o.filled_avg), kind: "fill" })
        .collect();
    for o in &synthetic {
        let d = o.cid.get(3..13).unwrap_or("").to_string();
        let shares = synth_whole(o)?;
        let qty = shares * UNITS_PER_SHARE;
        let step = if o.cid.starts_with("aj-") {
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: order_mult(&o.symbol), cash: None, price: None, kind: "adjustment" }
        } else if o.cid.ends_with("-shares") {
            // An exercise: the shares are bought at the strike.
            let strike = ledger.iter().filter(|x| x.cid == o.cid.trim_end_matches("-shares")).find_map(|x| option::parse_occ(&x.symbol)).map_or(0.0, |x| x.strike);
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: 1, cash: Some(-(shares as f64) * strike), price: Some(strike), kind: "event" }
        } else {
            // The contract leaves the sleeve with no cash (an expiry; an exercise pays the strike in its share step).
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: order_mult(&o.symbol), cash: Some(0.0), price: None, kind: "event" }
        };
        steps.push(step);
    }
    // The open orders: this sleeve's own refuse the start (an earlier firing's order); another known sleeve's are expected; no known prefix stops.
    let open = get(&format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}")).map_err(|e| format!("open orders: {e}"))?;
    let open_list = open.as_array().ok_or("open orders: the reply is not a list")?;
    if open_list.len() >= MAX_ORDER_LIST {
        return Err("open orders: the list is full, so it may be cut".into());
    }
    let mut open_orders = 0;
    let mut foreign_open = 0;
    for o in open_list.iter().filter(|o| o["symbol"].as_str().is_some_and(|s| s == underlying || option::is_option_of(s, underlying))) {
        match o["client_order_id"].as_str().and_then(known_sleeve_of) {
            Some(sl) if sl == sleeve => open_orders += 1,
            Some(_) => {}
            None => foreign_open += 1,
        }
    }
    // The notices of the last 7 days (control 6 e): an expiry, an exercise or an assignment (the option events from 7 days before today).
    let week = ny_midnight(now_secs - 7 * 86_400);
    let recent: Vec<String> = events.iter().filter(|e| e.date.as_str() >= week.get(..10).unwrap_or("")).map(|e| format!("{} {} {} x{}", e.kind, e.date, e.symbol, e.qty)).collect();
    let notices = if option_run { recent.len() } else { 0 };
    let notice_list = if option_run { recent } else { vec![] };
    // The shares of the underlying in this sleeve's ledger (an exercise of a call gives them to the option sleeve).
    let underlying_held = if option_run { whole_shares(led.get(underlying).and_then(|m| m.get(sleeve)).copied().unwrap_or(0), &format!("the ledger of sleeve {sleeve} in {underlying}"))? } else { 0 };
    let underlying_value = underlying_held as f64 * acct_pos.iter().find(|p| p.symbol == underlying).and_then(|p| p.current_price.or(p.last_day_price).or(p.avg_entry)).unwrap_or(0.0);
    let positions = if option_run && qty != 0 { vec![OptPos { symbol: held_symbol.clone(), qty, avg_entry: held.avg_entry, last_day_price: held.last_day_price }] } else { vec![] };
    Ok((BrokerState { held, gross, own_gross, own_rest, today, ours_net_all: Some(ours_net), all_ids, history_peak: history, history_points, open_orders, foreign_open, own_cash_all, mark_price, steps, other_today_qty, chain_orders }, OptExtra { positions, notices, notice_list, underlying_held, underlying_value }))
}

/// The start state of the stock sleeve spy-a (step A).
/// The symbols of the orders of a sleeve: the stock of the stock sleeve; the options of the underlying for the option sleeve, and the underlying
/// itself (only `fa algo close` sells it there: the shares that an exercise left).
pub fn sleeve_symbol_ok(option_run: bool, underlying: &str, s: &str) -> bool {
    s == underlying || (option_run && option::is_option_of(s, underlying))
}

pub fn read_broker_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, symbol: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<BrokerState, String> {
    read_sleeve_state(get, SLEEVE_STOCK, symbol, strategy, false, now_secs, adjustments).map(|(s, _)| s)
}

// ---------------------------------------------------------------- step B: the option state at the broker (read only)

/// The symbol part of our client ids for option orders: `fa-<date>-demo-SPYOPT-0001`. It differs from the stock id, so that a stock order of
/// step A and an option order of step B never look alike.
pub fn option_tag(underlying: &str) -> String {
    format!("{underlying}OPT")
}

/// One option position in `GET /v2/positions`.
#[derive(Debug, Clone, PartialEq)]
pub struct OptPos {
    pub symbol: String,
    pub qty: i64,
    pub avg_entry: Option<f64>,
    pub last_day_price: Option<f64>,
}

/// The option positions of the account (asset class `us_option`, or a symbol in the OCC form). A position that is not a whole number is an error.
pub fn parse_option_positions(v: &Value) -> Result<Vec<OptPos>, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let mut out = vec![];
    for p in list {
        let Some(sym) = p["symbol"].as_str() else { continue };
        if p["asset_class"].as_str() != Some("us_option") && option::parse_occ(sym).is_none() {
            continue;
        }
        let q = num(&p["qty"]).ok_or("an option position has no readable quantity")?;
        if q.fract() != 0.0 {
            return Err("a fractional option position is not handled".into());
        }
        if q != 0.0 {
            out.push(OptPos { symbol: sym.to_string(), qty: q as i64, avg_entry: num(&p["avg_entry_price"]).filter(|x| *x > 0.0), last_day_price: num(&p["lastday_price"]).filter(|x| *x > 0.0) });
        }
    }
    Ok(out)
}

/// What the start of a step B run reads besides `BrokerState`.
#[derive(Debug, Clone)]
pub struct OptExtra {
    /// The notices of the last 7 days, named (`OPEXC 2026-10-12 SPY261012C00700000 x1`).
    pub notice_list: Vec<String>,
    /// The option sleeve's shares of the underlying in its ledger (from an exercise): a person may close them with `fa algo close`.
    pub underlying_held: i64,
    /// Their value at the broker mark (part of the sleeve P&L).
    pub underlying_value: f64,
    /// The option position of this sleeve's ledger (at most one).
    pub positions: Vec<OptPos>,
    /// Exercise and assignment notices of the last 7 days (control 6 e): any one is a stop.
    pub notices: usize,
}


/// The account equity history (the period of the report, so that the equity of the first fill of a sleeve is in it): its peak and its points.
fn history_peak(get: &mut dyn FnMut(&str) -> Result<Value, String>) -> Result<(f64, Vec<(String, f64)>), String> {
    let v = get(&format!("/v2/account/portfolio/history?period={REPORT_HISTORY_PERIOD}&timeframe=1D")).map_err(|e| format!("sleeve peak (portfolio history): {e}"))?;
    Ok((parse_history_peak(&v).map_err(|e| format!("sleeve peak (portfolio history): {e}"))?, parse_history_points(&v)))
}

/// The start state of the option sleeve spy-opt-b (step B).
pub fn read_option_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, underlying: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<(BrokerState, OptExtra), String> {
    read_sleeve_state(get, SLEEVE_OPTION, underlying, strategy, true, now_secs, adjustments)
}

/// The lines of a dry run for a cloud order task: the state at the broker, read with GET only, in summary form (no account number).
/// Nothing is written and no order request is possible: the transport is wrapped so that it sends GET only.
pub fn dry_state_report(t: &mut dyn Transport, symbol: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<Vec<String>, String> {
    let mut get = |path: &str| -> Result<Value, String> {
        let url = paper_url(path)?;
        let r = t.send(Method::Get, &url, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let acct = get("/v2/account").and_then(|v| parse_paper_account(&v)).map_err(|e| format!("account check failed (paper: no): {e}"))?;
    let s = match read_broker_state(&mut get, symbol, strategy, now_secs, adjustments) {
        Ok(s) => s,
        Err(e) if e.contains("position not ours") => {
            return Ok(vec!["state at the broker (read only, GET requests on the paper host):".to_string(), format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash), format!("  {symbol} position: NOT OURS: a --send run would refuse: {e}")]);
        }
        Err(e) => return Err(e),
    };
    let net_today = net_filled(&s.today);
    let ours = match (s.held.qty, s.ours_net_all) {
        (0, _) => "flat".to_string(),
        (q, Some(n)) => match check_position_is_ours(q, n, symbol) {
            Ok(()) => format!("{q} share(s), ours (equal to the net fills of our orders)"),
            Err(_) => format!("{q} share(s), NOT OURS (our orders net {n}): a --send run would refuse: position not ours: tell the Head of Staff"),
        },
        (q, None) => format!("{q} share(s)"),
    };
    let peak = s.history_peak.max(acct.equity);
    let stop = if acct.equity <= peak * (1.0 - LIMITS.sleeve_stop_pct / 100.0) { "BELOW the sleeve stop: a --send run would refuse" } else { "above the sleeve stop" };
    Ok(vec![
        "state at the broker (read only, GET requests on the paper host):".to_string(),
        format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash),
        format!("  {symbol} position: {ours}; gross exposure {:.2} USD", s.gross),
        format!("  our orders of today at the broker: {} (net filled {net_today}, largest counter {}), open orders of this sleeve: {}, with no known sleeve: {}", s.today.len(), s.today.iter().filter_map(|o| o.counter).max().unwrap_or(0), s.open_orders, s.foreign_open),
        format!("  sleeve peak {peak:.2} USD (largest equity of the 1-month daily history {:.2} USD), equity is {stop}", s.history_peak),
    ])
}

/// The same for a step B run: the option positions, our option orders of today, the notices (GET only).
pub fn dry_option_state_report(t: &mut dyn Transport, underlying: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<Vec<String>, String> {
    let mut get = |path: &str| -> Result<Value, String> {
        let url = paper_url(path)?;
        let r = t.send(Method::Get, &url, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let acct = get("/v2/account").and_then(|v| parse_paper_account(&v)).map_err(|e| format!("account check failed (paper: no): {e}"))?;
    let (s, x) = match read_option_state(&mut get, underlying, strategy, now_secs, adjustments) {
        Ok(v) => v,
        Err(e) if e.contains("position not ours") => {
            return Ok(vec!["state at the broker (read only, GET requests on the paper host), step B:".to_string(), format!("  option position: NOT OURS: a --send run would refuse: {e}")]);
        }
        Err(e) => return Err(e),
    };
    let held = match x.positions.first() {
        None => "no option position".to_string(),
        Some(p) => match check_position_is_ours(p.qty, s.ours_net_all.unwrap_or(0), &p.symbol) {
            Ok(()) => format!("{} x {}, ours (equal to the net fills of our orders)", p.qty, p.symbol),
            Err(_) => format!("{} x {}, NOT OURS: a --send run would refuse", p.qty, p.symbol),
        },
    };
    Ok(vec![
        "state at the broker (read only, GET requests on the paper host), step B:".to_string(),
        format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash),
        format!("  option position: {held}; gross exposure {:.2} USD", s.gross),
        format!("  our option orders of today: {}, open orders of this sleeve: {}, open orders with no known sleeve: {}, expiry, exercise or assignment notices of 7 days: {}", s.today.len(), s.open_orders, s.foreign_open, x.notices),
    ])
}

/// A transport that sends GET only. A dry run that reads the state uses it: a POST or a DELETE is an error before it leaves.
pub struct GetOnly(pub Box<dyn Transport>);

impl Transport for GetOnly {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
        if method != Method::Get {
            return Err(format!("refused: a read-only transport sends GET only, not {}", method.name()));
        }
        self.0.send(method, url, body)
    }
}

/// The name of this machine, for the run log. No shell command: the environment, else the kernel file.
pub fn host_name() -> String {
    for var in ["HOSTNAME", "COMPUTERNAME"] {
        if let Ok(v) = std::env::var(var) {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    for f in ["/proc/sys/kernel/hostname", "/etc/hostname"] {
        if let Ok(t) = std::fs::read_to_string(f) {
            if !t.trim().is_empty() {
                return t.trim().to_string();
            }
        }
    }
    "unknown".into()
}

fn order_view(v: &Value) -> Value {
    let keep = ["id", "client_order_id", "status", "symbol", "side", "qty", "type", "time_in_force", "limit_price", "filled_qty", "filled_avg_price", "created_at", "submitted_at", "filled_at", "updated_at", "canceled_at", "expired_at", "failed_at"];
    let mut m = serde_json::Map::new();
    for k in keep {
        m.insert(k.to_string(), v[k].clone());
    }
    Value::Object(m)
}

fn is_terminal(status: &str) -> bool {
    matches!(status, "filled" | "canceled" | "expired" | "rejected" | "done_for_day" | "replaced" | "stopped")
}

fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

// ---------------------------------------------------------------- the hook

struct Tracked {
    decision_id: Option<usize>,
    client_order_id: String,
    /// The symbol of the order: the stock, or the option contract.
    symbol: String,
    /// Shares for each unit of quantity: 1, or 100 for an option contract.
    mult: i64,
    side: Side,
    qty: i64,
    limit: f64,
    bid: f64,
    ask: f64,
    decision_ms: i64,
    request: Value,
    broker_id: Option<String>,
    broker: Option<Value>,
    status: String,
    filled_qty: i64,
    filled_avg: f64,
    refused: Vec<String>,
    dry: bool,
    sim: Option<Value>,
    sent_ms: i64,
    cancel_sent: bool,
    written: bool,
    /// The comparison with the simulator fill is done (`paper_sync` written when they differ).
    synced: bool,
    /// A working order (the program close of 6 e): no cancel after `ORDER_TTL_MS`; its limit follows the bid at most every `REPRICE_EVERY_MS`.
    working: bool,
    last_reprice_ms: i64,
    /// The deterministic client id of the first program close of a day (control 6 e, two processes): see `fixed_close_id`. Taken by `submit`.
    fixed_id: Option<String>,
}

impl Tracked {
    fn open(&self) -> bool {
        !self.dry && self.refused.is_empty() && self.broker_id.is_some() && !is_terminal(&self.status)
    }
    fn done(&self) -> bool {
        self.dry || !self.refused.is_empty() || is_terminal(&self.status) || self.broker_id.is_none()
    }
}

/// The contract of one option decision, with the indicative quote that the checks used.
struct Chosen {
    symbol: String,
    expiry: String,
    strike: f64,
    bid: f64,
    ask: f64,
    limit: f64,
    oi: f64,
    oi_source: &'static str,
    days: i32,
    age_secs: i64,
    /// The strikes tried before this one and why each failed (the debit cap of 6 b, the quote tests of 6 c), nearest first;
    /// journaled with the chosen contract (Quality, 2026-12-02: the JOURNAL shows the candidates tried and the one chosen).
    tried: Vec<String>,
}

pub struct PaperHook {
    tr: Option<Box<dyn Transport>>,
    secrets: Vec<String>,
    symbol: String,
    strategy: String,
    stop_file: PathBuf,
    journal: Box<dyn Write>,
    seen_ids: HashSet<String>,
    counter: usize,
    sent_ms: VecDeque<i64>,
    orders_today: usize,
    budget: Budget,
    facts: Facts,
    tracked: Vec<Tracked>,
    now_ms: i64,
    api_errors: usize,
    stopped: bool,
    /// The scope of a stop that holds for the day (the sleeve, or `account`): `stop` writes its marker (control 4, item 2).
    stop_scope: Option<String>,
    /// True after `start` completed. Before that the hook cancels nothing: the open orders may be the person's own.
    started: bool,
    failed: Option<String>,
    broker_pos: i64,
    /// This sleeve's ledger at the start outside `broker_pos` (`BrokerState::own_rest`). `None`: the ledger is not read.
    own_rest: Option<Vec<(String, i64)>>,
    cash_flow: f64,
    last_mid: f64,
    day_loss_limit: f64,
    last_poll_ms: i64,
    /// A second kill file: the committed `trading/algo/KILL` of the repo checkout (a cloud order task).
    kill_file: Option<PathBuf>,
    /// The client ids that this process knows at the broker today: those at the start and those that it sent.
    known_ids: HashSet<String>,
    /// The position that the run continues at its start (`qty`, entry price): the engine starts with it. `None`: the run starts flat.
    start_position: Option<(i64, f64)>,
    pub paper_check: String,
    /// Step A: `Stock`. Step B: `Option` (a long SPY call), with `opt`.
    instrument: Instrument,
    opt: Option<OptRun>,
    /// The sleeve in the client id (`fa-<date>-<sleeve>-<strategy>-<tag>-NNNN`). `None`: the old id of step A.
    sleeve: Option<String>,
    /// The fills of the journal: `client id -> (option order, cash, filled quantity, average price)`.
    /// Stock orders and option orders are not mixed (a sleeve has its own journal, but an old shared file can hold both).
    prior_cash: std::collections::BTreeMap<String, (bool, f64, f64, f64)>,
    /// The last day of the order task (`YYYY-MM-DD`). Step B refuses an entry whose expiry is after it. `None`: not known (a real entry is refused).
    task_end: Option<String>,
    /// The clock of the option reads, UTC seconds. A test gives its own.
    clock: Box<dyn Fn() -> i64>,
    /// The close of today from the market calendar (seconds after New York midnight): 16:00, or earlier on an early-close day. `None` before the start
    /// and in a dry run (the full session is assumed).
    day_close: Option<i64>,
    /// The task asks the program to close our position between the no-new time and the latest time.
    flat_at_close: bool,
    last_flat_try_ms: i64,
    /// The differences with the simulator that the engine has not taken yet.
    syncs: Vec<super::engine::BrokerSync>,
    /// The sleeve P&L of the whole history is `day_pnl() + sleeve_pnl_offset` (the cash flows of the earlier days and the carried position).
    sleeve_pnl_offset: f64,
    /// The peak of the sleeve P&L (0 at least, the local file, and each loop).
    sleeve_pnl_peak: f64,
    /// The sleeve stop: a fall of this many USD from the peak of the sleeve P&L (10% of the sleeve capital). Infinite before the start.
    sleeve_stop_usd: f64,
    /// The last read of the account for the account daily loss stop (ms).
    last_account_read_ms: i64,
    /// ONE basis of the sleeve stops (S3 gate): the start capital of the first-fill day, the value at the previous close, and the numbers of the start.
    start_capital: f64,
    prev_close_value: f64,
    stop_numbers: Option<StopNumbers>,
    /// The last try of the program close of 6 e (ms).
    last_expiry_close_try_ms: i64,
    /// The adjustments of `trading/algo/adjustments.toml` (read from origin/main by the caller).
    adjustments: Vec<Adjustment>,
    /// The daily closes for the peak of the sleeve P&L (rebuilt at each start from the broker history).
    closes: Option<DailyCloses>,
    /// `fa algo close`: a close by a person (one sell of the sleeve's own position).
    close: Option<CloseRun>,
    /// The local file of the peak of the sleeve P&L (set at the start; written at the start, when the peak rises, and at the finish).
    sleeve_peak_file: Option<PathBuf>,
    peak_written: f64,
    /// `fa algo run --close-only`: this run only sells the held call to close (control 6 e). `submit` refuses every order that is not a sell of an
    /// option contract, so it can never open or add.
    close_only: bool,
    /// True while the program close of 6 e is sending its order: a sell of the same sleeve that another process made is then a wait, not a stop.
    closing_by_program: bool,
}

/// The state of `fa algo close`.
struct CloseRun {
    /// The close may run while a kill file exists (`--after-kill`; the journal records it).
    after_kill: bool,
    /// A dry run: the reads and the checks, no order request.
    dry: bool,
    /// The order of this close is the one closing order above the cap of the day.
    cap: bool,
    /// The broker has a closing order above the cap of today for this sleeve already: a second one is refused.
    cap_used: bool,
    /// The option sleeve: the notices of the last 7 days (named in the journal line of the order), and the shares of the underlying in its ledger
    /// (from an exercise), which the close sells when the sleeve holds no call.
    notices: Vec<String>,
    shares: i64,
}

/// The end of a close-only run (`fa algo run --close-only`).
#[derive(Debug, Clone, PartialEq)]
pub enum CloseOnlyEnd {
    /// The sleeve holds no option: the run ends at once (exit 0, no request for an order).
    NoOption(String),
    /// The sleeve holds a call and its close window is not open yet (exit 0).
    NotDue(String),
    Filled(String),
    NotFilled(String),
    Refused(String),
}

impl CloseOnlyEnd {
    /// The last line of the run.
    pub fn line(&self) -> String {
        match self {
            CloseOnlyEnd::NoOption(t) | CloseOnlyEnd::NotDue(t) => t.clone(),
            CloseOnlyEnd::Filled(t) => format!("CLOSE FILLED: {t}"),
            CloseOnlyEnd::NotFilled(t) => format!("CLOSE NOT FILLED: {t}"),
            CloseOnlyEnd::Refused(t) => format!("CLOSE REFUSED: {t}"),
        }
    }

    /// The exit code: 0 for nothing to do and for a fill; 1 for a close that did not fill or was refused.
    pub fn code(&self) -> i32 {
        match self {
            CloseOnlyEnd::NoOption(_) | CloseOnlyEnd::NotDue(_) | CloseOnlyEnd::Filled(_) => 0,
            CloseOnlyEnd::NotFilled(_) | CloseOnlyEnd::Refused(_) => 1,
        }
    }
}

/// A refusal of a client id that the broker already knows (HTTP 422 or 409).
fn is_duplicate_refusal(e: &str) -> bool {
    e.starts_with("HTTP 422") || e.starts_with("HTTP 409")
}

/// The limit of a working order (the program close of 6 e) follows the bid at most this often (ms).
pub const REPRICE_EVERY_MS: i64 = 300_000;

/// The default source of the daily closes: none (a start whose sleeve has fills then refuses: the peak cannot be rebuilt). The tests have one that
/// gives no close (the last fill price values a position).
#[cfg(not(test))]
fn default_closes() -> Option<DailyCloses> {
    None
}
#[cfg(test)]
fn default_closes() -> Option<DailyCloses> {
    Some(Box::new(|_: &[String], _: &str, _: &str| Ok(vec![])))
}

/// The state of a step B run.
struct OptRun {
    feed: Box<dyn OptionFeed>,
    /// The contract that the run holds or chose last: symbol and expiry.
    contract: Option<(String, String)>,
    /// The bid of the held contract at the last loop, zero with no bid (control 6 e: the mark of the daily stop).
    mark: f64,
    last_position_read_ms: i64,
    last_notice_read_ms: i64,
    previewed: bool,
    /// The market calendar of the paper host (`GET /v2/calendar`): holidays and early closes.
    calendar: Option<option::MarketCalendar>,
    /// The time (ms) of the last failed read of the calendar: it is not asked again for 5 minutes.
    calendar_failed_ms: Option<i64>,
    /// Failed reads of the option feed in a row (counted with the API errors: `MAX_API_ERRORS` end the run).
    feed_errors: usize,
}

/// Step B reads the account positions and the exercise notices at these intervals (ms), inside the request budget.
pub const OPTION_POSITION_EVERY_MS: i64 = 10_000;
pub const OPTION_NOTICE_EVERY_MS: i64 = 300_000;

impl PaperHook {
    /// `prior` is the text of the order journal of the day (a restart): its ids are never sent again, and its orders count.
    pub fn new(mode: Mode, symbol: &str, strategy: &str, stop_file: PathBuf, journal: Box<dyn Write>, prior: &str, budget: usize) -> PaperHook {
        let (tr, secrets) = match mode {
            Mode::DryRun => (None, vec![]),
            Mode::Send(t, s) => (Some(t), s),
        };
        let (mut seen, mut counter, mut today, mut sent) = (HashSet::new(), 0usize, 0usize, VecDeque::new());
        for l in prior.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if let Some(id) = v["client_order_id"].as_str() {
                seen.insert(id.to_string());
            }
            if v["kind"] == "paper_intent" {
                counter += 1;
                if v["dry_run"] == false {
                    today += 1;
                    if let Some(t) = v["t_ms"].as_i64() {
                        sent.push_back(t);
                    }
                }
            }
            // A cancel counts as an order (control 6): each cancel line of a real run is one.
            if v["kind"] == "paper_cancel" && v["dry_run"] != true {
                today += 1;
                if let Some(t) = v["t_ms"].as_i64() {
                    sent.push_back(t);
                }
            }
        }
        // A restart keeps the P&L of the day: the fills of the journal are the first cash flow. An option contract is 100 shares.
        let mut prior_cash: std::collections::BTreeMap<String, (bool, f64, f64, f64)> = std::collections::BTreeMap::new();
        for l in prior.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if v["kind"] == "paper_order" || v["kind"] == "paper_status" {
                let (Some(cid), Some(fq), Some(avg)) = (v["client_order_id"].as_str(), num(&v["broker"]["filled_qty"]), num(&v["broker"]["filled_avg_price"])) else { continue };
                let sign = if v["broker"]["side"] == "buy" { 1.0 } else { -1.0 };
                let symbol = v["broker"]["symbol"].as_str().unwrap_or("");
                prior_cash.insert(cid.to_string(), (option::parse_occ(symbol).is_some(), -sign * fq * avg * order_mult(symbol) as f64, fq, avg));
            }
        }
        let prior_cash_flow: f64 = prior_cash.values().filter(|x| !x.0).map(|x| x.1).sum();
        PaperHook {
            tr,
            secrets,
            symbol: symbol.to_string(),
            strategy: strategy.to_string(),
            stop_file,
            journal,
            seen_ids: seen,
            counter,
            sent_ms: sent,
            orders_today: today,
            budget: Budget::new(budget),
            facts: Facts::default(),
            tracked: vec![],
            now_ms: 0,
            api_errors: 0,
            stopped: false,
            stop_scope: None,
            started: false,
            failed: None,
            broker_pos: 0,
            own_rest: None,
            cash_flow: prior_cash_flow,
            last_mid: 0.0,
            day_loss_limit: f64::INFINITY,
            last_poll_ms: 0,
            kill_file: None,
            known_ids: HashSet::new(),
            start_position: None,
            paper_check: "not checked (dry run)".into(),
            instrument: Instrument::Stock,
            opt: None,
            sleeve: None,
            prior_cash,
            task_end: None,
            clock: Box::new(crate::market::alpaca::now_utc),
            day_close: None,
            flat_at_close: false,
            last_flat_try_ms: 0,
            syncs: vec![],
            sleeve_pnl_offset: 0.0,
            sleeve_pnl_peak: 0.0,
            sleeve_stop_usd: f64::INFINITY,
            last_account_read_ms: 0,
            start_capital: 0.0,
            prev_close_value: 0.0,
            stop_numbers: None,
            last_expiry_close_try_ms: 0,
            adjustments: vec![],
            closes: default_closes(),
            close: None,
            sleeve_peak_file: None,
            peak_written: f64::NEG_INFINITY,
            close_only: false,
            closing_by_program: false,
        }
    }

    /// The adjustments of the ledger (read from origin/main by the caller).
    pub fn with_adjustments(mut self, a: Vec<Adjustment>) -> Self {
        self.adjustments = a;
        self
    }

    /// The source of the daily closes (the data host) for the peak of the sleeve P&L.
    pub fn with_closes(mut self, c: DailyCloses) -> Self {
        self.closes = Some(c);
        self
    }

    /// No source of the daily closes (the production default of `PaperHook::new`): a start whose sleeve has fills refuses.
    pub fn with_no_closes(mut self) -> Self {
        self.closes = None;
        self
    }

    /// `fa algo close`: this hook makes one sell of the sleeve's own position. `after_kill`: it may run while a kill file exists. `dry`: it reads and
    /// checks, and sends no order.
    pub fn with_close(mut self, after_kill: bool, dry: bool) -> Self {
        self.close = Some(CloseRun { after_kill, dry, cap: false, cap_used: false, notices: vec![], shares: 0 });
        self
    }

    /// `fa algo run --close-only`: a run that only sells the held call to close, inside the close window of control 6 e. It never sends an order that
    /// opens or adds (`submit` refuses it), and it needs the option feed (`with_options`).
    pub fn with_close_only(mut self) -> Self {
        self.close_only = true;
        self
    }

    /// The task closes our position at the end of the session (`flat_at_close`).
    pub fn with_flat_at_close(mut self, on: bool) -> Self {
        self.flat_at_close = on;
        self
    }

    /// The window of today: the times move with the close of an early-close day.
    fn window(&self) -> Window {
        window_for(self.day_close.unwrap_or(16 * 3600))
    }

    /// The last day of the order task: step B refuses an entry whose expiry is after it.
    pub fn with_task_end(mut self, end: Option<String>) -> Self {
        self.task_end = end;
        self
    }

    /// A clock for the option reads (UTC seconds). The real one is the system clock.
    #[cfg(test)]
    fn with_clock(mut self, clock: Box<dyn Fn() -> i64>) -> Self {
        self.clock = clock;
        self
    }

    /// The capital share of the sleeve (percent of the account).
    fn sleeve_share(&self) -> f64 {
        self.sleeve.as_deref().and_then(sleeve_share_pct).unwrap_or(if self.is_option() { SLEEVE_OPTION_SHARE_PCT } else { SLEEVE_STOCK_SHARE_PCT })
    }

    /// The stop numbers of the start (`sleeve_stop_numbers`).
    pub fn stop_numbers(&self) -> Option<&StopNumbers> {
        self.stop_numbers.as_ref()
    }

    /// The capital of every percent limit: the capital share of the sleeve times the account equity.
    fn sleeve_capital(&self, equity: f64) -> f64 {
        let share = self.sleeve.as_deref().and_then(sleeve_share_pct).unwrap_or(if self.is_option() { SLEEVE_OPTION_SHARE_PCT } else { SLEEVE_STOCK_SHARE_PCT });
        equity * share / 100.0
    }

    /// The sleeve of the run: it is part of each client order id.
    pub fn with_sleeve(mut self, sleeve: &str) -> Self {
        self.sleeve = Some(sleeve.to_string());
        self
    }

    /// The client id prefix of today for this run: `fa-<date>-[<sleeve>-]<strategy>-<tag>-`.
    /// The sleeve of this run: the one set by `with_sleeve`, else the sleeve of the instrument.
    fn sleeve_name(&self) -> String {
        self.sleeve.clone().unwrap_or_else(|| sleeve_for(self.instrument).to_string())
    }

    /// The sleeve P&L of the whole history now (USD).
    pub fn sleeve_pnl(&self) -> f64 {
        self.day_pnl() + self.sleeve_pnl_offset
    }

    fn id_prefix(&self, date: &str) -> String {
        if let Some(c) = &self.close {
            return format!("fa-{date}-{}-{}-{}-", self.sleeve_name(), if c.cap { CLOSE_CAP_ID } else { CLOSE_ID }, self.tag());
        }
        match &self.sleeve {
            Some(sl) => format!("fa-{date}-{sl}-{}-{}-", self.strategy, self.tag()),
            None => format!("fa-{date}-{}-{}-", self.strategy, self.tag()),
        }
    }

    /// Step B: orders are one long call of the underlying. `feed` reads the option data. Everything else (controls 1 to 5, 7, 8) is the same.
    pub fn with_options(mut self, feed: Box<dyn OptionFeed>) -> Self {
        self.instrument = Instrument::Option;
        self.opt = Some(OptRun { feed, contract: None, mark: 0.0, last_position_read_ms: 0, last_notice_read_ms: 0, previewed: false, calendar: None, calendar_failed_ms: None, feed_errors: 0 });
        self.cash_flow = self.prior_cash.values().filter(|x| x.0).map(|x| x.1).sum();
        self
    }

    fn is_option(&self) -> bool {
        self.instrument == Instrument::Option
    }

    /// The symbol part of our client ids.
    fn tag(&self) -> String {
        if self.is_option() {
            option_tag(&self.symbol)
        } else {
            self.symbol.clone()
        }
    }

    fn mult(&self) -> i64 {
        if self.is_option() {
            option::MULTIPLIER
        } else {
            1
        }
    }

    pub fn is_send(&self) -> bool {
        self.tr.is_some()
    }

    /// A second kill file that refuses each new order (the engine stops at it too).
    pub fn with_kill_file(mut self, path: PathBuf) -> Self {
        self.kill_file = Some(path);
        self
    }

    /// The position that this run continues (`qty`, entry price), when the account held a position of ours at the start.
    pub fn start_position(&self) -> Option<(i64, f64)> {
        self.start_position
    }

    fn kill_present(&self) -> bool {
        super::marker_present(&self.stop_file) || self.kill_file.as_ref().is_some_and(|k| super::marker_present(k))
    }
    /// The daily loss limit in USD (2% of the capital). Infinite before `start` and in a dry run.
    pub fn day_loss_limit(&self) -> f64 {
        self.day_loss_limit
    }

    fn clean(&self, text: &str) -> String {
        let refs: Vec<&str> = self.secrets.iter().map(String::as_str).collect();
        scrub_all(&strip_account_numbers(&text.chars().take(300).collect::<String>()), &refs)
    }

    /// Append one line to the order journal, with the time. A failure is an error: the caller refuses to send.
    fn log(&mut self, mut v: Value) -> Result<(), String> {
        if let Some(m) = v.as_object_mut() {
            m.insert("t_ms".into(), json!(self.now_ms));
        }
        writeln!(self.journal, "{v}").and_then(|_| self.journal.flush()).map_err(|e| format!("order journal: {e}"))
    }

    fn log_soft(&mut self, v: Value) {
        if let Err(e) = self.log(v) {
            self.failed.get_or_insert(e);
        }
    }

    /// One call to the paper API. The budget and the error count are here.
    fn call(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, true, true)
    }

    /// A read of an order by its client id after a failed send: it uses the budget, but it does not count as a second API error.
    fn call_lookup(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, true, false)
    }

    /// A call at a stop: a cancel must not wait for the request budget, and it does not count in the error count.
    fn call_critical(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, false, false)
    }

    fn call_with(&mut self, method: Method, path: &str, body: Option<&str>, use_budget: bool, count_errors: bool) -> Result<Value, String> {
        if use_budget && !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used".into());
        }
        if !use_budget && self.tr.is_some() {
            // A call at a stop does not wait for the budget, but it counts in it (the sleeve's 100 a minute).
            self.budget.force(self.now_ms);
        }
        let url = paper_url(path)?;
        let result = match self.tr.as_mut() {
            Some(t) => t.send(method, &url, body),
            None => return Err("dry run: no request is made".into()),
        };
        let out = match result {
            Err(e) => Err(format!("transport: {}", self.clean(&e))),
            Ok(r) if (200..300).contains(&r.status) => {
                if r.body.trim().is_empty() {
                    Ok(Value::Null)
                } else {
                    serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
                }
            }
            Ok(r) => Err(format!("HTTP {}: {}", r.status, self.clean(&r.body))),
        };
        // A refusal of a possible wash trade (HTTP 403, "wash trade") is a refusal of the order, not an API error: it does not count.
        let wash = matches!(&out, Err(e) if is_wash_refusal(e));
        if !count_errors || wash {
            // no change of the error count
        } else if out.is_err() {
            self.api_errors += 1;
            if self.api_errors >= MAX_API_ERRORS {
                self.failed.get_or_insert(format!("{MAX_API_ERRORS} API errors in a row"));
            }
        } else {
            self.api_errors = 0;
        }
        out
    }

    /// Dry run: nothing to read. Returns the lines for the run log.
    pub fn start_dry(&mut self) -> Vec<String> {
        self.paper_check = "not checked (dry run)".into();
        vec![
            "DRY RUN: no order request and no request to the trading host is made. Use --send to send orders to the paper account.".into(),
            "  the limits that need the account (capital, cash, gross, liquidity) are not evaluated in a dry run".into(),
        ]
    }

    /// Real run: the account check, then the state from the broker (the sleeve peak, the position, our orders of today with their fills, the open
    /// orders). Any failure refuses the run, and a refusal is written to the journal. The local journal and the peak file are a second record:
    /// the cap, the next client id and the day P&L take the larger of the two counts (the less favourable P&L).
    pub fn start(&mut self, now_ms: i64, adv: Result<f64, String>, peak_file: &Path) -> Result<Vec<String>, String> {
        match self.start_inner(now_ms, adv, peak_file) {
            Ok(lines) => Ok(lines),
            Err(e) => {
                self.log_soft(json!({"kind": "paper_start_refused", "reason": e}));
                Err(e)
            }
        }
    }

    fn start_inner(&mut self, now_ms: i64, adv: Result<f64, String>, peak_file: &Path) -> Result<Vec<String>, String> {
        self.now_ms = now_ms;
        let closing = self.close.is_some();
        if self.close_only && (!self.is_option() || closing) {
            return Err("--close-only is a run of the option sleeve (--instrument option), and it is not a close by a person".into());
        }
        let acct = match self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
            Ok(a) => a,
            Err(e) => {
                self.paper_check = "no".into();
                return Err(format!("account check failed (paper: no): {e}. No order was sent"));
            }
        };
        self.paper_check = "yes".into();
        let (symbol, strategy) = (self.symbol.clone(), self.strategy.clone());
        let now_secs = now_ms.div_euclid(1000);
        // `fa algo close`: a kill file refuses it unless --after-kill. The journal records the flag.
        if let Some((after_kill, dry)) = self.close.as_ref().map(|c| (c.after_kill, c.dry)) {
            let kill = self.kill_present();
            if kill && !after_kill {
                return Err("a kill file exists (the STOP file of this machine or trading/algo/KILL): a close by a person after a kill needs --after-kill".into());
            }
            self.log(json!({"kind": "paper_close_start", "sleeve": self.sleeve_name(), "after_kill": after_kill, "kill_file_present": kill, "dry_run": dry, "host_machine": host_name()}))?;
        }
        // The stops that refuse a run do not refuse a close by a person (that is when a person closes): they are notes then.
        let mut notes: Vec<String> = vec![];
        // Control 4 (item 2): a stop of this sleeve, or an account stop, earlier today (in any container) holds the sleeve for the day: no order that
        // opens or adds. A close by a person and the close-only run of 6 e may run. The markers not readable: no start.
        let today_ny = crate::market::alpaca::ny_day(now_secs).0;
        let marks = self.call(Method::Get, "/v2/watchlists", None).and_then(|v| parse_stop_markers(&v)).map_err(|e| format!("the stop markers are not readable ({e}): no start (control 4)"))?;
        if let Some(why) = stop_mark_refusal(&marks, &self.sleeve_name(), &today_ny) {
            if !closing && !self.close_only {
                return Err(why);
            }
            notes.push(format!("{why}: a close may run"));
        }
        // The account daily loss stop (on the sum of the sleeves): its base must be known.
        if acct.last_equity.is_none() {
            let why = "the account has no readable equity of the day before (last_equity): the account daily loss stop cannot be checked".to_string();
            if !closing {
                return Err(format!("{why}, so no start"));
            }
            notes.push(why);
        }
        if let Some(why) = account_loss_stop(&acct) {
            if !closing {
                self.record_stop(ACCOUNT_SCOPE);
                return Err(why);
            }
            notes.push(format!("{why}: a close by a person may run after the account stop"));
        }
        let (sleeve, option_run) = (self.sleeve_name(), self.is_option());
        let adjustments = self.adjustments.clone();
        let (st, extra) = {
            let (s, e) = read_sleeve_state(&mut |path: &str| self.call(Method::Get, path, None), &sleeve, &symbol, &strategy, option_run, now_secs, &adjustments)?;
            (s, if option_run { Some(e) } else { None })
        };
        // The account stop: a fall of 10% from the peak of the account equity (the sum of the sleeves).
        let peak = match sleeve_peak(peak_file, acct.equity, st.history_peak) {
            Ok(p) => p,
            Err(e) if closing => {
                notes.push(format!("{e}: a close by a person may run after the account stop"));
                st.history_peak.max(acct.equity)
            }
            Err(e) => return Err(e),
        };
        // The trading window moves with the close of an early-close day, so each run reads the calendar and refuses to start when it cannot.
        // Step B (control 6 e) reads the next 45 days (the last trading days before an expiry); step A reads today.
        let today = crate::market::alpaca::ny_day(now_secs).0;
        let cal = if self.is_option() {
            let end = crate::trading::calendar::parse_iso(&today).map(|d| crate::trading::calendar::iso(d + option::MAX_DAYS)).ok_or("the date is not valid")?;
            self.read_calendar(&today, &end)
        } else {
            self.call(Method::Get, &format!("/v2/calendar?start={today}&end={today}"), None).map_err(|e| format!("the market calendar is not readable: {e}")).and_then(|v| option::MarketCalendar::parse(&v))
        }
        .map_err(|e| format!("{e}: the run does not start without the calendar (trading window, control 6 e)"))?;
        self.day_close = Some(cal.close_of(&today).ok_or_else(|| format!("today {today} is not a trading day in the market calendar: the run does not start"))?);
        let qty = st.held.qty;
        let held_symbol = extra.as_ref().and_then(|e| e.positions.first()).map(|p| p.symbol.clone());
        check_position_is_ours(qty, st.ours_net_all.unwrap_or(0), held_symbol.as_deref().unwrap_or(&symbol))?;
        if let Some(e) = extra.as_ref().filter(|e| e.notices > 0) {
            // A notice refuses the start of a run. It does not refuse a close by a person: after a notice a person closes what the event left.
            if !closing {
                return Err(format!("{} expiry, exercise or assignment notice(s) of the last 7 days: a stop of control 4 (control 6 e); the run sends no order and a person reads the account", e.notices));
            }
            notes.push(format!("the broker notice(s) of the last 7 days {}: a close by a person may run after a notice", e.notice_list.join(", ")));
        }
        if let (Some(c), Some(e)) = (self.close.as_mut(), extra.as_ref()) {
            c.notices = e.notice_list.clone();
            c.shares = e.underlying_held;
        }
        if st.foreign_open != 0 {
            return Err(format!("the account has open orders for {symbol} with no known sleeve prefix ({}): not ours, so no sleeve starts; tell the Head of Staff", st.foreign_open));
        }
        // A close-only run may start while an order of its sleeve is open: it is the close of the main loop (another process), which the run follows.
        if st.open_orders != 0 && self.close_only {
            notes.push(format!("sleeve {sleeve} has {} open order(s) for {symbol}: the close-only run follows a sell of the held call and sends no second close while one is open", st.open_orders));
        } else if st.open_orders != 0 {
            return Err(format!("sleeve {sleeve} has open orders for {symbol} from an earlier firing ({}): no start while one is open (a restart reads the open orders before it sends)", st.open_orders));
        }
        let mult = self.mult();
        // The P&L of the sleeve at each daily close of its history (M1): its fills, its broker events and its adjustments, marked at the daily closes.
        let (path, cash_all, other_today_cash, prices_before) = match self.sleeve_path(&st.steps, &today) {
            Ok(x) => x,
            Err(e) if closing => {
                notes.push(e);
                sleeve_pnl_path(&st.steps, &Default::default(), &[], &today)
            }
            Err(e) => return Err(e),
        };
        // The day P&L from the fills at the broker. A position from an earlier day is valued from the close of the day before.
        let today_net = net_filled(&st.today) + st.other_today_qty;
        let carried = qty - today_net;
        // The base of a carried position: the broker's close of the day before; when the position is gone today (sold, or removed by an event or an
        // adjustment), the last price before today from the sleeve's history (its last daily close or fill).
        let today_symbols: Vec<&str> = st.today.iter().map(|o| o.symbol.as_str()).chain(st.steps.iter().filter(|x| x.date == today && x.kind != "fill").map(|x| x.symbol.as_str())).collect();
        let base = st.held.last_day_price.or(st.held.avg_entry).filter(|_| qty != 0).or_else(|| today_symbols.iter().find_map(|sym| prices_before.get(*sym).copied()));
        let mut carried_adjust = 0.0;
        if carried != 0 {
            let Some(b) = base else {
                return Err(format!("our orders of today net {today_net} and the account holds {qty} {symbol}: the day P&L cannot be set: position not ours: tell the Head of Staff"));
            };
            carried_adjust = -(carried as f64) * b * mult as f64;
        }
        let entry = if qty != 0 { Some(st.held.avg_entry.or(st.held.last_day_price).ok_or("the position has no readable entry price")?) } else { None };
        let adv = if closing { adv.ok() } else { Some(adv.map_err(|e| format!("the 20-day dollar volume is not known ({e}): the liquidity limit cannot be checked"))?) };
        // Merge with the local journal (a second record). The events and adjustments of today are in neither, so both get them.
        let broker_cf: f64 = st.today.iter().map(DayOrder::cash_flow).sum::<f64>() + other_today_cash;
        let opt = self.is_option();
        // The journal knows only the orders of its own container: compare it with the broker's fills of the same client ids (2026-12-08), and only
        // the ids of no other sleeve (the client id prefix decides the sleeve; an id of no known sleeve stays in: fail closed).
        let sleeve = self.sleeve_name();
        let mine: std::collections::BTreeMap<&str, (f64, f64, f64)> = self.prior_cash.iter().filter(|(cid, x)| x.0 == opt && known_sleeve_of(cid).is_none_or(|k| k == sleeve.as_str())).map(|(cid, x)| (cid.as_str(), (x.1, x.2, x.3))).collect();
        let journal_has_fills = !mine.is_empty();
        let (ids, journal_cf) = journal_cash_by_chain(&st.chain_orders, &mine)?;
        let broker_cf_ids: f64 = st.today.iter().filter(|o| ids.contains(&o.client_order_id)).map(DayOrder::cash_flow).sum();
        if (broker_cf_ids - journal_cf).abs() > 0.005 && journal_has_fills {
            self.log_soft(json!({"kind": "paper_note", "note": "the fills of the local journal and of the broker differ for the same orders: the lower cash flow is used", "journal_cash_flow": journal_cf, "broker_cash_flow_same_orders": broker_cf_ids, "broker_cash_flow": broker_cf}));
        }
        self.cash_flow = start_day_cash_flow(broker_cf, broker_cf_ids, journal_cf, journal_has_fills) + carried_adjust;
        self.broker_pos = qty;
        self.start_position = entry.map(|e| (qty, e));
        self.orders_today = self.orders_today.max(counted_orders(&st.today));
        if let (Some(o), Some(p)) = (self.opt.as_mut(), extra.as_ref().and_then(|e| e.positions.first())) {
            o.contract = option::parse_occ(&p.symbol).map(|occ| (p.symbol.clone(), occ.expiry));
        }
        self.counter = self.counter.max(st.today.iter().filter_map(|o| o.counter).max().unwrap_or(0));
        self.seen_ids.extend(st.all_ids.iter().cloned());
        self.known_ids = st.today.iter().map(|o| o.client_order_id.clone()).collect();
        if let Some(c) = self.close.as_mut() {
            c.cap_used = st.today.iter().any(|o| is_close_cap_id(&o.client_order_id, &sleeve));
        }
        let recent: Vec<i64> = st.today.iter().filter_map(|o| o.submitted_ms).filter(|m| *m > now_ms - 60_000).collect();
        self.sent_ms.retain(|m| *m > now_ms - 60_000);
        if recent.len() > self.sent_ms.len() {
            self.sent_ms = recent.into();
        }
        let capital = self.sleeve_capital(acct.equity);
        // The mark of the position: the broker mark of a stock; the bid of a held call (the same mark as in the run: control 6 e).
        let mark_price = match held_symbol.clone().filter(|_| option_run && qty != 0) {
            Some(sym) => {
                let bid = self.option_bid(&sym).map_err(|e| format!("the bid of the held contract {sym} is not readable ({e}): the sleeve stop cannot be checked, so no start"))?;
                if let Some(o) = self.opt.as_mut() {
                    o.mark = bid;
                }
                Some(bid)
            }
            None => st.mark_price,
        };
        // The sleeve stop (G5): a fall of 10% of the sleeve capital from the peak of the sleeve P&L (its own fills, events and marks, the whole history).
        let sleeve_pnl = cash_all + qty as f64 * mark_price.unwrap_or(0.0) * mult as f64 + extra.as_ref().map_or(0.0, |e| e.underlying_value);
        if qty != 0 && mark_price.is_none() {
            return Err(format!("the position of sleeve {sleeve} has no broker mark: the sleeve stop cannot be checked, so no start"));
        }
        // The peak: the largest of 0, the local file, the P&L at each daily close of the history (rebuilt from the broker at each start, so a new
        // container has it too) and the P&L now. The file is written back.
        let path_peak = path.iter().map(|(_, x)| *x).fold(sleeve_pnl, f64::max);
        let peak_path = sleeve_peak_path(peak_file, &sleeve);
        let pnl_peak = match sleeve_pnl_peak(&peak_path, path_peak) {
            Ok(p) => p,
            Err(e) if closing => {
                notes.push(e);
                path_peak.max(0.0)
            }
            Err(e) => return Err(e),
        };
        self.sleeve_peak_file = Some(peak_path);
        self.peak_written = pnl_peak;
        // ONE basis with the report (`sleeve_stop_numbers`): the start capital of the first-fill day, the value at the previous close, the own peak.
        let first_fill = st.steps.iter().map(|x| x.date.as_str()).min();
        let start_capital = match sleeve_start_capital(&st.history_points, first_fill, self.sleeve_share(), acct.last_equity) {
            Some(c) => c,
            None if closing => capital,
            None => return Err(format!("the account equity of the first fill of sleeve {sleeve} ({}) is not in the broker history: its start capital is not known, so no start", first_fill.unwrap_or(""))),
        };
        let numbers = sleeve_stop_numbers(start_capital, &path, sleeve_pnl, &today, pnl_peak);
        self.start_capital = start_capital;
        self.prev_close_value = numbers.prev_value;
        self.stop_numbers = Some(numbers.clone());
        self.sleeve_stop_usd = numbers.drawdown_limit;
        if numbers.drawdown_stop() {
            let why = format!("the sleeve stop of {sleeve}: its value {:.2} USD is {:.2} USD below its peak {:.2} USD, at least {}% of the peak (its start capital {start_capital:.2} USD; only this sleeve stops)", numbers.value, numbers.peak_value - numbers.value, numbers.peak_value, LIMITS.sleeve_stop_pct);
            if !closing {
                self.record_stop(&sleeve);
                return Err(why);
            }
            notes.push(format!("{why}: a close by a person may run after the sleeve stop"));
        }
        self.sleeve_pnl_peak = pnl_peak;
        // The shares of an exercise that the option sleeve holds are kept at their mark of the start (the run trades the call only).
        self.sleeve_pnl_offset = cash_all - broker_cf - carried_adjust + extra.as_ref().map_or(0.0, |e| e.underlying_value);
        self.own_rest = Some(st.own_rest.clone());
        self.facts = Facts { capital: Some(capital), cash: Some(acct.cash), gross: Some(st.own_gross), account_gross: Some(st.gross), account_equity: Some(acct.equity), position_qty: Some(qty), adv, ..Facts::default() };
        self.day_loss_limit = numbers.day_limit;
        for n in &notes {
            self.log_soft(json!({"kind": "paper_note", "note": n}));
        }
        self.log(json!({"kind": "paper_start", "instrument": if self.is_option() { "option" } else { "stock" }, "option_symbol": held_symbol, "host_machine": host_name(), "paper": "yes", "capital": capital, "account_equity": acct.equity, "cash": acct.cash, "peak_equity": peak, "history_peak_equity": st.history_peak, "day_loss_limit": self.day_loss_limit, "adv_20d_dollars": adv,
                        "position_qty": qty, "position_entry": entry, "orders_today_at_broker": st.today.len(), "orders_today_counted": self.orders_today, "next_counter": self.counter + 1, "day_cash_flow": self.cash_flow, "sleeve_pnl": sleeve_pnl, "sleeve_pnl_peak": pnl_peak, "close_by_person": closing}))?;
        self.started = true;
        let mut lines = vec![
            "account check: paper: yes (host constant, status ACTIVE or PAPER_ONLY, no block; the account number is never printed or saved)".to_string(),
            format!("  sleeve capital {capital:.2} USD ({}% of the account equity {:.2} USD), cash {:.2} USD, sleeve peak {peak:.2} USD (of the account equity: largest of the 1-month broker history {:.2}, the equity and the local file), daily loss limit {:.2} USD ({}% of the sleeve capital)", capital / acct.equity * 100.0, acct.equity, acct.cash, st.history_peak, self.day_loss_limit, LIMITS.day_loss_pct),
            format!("  sleeve P&L {sleeve_pnl:.2} USD, its peak {pnl_peak:.2} USD (rebuilt from the broker history at {} daily close(s), the local file and 0)", path.len()),
            format!("  20-day dollar volume {} (IEX volume only, so the liquidity check is stricter than the real market)", adv.map_or("not read (a close only sells)".to_string(), |a| format!("{a:.0} USD"))),
            format!("  state from the broker: our orders of today {} (counted for the cap of {}: {}), next client id counter {}, day cash flow {:.2} USD", st.today.len(), LIMITS.orders_per_day, self.orders_today, self.counter + 1, self.cash_flow),
        ];
        lines.extend(notes.iter().map(|n| format!("  NOTE: {n}")));
        match entry {
            Some(e) => lines.push(format!("  the account holds {qty} {} (average entry {e:.2}): it equals the net fills of our orders, so this run continues it (the rule may sell it; long only stays)", held_symbol.as_deref().unwrap_or(&symbol))),
            None => lines.push("  the account holds no position and no open order for the symbol".to_string()),
        }
        Ok(lines)
    }

    /// The bid of an option contract from the feed (inside the request budget), zero with no bid (control 6 e).
    fn option_bid(&mut self, sym: &str) -> Result<f64, String> {
        if !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used".into());
        }
        let o = self.opt.as_mut().ok_or("no option feed")?;
        let v = o.feed.quotes(&[sym.to_string()])?;
        Ok(option::mark_bid(v.iter().find(|q| q.symbol == sym)))
    }

    /// The P&L path of the sleeve (`sleeve_pnl_path`) with the daily closes of its symbols from its first step to today. With steps and no source of
    /// the closes, or a failed read, it is an error (fail closed: the peak cannot be rebuilt).
    fn sleeve_path(&mut self, steps: &[PnlStep], today: &str) -> Result<PnlPath, String> {
        if steps.is_empty() {
            return Ok(sleeve_pnl_path(steps, &Default::default(), &[], today));
        }
        let mut symbols: Vec<String> = steps.iter().map(|s| s.symbol.clone()).collect();
        symbols.sort();
        symbols.dedup();
        let from = steps.iter().map(|s| s.date.clone()).min().unwrap_or_else(|| today.to_string());
        if !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used: the daily closes are not read, so the peak of the sleeve P&L cannot be rebuilt (fail closed)".into());
        }
        let read = match self.closes.as_mut() {
            Some(c) => c(&symbols, &from, today),
            None => Err("no source of the daily closes".into()),
        };
        let list = read.map_err(|e| format!("the daily closes are not readable ({}): the peak of the sleeve P&L cannot be rebuilt (fail closed)", self.clean(&e)))?;
        let mut closes: std::collections::BTreeMap<(String, String), f64> = Default::default();
        let mut days: Vec<String> = steps.iter().map(|s| s.date.clone()).collect();
        for (sym, d, c) in list {
            if c.is_finite() && c > 0.0 {
                days.push(d.clone());
                closes.insert((sym, d), c);
            }
        }
        days.retain(|d| d.as_str() < today);
        days.sort();
        days.dedup();
        Ok(sleeve_pnl_path(steps, &closes, &days, today))
    }

    /// The sleeve's own gross exposure now, from a positions reply: its ledger of the start, and the position of the run (`broker_pos`).
    fn own_gross(&self, v: &Value) -> Result<f64, String> {
        let mut own = self.own_rest.clone().ok_or("the ledger of the sleeve is not known")?;
        if self.broker_pos != 0 {
            let symbol = match self.opt.as_ref().filter(|_| self.is_option()) {
                Some(o) => o.contract.as_ref().map(|c| c.0.clone()).ok_or("the held contract is not known")?,
                None => self.symbol.clone(),
            };
            own.push((symbol, self.broker_pos * UNITS_PER_SHARE));
        }
        sleeve_gross(v, &own)
    }

    /// One read of the positions for the checks of an order.
    fn read_positions(&mut self) -> Result<PositionsRead, String> {
        let v = self.call(Method::Get, "/v2/positions", None)?;
        if self.is_option() {
            let (_, gross) = parse_positions(&v, "")?;
            let opts = parse_option_positions(&v)?;
            let want = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone()).unwrap_or_default();
            let qty = opts.iter().filter(|p| p.symbol == want).map(|p| p.qty).sum();
            return Ok((qty, gross, Some(opts.len()), self.own_gross(&v)));
        }
        let (q, g) = parse_positions(&v, &self.symbol)?;
        Ok((q, g, None, self.own_gross(&v)))
    }

    /// Fresh account facts for one order. A failed read leaves the fact `None`, so the order is refused.
    fn refresh(&mut self) {
        self.facts.capital = None;
        self.facts.cash = None;
        self.facts.gross = None;
        self.facts.account_gross = None;
        self.facts.account_equity = None;
        self.facts.position_qty = None;
        self.facts.option_positions = None;
        self.facts.sleeve_cash = None;
        if !self.day_loss_limit.is_finite() {
            return; // not started: nothing is read
        }
        if let Ok(a) = self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
            self.facts.capital = Some(self.sleeve_capital(a.equity));
            self.facts.cash = Some(a.cash);
            self.facts.account_equity = Some(a.equity);
            self.facts.sleeve_cash = a.last_equity.and_then(|l| self.sleeve_own_cash(l));
            if self.close.is_none() {
                self.account_stop_check(&a);
            }
        }
        // The position of the checks is this sleeve's own (its ledger: the start position and the fills of this run), never the broker total: a sell
        // of this sleeve never sells another sleeve's shares (long only by sleeve). The broker total must hold it; else the position is not known.
        if let Ok((total, all, _, own_gross)) = self.read_positions() {
            self.facts.account_gross = Some(all);
            match own_gross {
                Ok(g) => self.facts.gross = Some(g),
                Err(e) => self.log_soft(json!({"kind": "paper_note", "note": format!("the gross exposure of the sleeve is not known, so a buy is refused: {e}")})),
            }
            let own = self.broker_pos;
            if total >= own {
                self.facts.position_qty = Some(own);
                self.facts.option_positions = self.is_option().then_some(usize::from(own != 0));
            } else {
                self.log_soft(json!({"kind": "paper_note", "note": "the broker total is below the position of this sleeve: the position is not known, so the order is refused", "broker_total": total, "sleeve_position": own}));
            }
        }
    }

    /// S3: the sleeve's own cash: its capital share of `last_equity`, less its own position at the mark (the bid of a call, the last mid of a
    /// stock), less its open buy orders at their limit. `None` when a held position has no mark (the buy is then refused: fail closed).
    fn sleeve_own_cash(&self, last_equity: f64) -> Option<f64> {
        let mark = match self.opt.as_ref().filter(|_| self.is_option()) {
            Some(o) => o.mark,
            None => self.last_mid,
        };
        if self.broker_pos != 0 && !(mark > 0.0) {
            return None;
        }
        let own = self.broker_pos as f64 * mark * self.mult() as f64;
        let open_buys: f64 = self.tracked.iter().filter(|t| t.open() && t.side == Side::Buy).map(|t| (t.qty - t.filled_qty) as f64 * t.limit * t.mult as f64).sum();
        Some(self.sleeve_capital(last_equity) - own - open_buys)
    }

    /// Control 4 (item 2): write the marker of a stop that holds for the day, so that a later start in any container reads it. Not confirmed after
    /// `STOP_MARKER_TRIES`: the run stays stopped and writes the ALERT line. A dry run writes nothing.
    fn record_stop(&mut self, scope: &str) {
        if self.tr.is_none() {
            return;
        }
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let r = write_stop_marker(&mut |m: Method, p: &str, b: Option<&str>| self.call_critical(m, p, b), scope, &today);
        match r {
            Ok(()) => self.log_soft(json!({"kind": "paper_stop_marker", "marker": stop_marker_name(scope, &today)})),
            Err(e) => {
                let line = stop_marker_alert(scope, self.now_ms.div_euclid(1000), &e);
                println!("  {line}");
                self.log_soft(json!({"kind": "paper_alert", "alert": line}));
            }
        }
    }

    /// The account daily loss stop: it stops this run (each sleeve's run reads it, so all sleeves stop).
    fn account_stop_check(&mut self, a: &Account) {
        if let Some(why) = account_loss_stop(a) {
            if self.failed.is_none() {
                self.log_soft(json!({"kind": "paper_error", "stage": "account daily loss stop", "error": why}));
                self.stop_scope = Some(ACCOUNT_SCOPE.into());
            }
            self.failed.get_or_insert(why);
        }
    }

    /// The stops in each loop of a real run after the start: the account daily loss (a read of the account every 30 s, inside the budget), the daily
    /// loss of the sleeve and the sleeve stop. Each sets `failed`, so the engine stops this run.
    fn stop_checks(&mut self) {
        if self.tr.is_none() || !self.started || self.failed.is_some() || self.close.is_some() {
            return;
        }
        if self.now_ms - self.last_account_read_ms >= ACCOUNT_READ_EVERY_MS && self.budget.left(self.now_ms) > 0 {
            self.last_account_read_ms = self.now_ms;
            if let Ok(a) = self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
                self.account_stop_check(&a);
            }
        }
        // ONE basis with the report: the value now against the value at the previous close, and against the own peak.
        let pnl = self.sleeve_pnl();
        let value = self.start_capital + pnl;
        if self.failed.is_none() && self.prev_close_value - value > self.day_loss_limit {
            self.stop_scope = Some(self.sleeve_name());
            self.failed = Some(format!("paper daily loss stop of sleeve {}: its value {value:.2} USD is {:.2} USD below its value at the previous close {:.2} USD, more than {}% of it (only this sleeve stops)", self.sleeve_name(), self.prev_close_value - value, self.prev_close_value, LIMITS.day_loss_pct));
        }
        self.sleeve_pnl_peak = self.sleeve_pnl_peak.max(pnl);
        self.sleeve_stop_usd = (self.start_capital + self.sleeve_pnl_peak) * LIMITS.sleeve_stop_pct / 100.0;
        // The local file follows a new peak (M1: a restart on this machine keeps it; a new container rebuilds it from the broker history).
        if self.sleeve_pnl_peak > self.peak_written + 0.005 {
            self.write_peak();
        }
        if self.failed.is_none() && self.sleeve_pnl_peak - pnl >= self.sleeve_stop_usd {
            self.stop_scope = Some(self.sleeve_name());
            self.failed = Some(format!("the sleeve stop of {}: its value {value:.2} USD is {:.2} USD below its peak {:.2} USD ({}% of the peak; only this sleeve stops)", self.sleeve_name(), self.sleeve_pnl_peak - pnl, self.start_capital + self.sleeve_pnl_peak, LIMITS.sleeve_stop_pct));
        }
    }

    /// Write the peak of the sleeve P&L to the local file (the larger of the file and the peak of this run). A failure is a journal note.
    fn write_peak(&mut self) {
        let Some(path) = self.sleeve_peak_file.clone() else { return };
        match sleeve_pnl_peak(&path, self.sleeve_pnl_peak) {
            Ok(p) => self.peak_written = p,
            Err(e) => self.log_soft(json!({"kind": "paper_note", "note": format!("the peak file of the sleeve P&L was not written: {e}")})),
        }
    }

    fn open_qty(&self, side: Side) -> i64 {
        self.tracked.iter().filter(|t| t.open() && t.side == side).map(|t| t.qty - t.filled_qty).sum()
    }

    fn next_id(&mut self, date: &str) -> Result<String, String> {
        self.counter += 1;
        let id = format!("{}{:04}", self.id_prefix(date), self.counter);
        if id.len() > 128 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
            return Err(format!("client_order_id '{id}' is not valid (at most 128 characters)"));
        }
        if self.seen_ids.contains(&id) {
            return Err(format!("client_order_id {id} is in the journal already: not sent again"));
        }
        Ok(id)
    }

    /// Everything after the decision: checks, the journal, and the request (only in a real run).
    fn submit(&mut self, mut t: Tracked) {
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        // The instrument of the order (the option sleeve's close of the shares of an exercise is a stock order).
        let shares_close = self.is_option() && self.close.is_some() && t.side == Side::Sell && option::parse_occ(&t.symbol).is_none();
        let req = OrderReq { instrument: if shares_close { Instrument::Stock } else { self.instrument }, symbol: t.symbol.clone(), side: t.side, qty: t.qty, limit: t.limit };
        if self.stopped {
            t.refused.push("the run is stopped: no new order".into());
            self.finish_refused(t);
            return;
        }
        // `--close-only`: only a sell of an option contract goes (a sell to close). An order that opens or adds is refused here, at the one place
        // that every order passes, so no path can send it.
        if self.close_only && (t.side != Side::Sell || option::parse_occ(&t.symbol).is_none() || self.close.is_some()) {
            t.refused.push(format!("close-only run: only a sell to close of an option contract goes; {} {} is refused (no order that opens or adds, ever)", t.side_text(), if t.symbol.is_empty() { "(no symbol)" } else { t.symbol.as_str() }));
            self.finish_refused(t);
            return;
        }
        // The trading window (section 8): by the clock of the decision, with the close of today from the calendar.
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if let Some(why) = window_refusal(&self.window(), tod, t.side) {
            t.refused.push(why);
            self.finish_refused(t);
            return;
        }
        // `fa algo close` at the cap of the day: ONE closing order may go above the cap (a close reduces the risk); it has its own id
        // (`-closecap-`), so the report shows it as a note and a second one is refused.
        let orders_today = self.orders_today;
        if let Some(c) = self.close.as_mut() {
            c.cap = orders_today + 2 > LIMITS.orders_per_day;
            if c.cap && c.cap_used {
                t.refused.push(format!("{orders_today} orders today: the cap is {} ({CAP_REACHED_TEXT}); the one closing order above the cap of today was sent already, so a second one is refused", LIMITS.orders_per_day));
                self.finish_refused(t);
                return;
            }
        }
        // The first program close of the day for a contract has the deterministic client id of `fixed_close_id`; it is used once (a process that
        // knows the id already, from the journal or the broker, takes the next counter).
        let fixed = t.fixed_id.take().filter(|f| !self.seen_ids.contains(f) && !self.known_ids.contains(f) && f.len() <= 128);
        let is_fixed = fixed.is_some();
        let id = match fixed.map_or_else(|| self.next_id(&date), Ok) {
            Ok(id) => id,
            Err(e) => {
                t.refused.push(e);
                self.finish_refused(t);
                return;
            }
        };
        self.seen_ids.insert(id.clone());
        t.client_order_id = id.clone();
        t.request = json!({"symbol": t.symbol, "qty": t.qty.to_string(), "side": format!("{:?}", t.side).to_lowercase(), "type": "limit", "time_in_force": "day", "limit_price": format!("{:.2}", t.limit), "client_order_id": id});
        if self.kill_present() {
            let which = if super::marker_present(&self.stop_file) { &self.stop_file } else { self.kill_file.as_ref().unwrap_or(&self.stop_file) };
            if self.close.as_ref().is_some_and(|c| c.after_kill) {
                self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": format!("the kill file {} exists; --after-kill: a close by a person (a sell of the sleeve's own position only)", which.display())}));
            } else {
                t.refused.push(format!("the kill file {} exists", which.display()));
            }
        }
        let strict = self.tr.is_some();
        if strict {
            self.refresh();
            if shares_close {
                // The position of the check is the sleeve's own shares (its ledger; the broker total was read in `close_send`).
                self.facts.position_qty = self.close.as_ref().map(|c| c.shares);
            }
        } else {
            // A dry run keeps the position that the simulator holds, and checks what it can.
            self.facts.position_qty = Some(self.broker_pos);
            self.facts.option_positions = Some(usize::from(self.broker_pos != 0));
        }
        self.sent_ms.retain(|m| *m > self.now_ms - 60_000);
        self.facts.orders_last_min = self.sent_ms.len();
        self.facts.orders_today = self.orders_today;
        self.facts.budget_left = if strict { self.budget.left(self.now_ms) } else { 1 };
        self.facts.open_buy_qty = self.open_qty(Side::Buy);
        self.facts.open_sell_qty = self.open_qty(Side::Sell);
        let (mut refusals, skipped) = check_order(&req, &self.facts, strict);
        if self.close.as_ref().is_some_and(|c| c.cap) {
            refusals.retain(|r| !r.contains(CAP_REACHED_TEXT));
        }
        if shares_close && t.qty <= self.close.as_ref().map_or(0, |c| c.shares) {
            // The size cap of a new position does not limit the sale of the shares that an exercise left (at most the sleeve's own shares).
            refusals.retain(|r| !r.starts_with("quantity "));
        }
        // The cap of orders a day is a planned stop: the refusal ends the run (no BREACH; the report shows "cap reached").
        if refusals.iter().any(|r| r.contains(CAP_REACHED_TEXT)) {
            self.failed.get_or_insert("cap reached: the cap of orders a day is used, the run stops (a planned stop, not a breach)".into());
        }
        t.refused.append(&mut refusals);
        if !t.refused.is_empty() {
            self.finish_refused(t);
            return;
        }
        if strict {
            // Two processes with the same account: the broker is the only common truth. Before each send, the open orders and our orders of today
            // must be the ones that this process knows. Any other order stops the run (control 4: cancel ours, keep the position).
            let sym = t.symbol.clone();
            if let Err(e) = self.same_view_as_broker(t.side, &sym) {
                t.refused.push(e.clone());
                if e.starts_with("another process") {
                    self.failed.get_or_insert(e);
                } else if e.starts_with("wait:") {
                    self.log_soft(json!({"kind": "paper_wait", "client_order_id": id, "reason": e}));
                }
                self.finish_refused(t);
                return;
            }
            self.known_ids.insert(id.clone());
        }
        let close_dry = self.close.as_ref().is_some_and(|c| c.dry);
        let intent = json!({"kind": "paper_intent", "dry_run": !strict || close_dry, "client_order_id": id, "decision_id": t.decision_id, "request": t.request, "bid": t.bid, "ask": t.ask, "host": PAPER_HOST, "not_evaluated": skipped, "close_by_person": self.close.is_some(), "above_the_cap": self.close.as_ref().is_some_and(|c| c.cap), "after_notices": self.close.as_ref().map(|c| c.notices.clone()).unwrap_or_default()});
        if let Err(e) = self.log(intent) {
            t.refused.push(e);
            self.finish_refused(t);
            return;
        }
        if !strict || close_dry {
            t.dry = true;
            println!("  DRY RUN would send: {} {} {} limit {:.2} day (client_order_id {id}); not sent", t.side_text(), t.qty, t.symbol, t.limit);
            self.log_soft(json!({"kind": "paper_would_send", "client_order_id": id, "request": t.request}));
            if !strict {
                // The simulated fill is at the limit price: the cash flow moves with the position, so the day P&L is the price move only.
                self.broker_pos += t.side.sign() * t.qty;
                self.cash_flow -= t.side.sign() as f64 * t.qty as f64 * t.limit * t.mult as f64;
            }
            self.tracked.push(t);
            return;
        }
        if let Some(c) = self.close.as_mut().filter(|c| c.cap) {
            c.cap_used = true;
        }
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
        t.sent_ms = self.now_ms;
        let body = t.request.to_string();
        // The send of a deterministic id does not count its refusal as an API error at once: a duplicate means that another process sent the close.
        let sent = if is_fixed { self.call_with(Method::Post, "/v2/orders", Some(&body), true, false) } else { self.call(Method::Post, "/v2/orders", Some(&body)) };
        if is_fixed {
            match &sent {
                Ok(_) => self.api_errors = 0,
                Err(e) if is_duplicate_refusal(e) => {}
                Err(_) => self.count_api_error(),
            }
        }
        match sent {
            Ok(v) => self.accept_reply(&mut t, &v),
            // Two processes (the main loop and a close-only firing) made the same close: the broker keeps the first and refuses the second id. The
            // order is read by its client id; when it is a sell of the same contract, this is "another process sent the close", not an error.
            Err(e) if is_fixed && is_duplicate_refusal(&e) && self.other_process_sent(&id, &t) => {
                self.orders_today = self.orders_today.saturating_sub(1);
                self.sent_ms.pop_back();
                self.known_ids.insert(id.clone());
                self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": "another process sent the close of the day (the same deterministic client id; the broker refused the duplicate): this process follows that order, it is not an API error", "error": e}));
                t.refused.push(format!("another process sent the close of the day (client id {id}): this process follows that order and sends no second close"));
            }
            Err(e) => {
                self.log_soft(json!({"kind": "paper_error", "client_order_id": id, "stage": "send", "error": e}));
                // A refusal of a possible wash trade: a refusal of this order (no order exists), not an error and not a stop.
                if is_wash_refusal(&e) {
                    t.refused.push(format!("the broker refused a possible wash trade ({}): a refusal of this order, not an API error; it waits for the next signal", e.chars().take(120).collect::<String>()));
                } else
                // A refusal of the client id (HTTP 422 or 409) means that another process sent this id: stop, never adopt that order.
                if e.starts_with("HTTP 422") || e.starts_with("HTTP 409") {
                    let why = format!("another process may have sent the client id {id} (the broker refused it): stopped, the order is not adopted");
                    t.refused.push(why.clone());
                    self.failed.get_or_insert(why);
                } else {
                // The order may exist (a timeout): read it by its client id, and never send it again with a new id.
                match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={id}"), None) {
                    Ok(v) if v["client_order_id"].as_str() == Some(id.as_str()) => {
                        self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": "the order exists at the broker although the send call failed"}));
                        self.accept_reply(&mut t, &v);
                    }
                    Err(e2) if e2.starts_with("HTTP 404") => t.refused.push(format!("the send failed and the broker has no such order: {e}")),
                    _ => {
                        t.refused.push(format!("the send failed and the state of the order is not known: {e}"));
                        self.failed.get_or_insert("the state of an order is not known".into());
                    }
                }
                }
            }
        }
        if !t.refused.is_empty() {
            self.finish_refused(t);
            return;
        }
        println!("  PAPER ORDER sent: {} {} {} limit {:.2} day, status {} (client_order_id {id})", t.side_text(), t.qty, t.symbol, t.limit, t.status);
        self.tracked.push(t);
    }

    /// The check before each send. It reads the open orders of all sleeves and our orders of today.
    /// - `Err("another process ...")` is a stop: an open order for the symbol with no known sleeve prefix, an open order of this sleeve that this
    ///   process did not send, or an order of this sleeve today that this process does not know (two processes of one sleeve).
    /// - `Err("wait: ...")` is a refusal of this order only: another sleeve has an open order in the same symbol on the other side (the broker would
    ///   refuse a possible wash trade). The order waits for the next signal; the run goes on.
    /// - Another error: the reads failed, the order is refused.
    ///
    /// An open order of another known sleeve is expected (the sleeves run at the same time).
    fn same_view_as_broker(&mut self, side: Side, symbol: &str) -> Result<(), String> {
        let opt = self.is_option();
        let sleeve = self.sleeve_name();
        let open_path = if opt { format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}") } else { format!("/v2/orders?status=open&symbols={}&limit={MAX_ORDER_LIST}", self.symbol) };
        let open = self.call(Method::Get, &open_path, None).map_err(|e| format!("cannot check the open orders before the send: {e}"))?;
        let list = open.as_array().ok_or("cannot check the open orders before the send: the reply is not a list")?;
        if list.len() >= MAX_ORDER_LIST {
            return Err("cannot check the open orders before the send: the list is full, so it may be cut".into());
        }
        let mut wait = None;
        for o in list {
            let osym = o["symbol"].as_str().unwrap_or("");
            if !(osym == self.symbol || option::is_option_of(osym, &self.symbol)) {
                continue; // an order for another symbol: not ours to judge
            }
            let cid = o["client_order_id"].as_str().unwrap_or("");
            match known_sleeve_of(cid) {
                Some(sl) if sl == sleeve => {
                    let id = o["id"].as_str().unwrap_or("");
                    // The program close of 6 e: an open sell of the same contract that another process sent is a wait (it is the other close), not a stop.
                    if self.closing_by_program && side == Side::Sell && o["side"].as_str() == Some("sell") && osym == symbol && !id.is_empty() && !self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                        return Err(format!("wait: sleeve {sleeve} has an open sell of {symbol} that another process sent (client id {cid}); no second close while it is open"));
                    }
                    if id.is_empty() || !self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                        return Err(format!("another process may be running: an open order of sleeve {sleeve} for {} that this process did not send (client id {cid})", self.symbol));
                    }
                }
                Some(other) => {
                    let oside = match o["side"].as_str() {
                        Some("buy") => Some(Side::Buy),
                        Some("sell") => Some(Side::Sell),
                        _ => None,
                    };
                    if osym == symbol && oside.is_none_or(|x| x != side) {
                        wait = Some(format!("wait: sleeve {other} has an open {} order for {symbol} (client id {cid}); an opposite order now could be refused by the broker as a possible wash trade, so this order waits for the next signal", o["side"].as_str().unwrap_or("?")));
                    }
                }
                None => return Err(format!("another process may be running: an open order for {osym} with no known sleeve prefix (client id {}): not ours, every sleeve stops", if cid.is_empty() { "none" } else { cid })),
            }
        }
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let scope = if opt { String::new() } else { format!("&symbols={}", self.symbol) };
        let all = self.call(Method::Get, &format!("/v2/orders?status=all{scope}&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).map_err(|e| format!("cannot check the orders of today before the send: {e}"))?;
        let under = self.symbol.clone();
        let (tag, mult) = (self.tag(), self.mult());
        let mine = parse_orders_with(&all, &sleeve, &self.strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).map_err(|e| format!("cannot check the orders of today before the send: {e}"))?;
        // The program close of 6 e: an earlier sell of the same contract that another process sent (a closed one) is not a stop; the next close takes a new id.
        let program_sell_of_other = |o: &DayOrder| self.closing_by_program && o.side == Side::Sell && o.symbol == symbol;
        if let Some(o) = mine.iter().find(|o| !self.known_ids.contains(&o.client_order_id) && !program_sell_of_other(o)) {
            return Err(format!("another process may be running: an order of sleeve {sleeve} today that this process did not send (client id {})", o.client_order_id));
        }
        match wait {
            Some(w) => Err(w),
            None => Ok(()),
        }
    }

    /// Accept the reply to a send (or the read by client id) only when it matches the request. A reply with no id is read again by the
    /// client id, so that an open order is never left untracked. Any mismatch marks the order failed and stops the run.
    fn accept_reply(&mut self, t: &mut Tracked, v: &Value) {
        let mut v = v.clone();
        if v["id"].as_str().is_none_or(str::is_empty) {
            let path = format!("/v2/orders:by_client_order_id?client_order_id={}", t.client_order_id);
            match self.call_lookup(Method::Get, &path, None) {
                Ok(r) => v = r,
                Err(e) => {
                    self.mark_failed(t, format!("the reply has no order id and the read by client id failed: {e}"));
                    return;
                }
            }
        }
        if let Err(m) = verify_order(t, &v) {
            self.mark_failed(t, m);
            return;
        }
        let view = order_view(&v);
        t.broker_id = v["id"].as_str().map(String::from);
        t.status = v["status"].as_str().unwrap_or("unknown").to_string();
        if let Err(m) = self.apply_fill(t, &v) {
            self.mark_failed(t, m);
            return;
        }
        self.log_soft(json!({"kind": "paper_order", "client_order_id": t.client_order_id, "broker": view}));
        t.broker = Some(view);
    }

    fn mark_failed(&mut self, t: &mut Tracked, why: String) {
        t.refused.push(why.clone());
        t.status = "failed".into();
        self.failed.get_or_insert(why.clone());
        self.log_soft(json!({"kind": "paper_error", "client_order_id": t.client_order_id, "stage": "reply check", "error": why}));
    }

    /// Update the fills of an order from a reply: the cash flow and the broker position follow the filled quantity.
    /// The filled quantity must be a whole number from 0 to the order quantity, and it must not fall.
    fn apply_fill(&mut self, t: &mut Tracked, v: &Value) -> Result<(), String> {
        let raw = &v["filled_qty"];
        let fq = if raw.is_null() { 0.0 } else { num(raw).ok_or("the filled quantity is not a number")? };
        if fq < 0.0 || fq.fract() != 0.0 {
            return Err(format!("the filled quantity {fq} is negative or not a whole number"));
        }
        if fq > t.qty as f64 {
            return Err(format!("the filled quantity {fq} is above the order quantity {}", t.qty));
        }
        let fq = fq as i64;
        if fq < t.filled_qty {
            return Err(format!("the filled quantity fell from {} to {fq}", t.filled_qty));
        }
        if fq > t.filled_qty {
            let avg = num(&v["filled_avg_price"]).filter(|a| *a > 0.0).ok_or("the order has fills and no valid filled average price")?;
            let sign = t.side.sign() as f64;
            self.cash_flow -= sign * (fq as f64 * avg - t.filled_qty as f64 * t.filled_avg) * t.mult as f64;
            match self.close.as_mut().filter(|_| self.instrument == Instrument::Option && option::parse_occ(&t.symbol).is_none()) {
                // The option sleeve's close of the shares of an exercise: its shares, not its call position.
                Some(c) => c.shares += t.side.sign() * (fq - t.filled_qty),
                None => self.broker_pos += t.side.sign() * (fq - t.filled_qty),
            }
            t.filled_qty = fq;
            t.filled_avg = avg;
        }
        Ok(())
    }

    fn finish_refused(&mut self, mut t: Tracked) {
        let id = t.client_order_id.clone();
        println!("  PAPER ORDER REFUSED ({} {} {}): {}", t.side_text(), t.qty, if t.symbol.is_empty() { &self.symbol } else { &t.symbol }, t.refused.join("; "));
        self.log_soft(json!({"kind": "paper_refused", "client_order_id": id, "decision_id": t.decision_id, "request": t.request, "reasons": t.refused}));
        t.status = "refused".into();
        self.tracked.push(t);
    }

    fn write_pairs(&mut self, all: bool) {
        for i in 0..self.tracked.len() {
            let t = &self.tracked[i];
            if t.written || !(t.done() || all) || (t.sim.is_none() && !all) {
                continue;
            }
            let pair = json!({
                "kind": "paper_pair", "client_order_id": t.client_order_id, "decision_id": t.decision_id, "dry_run": t.dry,
                "decision": {"side": t.side_text(), "qty": t.qty, "decision_ms": t.decision_ms, "bid": t.bid, "ask": t.ask, "limit": t.limit},
                "request": t.request, "refused": t.refused,
                "broker": t.broker, "broker_status": t.status, "broker_filled_qty": t.filled_qty, "broker_filled_avg_price": if t.filled_qty > 0 { json!(t.filled_avg) } else { Value::Null },
                "simulator": t.sim,
            });
            self.tracked[i].written = true;
            self.log_soft(pair);
        }
    }

    fn poll_orders(&mut self) {
        if self.tr.is_none() || self.failed.is_some() {
            return;
        }
        let open: Vec<usize> = (0..self.tracked.len()).filter(|&i| self.tracked[i].open()).collect();
        if open.is_empty() || self.now_ms - self.last_poll_ms < POLL_EVERY_MS {
            return;
        }
        self.last_poll_ms = self.now_ms;
        for i in open {
            let Some(bid) = self.tracked[i].broker_id.clone() else { continue };
            if self.budget.left(self.now_ms) == 0 {
                return;
            }
            let Ok(v) = self.call(Method::Get, &format!("/v2/orders/{bid}"), None) else { continue };
            self.update_from(i, &v);
            let t = &self.tracked[i];
            if t.open() && t.working {
                // The working order of the program close of 6 e: no cancel; its limit follows the bid at most every 5 minutes.
                if self.now_ms - t.sent_ms.max(t.last_reprice_ms) >= REPRICE_EVERY_MS {
                    self.reprice(i);
                }
                continue;
            }
            if t.open() && !t.cancel_sent && self.now_ms - t.sent_ms >= ORDER_TTL_MS {
                self.tracked[i].cancel_sent = true;
                let cid = self.tracked[i].client_order_id.clone();
                let r = self.call(Method::Delete, &format!("/v2/orders/{bid}"), None);
                self.count_cancel();
                self.log_soft(json!({"kind": "paper_cancel", "client_order_id": cid, "reason": "not filled within the time limit", "ok": r.is_ok()}));
            }
        }
        self.write_pairs(false);
    }

    /// The new limit of the working order `i` (6 e): the bid of a fresh quote (at least the bid, `cents_up`), by a replacement of the order
    /// (`PATCH`, a new client id of the same prefix). A replacement counts as an order, so it goes only when it fits the cap of the day; else the
    /// order keeps working at its limit. Never after a stop, a failure or a kill.
    fn reprice(&mut self, i: usize) {
        self.tracked[i].last_reprice_ms = self.now_ms;
        if self.stopped || self.failed.is_some() || self.kill_present() {
            return;
        }
        if self.orders_today + 2 > LIMITS.orders_per_day {
            self.log_soft(json!({"kind": "paper_note", "client_order_id": self.tracked[i].client_order_id, "note": "the working close is not repriced: a replacement counts as an order and the cap of the day has no room; it keeps working at its limit"}));
            return;
        }
        let c = match self.option_exit() {
            Ok(c) => c,
            Err(r) => {
                self.log_soft(json!({"kind": "paper_note", "client_order_id": self.tracked[i].client_order_id, "note": "the working close is not repriced: no valid quote", "reasons": r}));
                return;
            }
        };
        if (c.limit - self.tracked[i].limit).abs() < 0.005 {
            return;
        }
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let new_id = match self.next_id(&date) {
            Ok(id) => id,
            Err(e) => {
                self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "error": e}));
                return;
            }
        };
        self.seen_ids.insert(new_id.clone());
        self.known_ids.insert(new_id.clone());
        let (Some(bid), old_id, old_limit) = (self.tracked[i].broker_id.clone(), self.tracked[i].client_order_id.clone(), self.tracked[i].limit) else { return };
        let body = json!({"limit_price": format!("{:.2}", c.limit), "client_order_id": new_id}).to_string();
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
        let reply = match self.call(Method::Patch, &format!("/v2/orders/{bid}"), Some(&body)) {
            Ok(v) => Some(v),
            // A failed or unclear PATCH (for example a timeout): the replacement may exist. Read it by its new client id, as after a failed POST; adopt
            // it if it exists, and never send the same id again.
            Err(e) => match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={new_id}"), None) {
                Ok(v) if v["client_order_id"].as_str() == Some(new_id.as_str()) => {
                    self.log_soft(json!({"kind": "paper_note", "client_order_id": new_id, "note": "the replacement exists at the broker although the PATCH failed: it is adopted", "error": e}));
                    Some(v)
                }
                Err(e2) if e2.starts_with("HTTP 404") => {
                    self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": old_id, "error": e, "note": "the failed reprice: the broker has no replacement; the order keeps working at its old limit"}));
                    None
                }
                other => {
                    let why = format!("the PATCH of a reprice failed ({e}) and the state of the replacement {new_id} is not known ({other:?})");
                    self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": new_id, "error": why}));
                    self.failed.get_or_insert("the state of an order is not known".into());
                    None
                }
            },
        };
        if let Some(v) = reply {
            self.adopt_replacement(i, &new_id, &c, &v, &old_id, old_limit);
        }
    }

    /// The tracked order `i` follows its replacement `v` (the reply of the PATCH, or the read by the new client id): the reply must match the
    /// request (the new id, the new limit, the same symbol, side and quantity); else the run stops.
    fn adopt_replacement(&mut self, i: usize, new_id: &str, c: &Chosen, v: &Value, old_id: &str, old_limit: f64) {
        let mut t = std::mem::replace(&mut self.tracked[i], Tracked::blank());
        let (keep_id, keep_limit, keep_fill, keep_avg) = (t.client_order_id.clone(), t.limit, t.filled_qty, t.filled_avg);
        t.client_order_id = new_id.to_string();
        t.limit = c.limit;
        t.filled_qty = 0;
        t.filled_avg = 0.0;
        match verify_order(&t, v) {
            Ok(()) => {
                t.broker_id = v["id"].as_str().map(String::from);
                t.status = v["status"].as_str().unwrap_or("unknown").to_string();
                t.bid = c.bid;
                t.ask = c.ask;
                t.request["limit_price"] = json!(format!("{:.2}", c.limit));
                t.request["client_order_id"] = json!(new_id);
                if let Err(m) = self.apply_fill(&mut t, v) {
                    self.failed.get_or_insert(m);
                }
                self.log_soft(json!({"kind": "paper_replace", "client_order_id": new_id, "replaces": old_id, "old_limit": old_limit, "limit": c.limit, "bid": c.bid, "broker": order_view(v), "note": "6 e: the working close follows the bid (a replacement counts as an order)"}));
            }
            Err(m) => {
                (t.client_order_id, t.limit, t.filled_qty, t.filled_avg) = (keep_id, keep_limit, keep_fill, keep_avg);
                self.failed.get_or_insert(m.clone());
                self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": new_id, "error": m}));
            }
        }
        self.tracked[i] = t;
    }

    /// The engine follows the broker: when an order of a decision has ended (filled, cancelled, expired, rejected, or refused by the checks) and its
    /// simulator result is known, a different filled quantity is a `paper_sync` line and a difference for the engine. Never an order. Not in a dry run.
    fn check_syncs(&mut self) {
        if self.tr.is_none() {
            return;
        }
        for i in 0..self.tracked.len() {
            let t = &self.tracked[i];
            if t.synced || t.dry || !t.done() || (t.decision_id.is_none() && t.client_order_id.is_empty()) {
                continue;
            }
            // A close that the program made by itself (no decision, so no simulator fill): the engine follows its fill.
            let sim = match (t.decision_id, t.sim.clone()) {
                (None, _) => json!({"kind": "none"}),
                (Some(_), Some(x)) => x,
                (Some(_), None) => continue,
            };
            let sim_qty = if sim["kind"] == "fill" { sim["qty"].as_i64().unwrap_or(0) } else { 0 };
            let (broker_qty, side, id) = (t.filled_qty, t.side, t.decision_id);
            self.tracked[i].synced = true;
            if broker_qty == sim_qty {
                continue;
            }
            // The price of the difference: the broker fill price for a stock fill that the simulator did not make; else the simulator price that is
            // undone. An option fill is in premium, not in the stock price of the simulator, so it uses the simulator price or the mid.
            let sim_price = sim["fill_price"].as_f64();
            let price = if broker_qty > sim_qty && !self.is_option() { Some(self.tracked[i].filled_avg) } else if sim_qty > 0 { sim_price } else { None };
            let cid = self.tracked[i].client_order_id.clone();
            let status = self.tracked[i].status.clone();
            self.log_soft(json!({"kind": "paper_sync", "client_order_id": cid, "decision_id": id, "broker_status": status, "broker_filled_qty": broker_qty, "simulator_filled_qty": sim_qty, "broker_pos": self.broker_pos, "note": "the engine position follows the broker; no order is sent for this"}));
            self.syncs.push(super::engine::BrokerSync { decision_id: id, side, broker_qty, sim_qty, price });
        }
    }

    /// A cancel counts as an order for the cap of 10 a day and for the cap of 6 a minute (control 6): count it when the request is made.
    fn count_cancel(&mut self) {
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
    }

    fn update_from(&mut self, i: usize, v: &Value) {
        let (want_id, want_cid) = (self.tracked[i].broker_id.clone(), self.tracked[i].client_order_id.clone());
        if v["id"].as_str() != want_id.as_deref() || v["client_order_id"].as_str() != Some(want_cid.as_str()) {
            let why = "the reply to a read of an order is for another order".to_string();
            self.failed.get_or_insert(why.clone());
            self.log_soft(json!({"kind": "paper_error", "client_order_id": want_cid, "stage": "status check", "error": why}));
            return;
        }
        let mut t = std::mem::replace(&mut self.tracked[i], Tracked::blank());
        let (old_status, old_fq) = (t.status.clone(), t.filled_qty);
        if let Err(why) = self.apply_fill(&mut t, v) {
            self.failed.get_or_insert(why.clone());
            self.log_soft(json!({"kind": "paper_error", "client_order_id": t.client_order_id, "stage": "status check", "error": why}));
            self.tracked[i] = t;
            return;
        }
        t.status = v["status"].as_str().unwrap_or(&t.status).to_string();
        if t.status != old_status || t.filled_qty != old_fq {
            let view = order_view(v);
            self.log_soft(json!({"kind": "paper_status", "client_order_id": t.client_order_id, "broker": view}));
            t.broker = Some(view);
        }
        self.tracked[i] = t;
    }

    /// Cancel every open order of the symbol at the broker. It skips the request budget and the error count.
    fn cancel_all(&mut self, why: &str) -> usize {
        if !self.started {
            return 0; // `start` did not complete: an open order may be the person's own
        }
        let mut cancelled = 0;
        let path = if self.is_option() { format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}") } else { format!("/v2/orders?status=open&symbols={}&limit=50", self.symbol) };
        match self.call_critical(Method::Get, &path, None) {
            Ok(Value::Array(list)) => {
                for o in list {
                    let cid = o["client_order_id"].as_str().unwrap_or("");
                    if !self.is_ours(cid) {
                        self.log_soft(json!({"kind": "paper_note", "note": "an open order that this program did not send is left open", "broker_order_id": o["id"]}));
                        continue;
                    }
                    if let Some(id) = o["id"].as_str() {
                        let r = self.call_critical(Method::Delete, &format!("/v2/orders/{id}"), None);
                        self.count_cancel();
                        cancelled += usize::from(r.is_ok());
                        self.log_soft(json!({"kind": "paper_cancel", "reason": why, "broker_order_id": id, "ok": r.is_ok()}));
                    }
                }
            }
            other => self.log_soft(json!({"kind": "paper_error", "stage": "list open orders at the stop", "error": format!("{other:?}").chars().take(200).collect::<String>()})),
        }
        cancelled
    }

    // ------------------------------------------------------------ step B: one long call

    /// The market calendar for the dates `today` to `expiry`: holidays and early closes (`GET /v2/calendar` on the paper host). A calendar that is
    /// held and has the expiry day is used again.
    fn read_calendar(&mut self, today: &str, expiry: &str) -> Result<option::MarketCalendar, String> {
        if let Some(c) = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).filter(|c| c.is_trading_day(expiry)) {
            return Ok(c.clone());
        }
        // The read starts 14 calendar days before today, so that the last trading days before an expiry are known also on the expiry day itself.
        let start = crate::trading::calendar::parse_iso(today).map(|d| crate::trading::calendar::iso(d - CALENDAR_BACK_DAYS)).ok_or_else(|| format!("the date '{today}' is not valid"))?;
        let v = self.call(Method::Get, &format!("/v2/calendar?start={start}&end={expiry}"), None).map_err(|e| format!("the market calendar is not readable: {e}"))?;
        let cal = option::MarketCalendar::parse(&v).map_err(|e| format!("the market calendar is not readable: {e}"))?;
        if let Some(o) = self.opt.as_mut() {
            o.calendar = Some(cal.clone());
        }
        Ok(cal)
    }

    /// The contract of an entry (control 6 b to d and A-158): the expiry nearest to 21 days; at that expiry, the strike nearest to the quote whose debit
    /// (limit x 100) is at most 5% of the sleeve capital and which passes every quote test of control 6 c. If none passes, the entry is refused.
    /// A real run also needs the market calendar (the expiry is a trading day) and an expiry that is not after the end of the order task.
    /// All prices are from the indicative feed. The age of a quote is measured from the read of the snapshots.
    fn option_entry(&mut self, spot: f64) -> Result<Chosen, Vec<String>> {
        let strict = self.tr.is_some();
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let under = self.symbol.clone();
        let cap = self.facts.capital.map(|c| c * LIMITS.order_pct / 100.0);
        if strict && cap.is_none() {
            return Err(vec!["the sleeve capital is not known: the debit cannot be tested against the 5% cap".into()]);
        }
        let (from, to) = option::expiry_window(&today).map_err(|e| vec![e])?;
        // The reads of the option feed count in the request budget of the sleeve (the contract list and each chunk of snapshots).
        if strict && !self.budget.take(self.now_ms) {
            return Err(vec!["the request budget of the minute is used: the contract list is not read".into()]);
        }
        let list = {
            let feed = &mut self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?.feed;
            feed.contracts(&under, &from, &to, spot - option::STRIKE_BELOW, spot * (1.0 + option::STRIKE_ABOVE_SHARE)).map_err(|e| vec![format!("the contract list is not readable: {e}")])?
        };
        let ranked = option::rank_contracts(&today, spot, &under, &list).map_err(|e| vec![e])?;
        let expiry = ranked.first().map(|c| c.expiry.clone()).ok_or_else(|| vec!["no strike is listed at the chosen expiry".to_string()])?;
        if strict {
            let cal = self.read_calendar(&today, &expiry).map_err(|e| vec![format!("{e}: fail closed, no entry")])?;
            if !cal.is_trading_day(&expiry) {
                return Err(vec![format!("the expiry {expiry} is not a trading day in the market calendar (a holiday or a weekend)")]);
            }
            // Control 6 e (2026-12-02): never open a call whose close window is open already (the program would sell it at once). With an expiry
            // of at least 7 days this cannot happen in a real calendar; the test keeps it so.
            if option::program_close_due(&expiry, self.now_ms.div_euclid(1000), &cal) {
                let (from, secs) = option::close_window_from(&expiry, &cal);
                return Err(vec![format!("the expiry {expiry}: its close window of 6 e opens {from} {:02}:{:02} New York and is open now, so no entry (the program would sell the call to close at once)", secs / 3600, secs % 3600 / 60)]);
            }
            match self.task_end.as_deref() {
                Some(end) if expiry.as_str() > end => return Err(vec![format!("the expiry {expiry} is after the end {end} of the order task: the position would outlive the permission, so no entry")]),
                Some(_) => {}
                None => return Err(vec!["the end date of the order task is not known: the expiry cannot be tested against it, so no entry".into()]),
            }
        }
        let days = crate::trading::calendar::parse_iso(&expiry).zip(crate::trading::calendar::parse_iso(&today)).map_or(0, |(e, t)| e - t);
        let mut why: Vec<String> = vec![];
        let mut tested = 0usize;
        // The strikes nearest the money first, in chunks of snapshots: the search stops at the first chunk that has a strike that passes.
        for chunk in ranked.chunks(option::QUOTE_CHUNK) {
            let symbols: Vec<String> = chunk.iter().map(|c| c.symbol.clone()).collect();
            if strict && !self.budget.take(self.now_ms) {
                return Err(vec!["the request budget of the minute is used: the option snapshots are not read".into(), why.join(" | ")]);
            }
            let quotes = {
                let feed = &mut self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?.feed;
                feed.quotes(&symbols).map_err(|e| vec![format!("the option quotes are not readable: {e}")])?
            };
            let read_secs = (self.clock)();
            for c in chunk {
                tested += 1;
                let q = quotes.iter().find(|q| q.symbol == c.symbol);
                let (oi, oi_source) = match (q.and_then(|q| q.open_interest), c.open_interest) {
                    (Some(x), _) => (Some(x), "the snapshot"),
                    (None, Some(x)) => (Some(x), "the contract list (the count of the day before)"),
                    (None, None) => (None, "none"),
                };
                let eq = match option::check_entry_quote(q, oi, read_secs) {
                    Ok(eq) => eq,
                    Err(r) => {
                        if why.len() < 8 {
                            why.push(format!("contract {} (indicative feed): {}", c.symbol, r.join("; ")));
                        }
                        continue;
                    }
                };
                let limit = option::cents_down(eq.ask);
                let debit = limit * option::MULTIPLIER as f64;
                if let Some(cap) = cap.filter(|cap| debit > *cap + 1e-9) {
                    if why.len() < 8 {
                        why.push(format!("contract {}: the debit {debit:.2} USD (limit {limit:.2} x 100) is over {}% of the sleeve capital, {cap:.2} USD", c.symbol, LIMITS.order_pct));
                    }
                    continue;
                }
                let age = q.and_then(|q| q.quote_t).map_or(-1, |t| read_secs - t);
                return Ok(Chosen { symbol: c.symbol.clone(), expiry: c.expiry.clone(), strike: c.strike, bid: eq.bid, ask: eq.ask, limit, oi: oi.unwrap_or(0.0), oi_source, days, age_secs: age, tried: why.clone() });
            }
        }
        Err(vec![format!("no strike of the expiry {expiry} passes the debit cap of 6 b and the quote tests of 6 c ({tested} strikes tested, the nearest to {spot:.2} first)"), why.join(" | ")])
    }

    /// The close: the held contract, a bid, and a fresh quote (the age is measured from the read of the snapshot). The limit is the bid, never below it.
    fn option_exit(&mut self) -> Result<Chosen, Vec<String>> {
        if self.tr.is_some() && !self.budget.take(self.now_ms) {
            return Err(vec!["the request budget of the minute is used: the option quote is not read".into()]);
        }
        let o = self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?;
        let (sym, expiry) = o.contract.clone().ok_or_else(|| vec!["this run has no option contract to close".to_string()])?;
        let quotes = o.feed.quotes(std::slice::from_ref(&sym)).map_err(|e| vec![format!("contract {sym}: the option quote is not readable: {e}")])?;
        let now = (self.clock)();
        let q = quotes.iter().find(|q| q.symbol == sym);
        let eq = option::check_exit_quote(q, now).map_err(|mut v| {
            v.insert(0, format!("contract {sym} (indicative feed)"));
            v
        })?;
        let strike = option::parse_occ(&sym).map_or(0.0, |x| x.strike);
        Ok(Chosen { symbol: sym, expiry, strike, bid: eq.bid, ask: q.and_then(|q| q.ask).unwrap_or(0.0), limit: option::cents_up(eq.bid), oi: 0.0, oi_source: "not tested for a close", days: 0, age_secs: q.and_then(|q| q.quote_t).map_or(-1, |t| now - t), tried: vec![] })
    }

    fn decision_option(&mut self, ctx: &DecisionCtx) {
        let mut t = Tracked { decision_id: Some(ctx.id), side: ctx.side, qty: ctx.qty.min(LIMITS.max_qty).max(0), mult: option::MULTIPLIER, decision_ms: ctx.input.read_ms, written: false, ..Tracked::blank() };
        if self.stopped {
            t.refused.push("the run is stopped: no new order".into());
            self.finish_refused(t);
            return;
        }
        // The trading window first: outside it no contract is chosen and no request is made.
        if let Some(why) = window_refusal(&self.window(), crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1, ctx.side) {
            t.refused.push(why);
            self.finish_refused(t);
            return;
        }
        // Control 6 a: no second entry while a position is held or a buy order is open. This is tested BEFORE the contract is chosen, so that a
        // refused entry never replaces the contract that the exit and the daily mark use.
        if ctx.side == Side::Buy && (self.broker_pos != 0 || self.open_qty(Side::Buy) > 0) {
            t.refused.push(format!("an option position is held or a buy order is open: at most one open option position for the sleeve (control 6 a), so no second entry (position {})", self.broker_pos));
            self.finish_refused(t);
            return;
        }
        let r = if ctx.side == Side::Buy { self.option_entry(ctx.input.mid()) } else { self.option_exit() };
        match r {
            Ok(c) => {
                println!("  OPTION {} (indicative feed): {} expiry {} ({} days) strike {:.2}, bid {:.2} ask {:.2}, limit {:.2}, max loss at entry {:.2} USD (limit x 100), open interest {:.0} from {}, quote age {} s", if ctx.side == Side::Buy { "to open" } else { "to close" }, c.symbol, c.expiry, c.days, c.strike, c.bid, c.ask, c.limit, c.limit * option::MULTIPLIER as f64, c.oi, c.oi_source, c.age_secs);
                self.log_soft(json!({"kind": "paper_contract", "decision_id": ctx.id, "price_source": "indicative", "symbol": c.symbol, "expiry": c.expiry, "strike": c.strike, "bid": c.bid, "ask": c.ask, "limit": c.limit, "open_interest": c.oi, "open_interest_source": c.oi_source, "quote_age_secs": c.age_secs, "days_to_expiry": c.days, "tried_before": c.tried}));
                t.symbol = c.symbol.clone();
                t.limit = c.limit;
                t.bid = c.bid;
                t.ask = c.ask;
                self.submit(t);
                // The contract that the run holds is set only after the broker accepted the order (or, in a dry run, the order was written).
                if ctx.side == Side::Buy && self.tracked.last().is_some_and(|x| x.refused.is_empty() && x.status != "failed") {
                    if let Some(o) = self.opt.as_mut() {
                        o.contract = Some((c.symbol, c.expiry));
                    }
                }
            }
            Err(reasons) => {
                t.refused = reasons;
                self.finish_refused(t);
            }
        }
    }

    /// The calendar for the ALERT of a held contract: the one that is held, else one read (a failed read is not repeated for 5 minutes). `None`: not
    /// known (a dry run, or the read failed): the ALERT then uses the early weekday rule.
    fn calendar_for_alert(&mut self, expiry: &str) -> Option<option::MarketCalendar> {
        self.tr.as_ref()?;
        if let Some(c) = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).filter(|c| c.is_trading_day(expiry)) {
            return Some(c.clone());
        }
        if self.opt.as_ref().and_then(|o| o.calendar_failed_ms).is_some_and(|t| self.now_ms - t < 300_000) {
            return None;
        }
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        match self.read_calendar(&today, expiry) {
            Ok(c) => Some(c),
            Err(e) => {
                if let Some(o) = self.opt.as_mut() {
                    o.calendar_failed_ms = Some(self.now_ms);
                }
                self.log_soft(json!({"kind": "paper_error", "stage": "market calendar", "error": e}));
                None
            }
        }
    }

    /// Each loop of a step B run: the preview once, the mark of the held contract, the ALERT line, the check of the account positions and of the notices.
    fn option_poll(&mut self, input: &Input) {
        let now_secs = self.now_ms.div_euclid(1000);
        if self.opt.as_ref().is_some_and(|o| !o.previewed) {
            if let Some(o) = self.opt.as_mut() {
                o.previewed = true;
            }
            self.option_preview(input.mid());
        }
        let held = self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos != 0);
        if let Some((sym, expiry)) = held {
            // The mark for the daily stop: the bid, zero with no bid or no snapshot (control 6 e). A failed read of the feed is a logged error and
            // counts with the API errors; the last mark stays (it is never set to zero by an error that nobody sees).
            let quote = self.opt.as_mut().map(|o| o.feed.quotes(std::slice::from_ref(&sym)));
            match quote {
                Some(Ok(v)) => {
                    let q = v.iter().find(|q| q.symbol == sym);
                    if q.is_none() {
                        self.log_soft(json!({"kind": "paper_note", "note": "the feed has no snapshot of the held contract: the mark is zero (control 6 e)", "symbol": sym}));
                    }
                    let mark = option::mark_bid(q);
                    if let Some(o) = self.opt.as_mut() {
                        o.mark = mark;
                        o.feed_errors = 0;
                    }
                }
                Some(Err(e)) => {
                    let n = self.opt.as_mut().map_or(0, |o| {
                        o.feed_errors += 1;
                        o.feed_errors
                    });
                    let e = self.clean(&e);
                    self.log_soft(json!({"kind": "paper_error", "stage": "option mark", "error": e, "feed_errors_in_a_row": n, "mark_kept": self.opt.as_ref().map(|o| o.mark)}));
                    if n >= MAX_API_ERRORS {
                        self.failed.get_or_insert(format!("{MAX_API_ERRORS} reads of the option feed failed in a row: the mark of the position is not known"));
                    }
                }
                None => {}
            }
            let cal = self.calendar_for_alert(&expiry);
            if let Some(line) = option::alert_line(&sym, &expiry, now_secs, cal.as_ref()) {
                let mark = self.opt.as_ref().map(|o| o.mark);
                println!("  {line}");
                self.log_soft(json!({"kind": "paper_alert", "alert": line, "mark_bid_indicative": mark}));
            }
            // 6 e by the program (G5): inside the close window (from 30 minutes before the deadline of the trading day before the last trading day
            // before the expiry, to the expiry day) the run sells the call to close by itself, whatever the signal (the ALERT stays). Never after a
            // stop or a kill: `submit` refuses then.
            if cal.as_ref().is_some_and(|c| option::program_close_due(&expiry, now_secs, c)) {
                self.program_close_step(input, "6 e: the close window (from 14:30 of the trading day before the last trading day before the expiry, to the expiry day); the program sells the call to close with one working order", true);
            }
        }
        if self.tr.is_some() && self.failed.is_none() && self.started {
            self.option_account_checks();
        }
    }

    /// Control 6 e: an option position that no order of ours made, or an exercise or assignment notice, is a stop of control 4.
    fn option_account_checks(&mut self) {
        let idle = !self.tracked.iter().any(Tracked::open);
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_position_read_ms >= OPTION_POSITION_EVERY_MS);
        if idle && due {
            if let Some(o) = self.opt.as_mut() {
                o.last_position_read_ms = self.now_ms;
            }
            if let Ok(v) = self.call(Method::Get, "/v2/positions", None) {
                if let Ok(ps) = parse_option_positions(&v) {
                    let ours = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone());
                    let bad = ps.iter().find(|p| !(self.broker_pos != 0 && Some(&p.symbol) == ours.as_ref() && p.qty == self.broker_pos));
                    if let Some(p) = bad {
                        let why = format!("an option position that no order of ours made: {} quantity {} (our quantity {}): a stop of control 4 (control 6 e)", p.symbol, p.qty, self.broker_pos);
                        self.log_soft(json!({"kind": "paper_error", "stage": "position check", "error": why}));
                        self.failed.get_or_insert(why);
                    } else if self.broker_pos != 0 && !ps.iter().any(|p| Some(&p.symbol) == ours.as_ref()) {
                        // The close-only process of the sleeve (another container) may have sold the call: a filled sell of today with the
                        // sleeve's prefix that covers our quantity. That is a planned end of this loop (not a breach); else a stop of control 4.
                        if let Some(cid) = ours.as_deref().and_then(|sym| self.own_sell_today(sym)) {
                            let why = format!("our call was sold to close by another process of the sleeve (client id {cid}): the run ends (a planned stop, not a breach)");
                            self.log_soft(json!({"kind": "paper_note", "note": why}));
                            self.failed.get_or_insert(why);
                        } else {
                            let why = format!("our option position of {} quantity is gone from the account (exercise, assignment or a person closed it): a stop of control 4 (control 6 e)", self.broker_pos);
                            self.log_soft(json!({"kind": "paper_error", "stage": "position check", "error": why}));
                            self.failed.get_or_insert(why);
                        }
                    }
                }
            }
        }
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_notice_read_ms >= OPTION_NOTICE_EVERY_MS);
        if due && self.failed.is_none() {
            if let Some(o) = self.opt.as_mut() {
                o.last_notice_read_ms = self.now_ms;
            }
            let after = ny_midnight(self.now_ms.div_euclid(1000) - 86_400);
            if let Ok(Value::Array(n)) = self.call(Method::Get, &format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={after}"), None) {
                if !n.is_empty() {
                    let why = format!("{} expiry, exercise or assignment notice(s): a stop of control 4 (control 6 e)", n.len());
                    self.log_soft(json!({"kind": "paper_error", "stage": "notice check", "error": why}));
                    self.failed.get_or_insert(why);
                }
            }
        }
    }

    /// At the first input of a step B run: what the run would choose now, and the result of each check of control 6 (a read of the data, no order).
    fn option_preview(&mut self, spot: f64) {
        println!("  OPTION PREVIEW (step B, a long {} call; all option prices are from the indicative feed, not OPRA):", self.symbol);
        let held = self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos != 0);
        if let Some((sym, exp)) = held {
            println!("    the run holds {sym} (expiry {exp}); control 6 a: no second option position; the rule may sell it to close at the bid");
            self.log_soft(json!({"kind": "paper_option_preview", "holds": sym}));
            return;
        }
        match self.option_entry(spot) {
            Ok(c) => {
                println!("    would choose {} expiry {} ({} days; rule 7 to 45, nearest to {}), strike {:.2} (the nearest to the SPY mid {spot:.2} that passes 6 c; a dry run does not read the account, so the 5% cap of the sleeve is not applied here: a --send run can choose a strike further out), indicative bid {:.2} ask {:.2}", c.symbol, c.expiry, c.days, option::TARGET_DAYS, c.strike, c.bid, c.ask);
                println!("    6 b: limit {:.2} x 100 = max loss {:.2} USD (counts for the 5% cap, the 10% position limit, the gross exposure and the cash)", c.limit, c.limit * option::MULTIPLIER as f64);
                println!("    6 c: limit {:.2} is at most the ask {:.2}; quote age {} s (at most {}); spread {:.1}% of the mid (at most {:.0}%); open interest {:.0} from {} (at least {:.0}): all pass", c.limit, c.ask, c.age_secs, option::MAX_QUOTE_AGE_SECS, (c.ask - c.bid) / ((c.ask + c.bid) / 2.0) * 100.0, option::MAX_SPREAD_SHARE * 100.0, c.oi, c.oi_source, option::MIN_OPEN_INTEREST);
                println!("    6 a: at most one open option position, 1 contract, no short leg, no multi-leg order, the program never exercises; 6 e: ALERT lines from the first loop of the last two trading days before {}", c.expiry);
                if self.tr.is_none() {
                    println!("    (a dry run does not read the account or the market calendar: the 5% cap of the sleeve, the cash, the trading day of the expiry and the end of the task are checked in a --send run)");
                }
                self.log_soft(json!({"kind": "paper_option_preview", "price_source": "indicative", "symbol": c.symbol, "expiry": c.expiry, "strike": c.strike, "bid": c.bid, "ask": c.ask, "limit": c.limit, "max_loss": c.limit * option::MULTIPLIER as f64, "open_interest": c.oi, "open_interest_source": c.oi_source, "quote_age_secs": c.age_secs, "days_to_expiry": c.days}));
            }
            Err(r) => {
                println!("    the run would REFUSE an entry now: {}", r.join("; "));
                self.log_soft(json!({"kind": "paper_option_preview", "refused": r}));
            }
        }
    }

    /// `flat_at_close`: between the no-new time and the latest time the program sells our long position (a limit at the bid, a day order). It tries
    /// again every 30 s while no sell is open. It never runs after a stop or a kill (`submit` refuses then), and the cap of 10 orders holds.
    fn flat_at_close_step(&mut self, input: &Input) {
        if !self.flat_at_close {
            return;
        }
        let w = self.window();
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if tod < w.no_new || tod >= w.latest {
            return;
        }
        self.program_close_step(input, "flat at the close: the task asks the program to close our position", false);
    }

    /// A close that the program makes by itself (flat at the close, 6 e): a sell of our position with a limit at the bid, a day order. It tries again
    /// every 30 s while no sell is open and the position is held. Never after a stop, a kill or a failure (`submit` refuses a stopped run and a kill
    /// file), and the cap of 10 orders holds. The engine follows the fill (`check_syncs`).
    fn program_close_step(&mut self, input: &Input, note: &str, working: bool) {
        if self.stopped || self.failed.is_some() || self.broker_pos <= 0 || !(self.tr.is_none() || self.started) {
            return;
        }
        let last_try = self.last_flat_try_ms.max(self.last_expiry_close_try_ms);
        if self.open_qty(Side::Sell) > 0 || (last_try > 0 && self.now_ms - last_try < 30_000) {
            return;
        }
        self.last_flat_try_ms = self.now_ms;
        self.last_expiry_close_try_ms = self.now_ms;
        // 6 e, two processes (the main loop and a close-only firing, no shared disk): the broker is the only common truth. No new close while an order
        // of the sleeve is open at the broker; the ids of the closes that the other process sent are learned first.
        if working && self.is_option() && self.tr.is_some() {
            if let Err(why) = self.close_precheck() {
                self.log_soft(json!({"kind": "paper_note", "note": "no close now: another close of the sleeve is open at the broker, or the orders of the sleeve are not readable; it is read again in 30 s", "why": why}));
                return;
            }
            if self.broker_pos <= 0 || self.open_qty(Side::Sell) > 0 {
                return; // the precheck took over an open close (close-only), or the close of the other process filled
            }
        }
        let qty = self.broker_pos.min(LIMITS.max_qty);
        let mut t = Tracked { decision_id: None, side: Side::Sell, qty, decision_ms: input.read_ms, written: false, ..Tracked::blank() };
        if working && self.is_option() {
            let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
            t.fixed_id = Some(self.fixed_close_id(&date));
        }
        if self.is_option() {
            t.mult = option::MULTIPLIER;
            match self.option_exit() {
                Ok(c) => {
                    t.symbol = c.symbol;
                    t.limit = c.limit;
                    t.bid = c.bid;
                    t.ask = c.ask;
                }
                Err(r) => {
                    t.refused = r;
                    self.finish_refused(t);
                    return;
                }
            }
        } else {
            t.symbol = self.symbol.clone();
            t.limit = cents(input.bid);
            t.bid = input.bid;
            t.ask = input.ask;
        }
        self.log_soft(json!({"kind": "paper_note", "note": note, "qty": qty, "symbol": t.symbol}));
        self.closing_by_program = working;
        self.submit(t);
        self.closing_by_program = false;
        // 6 e: ONE working day order (no cancel after 30 s, so the cap is not spent); its limit follows the bid at most every 5 minutes.
        if working {
            if let Some(last) = self.tracked.last_mut().filter(|x| x.decision_id.is_none() && x.refused.is_empty() && !x.dry) {
                last.working = true;
            }
        }
    }

    /// The deterministic client id of the FIRST program close of a day for the sleeve (control 6 e): `fa-<date>-<sleeve>-<strategy>-<tag>-0000`. It has
    /// the sleeve prefix, so the ledger and the cap count it. The counter 0000 is never made by `next_id` (it starts at 0001). The main loop and a
    /// close-only firing make the same id, so the broker keeps one of two simultaneous closes and refuses the other as a duplicate.
    fn fixed_close_id(&self, date: &str) -> String {
        format!("{}0000", self.id_prefix(date))
    }

    fn count_api_error(&mut self) {
        self.api_errors += 1;
        if self.api_errors >= MAX_API_ERRORS {
            self.failed.get_or_insert(format!("{MAX_API_ERRORS} API errors in a row"));
        }
    }

    /// After a refusal of a client id: is there an order of that id at the broker that is a sell of the same contract? (Read by client id; it does not
    /// count as an API error.)
    fn other_process_sent(&mut self, id: &str, t: &Tracked) -> bool {
        match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={id}"), None) {
            Ok(v) => v["client_order_id"].as_str() == Some(id) && v["side"].as_str() == Some("sell") && v["symbol"].as_str() == Some(t.symbol.as_str()),
            Err(_) => false,
        }
    }

    /// Before a program close is sent (control 6 e, two processes): read the open orders of the sleeve and the orders of the sleeve today at the broker.
    /// `Err(why)`: no close now (an order of the sleeve that this process did not send is open, or the reads failed): the caller tries again in 30 s.
    /// `Ok(())`: no such order; the closes of the other process that ended are in `known_ids` (so they are not a stop at the send), and the counter and
    /// the count of the day are not below the broker's. A close-only run takes over an open sell of the held call (`adopt_foreign_close`): it follows
    /// and reprices it. The main loop only waits.
    /// The client id of a filled sell of `sym` of today with the sleeve's prefix whose filled quantity covers our position (the close of another
    /// process of the sleeve), or `None` (also when the orders cannot be read: the caller then stops as control 4).
    fn own_sell_today(&mut self, sym: &str) -> Option<String> {
        let (sleeve, opt, under) = (self.sleeve_name(), self.is_option(), self.symbol.clone());
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let all = self.call(Method::Get, &format!("/v2/orders?status=all&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).ok()?;
        let (tag, mult, strategy) = (self.tag(), self.mult(), self.strategy.clone());
        let mine = parse_orders_with(&all, &sleeve, &strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).ok()?;
        let held = self.broker_pos.abs();
        mine.iter().find(|o| o.side == Side::Sell && o.symbol == sym && o.filled_qty >= held && !self.tracked.iter().any(|t| t.client_order_id == o.client_order_id)).map(|o| o.client_order_id.clone())
    }

    fn close_precheck(&mut self) -> Result<(), String> {
        let (sleeve, opt, under) = (self.sleeve_name(), self.is_option(), self.symbol.clone());
        let open = self.call(Method::Get, &format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}"), None).map_err(|e| format!("cannot read the open orders: {e}"))?;
        let list = open.as_array().ok_or("cannot read the open orders: the reply is not a list")?;
        if list.len() >= MAX_ORDER_LIST {
            return Err("cannot read the open orders: the list is full, so it may be cut".into());
        }
        let mut wait = None;
        for o in list {
            let osym = o["symbol"].as_str().unwrap_or("");
            let cid = o["client_order_id"].as_str().unwrap_or("");
            if !(osym == under || option::is_option_of(osym, &under)) || known_sleeve_of(cid) != Some(sleeve.as_str()) {
                continue; // not an order of this sleeve: the check before the send judges it
            }
            let id = o["id"].as_str().unwrap_or("");
            if !id.is_empty() && self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                continue; // ours
            }
            if self.close_only && self.adopt_foreign_close(o) {
                continue;
            }
            wait = Some(format!("an open order of sleeve {sleeve} that this process does not track (client id {cid}): no new close while it is open"));
        }
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let all = self.call(Method::Get, &format!("/v2/orders?status=all&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).map_err(|e| format!("cannot read the orders of today: {e}"))?;
        let (tag, mult, strategy) = (self.tag(), self.mult(), self.strategy.clone());
        let mine = parse_orders_with(&all, &sleeve, &strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).map_err(|e| format!("cannot read the orders of today: {e}"))?;
        for o in mine.iter().filter(|o| o.side == Side::Sell && option::parse_occ(&o.symbol).is_some()) {
            self.known_ids.insert(o.client_order_id.clone());
            self.counter = self.counter.max(o.counter.unwrap_or(0));
        }
        self.orders_today = self.orders_today.max(counted_orders(&mine));
        wait.map_or(Ok(()), Err)
    }

    /// A close-only run takes over an open order of its sleeve (the working close of the main loop) when it is a limit day sell of the held call for
    /// the whole position with no fill: it is then tracked as a working order (polled, repriced every 5 minutes at most). `false`: not takeable; the run waits.
    fn adopt_foreign_close(&mut self, o: &Value) -> bool {
        let held = self.opt.as_ref().and_then(|x| x.contract.as_ref()).map(|c| c.0.clone());
        let (cid, id) = (o["client_order_id"].as_str().unwrap_or(""), o["id"].as_str().unwrap_or(""));
        let ok = held.as_deref() == o["symbol"].as_str()
            && !id.is_empty()
            && !cid.is_empty()
            && o["side"].as_str() == Some("sell")
            && o["type"].as_str() == Some("limit")
            && o["time_in_force"].as_str() == Some("day")
            && num(&o["qty"]).is_some_and(|q| q >= 1.0 && q.fract() == 0.0 && q as i64 <= self.broker_pos)
            && num(&o["filled_qty"]).unwrap_or(0.0) == 0.0
            && matches!(o["status"].as_str(), Some("new" | "accepted" | "pending_new" | "partially_filled" | "pending_replace" | "accepted_for_bidding"))
            && num(&o["limit_price"]).is_some_and(|p| p > 0.0);
        if !ok {
            return false;
        }
        let qty = num(&o["qty"]).unwrap_or(1.0) as i64;
        let t = Tracked {
            client_order_id: cid.to_string(),
            symbol: o["symbol"].as_str().unwrap_or("").to_string(),
            mult: option::MULTIPLIER,
            side: Side::Sell,
            qty,
            limit: num(&o["limit_price"]).unwrap_or(0.0),
            decision_ms: self.now_ms,
            broker_id: Some(id.to_string()),
            broker: Some(order_view(o)),
            status: o["status"].as_str().unwrap_or("accepted").to_string(),
            sent_ms: o["submitted_at"].as_str().and_then(crate::market::alpaca::parse_rfc3339).map_or(self.now_ms, |s| s * 1000),
            working: true,
            synced: true,
            ..Tracked::blank()
        };
        self.known_ids.insert(cid.to_string());
        self.seen_ids.insert(cid.to_string());
        self.log_soft(json!({"kind": "paper_note", "client_order_id": cid, "note": "close-only: an open close of the sleeve (another process) is taken over: this run follows it and reprices it (at most every 5 minutes)", "limit": t.limit}));
        println!("  close-only: following the open close {cid} of the sleeve (limit {:.2})", t.limit);
        self.tracked.push(t);
        true
    }

    // ------------------------------------------------------------ `fa algo run --close-only`

    /// The call that the sleeve holds (symbol, expiry), from the start.
    pub fn close_only_held(&self) -> Option<(String, String)> {
        self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos > 0)
    }

    /// Is the close window of 6 e open for the held call at `now_ms`? `Ok(None)`: open. `Ok(Some(text))`: not yet (the text says when it opens).
    /// `Err`: the calendar is not known (the start reads it; fail closed).
    pub fn close_only_window(&self, now_ms: i64) -> Result<Option<String>, String> {
        let (sym, expiry) = self.close_only_held().ok_or("the sleeve holds no call")?;
        let cal = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).ok_or("the market calendar is not known")?;
        if option::program_close_due(&expiry, now_ms.div_euclid(1000), cal) {
            return Ok(None);
        }
        let (from, secs) = option::close_window_from(&expiry, cal);
        Ok(Some(format!("close-only: the sleeve {} holds {sym} (expiry {expiry}); its close window opens {from} {:02}:{:02} New York: nothing to do now", self.sleeve_name(), secs / 3600, secs % 3600 / 60)))
    }

    /// The start of the close window of the held call (`option::close_window_from`), or `None` (no call, or no calendar).
    fn close_only_window_start(&self) -> Option<(String, i64)> {
        let (_, expiry) = self.close_only_held()?;
        let cal = self.opt.as_ref().and_then(|o| o.calendar.as_ref())?;
        Some(option::close_window_from(&expiry, cal))
    }

    /// One loop of a close-only run: follow the orders, learn the position, and send the program close when none is open. `Some(end)`: the run is over.
    pub fn close_only_tick(&mut self, now_ms: i64) -> Option<CloseOnlyEnd> {
        self.now_ms = now_ms;
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.stopped {
            return Some(CloseOnlyEnd::Refused("the run is stopped".into()));
        }
        if self.kill_present() {
            return Some(CloseOnlyEnd::Refused("a kill file exists: no order".into()));
        }
        self.poll_orders();
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.broker_pos <= 0 {
            return Some(CloseOnlyEnd::Filled(self.close_only_fill_text()));
        }
        if let Some(end) = self.close_only_position_check() {
            return Some(end);
        }
        let input = Input { quote_ms: now_ms, read_ms: now_ms, symbol: self.symbol.clone(), bid: 0.0, ask: 0.0, kind: "close-only".into() };
        self.program_close_step(&input, "6 e: close-only run: the program sells the call to close with one working order", true);
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.broker_pos <= 0 {
            return Some(CloseOnlyEnd::Filled(self.close_only_fill_text()));
        }
        None
    }

    fn close_only_fill_text(&self) -> String {
        match self.tracked.iter().rfind(|t| t.filled_qty > 0) {
            Some(t) => format!("the close {} filled {} of {} at {:.4} (model of the broker: paper)", t.client_order_id, t.filled_qty, t.qty, t.filled_avg),
            None => "the call is no longer held (another process closed it)".into(),
        }
    }

    /// Every `OPTION_POSITION_EVERY_MS`: is the held call still in the account? Gone: another process closed it (or a notice): read the notices.
    fn close_only_position_check(&mut self) -> Option<CloseOnlyEnd> {
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_position_read_ms >= OPTION_POSITION_EVERY_MS);
        if !due {
            return None;
        }
        if let Some(o) = self.opt.as_mut() {
            o.last_position_read_ms = self.now_ms;
        }
        let ours = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone())?;
        let v = self.call(Method::Get, "/v2/positions", None).ok()?;
        let ps = parse_option_positions(&v).ok()?;
        if ps.iter().any(|p| p.symbol == ours) {
            return None;
        }
        // The call is gone from the account. A notice (exercise, assignment, expiry) is not a close: a person reads the account.
        let after = ny_midnight(self.now_ms.div_euclid(1000) - 86_400);
        let notices = match self.call(Method::Get, &format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={after}"), None) {
            Ok(Value::Array(n)) => n.len(),
            _ => return None, // not readable: try again at the next read
        };
        self.broker_pos = 0;
        Some(if notices > 0 {
            CloseOnlyEnd::NotFilled(format!("the call {ours} is gone from the account and {notices} expiry, exercise or assignment notice(s) exist: a stop of control 4; a person reads the account"))
        } else {
            CloseOnlyEnd::Filled(format!("the call {ours} is no longer held and no notice exists: another process closed it"))
        })
    }

    /// The end of a close-only run: the journal lines. A failed or refused run cancels its open orders (control 4); a run that reached `--until` leaves
    /// the working close at the broker (a day order: it ends itself at the close of the day).
    pub fn close_only_finish(&mut self, end: &CloseOnlyEnd) {
        self.write_pairs(true);
        let refused = matches!(end, CloseOnlyEnd::Refused(_));
        let open: Vec<String> = self.tracked.iter().filter(|t| t.open()).map(|t| t.client_order_id.clone()).collect();
        if refused && self.tr.is_some() {
            let n = self.cancel_all("close-only run refused or stopped");
            self.log_soft(json!({"kind": "paper_stop", "reason": "close-only run refused or stopped", "dry_run": false, "cancelled": n}));
        }
        self.log_soft(json!({"kind": "paper_close_only_end", "result": end.line(), "sleeve_position": self.broker_pos, "open_orders_left": if refused { Vec::new() } else { open }, "orders_today": self.orders_today}));
        self.stopped = true;
    }

    /// The whole close-only run after the start: the checks of the position and of the window, then the loop until the call is closed or `until_secs`
    /// (seconds after New York midnight). `now_ms` is the clock and `sleep_ms` the wait between two loops (a test gives its own).
    pub fn close_only_run(&mut self, now_ms: &mut dyn FnMut() -> i64, sleep_ms: &mut dyn FnMut(u64), poll_ms: u64, until_secs: i64) -> CloseOnlyEnd {
        let end = self.close_only_run_inner(now_ms, sleep_ms, poll_ms, until_secs);
        self.close_only_finish(&end);
        end
    }

    fn close_only_run_inner(&mut self, now_ms: &mut dyn FnMut() -> i64, sleep_ms: &mut dyn FnMut(u64), poll_ms: u64, until_secs: i64) -> CloseOnlyEnd {
        if self.close_only_held().is_none() {
            return CloseOnlyEnd::NoOption(format!("close-only: the sleeve {} holds no option", self.sleeve_name()));
        }
        // The window may open later today (14:30 of T-1, or 11:30 on an early close): the run waits for it with no request, so one firing in the
        // late morning covers T-1 and T. A window that opens on a later day (or after the end time) ends the run at once.
        loop {
            match self.close_only_window(now_ms()) {
                Err(e) => return CloseOnlyEnd::Refused(e),
                Ok(None) => break,
                Ok(Some(text)) => {
                    let (day, tod) = crate::market::alpaca::ny_day(now_ms().div_euclid(1000));
                    let opens_today = self.close_only_window_start().is_some_and(|(from, secs)| from == day && secs < until_secs && tod < secs);
                    if !opens_today {
                        return CloseOnlyEnd::NotDue(text);
                    }
                    if self.kill_present() {
                        return CloseOnlyEnd::Refused("a kill file exists: no order".into());
                    }
                    sleep_ms(poll_ms);
                }
            }
        }
        loop {
            let now = now_ms();
            if let Some(end) = self.close_only_tick(now) {
                return end;
            }
            if crate::market::alpaca::ny_day(now.div_euclid(1000)).1 >= until_secs {
                let last = self.tracked.iter().rev().find(|t| !t.refused.is_empty()).map(|t| t.refused.join("; "));
                return CloseOnlyEnd::NotFilled(format!("the end time of the run came and the call is still held (position {}){}", self.broker_pos, last.map(|l| format!("; the last refusal: {l}")).unwrap_or_default()));
            }
            sleep_ms(poll_ms);
        }
    }

    // ------------------------------------------------------------ `fa algo close`: a close by a person

    /// One sell of this sleeve's own position (its ledger), never a buy and never more than the ledger position: the stock with a limit of at least
    /// the bid of a fresh, uncrossed quote (`stock_quote`: quote time ms, bid, ask), or the held call with a limit of at least its bid (the quote
    /// tests of 6 c for a close). A day order with the sleeve's client id prefix (`-close-`, or `-closecap-` above the cap), so the ledger balances.
    /// `Ok(text)`: sent (or, in a dry run, what it would send). `Err(reason)`: refused, nothing was sent.
    pub fn close_send(&mut self, now_ms: i64, stock_quote: Result<(i64, f64, f64), String>) -> Result<String, String> {
        if self.close.is_none() || !self.started {
            return Err("not a started close (fa algo close)".into());
        }
        self.now_ms = now_ms;
        let sleeve = self.sleeve_name();
        let shares = self.close.as_ref().map_or(0, |c| c.shares);
        // The option sleeve with no call and shares of the underlying in its ledger (an exercise): the close sells those shares.
        let sell_shares = self.is_option() && self.broker_pos <= 0 && shares > 0;
        if self.broker_pos <= 0 && !sell_shares {
            return Err(format!("sleeve {sleeve} holds nothing in its ledger: nothing to close (a close never buys)"));
        }
        let qty = if sell_shares { shares } else { self.broker_pos.min(LIMITS.max_qty) };
        let mut t = Tracked { decision_id: None, side: Side::Sell, qty, decision_ms: now_ms, written: false, ..Tracked::blank() };
        if sell_shares {
            // The broker must hold them (the ledger reconciled at the start; this read is the second check before the sell).
            let total = self.call(Method::Get, "/v2/positions", None).and_then(|v| parse_positions(&v, &self.symbol).map(|x| x.0)).map_err(|e| format!("the positions are not readable: {e}"))?;
            if total < shares {
                return Err(format!("the account holds {total} {}, below the {shares} of sleeve {sleeve}: nothing is sold", self.symbol));
            }
            match check_close_quote(stock_quote, now_ms) {
                Ok((bid, ask)) => {
                    t.symbol = self.symbol.clone();
                    t.limit = option::cents_up(bid);
                    t.bid = bid;
                    t.ask = ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        } else if self.is_option() {
            t.mult = option::MULTIPLIER;
            match self.option_exit() {
                Ok(c) => {
                    t.symbol = c.symbol;
                    t.limit = c.limit;
                    t.bid = c.bid;
                    t.ask = c.ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        } else {
            match check_close_quote(stock_quote, now_ms) {
                Ok((bid, ask)) => {
                    t.symbol = self.symbol.clone();
                    t.limit = option::cents_up(bid);
                    t.bid = bid;
                    t.ask = ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        }
        self.log_soft(json!({"kind": "paper_note", "note": "a close by a person (fa algo close): a sell of the sleeve's own position", "sleeve": sleeve, "qty": qty, "symbol": t.symbol}));
        self.submit(t);
        let last = self.tracked.last().ok_or("no order")?;
        if !last.refused.is_empty() {
            return Err(last.refused.join("; "));
        }
        let what = format!("sell {} {} limit {:.2} day (client_order_id {})", last.qty, last.symbol, last.limit, last.client_order_id);
        Ok(if last.dry { format!("DRY RUN: would send {what}") } else { format!("sent {what}, status {}", last.status) })
    }

    /// The close order after a send: it is read every `POLL_EVERY_MS` and cancelled after `ORDER_TTL_MS` (the cancel counts as an order).
    /// `Some((status, filled, qty, average price))` when it is final (or a dry run).
    pub fn close_poll(&mut self, now_ms: i64) -> Option<(String, i64, i64, f64)> {
        self.now_ms = now_ms;
        self.poll_orders();
        let t = self.tracked.last()?;
        t.done().then(|| (if t.dry { "dry run".to_string() } else { t.status.clone() }, t.filled_qty, t.qty, t.filled_avg))
    }

    /// The end of a close: the journal lines, and no open order is left (an open one is cancelled when the hook is dropped).
    pub fn close_finish(&mut self) -> Option<String> {
        self.write_pairs(true);
        let open = self.tracked.iter().any(Tracked::open);
        let last = self.tracked.last().map(|t| (t.client_order_id.clone(), t.status.clone(), t.filled_qty));
        self.log_soft(json!({"kind": "paper_close_end", "order": last.as_ref().map(|l| &l.0), "status": last.as_ref().map(|l| &l.1), "filled_qty": last.as_ref().map(|l| l.2), "sleeve_position": self.broker_pos, "open_order_left": open}));
        if !open {
            self.stopped = true;
        }
        self.failed.clone()
    }

    /// An order is ours when its client id has our prefix of the day AND is in the journal (this run or an earlier run of the day).
    fn is_ours(&self, client_order_id: &str) -> bool {
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        is_sleeve_or_close_id(client_order_id, &self.sleeve_name(), &self.strategy, &self.tag()) && client_order_id.starts_with(&format!("fa-{date}-")) && self.seen_ids.contains(client_order_id)
    }

    /// The broker day P&L: cash flow of the fills plus the position at the mid.
    pub fn day_pnl(&self) -> f64 {
        match self.opt.as_ref().filter(|_| self.is_option()) {
            // Control 6 e: a long option is marked at its bid (zero with no bid), 100 shares for each contract.
            Some(o) => self.cash_flow + self.broker_pos as f64 * o.mark * option::MULTIPLIER as f64,
            None => self.cash_flow + self.broker_pos as f64 * self.last_mid,
        }
    }
}

impl Tracked {
    fn side_text(&self) -> String {
        format!("{:?}", self.side).to_lowercase()
    }
    fn blank() -> Tracked {
        Tracked { decision_id: None, client_order_id: String::new(), symbol: String::new(), mult: 1, side: Side::Buy, qty: 0, limit: 0.0, bid: 0.0, ask: 0.0, decision_ms: 0, request: Value::Null, broker_id: None, broker: None, status: String::new(), filled_qty: 0, filled_avg: 0.0, refused: vec![], dry: false, sim: None, sent_ms: 0, cancel_sent: false, written: true, synced: false, working: false, last_reprice_ms: 0, fixed_id: None }
    }
}

impl OrderHook for PaperHook {
    fn poll(&mut self, input: &Input) {
        self.now_ms = input.read_ms;
        self.last_mid = input.mid();
        self.poll_orders();
        self.check_syncs();
        if self.is_option() {
            self.option_poll(input);
        }
        self.flat_at_close_step(input);
        self.stop_checks();
    }

    fn decision(&mut self, ctx: &DecisionCtx) {
        self.now_ms = ctx.input.read_ms;
        if self.is_option() {
            self.decision_option(ctx);
            return;
        }
        let (bid, ask) = (ctx.input.bid, ctx.input.ask);
        // A limit order at the touch: a buy at the ask, a sell at the bid (the NBBO is at least as good as the IEX quote: its ask is not above the IEX ask, its bid is not below the IEX bid, so a limit at the IEX touch is marketable).
        let touch = if ctx.side == Side::Buy { ask } else { bid };
        let limit = match (ctx.limit, ctx.side) {
            (Some(l), Side::Buy) => touch.min(l),
            (Some(l), Side::Sell) => touch.max(l),
            (None, _) => touch,
        };
        let t = Tracked {
            decision_id: Some(ctx.id),
            side: ctx.side,
            qty: ctx.qty.min(LIMITS.max_qty).max(0),
            limit: cents(limit),
            bid,
            ask,
            decision_ms: ctx.input.read_ms,
            written: false,
            symbol: self.symbol.clone(),
            ..Tracked::blank()
        };
        if ctx.qty > LIMITS.max_qty {
            self.log_soft(json!({"kind": "paper_note", "decision_id": ctx.id, "note": format!("the size {} is cut to {} share (step A)", ctx.qty, LIMITS.max_qty)}));
        }
        self.submit(t);
    }

    fn sim_result(&mut self, id: usize, record: &Value) {
        if let Some(t) = self.tracked.iter_mut().find(|t| t.decision_id == Some(id)) {
            t.sim = Some(record.clone());
        }
        self.check_syncs();
        self.write_pairs(false);
    }

    /// Control 4: cancel all open orders, KEEP the position, write the log line, send no new order. A person closes a position.
    /// The simulator closes its own position for its P&L (`sim` is that record); the broker position is not touched.
    fn stop(&mut self, why: Stop, input: &Input, sim: Option<&Value>) {
        self.now_ms = input.read_ms;
        self.stopped = true;
        if self.tr.is_none() {
            println!("  DRY RUN stop ({}): would cancel the open orders, keep the position ({} shares), send no new order", why.label(), self.broker_pos);
            self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": true, "position_kept_qty": self.broker_pos, "simulator_close": sim}));
            self.write_pairs(true);
            return;
        }
        println!("  STOP ({}): cancel all open orders, keep the position, send no new order", why.label());
        let cancelled = self.cancel_all(why.label());
        if let Some(scope) = self.stop_scope.clone() {
            self.record_stop(&scope);
        }
        for i in 0..self.tracked.len() {
            if self.tracked[i].open() {
                if let Some(bid) = self.tracked[i].broker_id.clone() {
                    if let Ok(v) = self.call_critical(Method::Get, &format!("/v2/orders/{bid}"), None) {
                        self.update_from(i, &v);
                    }
                }
            }
        }
        // The position that is kept: quantity and average entry price (no account number).
        let kept = self.call_critical(Method::Get, "/v2/positions", None).and_then(|v| {
            if self.is_option() {
                parse_option_positions(&v).map(|ps| (ps.iter().map(|p| p.qty).sum::<i64>(), ps.first().and_then(|p| p.avg_entry)))
            } else {
                parse_positions(&v, &self.symbol).map(|(q, _)| (q, avg_entry(&v, &self.symbol)))
            }
        });
        match kept {
            Ok((total, avg)) => {
                // The position that this sleeve keeps is its own (its ledger: the start position and the fills of this run), never the broker total
                // of all sleeves (G5).
                let q = self.broker_pos;
                self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": false, "cancelled": cancelled, "position_kept_qty": q, "broker_total_qty": total, "position_kept_avg_entry_price": avg, "simulator_close": sim}));
                if q != 0 {
                    println!("  position kept: {q} {} of {} (average entry {}); a person closes it", if self.is_option() { "contract(s)" } else { "shares" }, self.opt.as_ref().and_then(|o| o.contract.as_ref()).map_or(self.symbol.as_str(), |c| c.0.as_str()), avg.map(|a| format!("{a:.2}")).unwrap_or_else(|| "not known".into()));
                } else {
                    println!("  position kept: 0 shares");
                }
            }
            Err(e) => {
                self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": false, "cancelled": cancelled, "position_kept_qty": Value::Null, "error": e, "simulator_close": sim}));
                println!("  WARNING: the position at the broker is not known: check the paper account by hand");
            }
        }
        self.write_pairs(true);
    }

    fn stop_request(&self) -> Option<String> {
        self.failed.clone()
    }

    fn take_syncs(&mut self) -> Vec<super::engine::BrokerSync> {
        std::mem::take(&mut self.syncs)
    }

    fn finish(&mut self) {
        self.write_pairs(true);
        if self.tr.is_some() && self.started && self.close.is_none() {
            self.sleeve_pnl_peak = self.sleeve_pnl_peak.max(self.sleeve_pnl());
            self.write_peak();
        }
        if self.tr.is_some() {
            println!("  position kept: {} shares; a person closes it (the engine and the broker close nothing)", self.broker_pos);
        }
        let n = self.tracked.iter().filter(|t| !t.dry && t.refused.is_empty()).count();
        self.log_soft(json!({"kind": "paper_end", "orders_sent": n, "orders_today": self.orders_today, "trading_requests_api_errors_in_a_row": self.api_errors, "broker_pos": self.broker_pos, "broker_day_pnl": self.day_pnl()}));
    }
}

impl Drop for PaperHook {
    /// An exit with no stop (an error path, a panic that unwinds) still cancels the open orders. The position is kept.
    fn drop(&mut self) {
        if self.tr.is_some() && !self.stopped && self.started {
            self.stopped = true;
            let n = self.cancel_all("abnormal exit");
            self.log_soft(json!({"kind": "paper_stop", "reason": "abnormal exit", "dry_run": false, "cancelled": n}));
            let _ = writeln!(std::io::stderr(), "  abnormal exit: {n} open order(s) cancelled; the position is kept; a person checks the paper account");
        }
    }
}

/// The path of the order journal of a sleeve: one file for each sleeve, so that the fills of a sleeve never enter the cash flow of another. It is
/// under `data/processed/algo/`, which git ignores.
pub fn journal_path(algo_dir: &Path, date: &str, strategy: &str, sleeve: &str) -> PathBuf {
    algo_dir.join(date).join(format!("{strategy}-{sleeve}-orders.jsonl"))
}

/// The journals of one day that the report reads: the old file of step A (before the files of the sleeves) and the file of each sleeve of the code.
pub fn journal_paths(algo_dir: &Path, date: &str, strategy: &str) -> Vec<PathBuf> {
    let mut v = vec![algo_dir.join(date).join(format!("{strategy}-orders.jsonl"))];
    v.extend([SLEEVE_STOCK, SLEEVE_OPTION].iter().map(|s| journal_path(algo_dir, date, strategy, s)));
    v
}

/// The end date of the order task of a run: the task of the given name, else the first task of the sleeve.
pub fn task_end_for(tasks: &[OrderTask], name: Option<&str>, sleeve: &str) -> Option<String> {
    task_for(tasks, name, sleeve).map(|t| t.end.clone())
}

/// The task of a run: the one of the given name, else the first task of the sleeve.
pub fn task_for<'a>(tasks: &'a [OrderTask], name: Option<&str>, sleeve: &str) -> Option<&'a OrderTask> {
    tasks.iter().find(|t| name.map_or(t.sleeve == sleeve, |n| t.name == n))
}

pub fn peak_path(algo_dir: &Path) -> PathBuf {
    algo_dir.join("paper-sleeve-peak.json")
}

/// The reply to an order call must be the order that we asked for: id, client id, symbol, side, quantity, type, day and limit price.
fn verify_order(t: &Tracked, v: &Value) -> Result<(), String> {
    let symbol = t.symbol.as_str();
    let bad = |name: &str| Err(format!("the broker reply does not match the request: {name}"));
    if v["id"].as_str().is_none_or(str::is_empty) {
        return bad("id");
    }
    if v["client_order_id"].as_str() != Some(t.client_order_id.as_str()) {
        return bad("client_order_id");
    }
    if v["symbol"].as_str() != Some(symbol) {
        return bad("symbol");
    }
    if v["side"].as_str() != Some(t.side_text().as_str()) {
        return bad("side");
    }
    if num(&v["qty"]) != Some(t.qty as f64) {
        return bad("qty");
    }
    if v["type"].as_str() != Some("limit") || v["time_in_force"].as_str() != Some("day") {
        return bad("type or time_in_force");
    }
    if !num(&v["limit_price"]).is_some_and(|p| (p - t.limit).abs() < 1e-9) {
        return bad("limit_price");
    }
    if t.mult != 1 {
        // An option order: when the reply has these fields they must say an option and the intent of the side.
        if v["asset_class"].as_str().is_some_and(|a| a != "us_option") {
            return bad("asset_class");
        }
        let want = if t.side == Side::Buy { "buy_to_open" } else { "sell_to_close" };
        if v["position_intent"].as_str().is_some_and(|i| i != want) {
            return bad("position_intent");
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- where an order run may start

/// The quote of a stock close by a person (`fa algo close`): the latest quote is read, not crossed (the ask at least the bid), with a positive bid,
/// at most `STALE_SECS` old and not after the read. Returns `(bid, ask)`.
pub fn check_close_quote(q: Result<(i64, f64, f64), String>, now_ms: i64) -> Result<(f64, f64), Vec<String>> {
    let (t, bid, ask) = q.map_err(|e| vec![format!("the quote is not readable: {e}")])?;
    let mut no = vec![];
    if !(bid.is_finite() && bid > 0.0) {
        no.push(format!("the quote has no valid bid ({bid})"));
    }
    if !(ask.is_finite() && ask >= bid) {
        no.push(format!("the quote is crossed (bid {bid:.2}, ask {ask:.2})"));
    }
    if now_ms - t > super::source::STALE_SECS * 1000 {
        no.push(format!("the quote is {} s old (the limit is {} s)", (now_ms - t) / 1000, super::source::STALE_SECS));
    }
    if t - now_ms > 5_000 {
        no.push("the quote time is after the read time".into());
    }
    if no.is_empty() {
        Ok((bid, ask))
    } else {
        Err(no)
    }
}

/// Is an error text the broker's refusal of a possible wash trade (an order opposite to an open order of the account in the same symbol)?
pub fn is_wash_refusal(e: &str) -> bool {
    e.starts_with("HTTP 403") && e.to_lowercase().contains("wash trade")
}

/// The facts about the machine and the session, as data. Tests give their own; `from_process` reads the real ones.
pub struct OrderEnv {
    /// The names of the environment variables (the values are not needed).
    pub vars: Vec<String>,
    /// The order host file, outside the repo: `$HOME/.config/fa/order-host` (Windows: `%APPDATA%\fa\order-host`).
    pub host_file: Option<PathBuf>,
    pub hostname: String,
    pub windows: bool,
    /// The value of `CLAUDE_CODE_ENTRYPOINT` (`remote_trigger` in a scheduled firing).
    pub entrypoint: Option<String>,
}

impl OrderEnv {
    pub fn from_process() -> OrderEnv {
        let windows = cfg!(windows);
        let host_file = if windows {
            std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("fa").join("order-host"))
        } else {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("fa").join("order-host"))
        };
        OrderEnv { vars: std::env::vars_os().map(|(k, _)| k.to_string_lossy().to_string()).collect(), host_file, hostname: host_name(), windows, entrypoint: std::env::var("CLAUDE_CODE_ENTRYPOINT").ok() }
    }
}

/// The one command that makes the order host file on this machine.
pub fn order_host_command(env: &OrderEnv) -> String {
    if env.windows {
        format!("mkdir %APPDATA%\\fa & echo {}> %APPDATA%\\fa\\order-host", env.hostname)
    } else {
        format!("mkdir -p ~/.config/fa && echo {} > ~/.config/fa/order-host", env.hostname)
    }
}

/// The path with symlinks, `..` and relative parts resolved. A path that does not exist yet: the longest existing parent is resolved
/// and the rest is added.
pub fn canonical(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf()) };
    let mut rest: Vec<std::ffi::OsString> = vec![];
    let mut cur = abs.clone();
    loop {
        if let Ok(c) = std::fs::canonicalize(&cur) {
            return rest.iter().rev().fold(c, |acc, part| acc.join(part));
        }
        match (cur.file_name().map(|n| n.to_os_string()), cur.parent().map(Path::to_path_buf)) {
            (Some(name), Some(parent)) => {
                if name == ".." {
                    return abs; // cannot resolve a missing path with ..
                }
                rest.push(name);
                cur = parent;
            }
            _ => return abs,
        }
    }
}

/// `--send` is allowed only on the laptop or the order host, never in a Claude Code or cloud session: a session can hold real paper keys.
/// (a) no variable `CLAUDECODE` or `CCR_*`; (b) the order host file, outside the repo, whose first line is the host name of this machine.
pub fn check_order_host(env: &OrderEnv, repo: &Path) -> Result<(), String> {
    if env.vars.iter().any(|v| v == "CLAUDECODE" || v.starts_with("CCR_")) {
        return Err(SESSION_REFUSAL.into());
    }
    let help = format!("--send needs the order host file; make it on this machine with: {}", order_host_command(env));
    let Some(file) = &env.host_file else {
        return Err(format!("no home folder is known. {help}"));
    };
    if canonical(file).starts_with(canonical(repo)) {
        return Err(format!("the order host file {} is inside the repo: it must be outside. {help}", file.display()));
    }
    let text = std::fs::read_to_string(file).map_err(|_| format!("the order host file {} is missing. {help}", file.display()))?;
    if text.lines().next().map(str::trim) != Some(env.hostname.as_str()) {
        return Err(format!("the first line of {} is not the host name of this machine. {help}", file.display()));
    }
    Ok(())
}

// ---------------------------------------------------------------- the approved order task (a session may send only this)

/// The committed file with the order tasks that a person approved, under the repo folder.
pub const ORDER_TASKS_FILE: &str = "trading/algo/order-tasks.toml";
/// The committed kill file of the repo checkout: a firing that finds it stops at its start. A person makes it from the GitHub app.
pub const KILL_FILE: &str = "trading/algo/KILL";
/// The first words of the refusal of a session. A test compares them.
/// The value of `CLAUDE_CODE_ENTRYPOINT` in a scheduled firing.
const SCHEDULED_ENTRYPOINT: &str = "remote_trigger";
const SESSION_REFUSAL: &str = "orders are sent only from the laptop or the order host, not from a Claude Code or cloud session";

/// One entry of `trading/algo/order-tasks.toml`: the exact command that a person approved, and until when.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderTask {
    pub name: String,
    /// The date of the owner word (`YYYY-MM-DD`).
    pub owner_word: String,
    /// The last day of the permission (`YYYY-MM-DD`, included). A new review renews it.
    pub end: String,
    pub strategy: String,
    /// The symbol of the task; empty for the sleeve dcf-stocks (the names of its targets file).
    #[serde(default)]
    pub symbol: String,
    pub broker: String,
    /// The latest `--until` (`HH:MM`, New York). Without it the task gets the envelope time (the full session, 15:55).
    #[serde(default)]
    pub latest_until: Option<String>,
    /// The reason of a window that is shorter than the full session (a latest_until before 15:55). `admit` refuses a shorter window without it.
    #[serde(default)]
    pub window_reason: Option<String>,
    /// The program closes our position between 15:45 and 15:55 (limit at the bid, day order). Default false: the position may stay overnight.
    #[serde(default)]
    pub flat_at_close: bool,
    pub poll_secs: f64,
    /// `stock` (step A, the default) or `option` (step B).
    #[serde(default = "default_instrument")]
    pub instrument: String,
    /// The sleeve of the envelope (`spy-a`, `spy-opt-b`, ...). It is part of each client order id.
    pub sleeve: String,
    /// S3: the first-build day of the sleeve dcf-stocks (a person sets it). A targets file of this date is valid (6 g), and `--send` of a
    /// targets task is refused while it is not set.
    #[serde(default)]
    pub first_build_date: Option<String>,
    /// The report form of the backtest of this task (`report_form`), a path from the repository root. When it is there,
    /// the task is admitted only with a good form (`check_task_report`). Without it nothing changes.
    #[serde(default)]
    pub report: Option<String>,
}

impl OrderTask {
    /// The latest `--until` of the task: its own, else the envelope time.
    pub fn latest(&self) -> &str {
        self.latest_until.as_deref().unwrap_or(LATEST_UNTIL_NEW_YORK)
    }
}

fn default_instrument() -> String {
    "stock".into()
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    #[serde(default)]
    task: Vec<OrderTask>,
}

pub fn parse_order_tasks(text: &str) -> Result<Vec<OrderTask>, String> {
    toml::from_str::<TaskFile>(text).map(|f| f.task).map_err(|e| format!("{ORDER_TASKS_FILE}: {e}"))
}

/// The arguments of the command that asks for a task.
pub struct TaskRequest<'a> {
    pub name: &'a str,
    pub strategy: &'a str,
    pub symbol: &'a str,
    pub broker: Option<&'a str>,
    pub poll_secs: f64,
    pub until: &'a str,
    pub instrument: Instrument,
    pub sleeve: &'a str,
}

/// The command is the approved one: the name is in the file, the day is inside the dates, and the arguments equal the entry (`--until` at most
/// `latest_until`). `today` is the New York date.
pub fn check_order_task(req: &TaskRequest, tasks: &[OrderTask], today: &str) -> Result<(), String> {
    let t = tasks.iter().find(|t| t.name == req.name).ok_or_else(|| format!("--order-task {}: no such task in {ORDER_TASKS_FILE}", req.name))?;
    if t.strategy == STRATEGY_TARGETS && t.first_build_date.is_none() {
        return Err(format!("order task {}: first_build_date is not set: no --send of the sleeve {SLEEVE_DCF} until a person sets it in {ORDER_TASKS_FILE}", t.name));
    }
    let date = |what: &str, v: &str| crate::trading::calendar::parse_iso(v).ok_or_else(|| format!("order task {}: {what} '{v}' is not a date", t.name));
    let (word, end, now) = (date("owner_word", &t.owner_word)?, date("end", &t.end)?, date("today", today)?);
    if now < word {
        return Err(format!("order task {}: the owner word is dated {}, after today ({today})", t.name, t.owner_word));
    }
    if now > end {
        return Err(format!("order task {} ended on {}: it needs a new review and a new end date in {ORDER_TASKS_FILE}", t.name, t.end));
    }
    let mut wrong = vec![];
    let mut same = |name: &str, ok: bool, got: String, want: String| {
        if !ok {
            wrong.push(format!("{name} is {got}, the task allows {want}"));
        }
    };
    same("--strategy", req.strategy == t.strategy, req.strategy.to_string(), t.strategy.clone());
    same("--symbol", req.symbol == t.symbol, req.symbol.to_string(), t.symbol.clone());
    same("--broker", req.broker == Some(t.broker.as_str()), req.broker.unwrap_or("not set").to_string(), t.broker.clone());
    same("--instrument", req.instrument == Instrument::parse(&t.instrument).unwrap_or(Instrument::Stock) && matches!(t.instrument.as_str(), "stock" | "option"), format!("{:?}", req.instrument).to_lowercase(), t.instrument.clone());
    same("sleeve", req.sleeve == t.sleeve, req.sleeve.to_string(), t.sleeve.clone());
    same("--poll-secs", (req.poll_secs - t.poll_secs).abs() < 1e-9, req.poll_secs.to_string(), t.poll_secs.to_string());
    match (super::cli::until_secs(req.until), super::cli::until_secs(t.latest())) {
        (Ok(u), Ok(l)) => same("--until", u <= l, req.until.to_string(), format!("at most {}", t.latest())),
        (Err(e), _) | (_, Err(e)) => wrong.push(e),
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("order task {}: the arguments are not the approved ones: {}", t.name, wrong.join("; ")))
    }
}

// ---------------------------------------------------------------- the envelope and the admission of a task

/// The committed envelope of the paper order tasks (Quality and Risk owns it; `docs/QUALITY-STANDARDS.md` section 8, "Automatic admission").
pub const ENVELOPE_FILE: &str = "trading/algo/envelope.toml";
/// The version of the envelope that this code runs (v3: S3, 2026-12-01).
pub const ENVELOPE_VERSION: i64 = 3;
/// The constants that the envelope is compared with (the rest are `LIMITS`, `SYMBOLS`, `MAX_API_ERRORS` and the `option` constants).
pub const ORDER_TYPES: [&str; 1] = ["limit"];
pub const TIME_IN_FORCE: [&str; 1] = ["day"];
pub const BROKERS: [&str; 1] = ["alpaca-paper"];
pub const LONG_ONLY: bool = true;
pub const MARGIN: bool = false;
pub const MAX_OPEN_OPTION_POSITIONS: usize = 1;
pub const MAX_TASK_LIFE_DAYS: i64 = 92;
/// G5, the request budget: each sleeve's process makes at most this many requests a minute (data and trading together); the Alpaca plan allows
/// `ACCOUNT_REQUESTS_PER_MIN` for the account, and `SLEEVES_AT_THE_SAME_TIME` sleeves run at the same time.
pub const REQUESTS_PER_MIN_PER_SLEEVE: usize = 60;
pub const ACCOUNT_REQUESTS_PER_MIN: usize = 200;
/// S3 (Quality and Risk, 2026-12-01): every known sleeve may run at the same time: 3 x 60 = 180, inside the 200 of the account.
pub const SLEEVES_AT_THE_SAME_TIME: usize = KNOWN_SLEEVES.len();
/// The trading window (docs/QUALITY-STANDARDS.md section 8, "Trading window"): the full session by default.
pub const EARLIEST_NEW_YORK: &str = "09:35";
pub const NO_NEW_POSITION_AFTER_NEW_YORK: &str = "15:45";
pub const LATEST_UNTIL_NEW_YORK: &str = "15:55";

/// The market calendar of step B is read from this many calendar days before today (the ALERT on the expiry day needs the days before it).
pub const CALENDAR_BACK_DAYS: i32 = 14;

/// The words in the refusal at the cap of orders a day. The report reads them in the journal.
pub const CAP_REACHED_TEXT: &str = "cap reached";

/// The three times of the window in seconds after New York midnight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub earliest: i64,
    /// An order that opens or adds to a position is refused from this time.
    pub no_new: i64,
    /// No order at all from this time.
    pub latest: i64,
}

/// The window of a day. On an early-close day (`close_secs` before 16:00) the last two times move with the close: 15 and 5 minutes before it.
pub fn window_for(close_secs: i64) -> Window {
    let hm = |t: &str| super::cli::until_secs(t).unwrap_or(0);
    Window { earliest: hm(EARLIEST_NEW_YORK), no_new: hm(NO_NEW_POSITION_AFTER_NEW_YORK).min(close_secs - 15 * 60), latest: hm(LATEST_UNTIL_NEW_YORK).min(close_secs - 5 * 60) }
}

/// The time check of one order: `None` when the order may go, else the reason. A buy opens or adds to a long position; a sell closes or reduces it.
pub fn window_refusal(w: &Window, tod: i64, side: Side) -> Option<String> {
    let at = |t: i64| format!("{:02}:{:02}", t / 3600, t % 3600 / 60);
    if tod < w.earliest {
        return Some(format!("it is {} New York: no order before {} (the opening quotes are not settled)", at(tod), at(w.earliest)));
    }
    if tod >= w.latest {
        return Some(format!("it is {} New York: no order from {}", at(tod), at(w.latest)));
    }
    if side == Side::Buy && tod >= w.no_new {
        return Some(format!("it is {} New York: no order that opens or adds to a position from {} (a closing order may go until {})", at(tod), at(w.no_new), at(w.latest)));
    }
    None
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub version: i64,
    pub date: String,
    pub account: EnvAccount,
    pub task: EnvTask,
    pub stock: EnvStock,
    pub caps: EnvCaps,
    pub stops: EnvStops,
    pub options: EnvOptions,
    #[serde(default)]
    pub sleeve: Vec<EnvSleeve>,
}

/// One sleeve of the envelope (v2): a name (the client id part), a share of the paper account, and its own limits. A sleeve can only narrow the
/// account limits. A field that the order code does not know stays `None`, and a task for a sleeve whose fields cannot be checked is refused.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvSleeve {
    pub name: String,
    pub capital_share_pct: f64,
    pub instruments: Vec<String>,
    pub symbols: Option<Vec<String>>,
    pub max_qty: Option<i64>,
    pub underlyings: Option<Vec<String>>,
    /// The benchmark of the sleeve test (docs/QUALITY-STANDARDS.md section 8, "Paper sleeve evaluation"): one benchmark for each sleeve.
    #[serde(default)]
    pub benchmarks: Vec<String>,
    /// Benchmarks that are shown for information and are not a test (for example SPY total return for a stock sleeve of a narrow universe).
    #[serde(default)]
    pub report_also: Vec<String>,
    // The fields of a sleeve that the order code does not run yet (dcf-stocks): read, never used. `admit` refuses a task for such a sleeve.
    pub long_only: Option<bool>,
    pub universe: Option<String>,
    pub universe_note: Option<String>,
    pub max_names: Option<i64>,
    pub max_name_pct_at_rebalance: Option<f64>,
    pub max_name_pct_after_drift: Option<f64>,
    pub max_orders_per_name_per_day: Option<i64>,
    pub min_price_usd: Option<f64>,
    pub min_median_dollar_volume_20d_usd: Option<f64>,
    pub max_order_pct_of_dollar_volume_20d: Option<f64>,
    pub rebalance: Option<String>,
    pub rebalance_spread_max_market_days: Option<i64>,
    /// Control 6 g (dcf-stocks): the cap of an order day and the order days.
    pub order_day_cap_per_name: Option<i64>,
    pub order_day_cap_extra: Option<i64>,
    pub order_day_cap_max: Option<i64>,
    pub order_day_extra_market_days: Option<i64>,
    pub fraction_decimals: Option<i64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvAccount {
    pub host: String,
    pub paper_only: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvTask {
    pub max_life_days: i64,
    pub earliest_new_york: String,
    pub no_new_position_after_new_york: String,
    pub latest_until_new_york: String,
    pub order_types: Vec<String>,
    pub time_in_force: Vec<String>,
    pub brokers: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvStock {
    pub long_only: bool,
    /// Text of the envelope that the order code does not read (the universe of the stock sleeves and its price floor).
    pub universe_limit: Option<String>,
    pub min_price_usd: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvCaps {
    pub max_orders_per_day: usize,
    pub max_orders_per_minute: usize,
    /// G5: the request budget of one sleeve's process (the account plan allows `ACCOUNT_REQUESTS_PER_MIN`; the sleeves together stay inside it).
    pub max_requests_per_minute_per_sleeve: usize,
    pub max_order_pct_of_sleeve: f64,
    pub margin: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvStops {
    pub daily_loss_pct: f64,
    pub sleeve_drawdown_pct: f64,
    pub max_api_errors: usize,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvOptions {
    pub allowed: bool,
    pub underlyings: Vec<String>,
    pub long_only: bool,
    pub max_contracts: i64,
    pub max_open_positions: usize,
    pub multi_leg: bool,
    pub exercise_by_program: bool,
    pub max_loss_is_debit_x100: bool,
    pub limit_at_most_ask: bool,
    pub max_quote_age_secs: i64,
    pub max_spread_pct_of_mid: f64,
    pub min_open_interest: f64,
    pub min_days_to_expiry: i32,
    pub max_days_to_expiry: i32,
    pub close_before_new_york: String,
    pub alert_last_trading_days: i64,
}

pub fn parse_envelope(text: &str) -> Result<Envelope, String> {
    toml::from_str::<Envelope>(text).map_err(|e| format!("{ENVELOPE_FILE}: {e}"))
}

/// The run-time limits are the constants of the code. The envelope never widens one: each difference is a refusal to start (a change of a limit needs a
/// change of the code and of the envelope, each with its gate).
pub fn check_envelope_constants(e: &Envelope) -> Result<(), String> {
    let mut bad: Vec<String> = vec![];
    let mut same = |name: &str, ok: bool, env: String, code: String| {
        if !ok {
            bad.push(format!("{name}: envelope {env}, code {code}"));
        }
    };
    same("version", e.version == ENVELOPE_VERSION, e.version.to_string(), ENVELOPE_VERSION.to_string());
    let list = |v: &[String]| format!("{v:?}");
    let code_list = |v: &[&str]| format!("{v:?}");
    let eq = |a: &[String], b: &[&str]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y);
    let f = |a: f64, b: f64| (a - b).abs() < 1e-9;
    same("account.host", e.account.host == PAPER_HOST, e.account.host.clone(), PAPER_HOST.into());
    same("account.paper_only", e.account.paper_only, e.account.paper_only.to_string(), "true".into());
    same("task.max_life_days", e.task.max_life_days == MAX_TASK_LIFE_DAYS, e.task.max_life_days.to_string(), MAX_TASK_LIFE_DAYS.to_string());
    same("task.earliest_new_york", e.task.earliest_new_york == EARLIEST_NEW_YORK, e.task.earliest_new_york.clone(), EARLIEST_NEW_YORK.into());
    same("task.no_new_position_after_new_york", e.task.no_new_position_after_new_york == NO_NEW_POSITION_AFTER_NEW_YORK, e.task.no_new_position_after_new_york.clone(), NO_NEW_POSITION_AFTER_NEW_YORK.into());
    same("task.latest_until_new_york", e.task.latest_until_new_york == LATEST_UNTIL_NEW_YORK, e.task.latest_until_new_york.clone(), LATEST_UNTIL_NEW_YORK.into());
    same("task.order_types", eq(&e.task.order_types, &ORDER_TYPES), list(&e.task.order_types), code_list(&ORDER_TYPES));
    same("task.time_in_force", eq(&e.task.time_in_force, &TIME_IN_FORCE), list(&e.task.time_in_force), code_list(&TIME_IN_FORCE));
    same("task.brokers", eq(&e.task.brokers, &BROKERS), list(&e.task.brokers), code_list(&BROKERS));
    same("stock.long_only", e.stock.long_only == LONG_ONLY, e.stock.long_only.to_string(), LONG_ONLY.to_string());
    same("caps.max_orders_per_day", e.caps.max_orders_per_day == LIMITS.orders_per_day, e.caps.max_orders_per_day.to_string(), LIMITS.orders_per_day.to_string());
    same("caps.max_orders_per_minute", e.caps.max_orders_per_minute == LIMITS.orders_per_min, e.caps.max_orders_per_minute.to_string(), LIMITS.orders_per_min.to_string());
    same("caps.max_requests_per_minute_per_sleeve", e.caps.max_requests_per_minute_per_sleeve == REQUESTS_PER_MIN_PER_SLEEVE, e.caps.max_requests_per_minute_per_sleeve.to_string(), REQUESTS_PER_MIN_PER_SLEEVE.to_string());
    same("caps.max_order_pct_of_sleeve", f(e.caps.max_order_pct_of_sleeve, LIMITS.order_pct), e.caps.max_order_pct_of_sleeve.to_string(), LIMITS.order_pct.to_string());
    same("caps.margin", e.caps.margin == MARGIN, e.caps.margin.to_string(), MARGIN.to_string());
    same("stops.daily_loss_pct", f(e.stops.daily_loss_pct, LIMITS.day_loss_pct), e.stops.daily_loss_pct.to_string(), LIMITS.day_loss_pct.to_string());
    same("stops.sleeve_drawdown_pct", f(e.stops.sleeve_drawdown_pct, LIMITS.sleeve_stop_pct), e.stops.sleeve_drawdown_pct.to_string(), LIMITS.sleeve_stop_pct.to_string());
    same("stops.max_api_errors", e.stops.max_api_errors == MAX_API_ERRORS, e.stops.max_api_errors.to_string(), MAX_API_ERRORS.to_string());
    let o = &e.options;
    same("options.allowed", o.allowed, o.allowed.to_string(), "true".into());
    same("options.underlyings", eq(&o.underlyings, &SYMBOLS), list(&o.underlyings), code_list(&SYMBOLS));
    same("options.long_only", o.long_only, o.long_only.to_string(), "true".into());
    same("options.max_contracts", o.max_contracts == LIMITS.max_qty, o.max_contracts.to_string(), LIMITS.max_qty.to_string());
    same("options.max_open_positions", o.max_open_positions == MAX_OPEN_OPTION_POSITIONS, o.max_open_positions.to_string(), MAX_OPEN_OPTION_POSITIONS.to_string());
    same("options.multi_leg", !o.multi_leg, o.multi_leg.to_string(), "false".into());
    same("options.exercise_by_program", !o.exercise_by_program, o.exercise_by_program.to_string(), "false".into());
    same("options.max_loss_is_debit_x100", o.max_loss_is_debit_x100, o.max_loss_is_debit_x100.to_string(), "true".into());
    same("options.limit_at_most_ask", o.limit_at_most_ask, o.limit_at_most_ask.to_string(), "true".into());
    same("options.max_quote_age_secs", o.max_quote_age_secs == option::MAX_QUOTE_AGE_SECS, o.max_quote_age_secs.to_string(), option::MAX_QUOTE_AGE_SECS.to_string());
    same("options.max_spread_pct_of_mid", f(o.max_spread_pct_of_mid, option::MAX_SPREAD_SHARE * 100.0), o.max_spread_pct_of_mid.to_string(), (option::MAX_SPREAD_SHARE * 100.0).to_string());
    same("options.min_open_interest", f(o.min_open_interest, option::MIN_OPEN_INTEREST), o.min_open_interest.to_string(), option::MIN_OPEN_INTEREST.to_string());
    same("options.min_days_to_expiry", o.min_days_to_expiry == option::MIN_DAYS, o.min_days_to_expiry.to_string(), option::MIN_DAYS.to_string());
    same("options.max_days_to_expiry", o.max_days_to_expiry == option::MAX_DAYS, o.max_days_to_expiry.to_string(), option::MAX_DAYS.to_string());
    let hm = |s: &str| super::cli::until_secs(s).ok();
    same("options.close_before_new_york", hm(&o.close_before_new_york) == Some(option::CLOSE_BEFORE_SECS), o.close_before_new_york.clone(), format!("{} s", option::CLOSE_BEFORE_SECS));
    same("options.alert_last_trading_days", o.alert_last_trading_days == option::ALERT_LAST_TRADING_DAYS, o.alert_last_trading_days.to_string(), option::ALERT_LAST_TRADING_DAYS.to_string());
    // The sleeves: the two that the code runs must be in the envelope with the values of the code. The sleeves together are at most the account.
    match e.sleeve.iter().find(|x| x.name == SLEEVE_STOCK) {
        Some(x) => {
            same("sleeve spy-a capital_share_pct", f(x.capital_share_pct, SLEEVE_STOCK_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_STOCK_SHARE_PCT.to_string());
            same("sleeve spy-a instruments", x.instruments == ["stock"], format!("{:?}", x.instruments), "[\"stock\"]".into());
            same("sleeve spy-a symbols", x.symbols.as_deref().is_some_and(|v| eq(v, &SYMBOLS)), format!("{:?}", x.symbols), code_list(&SYMBOLS));
            same("sleeve spy-a max_qty", x.max_qty == Some(LIMITS.max_qty), format!("{:?}", x.max_qty), LIMITS.max_qty.to_string());
        }
        None => same("sleeve spy-a", false, "missing".into(), "present".into()),
    }
    match e.sleeve.iter().find(|x| x.name == SLEEVE_OPTION) {
        Some(x) => {
            same("sleeve spy-opt-b capital_share_pct", f(x.capital_share_pct, SLEEVE_OPTION_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_OPTION_SHARE_PCT.to_string());
            same("sleeve spy-opt-b instruments", x.instruments == ["option"], format!("{:?}", x.instruments), "[\"option\"]".into());
            same("sleeve spy-opt-b underlyings", x.underlyings.as_deref().is_some_and(|v| eq(v, &SYMBOLS)), format!("{:?}", x.underlyings), code_list(&SYMBOLS));
        }
        None => same("sleeve spy-opt-b", false, "missing".into(), "present".into()),
    }
    let total: f64 = e.sleeve.iter().map(|x| x.capital_share_pct).sum();
    same("the sum of the sleeve shares", total <= 100.0, total.to_string(), "at most 100".into());
    // G5: the ledger knows the prefix of each sleeve of the envelope, and no other: the envelope has exactly the known sleeves.
    let mut names: Vec<&str> = e.sleeve.iter().map(|x| x.name.as_str()).collect();
    names.sort_unstable();
    let mut known = KNOWN_SLEEVES.to_vec();
    known.sort_unstable();
    same("the sleeves of the envelope", names == known, format!("{names:?}"), format!("{known:?}"));
    if let Some(x) = e.sleeve.iter().find(|x| x.name == SLEEVE_DCF) {
        use super::targets as tg;
        same("sleeve dcf-stocks capital_share_pct", f(x.capital_share_pct, SLEEVE_DCF_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_DCF_SHARE_PCT.to_string());
        // Control 6 g: the numbers of the targets code.
        let int = |name: &str, v: Option<i64>, want: i64, same: &mut dyn FnMut(&str, bool, String, String)| same(name, v == Some(want), format!("{v:?}"), want.to_string());
        int("sleeve dcf-stocks order_day_cap_per_name", x.order_day_cap_per_name, tg::CAP_PER_NAME as i64, &mut same);
        int("sleeve dcf-stocks order_day_cap_extra", x.order_day_cap_extra, tg::CAP_EXTRA as i64, &mut same);
        int("sleeve dcf-stocks order_day_cap_max", x.order_day_cap_max, tg::CAP_MAX as i64, &mut same);
        int("sleeve dcf-stocks order_day_extra_market_days", x.order_day_extra_market_days, tg::EXTRA_ORDER_DAYS as i64, &mut same);
        int("sleeve dcf-stocks rebalance_spread_max_market_days", x.rebalance_spread_max_market_days, tg::EXTRA_ORDER_DAYS as i64 + 1, &mut same);
        int("sleeve dcf-stocks fraction_decimals", x.fraction_decimals, tg::FRACTION_DECIMALS as i64, &mut same);
        int("sleeve dcf-stocks max_names", x.max_names, tg::MAX_NAMES as i64, &mut same);
        int("sleeve dcf-stocks max_orders_per_name_per_day", x.max_orders_per_name_per_day, 1, &mut same);
        same("sleeve dcf-stocks max_name_pct_at_rebalance", x.max_name_pct_at_rebalance.is_some_and(|v| f(v, tg::MAX_WEIGHT * 100.0)), format!("{:?}", x.max_name_pct_at_rebalance), (tg::MAX_WEIGHT * 100.0).to_string());
    }
    // The request budgets of the sleeves that run at the same time fit in the plan of the account.
    same("the request budgets of the sleeves together", REQUESTS_PER_MIN_PER_SLEEVE * SLEEVES_AT_THE_SAME_TIME <= ACCOUNT_REQUESTS_PER_MIN, (REQUESTS_PER_MIN_PER_SLEEVE * SLEEVES_AT_THE_SAME_TIME).to_string(), format!("at most {ACCOUNT_REQUESTS_PER_MIN}"));
    same("sleeve names", e.sleeve.iter().enumerate().all(|(i, x)| e.sleeve.iter().skip(i + 1).all(|y| y.name != x.name)), "a name twice".into(), "each name once".into());
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("the envelope {ENVELOPE_FILE} and the code differ, so no run starts: {}", bad.join("; ")))
    }
}

/// The admission of a task: each field is inside the envelope, the end date is not past, and the task lives at most `max_life_days`. `today` is the
/// New York date. Nothing here reads a key or makes a request.
pub fn admit(t: &OrderTask, e: &Envelope, today: &str) -> Result<(), String> {
    use crate::trading::calendar::parse_iso;
    let mut no: Vec<String> = vec![];
    if !e.task.brokers.contains(&t.broker) {
        no.push(format!("broker {} is not in {:?}", t.broker, e.task.brokers));
    }
    if t.sleeve == "dcf-stocks" && !SLEEVE_OWN_VALUE_STOPS {
        no.push("sleeve dcf-stocks is blocked: its sleeve stop and daily loss line would use the account equity, not the own value of the sleeve (capital + the cash flows of its fills + the mark of its positions); SLEEVE_OWN_VALUE_STOPS is false".into());
    }
    if !STRATEGIES.contains(&t.strategy.as_str()) {
        no.push(format!("strategy '{}' is not a strategy of the code {:?}", t.strategy, STRATEGIES));
    }
    // The sleeve of the task: its limits narrow the account limits. A sleeve whose fields cannot be checked here is refused.
    match e.sleeve.iter().find(|x| x.name == t.sleeve) {
        None => no.push(format!("sleeve '{}' is not in the envelope", t.sleeve)),
        Some(sl) => {
            if !sl.instruments.contains(&t.instrument) {
                no.push(format!("instrument {} is not in the instruments {:?} of sleeve {}", t.instrument, sl.instruments, sl.name));
            }
            if !(sl.capital_share_pct > 0.0 && sl.capital_share_pct <= 100.0) {
                no.push(format!("sleeve {} has the capital share {}, not in (0, 100]", sl.name, sl.capital_share_pct));
            }
            if (t.strategy == STRATEGY_TARGETS) != (sl.name == SLEEVE_DCF) {
                no.push(format!("strategy {} with sleeve {}: the strategy targets runs the sleeve {SLEEVE_DCF} only, and that sleeve runs no other strategy", t.strategy, sl.name));
            }
            match t.instrument.as_str() {
                // S3: the sleeve dcf-stocks trades the names of its targets files (6 g), inside its universe; the task names no symbol.
                "stock" if sl.name == SLEEVE_DCF => {
                    if sl.universe.is_none() || sl.max_names.is_none() {
                        no.push(format!("sleeve {} has no universe or max_names", sl.name));
                    }
                    if !t.symbol.is_empty() {
                        no.push(format!("task {}: the sleeve {SLEEVE_DCF} trades the names of its targets file; the task names no symbol ({})", t.name, t.symbol));
                    }
                }
                "stock" => match (&sl.symbols, sl.max_qty) {
                    (Some(sym), Some(q)) if q >= 1 => {
                        if !sym.contains(&t.symbol) {
                            no.push(format!("symbol {} is not in the symbols {:?} of sleeve {}", t.symbol, sym, sl.name));
                        }
                    }
                    _ => no.push(format!("sleeve {} has no symbols and max_qty, so this code cannot check a task for it (its rule is not built)", sl.name)),
                },
                "option" => {
                    if !e.options.allowed {
                        no.push("options are not allowed by the envelope".into());
                    }
                    match &sl.underlyings {
                        Some(u) => {
                            if !u.contains(&t.symbol) || !e.options.underlyings.contains(&t.symbol) {
                                no.push(format!("underlying {} is not in the underlyings {:?} of sleeve {} and of the account", t.symbol, u, sl.name));
                            }
                        }
                        None => no.push(format!("sleeve {} has no underlyings, so this code cannot check a task for it", sl.name)),
                    }
                }
                other => no.push(format!("instrument '{other}' is not stock or option")),
            }
        }
    }
    match (super::cli::until_secs(t.latest()), super::cli::until_secs(&e.task.latest_until_new_york)) {
        (Ok(u), Ok(l)) if u > l => no.push(format!("latest_until {} is after the envelope time {}", t.latest(), e.task.latest_until_new_york)),
        (Ok(u), Ok(l)) => {
            // The full session is the default. A shorter window needs its reason (the hypothesis file states it).
            if u < l && t.window_reason.as_deref().is_none_or(|r| r.trim().is_empty()) {
                no.push(format!("latest_until {} is before the end of the session {}: a shorter window needs a window_reason", t.latest(), e.task.latest_until_new_york));
            }
        }
        _ => no.push("latest_until or the envelope time is not HH:MM".into()),
    }
    if !(t.poll_secs.is_finite() && t.poll_secs > 0.0) {
        no.push(format!("poll_secs {} is not valid", t.poll_secs));
    }
    match (parse_iso(&t.owner_word), parse_iso(&t.end), parse_iso(today)) {
        (Some(w), Some(en), Some(now)) => {
            if en < now {
                no.push(format!("the end date {} is in the past (today {today})", t.end));
            }
            if en < w {
                no.push(format!("the end date {} is before the owner word {}", t.end, t.owner_word));
            }
            if w > now {
                no.push(format!("the owner word is dated {}, after today ({today})", t.owner_word));
            }
            if (en - w) as i64 > e.task.max_life_days {
                no.push(format!("the task lives {} days from the owner word {} to the end {}; the envelope allows {}", en - w, t.owner_word, t.end, e.task.max_life_days));
            }
        }
        _ => no.push("owner_word, end or today is not a date".into()),
    }
    if no.is_empty() {
        Ok(())
    } else {
        Err(format!("task {} is NOT admitted: {}", t.name, no.join("; ")))
    }
}

/// The strategy name that the report form of a task must have. The sleeve `dcf-stocks` runs the strategy `targets` (it trades a
/// targets file); its backtest is the rule `dcf-sleeve`. Each other task has the name of its own strategy.
pub fn report_strategy(t: &OrderTask) -> &str {
    if t.sleeve == SLEEVE_DCF {
        "dcf-sleeve"
    } else {
        &t.strategy
    }
}

/// The text of a file on origin/main, by its path from the repository root (`cli::remote_file_text`). Any error refuses (fail closed).
pub type MainText<'a> = &'a mut dyn FnMut(&str) -> Result<String, String>;

/// The report form of a task (`report = "..."`). Each error refuses the task: the path is not inside the repository (an
/// absolute path, `..`, or a link that leads out), the file is missing, it is not on origin/main or is different from the
/// one there (only a reviewed form counts), it does not parse, `check()` finds a fault, the strategy is not the one of the
/// task, the code was dirty, there is no hypothesis, or the verdict is not `pass`. `Ok` gives the form of origin/main.
pub fn check_task_report(repo: &Path, t: &OrderTask, rel: &str, read: &dyn Fn(&Path) -> Result<String, String>, main: MainText) -> Result<ReportForm, String> {
    use std::path::Component;
    let path = Path::new(rel);
    if rel.trim().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err("the path must be a file inside the repository: no empty path, no absolute path, no '..'".into());
    }
    let root = repo.canonicalize().map_err(|e| format!("the repository folder is not readable: {e}"))?;
    let full = repo.join(path).canonicalize().map_err(|e| format!("the file is missing or not readable: {e}"))?;
    if !full.starts_with(&root) {
        return Err("a link leads outside the repository".into());
    }
    if !full.is_file() {
        return Err("it is not a file".into());
    }
    // Git needs the path with '/' and with no './'.
    let git_path: Vec<String> = path.components().filter(|c| matches!(c, Component::Normal(_))).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let reviewed = main(&git_path.join("/"))?.replace("\r\n", "\n");
    if read(&full)?.replace("\r\n", "\n") != reviewed {
        return Err("the file of this checkout is different from the one on origin/main".into());
    }
    let form = ReportForm::parse(&reviewed)?;
    let mut no = form.check();
    if form.strategy != report_strategy(t) {
        no.push(format!("the report is of the strategy '{}', the task needs a report of '{}'", form.strategy, report_strategy(t)));
    }
    if form.code.dirty {
        no.push("code.dirty is true: the run used code with a change that was not committed".into());
    }
    if form.hypothesis.as_deref().is_none_or(|h| h.trim().is_empty()) {
        no.push("the report names no hypothesis".into());
    }
    if form.verdict.result != VerdictResult::Pass {
        no.push(format!("the verdict is not pass: {} ({})", if form.verdict.result == VerdictResult::Fail { "fail" } else { "none" }, form.verdict.reason));
    }
    if no.is_empty() {
        Ok(form)
    } else {
        Err(no.join("; "))
    }
}

/// The checks at `--send`, before any key is read: the envelope parses, its limits equal the constants, and the named task (if any) is admitted.
/// `read` reads a file under the repo. The close commands use this check: it does not read the report form, because a bad
/// report must never stop a close. A run that can open a position uses `admit_open`.
pub fn admit_send(repo: &Path, task_name: Option<&str>, today: &str, read: &dyn Fn(&Path) -> Result<String, String>) -> Result<(), String> {
    let env = parse_envelope(&read(&repo.join(ENVELOPE_FILE))?)?;
    check_envelope_constants(&env)?;
    if let Some(name) = task_name {
        let tasks = parse_order_tasks(&read(&repo.join(ORDER_TASKS_FILE))?)?;
        let t = tasks.iter().find(|t| t.name == name).ok_or_else(|| format!("--order-task {name}: no such task in {ORDER_TASKS_FILE}"))?;
        admit(t, &env, today)?;
    }
    Ok(())
}

/// `admit_send`, and the report form of the task when it names one: the check of each run that can open a position. `main` is
/// called only for a task that names a form.
pub fn admit_open(repo: &Path, task_name: Option<&str>, today: &str, read: &dyn Fn(&Path) -> Result<String, String>, main: MainText) -> Result<(), String> {
    admit_send(repo, task_name, today, read)?;
    let Some(name) = task_name else { return Ok(()) };
    let tasks = parse_order_tasks(&read(&repo.join(ORDER_TASKS_FILE))?)?;
    let t = tasks.iter().find(|t| t.name == name).ok_or_else(|| format!("--order-task {name}: no such task in {ORDER_TASKS_FILE}"))?;
    if let Some(rel) = &t.report {
        check_task_report(repo, t, rel, read, main).map_err(|e| format!("task {0} is NOT admitted: report {rel}: {e}. A held position is not managed by this task: use fa algo close --order-task {0}", t.name))?;
    }
    Ok(())
}

/// `fa algo admit <file>`: one line for each task of the file, and one `report:` line for a task that names a report form.
/// `Ok(true)` when all are admitted.
pub fn admit_report(repo: &Path, env_text: &str, tasks_text: &str, today: &str, main: MainText) -> Result<(Vec<String>, bool), String> {
    let env = parse_envelope(env_text)?;
    check_envelope_constants(&env)?;
    let tasks = parse_order_tasks(tasks_text)?;
    let mut lines = vec![format!("envelope version {} of {}: its limits equal the constants of the code", env.version, env.date)];
    let mut all = true;
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("the file is not readable: {e}"));
    for t in &tasks {
        let report = t.report.as_deref().map(|rel| (rel, check_task_report(repo, t, rel, &read, &mut *main)));
        match admit(t, &env, today) {
            Ok(()) if matches!(report, Some((_, Err(_)))) => {
                all = false;
                lines.push(format!("task {} is NOT admitted: its report is refused", t.name));
            }
            Ok(()) => lines.push(format!("task {} ({}, {} {}): admitted", t.name, t.instrument, t.symbol, t.broker)),
            Err(e) => {
                all = false;
                lines.push(e);
            }
        }
        if let Some((rel, result)) = report {
            let text = match result {
                Ok(f) => format!("ok, strategy {}, hypothesis {}, verdict pass ({})", f.strategy, f.hypothesis.as_deref().unwrap_or(""), f.verdict.reason),
                Err(e) => format!("REFUSED: {e}"),
            };
            // One line: a text from a file cannot start a second line.
            lines.push(format!("report: {rel} (task {}): {text}", t.name).replace(['\n', '\r'], " "));
        }
    }
    if tasks.is_empty() {
        // A file with no task admits nothing: the result is a refusal (exit 1), not a pass.
        all = false;
        lines.push("NOT ADMITTED: the file has no task".into());
    }
    Ok((lines, all))
}

// ---------------------------------------------------------------- the daily risk report (GET only)

/// One order of ours at the broker, as the report reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportOrder {
    pub cid: String,
    /// The New York date in the client id.
    pub date: String,
    pub symbol: String,
    pub side: Side,
    pub status: String,
    pub kind: String,
    pub tif: String,
    /// The quantities in whole shares (the integer part); the exact ones are in units.
    pub qty: i64,
    pub filled_qty: i64,
    /// S3: the exact quantities in units (`UNITS_PER_SHARE` a share): the ledger, the reconcile and the long-only check use them.
    pub qty_units: i64,
    pub filled_units: i64,
    pub filled_avg: f64,
    pub limit: Option<f64>,
    pub submitted_secs: Option<i64>,
}

/// What the report reads from the broker, once.
#[derive(Debug, Clone, Default)]
pub struct ReportData {
    pub now_secs: i64,
    pub equity: Option<f64>,
    pub last_equity: Option<f64>,
    /// `(New York date, equity)` of the daily history points with a positive equity.
    pub history: Vec<(String, f64)>,
    pub orders: Vec<ReportOrder>,
    /// `(symbol, quantity in units)` of each position.
    pub positions: Vec<(String, i64)>,
    /// The dates of the exercise and assignment notices.
    pub notices: Vec<String>,
    /// The prices of the scorecard (the data host; empty when they were not read).
    pub prices: scorecard::Prices,
    /// The option events of the broker of the whole history (expiry, exercise, assignment): the ledger gives each to its sleeve.
    pub events: Vec<OptEvent>,
    /// The adjustments of `trading/algo/adjustments.toml` (from origin/main).
    pub adjustments: Vec<Adjustment>,
    /// S3: the targets files of the sleeve dcf-stocks on origin/main: `(date, names)`.
    pub targets: Vec<(String, Vec<String>)>,
    /// The `first_build_date` of the order task of dcf-stocks (`None`: not set or not readable).
    pub first_build_date: Option<String>,
    /// S3: the valid benchmark lists on origin/main: `(date, names)` (rule 6; `targets::parse_benchmark`).
    pub benchmarks: Vec<(String, Vec<String>)>,
    /// The price reads that failed (a chunk of names, or SPY): a sleeve that holds a name with no close cannot be checked (a BREACH).
    pub price_errors: Vec<String>,
    /// The market calendar of the broker for the report window (`GET /v2/calendar`): the close window of a call (control 6 e) starts at T-1. Empty when
    /// it was not read: the close window then starts 7 days before the expiry (fail closed, `option::close_window_from`).
    pub calendar: option::MarketCalendar,
    /// The stops of a day (control 4, item 2): the markers of the broker (`GET /v2/watchlists`) and the entries of `trading/algo/stops.toml`.
    pub stop_marks: Vec<StopMark>,
}

/// Days of orders and of equity history that the report reads: a task lives at most 92 days, and the breach gate looks at every date since the
/// first order. (The list of orders is one page of at most `MAX_ORDER_LIST`: a full page is an error, so the report fails closed.)
pub const REPORT_LOOKBACK_DAYS: i64 = 100;
/// The calendar of the report reaches this many days after today (a call has at most 45 days to its expiry).
pub const REPORT_CALENDAR_AHEAD_DAYS: i64 = 60;

/// The New York date `days` days from the time `secs` (UTC seconds).
fn iso_days_from(secs: i64, days: i64) -> String {
    let today = crate::market::alpaca::ny_day(secs).0;
    crate::trading::calendar::parse_iso(&today).map_or(today.clone(), |d| crate::trading::calendar::iso(d + days as i32))
}

/// The period of the equity history that the report reads (a few days more than the lookback).
pub const REPORT_HISTORY_PERIOD: &str = "4M";

fn order_mult(symbol: &str) -> i64 {
    if option::parse_occ(symbol).is_some() {
        option::MULTIPLIER
    } else {
        1
    }
}

/// Our orders in a reply of the order list: each order whose client id is `fa-<date>-<strategy>-<tag>-NNNN`. A full page is an error.
pub fn parse_report_orders(v: &Value) -> Result<Vec<ReportOrder>, String> {
    let list = v.as_array().ok_or("the order list is not a list")?;
    if list.len() >= MAX_ORDER_LIST {
        return Err(format!("the order list has {} entries (the page limit): it may be cut", list.len()));
    }
    parse_report_list(list)
}

/// Our orders in a list of any length (the paged history of `read_order_history`).
pub fn parse_report_list(list: &[Value]) -> Result<Vec<ReportOrder>, String> {
    let mut out = vec![];
    for o in list {
        let Some(cid) = o["client_order_id"].as_str().filter(|c| c.starts_with("fa-")) else { continue };
        let Some(date) = cid.get(3..13).filter(|d| crate::trading::calendar::parse_iso(d).is_some()) else { continue };
        let side = match o["side"].as_str() {
            Some("buy") => Side::Buy,
            Some("sell") => Side::Sell,
            _ => return Err(format!("our order {cid}: no readable side")),
        };
        let fu = units_of(&o["filled_qty"]).map_err(|e| format!("our order {cid}: the filled quantity: {e}"))?;
        let qu = units_of(&o["qty"]).map_err(|e| format!("our order {cid}: the quantity: {e}"))?;
        let filled_avg = if fu > 0 { num(&o["filled_avg_price"]).ok_or_else(|| format!("our order {cid}: fills and no average price"))? } else { 0.0 };
        out.push(ReportOrder {
            cid: cid.to_string(),
            date: date.to_string(),
            symbol: o["symbol"].as_str().unwrap_or("").to_string(),
            side,
            status: o["status"].as_str().unwrap_or("unknown").to_string(),
            kind: o["type"].as_str().unwrap_or("").to_string(),
            tif: o["time_in_force"].as_str().unwrap_or("").to_string(),
            qty: qu / UNITS_PER_SHARE,
            filled_qty: fu / UNITS_PER_SHARE,
            qty_units: qu,
            filled_units: fu,
            filled_avg,
            limit: num(&o["limit_price"]),
            submitted_secs: o["submitted_at"].as_str().or(o["created_at"].as_str()).and_then(crate::market::alpaca::parse_rfc3339),
        });
    }
    Ok(out)
}

/// The reads of the report: the account, the equity history, our orders of the whole history (in pages, from `LEDGER_FROM`: the ledger of the
/// sleeves), the positions and the notices. GET only.
pub fn fetch_report_data(get: &mut dyn FnMut(&str) -> Result<Value, String>, now_secs: i64) -> Result<ReportData, String> {
    let acct = get("/v2/account").map_err(|e| format!("account: {e}"))?;
    let account = parse_paper_account(&acct).map_err(|e| format!("account: {e}"))?;
    let hist = get(&format!("/v2/account/portfolio/history?period={REPORT_HISTORY_PERIOD}&timeframe=1D")).map_err(|e| format!("portfolio history: {e}"))?;
    let (ts, eq) = (hist["timestamp"].as_array().ok_or("portfolio history: no timestamps")?, hist["equity"].as_array().ok_or("portfolio history: no equity list")?);
    let history = ts.iter().zip(eq).filter_map(|(t, e)| Some((crate::market::alpaca::ny_day(t.as_i64()?).0, num(e).filter(|x| *x > 0.0)?))).collect();
    let after = ny_midnight(now_secs - REPORT_LOOKBACK_DAYS * 86_400);
    let orders = parse_report_list(&follow_replace_chains(read_order_history(get, LEDGER_FROM)?)?)?;
    let pos = get("/v2/positions").map_err(|e| format!("positions: {e}"))?;
    let positions = pos
        .as_array()
        .ok_or("positions: the reply is not a list")?
        .iter()
        .map(|p| Ok((p["symbol"].as_str().ok_or("a position has no symbol")?.to_string(), units_of(&p["qty"]).map_err(|e| format!("a position: {e}"))?)))
        .collect::<Result<Vec<_>, String>>()?;
    // The option events of the whole history (expiry, exercise, assignment): the notices of control 6 e and the ledger.
    let events = read_option_events(get)?;
    let notices = events.iter().filter(|e| e.date.as_str() >= after.get(..10).unwrap_or("")).map(|e| e.date.clone()).collect();
    // The market calendar of the report window (the close window of a call starts at T-1). A failed read leaves it empty: the report then uses the
    // early fallback of `option::close_window_from` (fail closed) and says so.
    let (from, to) = (iso_days_from(now_secs, -REPORT_LOOKBACK_DAYS), iso_days_from(now_secs, REPORT_CALENDAR_AHEAD_DAYS));
    let calendar = get(&format!("/v2/calendar?start={from}&end={to}")).and_then(|v| option::MarketCalendar::parse(&v)).unwrap_or_default();
    // The stop markers: not readable is an error (fail closed: the report cannot say whether an order came after a stop).
    let stop_marks = get("/v2/watchlists").and_then(|v| parse_stop_markers(&v)).map_err(|e| format!("the stop markers (watchlists): {e}"))?;
    Ok(ReportData { now_secs, equity: Some(account.equity), last_equity: num(&acct["last_equity"]).filter(|x| *x > 0.0), history, orders, positions, notices, prices: Default::default(), events, adjustments: vec![], targets: vec![], first_build_date: None, benchmarks: vec![], price_errors: vec![], calendar, stop_marks })
}

/// The result of the report of one date.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub lines: Vec<String>,
    pub breaches: Vec<String>,
    /// The stops of one sleeve on a market move (its daily loss or its fall of 10% from its peak, with no order of it after the stop): a STOP of
    /// that sleeve only, not a BREACH. The run of that sleeve holds the stop; the other sleeves start (Quality and Risk, item 2, 2026-12-15).
    pub stops: Vec<String>,
    /// The sleeves whose stop is NOT CHECKABLE on the date (each has its line in `stops`). The breach gate refuses the start of these sleeves only.
    pub not_checkable: Vec<&'static str>,
}

impl Report {
    /// The last line: exactly `RISK PASS` or `RISK BREACH: <reasons>`.
    pub fn verdict(&self) -> String {
        if self.breaches.is_empty() {
            "RISK PASS".to_string()
        } else {
            format!("RISK BREACH: {}", self.breaches.join("; "))
        }
    }
}

/// The report of the New York date `date` against the envelope and the stops. `journal` is the order journal of the day, if it exists: it adds the
/// refusals, the errors and, for each order, the simulator fill next to the broker fill and the spread paid. The checks that read only the broker
/// are the ones that can breach.
pub fn evaluate_report(d: &ReportData, date: &str, e: &Envelope, journal: Option<&str>) -> Report {
    let mut lines = vec![];
    let mut breaches: Vec<String> = vec![];
    let mut stops: Vec<String> = vec![];
    let mut not_checkable: Vec<&'static str> = vec![];
    let (today, now_of_day) = crate::market::alpaca::ny_day(d.now_secs);
    // Before 16:20 New York the daily bar of today is not the close (the session is open, or the free plan is 15 minutes late).
    let open_bar = date == today && now_of_day < 16 * 3600 + 20 * 60;
    let last_bar = |sleeve: &str| open_bar && (sleeve == SLEEVE_STOCK || sleeve == SLEEVE_OPTION);
    let mut day: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.date == date).collect();
    day.sort_by(|a, b| (a.submitted_secs, &a.cid).cmp(&(b.submitted_secs, &b.cid)));
    let count = |st: &str| day.iter().filter(|o| o.status == st).count();
    lines.push(format!("risk report of {date} (the broker, GET only): our orders {} (filled {}, canceled {}, rejected {}, other {})", day.len(), count("filled"), count("canceled"), count("rejected"), day.len() - count("filled") - count("canceled") - count("rejected")));
    // The capital of the day: the history point of the date, else the nearest earlier point, else the equity now.
    let capital = d.history.iter().rfind(|(h, _)| h.as_str() <= date).map(|(_, x)| *x).or(d.equity);
    // The capital of the 5% limit of an order: the equity at the close before the date (the `last_equity` of the order day), which the run sizes
    // its buys with. The close of the date itself comes after the orders: it moves the limit of an order that was sent before it. No earlier
    // point: the capital of the day.
    let order_capital = d.history.iter().rfind(|(h, _)| h.as_str() < date).map(|(_, x)| *x).or(capital);
    // The checks for each sleeve (the sleeve is a part of the client id): the caps, the types and the sleeve limits.
    let mut groups: std::collections::BTreeMap<String, Vec<&ReportOrder>> = Default::default();
    for o in &day {
        match sleeve_of_cid(&o.cid, e) {
            Some(n) => groups.entry(n).or_default().push(o),
            None => breaches.push(format!("order {} has no sleeve of the envelope in its client id", o.cid)),
        }
    }
    for (name, orders) in &groups {
        // A cancel counts as an order (control 6): an order with the status `canceled` was cancelled by a cancel request.
        let cancels = orders.iter().filter(|o| o.status == "canceled").count();
        lines.push(format!("  sleeve {name}: {} order(s) and {cancels} cancel(s)", orders.len()));
        // `fa algo close` may send ONE closing order above the cap of a day (a close reduces the risk): it and its cancel are a note, not a breach.
        // A second one is a breach.
        let above: Vec<&&ReportOrder> = orders.iter().filter(|o| is_close_cap_id(&o.cid, name)).collect();
        let above_n = above.first().map_or(0, |o| 1 + usize::from(o.status == "canceled"));
        if let Some(o) = above.first() {
            lines.push(format!("  sleeve {name}: closing order above the cap by a person: {} (status {}): a note, not a breach", o.cid, o.status));
        }
        if above.len() > 1 {
            breaches.push(format!("sleeve {name}: {} closing orders above the cap on {date}; at most one is allowed", above.len()));
        }
        let counted = orders.len() + cancels - above_n;
        // The cap of the day: 10 for each sleeve; for dcf-stocks control 6 g (the order-day formula, and no new order on another day).
        let cap = if name == SLEEVE_DCF {
            let rule_cap = match dcf_cap_of_day(d, date) {
                Ok(c) => Some(c),
                Err(why) => {
                    // Not an order day: an order of the rule is a BREACH (a close by a person is not one of them).
                    let rule_orders: Vec<&&ReportOrder> = orders.iter().filter(|o| !is_close_id(&o.cid, name)).collect();
                    if !rule_orders.is_empty() {
                        breaches.push(format!("sleeve {name}: {} order(s) on {date}, which is not an order day of 6 g ({why})", rule_orders.len()));
                    }
                    None
                }
            };
            // A day with a close by a person: the cap of the run's close (`dcf_person_cap`) for all the orders of the day, and the orders of the
            // rule alone stay inside the cap of the rule.
            if orders.iter().any(|o| is_close_id(&o.cid, name)) {
                if let Some(rc) = rule_cap {
                    let rule: Vec<&&ReportOrder> = orders.iter().filter(|o| !is_close_id(&o.cid, name)).collect();
                    let rule_n = rule.len() + rule.iter().filter(|o| o.status == "canceled").count();
                    if rc > 0 && rule_n > rc {
                        breaches.push(format!("sleeve {name}: {rule_n} orders and cancels of the rule on {date}, the cap of the order day is {rc}"));
                    }
                }
                dcf_person_cap(rule_cap)
            } else {
                rule_cap.unwrap_or(0)
            }
        } else {
            e.caps.max_orders_per_day
        };
        // The run refuses a new order when the order and its possible cancel do not both fit, so a day ends one below the cap (with a refusal) or at
        // the cap (the last order and its cancel). Both are the planned stop "cap reached", not a breach; only more than the cap is a breach.
        if cap > 0 && counted + 1 >= cap {
            lines.push(format!("  sleeve {name}: {CAP_REACHED_TEXT} ({counted} of {cap} orders a day): a planned stop, not a breach"));
        }
        let Some(sl) = e.sleeve.iter().find(|x| &x.name == name) else { continue };
        if cap > 0 && counted > cap {
            breaches.push(format!("sleeve {name}: {} orders and {cancels} cancels ({counted} in all without the one closing order above the cap; a cancel counts as an order) on {date}, the cap is {cap}", orders.len()));
        }
        let times: Vec<i64> = orders.iter().filter_map(|o| o.submitted_secs).collect();
        if let Some(w) = times.windows(e.caps.max_orders_per_minute + 1).find(|w| w[w.len() - 1] - w[0] < 60) {
            breaches.push(format!("sleeve {name}: more than {} orders inside 60 seconds (from {})", e.caps.max_orders_per_minute, crate::usage::format_utc(w[0])));
        }
        // 6 g: one order a name a day for dcf-stocks. The one exception (6 g amended): a fractional order that the broker rejected, then the whole-share
        // order of the same name in the same firing; and the steps of a close (the market part, a person's close). These are not a breach.
        if name == SLEEVE_DCF {
            let mut per: std::collections::BTreeMap<&str, usize> = Default::default();
            for o in orders.iter().filter(|o| !is_market_part_id(&o.cid) && !is_close_id(&o.cid, name) && !(o.status == "rejected" && o.qty_units % UNITS_PER_SHARE != 0)) {
                *per.entry(o.symbol.as_str()).or_insert(0) += 1;
            }
            for (sym, n) in per.iter().filter(|(_, n)| **n > 1) {
                breaches.push(format!("sleeve {name}: {n} orders for {sym} on {date}; one a name a day (6 g), except a rejected fractional order and its whole-share order"));
            }
        }
        // The notices of the 7 days before the date: a close by a person after one is named in a note.
        let week_before = crate::trading::calendar::parse_iso(date).map(|d| crate::trading::calendar::iso(d - 7)).unwrap_or_default();
        let notices: Vec<String> = d.events.iter().filter(|x| x.date.as_str() >= week_before.as_str() && x.date.as_str() <= date).map(|x| format!("{} {} {} x{}", x.kind, x.date, x.symbol, x.qty)).collect();
        for o in orders {
            let mult = order_mult(&o.symbol);
            let is_opt = mult != 1;
            // The sleeve dcf-stocks (6 g): its names come from its targets file (checked at the run). The one market order of the controls: a sell of
            // a part below one share in a close, with its own id (`-mpart-`). Each buy at most 5% of the sleeve capital.
            if name == SLEEVE_DCF {
                let market_part = is_market_part_id(&o.cid) && o.side == Side::Sell && o.qty_units < UNITS_PER_SHARE && o.kind == "market";
                if !(o.kind == "limit" || market_part) {
                    breaches.push(format!("order {} has the type '{}': a limit order, or the market sell of a part below one share in a close (6 g)", o.cid, o.kind));
                }
                if !e.task.time_in_force.contains(&o.tif) {
                    breaches.push(format!("order {} has the time in force '{}', not day", o.cid, o.tif));
                }
                if let (Some(l), Some(c), true) = (o.limit, order_capital, o.side == Side::Buy) {
                    let sleeve_capital = c * sl.capital_share_pct / 100.0;
                    let value = o.qty_units as f64 / UNITS_PER_SHARE as f64 * l;
                    if value > sleeve_capital * e.caps.max_order_pct_of_sleeve / 100.0 {
                        breaches.push(format!("order {} is worth {value:.2} USD, over {}% of the sleeve capital {sleeve_capital:.2} USD", o.cid, e.caps.max_order_pct_of_sleeve));
                    }
                }
                continue;
            }
            if is_close_id(&o.cid, name) {
                if o.side == Side::Buy {
                    breaches.push(format!("order {} has the id of a close by a person and is a buy", o.cid));
                }
                if !notices.is_empty() {
                    lines.push(format!("  sleeve {name}: closing order {} by a person after the broker notice(s) {}: a note, not a breach", o.cid, notices.join(", ")));
                }
                // The option sleeve's sale of the shares that an exercise left: a stock sell of its underlying, at most its ledger (checked at the send).
                if !is_opt && o.side == Side::Sell && sl.underlyings.as_ref().is_some_and(|u| u.contains(&o.symbol)) {
                    if o.kind != "limit" || !e.task.time_in_force.contains(&o.tif) {
                        breaches.push(format!("order {} is not a limit day order", o.cid));
                    }
                    continue;
                }
            }
            if o.kind != "limit" || !e.task.order_types.contains(&o.kind) {
                breaches.push(format!("order {} has the type '{}', not limit", o.cid, o.kind));
            }
            if !e.task.time_in_force.contains(&o.tif) {
                breaches.push(format!("order {} has the time in force '{}', not day", o.cid, o.tif));
            }
            if !sl.instruments.iter().any(|i| i == if is_opt { "option" } else { "stock" }) {
                breaches.push(format!("order {} is {} but sleeve {name} allows {:?}", o.cid, if is_opt { "an option order" } else { "a stock order" }, sl.instruments));
            }
            let checked = if is_opt {
                sl.underlyings.as_ref().map(|u| (e.options.max_contracts, e.options.allowed && option::parse_occ(&o.symbol).is_some_and(|x| x.call && u.contains(&x.underlying) && e.options.underlyings.contains(&x.underlying))))
            } else {
                sl.symbols.as_ref().zip(sl.max_qty).map(|(sym, q)| (q, sym.contains(&o.symbol)))
            };
            let Some((max_qty, ok_symbol)) = checked else {
                breaches.push(format!("order {} is in sleeve {name}, whose limits this code cannot check", o.cid));
                continue;
            };
            if !ok_symbol {
                breaches.push(format!("order {} is for {}, which sleeve {name} does not allow (a long call of SPY or SPY shares)", o.cid, o.symbol));
            }
            if o.qty < 1 || o.qty > max_qty {
                breaches.push(format!("order {} has the quantity {}, sleeve {name} allows 1 to {max_qty}", o.cid, o.qty));
            }
            match (o.limit, order_capital) {
                (Some(l), Some(c)) => {
                    // The capital of the percent limit is the sleeve capital: the share of the sleeve times the account equity at the close before the day.
                    let sleeve_capital = c * sl.capital_share_pct / 100.0;
                    let value = o.qty as f64 * l * mult as f64;
                    if o.side == Side::Buy && value > sleeve_capital * e.caps.max_order_pct_of_sleeve / 100.0 {
                        breaches.push(format!("order {} is worth {value:.2} USD, over {}% of the sleeve capital {sleeve_capital:.2} USD", o.cid, e.caps.max_order_pct_of_sleeve));
                    }
                }
                _ => breaches.push(format!("order {}: the limit price or the sleeve value is not known, so the 5% cap cannot be checked", o.cid)),
            }
        }
    }
    // Long only: the running net of the filled orders up to the end of the date never goes below zero. The broker events count too (at the start of
    // their date: an exercise brings the shares that a person may then sell) and the adjustments (at the end of their date).
    let mut steps: Vec<(String, i64, String, i64, String)> = d.orders.iter().filter(|o| o.date.as_str() <= date).map(|o| (o.date.clone(), o.submitted_secs.unwrap_or(0), o.symbol.clone(), o.side.sign() * o.filled_units, o.cid.clone())).collect();
    let as_ledger: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    if let Ok(led) = build_ledger(&as_ledger, &d.events, &d.adjustments) {
        for x in led.iter().filter(|x| !x.cid.starts_with("fa-")) {
            let day = x.cid.get(3..13).unwrap_or("").to_string();
            if day.as_str() <= date {
                steps.push((day, if x.cid.starts_with("ev-") { i64::MIN } else { i64::MAX }, x.symbol.clone(), x.side.sign() * x.filled_units, x.cid.clone()));
            }
        }
    }
    steps.sort_by(|a, b| (&a.0, a.1, &a.4).cmp(&(&b.0, b.1, &b.4)));
    let mut net: std::collections::BTreeMap<String, i64> = Default::default();
    for (_, _, sym, q, cid) in &steps {
        let n = net.entry(sym.clone()).or_insert(0);
        *n += q;
        if *n < 0 {
            breaches.push(format!("a short position in {sym} after order {cid} (long only)"));
            *n = 0;
        }
    }
    // The daily loss and the sleeve stop.
    let at_date = d.history.iter().find(|(h, _)| h == date).map(|(_, x)| *x);
    let prev = d.history.iter().rfind(|(h, _)| h.as_str() < date).map(|(_, x)| *x);
    let (cur, base) = match (at_date, date == today) {
        (Some(c), _) => (Some(c), prev),
        (None, true) => (d.equity, d.last_equity.or(prev)),
        (None, false) => (None, None),
    };
    // The base of the account daily loss stop is the sum of the capitals of the sleeves that run (Quality and Risk, 2026-11-30).
    let running_pct: f64 = e.sleeve.iter().filter(|x| RUNNING_SLEEVES.contains(&x.name.as_str())).map(|x| x.capital_share_pct).sum();
    match (cur, base) {
        (Some(c), Some(b)) => {
            let loss = b - c;
            let sum = b * running_pct / 100.0;
            lines.push(format!("  equity {c:.2} USD against {b:.2} USD before: {:+.2} USD ({:+.2}%); the daily loss stop is {}% of {sum:.2} USD, the sum of the capitals of the sleeves that run ({running_pct}% of the equity)", c - b, (c - b) / b * 100.0, e.stops.daily_loss_pct));
            if loss > sum * e.stops.daily_loss_pct / 100.0 {
                breaches.push(format!("the daily loss {loss:.2} USD of the account is over {}% of {sum:.2} USD, the sum of the capitals of the sleeves that run", e.stops.daily_loss_pct));
            }
        }
        _ if !day.is_empty() => breaches.push("the daily loss cannot be checked: the equity of the day is not in the broker history".into()),
        _ => lines.push("  no order on this date: the daily loss is not checked".into()),
    }
    if let Some(c) = cur {
        let peak = d.history.iter().filter(|(h, _)| h.as_str() <= date).map(|(_, x)| *x).fold(c, f64::max);
        if c <= peak * (1.0 - e.stops.sleeve_drawdown_pct / 100.0) {
            breaches.push(format!("the equity {c:.2} USD is {}% or more below the peak {peak:.2} USD (the sleeve stop)", e.stops.sleeve_drawdown_pct));
        }
    }
    // The stops of each sleeve from its own history (the daily loss of 2% of its value at the previous close and the fall of 10% from its own peak
    // value), the same path
    // as the stops of the run. An account move without a sleeve move does not change them.
    for name in KNOWN_SLEEVES {
        let Some(h) = sleeve_history(d, e, name, date) else { continue };
        let Some(cap) = h.start_capital else {
            breaches.push(format!("sleeve {name}: its start capital is not known (no account equity in the broker history on or before {}; never today's equity)", h.start));
            continue;
        };
        // (Gate cycle 1, MAJ 2) A held name with no price for the date, or a failed price read, makes the stop NOT CHECKABLE, never a silent price. It is a
        // STOP of that sleeve only (Head of Staff, 2026-12-22): the breach gate refuses the start of this sleeve, and the other sleeves start.
        if !h.unpriced.is_empty() && stop_checkable_on(d, date) {
            not_checkable.push(name);
            let price = if last_bar(name) { "last bar value (at least 15 minutes old)" } else { "close" };
            stops.push(format!("sleeve {name}: STOP NOT CHECKABLE on {date}: no {price} for the held name(s) {}{}", h.unpriced.join(","), if d.price_errors.is_empty() { String::new() } else { format!(" (price reads that failed: {})", d.price_errors.join("; ")) }));
            continue;
        }
        if stop_checkable_on(d, date) {
            for (sym, from) in &h.last_price {
                lines.push(format!("  sleeve {name}: {sym} has no trade on {date} in the price source: it is valued at its {from}"));
            }
        }
        let Some(now) = h.path.iter().find(|(dd, _)| dd == date).map(|(_, x)| *x) else { continue };
        // ONE basis with the run (`sleeve_stop_numbers`).
        let n = sleeve_stop_numbers(cap, &h.path, now, date, 0.0);
        lines.push(format!("  sleeve {name}: its own P&L {now:+.2} USD, its value {:.2} USD (at the previous close {:.2} USD; its peak {:.2} USD) from a start capital of {cap:.2} USD ({}){}", n.value, n.prev_value, n.peak_value, h.start, if last_bar(name) && !h.marked.is_empty() { format!("; the price of {date} for {} is the last bar value (at least 15 minutes old)", h.marked.join(",")) } else { String::new() }));
        // A sleeve stop on a market move is a STOP of that sleeve only (item 2); an order of the sleeve after its stop is a BREACH (below).
        if n.day_stop() {
            stops.push(format!("sleeve {name}: the daily loss {:.2} USD is over {}% of its value at the previous close {:.2} USD", n.prev_value - n.value, e.stops.daily_loss_pct, n.prev_value));
        }
        if n.drawdown_stop() {
            stops.push(format!("sleeve {name}: its value {:.2} USD is {:.2} USD below its peak {:.2} USD, at least {}% of the peak (the sleeve stop)", n.value, n.peak_value - n.value, n.peak_value, e.stops.sleeve_drawdown_pct));
        }
        // The fall of 10% at the previous close holds the whole date: a buy of the sleeve on the date is an order after its stop.
        let prev_n = h.path.iter().rfind(|(dd, _)| dd.as_str() < date).map(|(dd, x)| sleeve_stop_numbers(cap, &h.path, *x, dd, 0.0));
        if let Some(p) = prev_n.filter(StopNumbers::drawdown_stop) {
            for o in day.iter().filter(|o| sleeve_of_cid(&o.cid, e).as_deref() == Some(name) && o.side == Side::Buy) {
                breaches.push(format!("sleeve {name}: order {} on {date} after its sleeve stop (its value {:.2} USD at the previous close was at least {}% below its peak {:.2} USD)", o.cid, p.value, e.stops.sleeve_drawdown_pct, p.peak_value));
            }
        }
    }
    // Control 4 (item 2): a stop holds its sleeve (an account stop: every sleeve) for the rest of its New York day. An order that opens or adds (a buy:
    // the sleeves are long only), submitted after the stop, is a BREACH. An order with no submit time counts as after (fail closed).
    for m in d.stop_marks.iter().filter(|m| m.date == date) {
        lines.push(format!("  stop of {} on {date} at {:02}:{:02}:{:02} New York ({})", m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source));
    }
    for o in day.iter().filter(|o| o.side == Side::Buy) {
        let Some(sleeve) = sleeve_of_cid(&o.cid, e) else { continue };
        let Some(m) = stop_mark_for(&d.stop_marks, &sleeve, date) else { continue };
        let after = o.submitted_secs.is_none_or(|t| {
            let (od, os) = crate::market::alpaca::ny_day(t);
            od.as_str() > date || (od == date && os > m.second)
        });
        if after {
            let at = o.submitted_secs.map(|t| crate::market::alpaca::ny_day(t).1).map_or("an unknown time".to_string(), |x| format!("{:02}:{:02}:{:02}", x / 3600, x % 3600 / 60, x % 60));
            breaches.push(format!("sleeve {sleeve}: order {} submitted at {at} New York on {date}, after the stop of {} at {:02}:{:02}:{:02} ({}): no order opens or adds after a stop on its day", o.cid, m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source));
        }
    }
    // Control 6 e: an exercise or assignment notice on this date (a notice with no date counts for today).
    if d.notices.iter().any(|n| n.as_str() == date) || (date == today && d.notices.iter().any(|n| n.is_empty())) {
        breaches.push(format!("an expiry, exercise or assignment notice on {date} (or one with no date)"));
    }
    // Control 6 e, the close window (2026-12-02): a call of the option sleeve that is still held at the end of a date on which its close window was
    // open (the date of T-1 or later) is a BREACH. The position at the end of the date comes from the ledger (the orders, the broker events and the
    // adjustments up to the date), so it is right for a past date too.
    for (sym, units) in held_options_at_end(d, SLEEVE_OPTION, date) {
        let Some(occ) = option::parse_occ(&sym) else { continue };
        let (from, from_secs) = option::close_window_from(&occ.expiry, &d.calendar);
        if option::close_window_open_at_end_of(&occ.expiry, date, &d.calendar) {
            let calendar_note = if d.calendar.span().is_none() { "; the market calendar was not read, so the window is counted from 7 days before the expiry" } else { "" };
            breaches.push(format!("6 e: the call {sym} is still held at the end of {date}, inside its close window (expiry {}): close it before the expiry (the window opened {from} {:02}:{:02} New York{calendar_note}; {} held)", occ.expiry, from_secs / 3600, from_secs % 3600 / 60, fmt_units(units)));
        }
    }
    // The reconcile of the sleeve ledgers (G5; the state now: it belongs to the report of today): for each symbol the broker total equals the sum of
    // the ledgers of the known sleeves (the net fills of their orders of the whole history, by the client id prefix), and no sleeve is short.
    // The adjustments of the date (a manual close outside the program, from the file on main).
    for a in d.adjustments.iter().filter(|a| a.date == date) {
        lines.push(format!("  adjustment of {date} ({ADJUSTMENTS_FILE}): sleeve {} removes {} {} (a manual close outside the program), valued at the {} {date}; reason: {}; by {}", a.sleeve, a.qty, a.symbol, if last_bar(&a.sleeve) { "last bar value (at least 15 minutes old) of" } else { "close of" }, a.reason, a.by_whom));
    }
    for ev in d.events.iter().filter(|x| x.date == date) {
        lines.push(format!("  broker event of {date}: {} {} x {} (the ledger gives it to the sleeve that holds the contract)", ev.kind, ev.qty, ev.symbol));
    }
    if date == today {
        let mut ours: std::collections::BTreeMap<String, i64> = Default::default();
        let mut by_sleeve: std::collections::BTreeMap<(String, String), i64> = Default::default();
        let orders: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
        match build_ledger(&orders, &d.events, &d.adjustments) {
            Ok(led) => {
                for o in &led {
                    *ours.entry(o.symbol.clone()).or_insert(0) += o.side.sign() * o.filled_units;
                    *by_sleeve.entry((o.symbol.clone(), o.sleeve.to_string())).or_insert(0) += o.side.sign() * o.filled_units;
                }
            }
            Err(err) => breaches.push(err),
        }
        for (sym, q) in &d.positions {
            if ours.get(sym).copied().unwrap_or(0) != *q {
                breaches.push(format!("position not ours: the account holds {} {sym}; the sleeve ledgers (our orders of the whole history, the broker events and the adjustments) sum to {} (a position that no order of ours made)", fmt_units(*q), fmt_units(ours.get(sym).copied().unwrap_or(0))));
            }
        }
        for ((sym, sl), n) in &by_sleeve {
            if *n < 0 {
                breaches.push(format!("the ledger of sleeve {sl} is short {} {sym} (long only by sleeve)", fmt_units(*n)));
            }
        }
        for (sym, n) in &ours {
            if *n != 0 && !d.positions.iter().any(|(s, _)| s == sym) {
                breaches.push(format!("our orders net {} {sym} but the account holds none (closed, exercised or assigned by someone else)", fmt_units(*n)));
            }
        }
    }
    // The orders, with the journal when it exists.
    let pairs: Vec<Value> = journal.map(|j| j.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()).unwrap_or_default();
    let count_kind = |k: &str| pairs.iter().filter(|v| v["kind"] == k).count();
    if journal.is_some() {
        lines.push(format!("  journal of the day: refused {}, errors {}, stops {} (the stop reasons are in the journal)", count_kind("paper_refused"), count_kind("paper_error"), count_kind("paper_stop")));
    } else {
        lines.push("  no journal of the day on this machine: the lines below are the broker fields only".into());
    }
    for o in &day {
        let mut line = format!("  order {} {} {} {} limit {} status {}", o.cid, format!("{:?}", o.side).to_lowercase(), o.qty, o.symbol, o.limit.map_or("none".into(), |l| format!("{l:.2}")), o.status);
        if o.filled_qty > 0 {
            line.push_str(&format!(", broker fill {} at {:.4}", o.filled_qty, o.filled_avg));
        }
        if let Some(p) = pairs.iter().find(|v| v["kind"] == "paper_pair" && v["client_order_id"] == o.cid.as_str()) {
            let sim = p["simulator"]["fill_price"].as_f64();
            let (bid, ask) = (p["decision"]["bid"].as_f64(), p["decision"]["ask"].as_f64());
            match sim {
                Some(x) => line.push_str(&format!("; simulator fill {x:.4}")),
                None => line.push_str("; no simulator fill"),
            }
            if let (Some(b), Some(a)) = (bid, ask) {
                let mid = (a + b) / 2.0;
                if o.filled_qty > 0 && mid > 0.0 {
                    let paid = (o.filled_avg - mid) * o.side.sign() as f64;
                    line.push_str(&format!("; spread paid against the decision mid {mid:.4}: {paid:.4} per share ({:.2}% of the mid){}", paid / mid * 100.0, if option::parse_occ(&o.symbol).is_some() { " (option prices are indicative)" } else { "" }));
                }
            }
        }
        lines.push(line);
    }
    // The scorecard of each sleeve that the code runs (a measurement: it never makes a BREACH).
    let mut started = 0;
    for name in [SLEEVE_STOCK, SLEEVE_OPTION] {
        let Some(sl) = e.sleeve.iter().find(|x| x.name == name) else { continue };
        let fills: Vec<scorecard::SleeveFill> = d
            .orders
            .iter()
            .filter(|o| o.filled_qty > 0 && o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name))
            .map(|o| scorecard::SleeveFill { date: o.date.clone(), symbol: o.symbol.clone(), qty: o.side.sign() * o.filled_qty, price: o.filled_avg, mult: order_mult(&o.symbol) })
            .collect();
        let Some(start) = fills.iter().map(|f| f.date.as_str()).min() else {
            lines.push(format!("  scorecard {name}: no fill yet, so no sleeve start"));
            continue;
        };
        started += 1;
        // The start capital: the account equity of the broker history on or before the start, never today's equity.
        let equity = d.history.iter().rfind(|(h, _)| h.as_str() <= start).map(|(_, x)| *x);
        let Some(equity) = equity else {
            lines.push(format!("  scorecard {name}: the account equity at the start ({start}) is not in the broker history, so the start capital is not known (today's equity is never used)"));
            continue;
        };
        let costs = journal.map(|_| {
            day.iter()
                .filter(|o| o.filled_qty > 0 && sleeve_of_cid(&o.cid, e).as_deref() == Some(name))
                .filter_map(|o| {
                    let p = pairs.iter().find(|v| v["kind"] == "paper_pair" && v["client_order_id"] == o.cid.as_str())?;
                    let mid = (p["decision"]["bid"].as_f64()? + p["decision"]["ask"].as_f64()?) / 2.0;
                    Some((o.filled_avg - mid) * o.side.sign() as f64 * o.filled_qty as f64 * order_mult(&o.symbol) as f64)
                })
                .sum::<f64>()
        });
        lines.extend(scorecard::scorecard(name, equity * sl.capital_share_pct / 100.0, &fills, &d.prices, date, costs).lines);
    }
    // S3: the scorecard of dcf-stocks (the build days, the forward test from the complete build, the benchmark lists of rule 6).
    if !d.targets.is_empty() {
        let fills: Vec<scorecard::UnitFill> = d.orders.iter().filter(|o| o.filled_units > 0 && o.date.as_str() <= date && known_sleeve_of(&o.cid) == Some(SLEEVE_DCF)).map(|o| (o.date.clone(), o.symbol.clone(), o.side.sign() * o.filled_units, o.filled_avg)).collect();
        let share = e.sleeve.iter().find(|x| x.name == SLEEVE_DCF).map_or(0.0, |x| x.capital_share_pct);
        // A targets file that no run used (no order, and replaced before its order days ended) is shown once and is not a build.
        let order_dates: Vec<String> = d.orders.iter().filter(|o| o.date.as_str() <= date && is_dcf_rule_id(&o.cid)).map(|o| o.date.clone()).collect();
        let (used, unused) = super::targets::used_targets(&d.targets, &order_dates, date);
        for (f, by) in &unused {
            lines.push(format!("  dcf-stocks: the targets file of {f} was not used (no order of the rule; the file of {by} replaced it): it is not a build"));
        }
        let first = used.iter().map(|(t, _)| t.as_str()).min().unwrap_or(date);
        // Fail closed: the first build that the report finds must be the one of the order task; else the start capital and the start of the forward
        // test would move with no note.
        let approved = d.first_build_date.as_deref();
        match d.history.iter().rfind(|(h, _)| h.as_str() <= first).map(|(_, x)| *x * share / 100.0) {
            _ if approved.is_some_and(|a| date < a) => lines.push(format!("  scorecard {SLEEVE_DCF}: the first build of the order task is {}, after this date: no scorecard", approved.unwrap_or_default())),
            _ if approved != Some(first) => lines.push(format!(
                "  scorecard {SLEEVE_DCF}: NO SCORECARD: the first build of the report is {first}, and first_build_date of the order task is {} ({ORDER_TASKS_FILE}): a person reads why they differ",
                approved.unwrap_or("not set or not readable")
            )),
            Some(cap) => {
                started += usize::from(!fills.is_empty());
                lines.extend(scorecard::dcf_scorecard(cap, &fills, &used, &d.benchmarks, &d.prices, date));
            }
            None => lines.push(format!("  scorecard {SLEEVE_DCF}: the account equity at the first build ({first}) is not in the broker history, so the start capital is not known (today's equity is never used)")),
        }
    }
    lines.push(format!("  sleeves with a record so far: {started} (with many sleeves one false 'better than the benchmark' is likely; a read needs 120 days and 30 closed trades)"));
    // The market days with no evidence of a run (12-01: the platform refused whole firings): a measurement, never a BREACH.
    for name in KNOWN_SLEEVES {
        if let Some((days, none)) = run_evidence(d, e, name, date) {
            lines.push(format!("  run evidence {name} (an order of the sleeve on the day; a firing refused by the platform leaves no broker trace, so the run log of the firings is the source for 'no run'):"));
            lines.extend(days.into_iter().map(|(dd, run)| format!("    {dd}: {}", if run { "run" } else { "no run or no signal (not distinguishable from the broker)" })));
            lines.push(format!("  scorecard {name}: {none} market day(s) with no evidence of a run (no order and no fill), counted apart from the scored days"));
        }
    }
    Report { lines, breaches, stops, not_checkable }
}

/// The option contracts that a sleeve holds at the end of the New York date `date`, from the ledger of the orders, the broker events and the
/// adjustments dated up to it: `(OCC symbol, units)`, only a long position. A ledger that cannot be built gives none (the other checks of the
/// report breach on it).
pub fn held_options_at_end(d: &ReportData, sleeve: &str, date: &str) -> Vec<(String, i64)> {
    let orders: Vec<LedgerOrder> = d.orders.iter().filter(|o| o.date.as_str() <= date).filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    let events: Vec<OptEvent> = d.events.iter().filter(|x| x.date.as_str() <= date).cloned().collect();
    let adjustments: Vec<Adjustment> = d.adjustments.iter().filter(|a| a.date.as_str() <= date).cloned().collect();
    let Ok(led) = build_ledger(&orders, &events, &adjustments) else { return vec![] };
    ledger_positions(&led).into_iter().filter(|(sym, _)| option::parse_occ(sym).is_some()).filter_map(|(sym, m)| m.get(sleeve).copied().filter(|q| *q > 0).map(|q| (sym, q))).collect()
}

/// The history of one sleeve in the report (S3; ticket T-20261130-scorecard-sleeve-history): its own P&L at each daily close from its own fills,
/// broker events and adjustments (the ledger in units since `LEDGER_FROM`), marked at the daily closes of `ReportData::prices` with
/// `sleeve_pnl_path` (the path of the stops of the run), and its start capital: its capital share of the account equity on the day of its first
/// fill (the broker history; never today's equity). `None` when the sleeve has no fill up to `date`.
#[derive(Debug, Clone, PartialEq)]
pub struct SleeveHistory {
    pub start: String,
    pub start_capital: Option<f64>,
    /// `(date, P&L in USD)` at each daily close up to `date`.
    pub path: Vec<(String, f64)>,
    /// The names that the sleeve holds at the end of `date` with no price for `date` (the stop cannot be checked).
    pub unpriced: Vec<String>,
    /// The stock names with no trade on `date`, valued at their last price (`last_price_of`): `(name, the price in words)`.
    pub last_price: Vec<(String, String)>,
    /// The names that the sleeve holds at the end of `date`, valued at the daily bar of `date`.
    pub marked: Vec<String>,
}

/// The last-close rule: the price of a held STOCK that has no daily bar on `date`. It holds only when SPY has its bar of `date` (the source has the
/// date, so no bar means no trade; before 10:00 New York a thin name often has no IEX trade) and no price read failed. The price is the last fill of
/// the sleeve on `date`, else the close of the session just before `date`; an older close is not used. An option has no such rule: its value can
/// change much in one day with no trade. `sleeve_pnl_path` uses the same price. `None`: the name has no price for the date.
fn last_price_of(d: &ReportData, steps: &[PnlStep], closes: &std::collections::BTreeMap<(String, String), f64>, sym: &str, date: &str) -> Option<String> {
    if option::parse_occ(sym).is_some() || !d.price_errors.is_empty() || !d.prices.spy_raw.iter().any(|(x, _)| x == date) {
        return None;
    }
    if let Some(p) = steps.iter().filter(|s| s.symbol == sym && s.date == date && s.price.is_some()).max_by_key(|s| s.t).and_then(|s| s.price) {
        return Some(format!("fill price of {date}, {p:.2} USD"));
    }
    let day = crate::trading::calendar::parse_iso(date)?;
    let prev = crate::trading::calendar::iso(crate::trading::calendar::session_offset(day, -1, false));
    closes.get(&(sym.to_string(), prev.clone())).map(|c| format!("close of {prev}, {c:.2} USD"))
}

pub fn sleeve_history(d: &ReportData, e: &Envelope, name: &str, date: &str) -> Option<SleeveHistory> {
    let mine: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.filled_units > 0 && o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name)).collect();
    let start = mine.iter().map(|o| o.date.clone()).min()?;
    let mut steps: Vec<PnlStep> = mine
        .iter()
        .map(|o| {
            let units = o.side.sign() * o.filled_units;
            PnlStep { date: o.date.clone(), t: o.submitted_secs.unwrap_or(0), symbol: o.symbol.clone(), qty: units, mult: order_mult(&o.symbol), cash: Some(-(units as f64) / UNITS_PER_SHARE as f64 * o.filled_avg * order_mult(&o.symbol) as f64), price: Some(o.filled_avg), kind: "fill" }
        })
        .collect();
    let as_ledger: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    if let Ok(led) = build_ledger(&as_ledger, &d.events, &d.adjustments) {
        for x in led.iter().filter(|x| x.sleeve == name && !x.cid.starts_with("fa-") && x.cid.get(3..13).is_some_and(|t| t <= date)) {
            let adj = x.cid.starts_with("aj-");
            steps.push(PnlStep { date: x.cid[3..13].to_string(), t: i64::MAX, symbol: x.symbol.clone(), qty: x.side.sign() * x.filled_units, mult: order_mult(&x.symbol), cash: if adj { None } else { Some(0.0) }, price: None, kind: if adj { "adjustment" } else { "event" } });
        }
    }
    let mut closes: std::collections::BTreeMap<(String, String), f64> = Default::default();
    for (dd, c) in &d.prices.spy_raw {
        closes.insert(("SPY".into(), dd.clone()), *c);
    }
    for (sym, dd, c) in d.prices.option_close.iter().chain(d.prices.stock_close.iter()) {
        closes.insert((sym.clone(), dd.clone()), *c);
    }
    let mut days: Vec<String> = closes.keys().map(|(_, dd)| dd.clone()).chain(steps.iter().map(|s| s.date.clone())).filter(|dd| dd.as_str() >= start.as_str() && dd.as_str() <= date).collect();
    days.sort();
    days.dedup();
    let after = format!("{date}~");
    let (path, _, _, _) = sleeve_pnl_path(&steps, &closes, &days, &after);
    let share = e.sleeve.iter().find(|x| x.name == name).map(|x| x.capital_share_pct)?;
    let start_capital = sleeve_start_capital(&d.history, Some(&start), share, None);
    let mut held: std::collections::BTreeMap<&str, i64> = Default::default();
    for x in &steps {
        *held.entry(x.symbol.as_str()).or_insert(0) += x.qty;
    }
    let (mut unpriced, mut last_price) = (vec![], vec![]);
    for (sym, _) in held.iter().filter(|(sym, u)| **u != 0 && !closes.contains_key(&(sym.to_string(), date.to_string()))) {
        match last_price_of(d, &steps, &closes, sym, date) {
            Some(from) => last_price.push((sym.to_string(), from)),
            None => unpriced.push(sym.to_string()),
        }
    }
    let marked = held.iter().filter(|(sym, u)| **u != 0 && closes.contains_key(&(sym.to_string(), date.to_string()))).map(|(sym, _)| sym.to_string()).collect();
    Some(SleeveHistory { start, start_capital, path, unpriced, last_price, marked })
}

/// (Gate cycle 2, NEW-1) Is `date` a date on which a held name must have a close? Only a TRADING date (an NYSE session of the calendar: not a
/// Saturday, a Sunday or a holiday), and today only after its daily bar exists (the SPY raw bar of today is in the prices). A failed price read
/// (`price_errors`) keeps every trading date checkable, today included: the stop is then NOT CHECKABLE (fail closed).
pub fn stop_checkable_on(d: &ReportData, date: &str) -> bool {
    let Some(day) = crate::trading::calendar::parse_iso(date) else { return true };
    if !crate::trading::calendar::is_session(day) {
        return false;
    }
    let today = crate::market::alpaca::ny_day(d.now_secs).0;
    date != today || !d.price_errors.is_empty() || d.prices.spy_raw.iter().any(|(x, _)| x == date)
}

/// The market days (NYSE sessions) from the sleeve start (its first fill) up to `date`, each with `true` when the broker has an order of the sleeve
/// on that day (any status; a fill is an order), and the count of the days with neither an order nor a fill. The broker cannot tell a firing
/// that ran and sent nothing from a firing that never ran (the platform refused it): both are "no run or no signal". `None` before the start.
pub fn run_evidence(d: &ReportData, e: &Envelope, name: &str, date: &str) -> Option<(Vec<(String, bool)>, usize)> {
    let mine: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name)).collect();
    let start = mine.iter().filter(|o| o.filled_units > 0).map(|o| o.date.as_str()).min()?;
    let (a, b) = (crate::trading::calendar::parse_iso(start)?, crate::trading::calendar::parse_iso(date)?);
    let days: Vec<(String, bool)> = (a..=b).filter(|x| crate::trading::calendar::is_session(*x)).map(crate::trading::calendar::iso).map(|dd| {
        let run = mine.iter().any(|o| o.date == dd);
        (dd, run)
    }).collect();
    let none = days.iter().filter(|(_, r)| !r).count();
    Some((days, none))
}

/// The sleeve of a client order id of the envelope: `fa-<date>-<sleeve>-...`. The old id of step A (`fa-<date>-demo-...`) is the sleeve spy-a.
pub fn sleeve_of_cid(cid: &str, e: &Envelope) -> Option<String> {
    let rest = cid.strip_prefix("fa-")?.get(11..)?;
    if let Some(sl) = e.sleeve.iter().find(|x| rest.starts_with(&format!("{}-", x.name))) {
        return Some(sl.name.clone());
    }
    rest.starts_with("demo-").then(|| SLEEVE_STOCK.to_string())
}

/// The dates (New York) that a start looks at: every date from the first order of ours in the data (the start of the sleeves) up to today, or today
/// alone when there is no order. A breach does not age: it stays until its `CLEARED-<date>` file is on main.
pub fn scan_dates(d: &ReportData) -> Vec<String> {
    let today = crate::market::alpaca::ny_day(d.now_secs).0;
    let (Some(now), Some(first)) = (crate::trading::calendar::parse_iso(&today), d.orders.iter().filter_map(|o| crate::trading::calendar::parse_iso(&o.date)).min()) else { return vec![today] };
    (first.min(now)..=now).map(crate::trading::calendar::iso).collect()
}

/// A breach of any date of `dates` blocks the start until `trading/algo/CLEARED-<date>` is on main. `exists` reads that file from origin/main and fails
/// closed (an `Err`). `Ok` when no date breaches or each breach is cleared. The file is asked for only on a date with a breach. A date on which the
/// stop of `sleeve` (the sleeve that starts) is NOT CHECKABLE blocks it in the same way; the same state of another sleeve does not.
pub fn breach_gate(d: &ReportData, e: &Envelope, sleeve: &str, dates: &[String], exists: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<(), String> {
    for date in dates {
        let r = evaluate_report(d, date, e, None);
        let own = r.not_checkable.contains(&sleeve);
        if r.breaches.is_empty() && !own {
            continue;
        }
        let file = format!("trading/algo/CLEARED-{date}");
        if !exists(&file)? {
            if r.breaches.is_empty() {
                let why = r.stops.iter().find(|x| x.starts_with(&format!("sleeve {sleeve}: STOP NOT CHECKABLE"))).cloned().unwrap_or_default();
                return Err(format!("{why}: no run of sleeve {sleeve} starts until the price is there or the file {file} is on origin/main (only Quality and Risk writes it); the other sleeves start"));
            }
            return Err(format!("{}: no run starts until the file {file} is on origin/main (only Quality and Risk writes it)", r.verdict()));
        }
    }
    Ok(())
}

/// One date of `fa algo gate`: what a start sees for it. `verdict` is `PASS`, `BREACH` or `NOT CHECKABLE <sleeves>`; `why` is the text of the breach
/// or of the stop; `cleared` says that the CLEARED file of the date is on main.
#[derive(Debug, Clone, PartialEq)]
pub struct GateDay {
    pub date: String,
    pub verdict: String,
    pub why: String,
    pub cleared: bool,
}

impl GateDay {
    /// The date stops a start (of all sleeves, or of the sleeves of the verdict).
    pub fn blocks(&self) -> bool {
        self.verdict != "PASS" && !self.cleared
    }
}

/// The verdict of each date that a start looks at (`scan_dates`), with the same report and the same CLEARED files as `breach_gate`. The gate stops at
/// the first bad date; this list shows them all.
pub fn gate_days(d: &ReportData, e: &Envelope, exists: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<Vec<GateDay>, String> {
    let mut out = vec![];
    for date in scan_dates(d) {
        let r = evaluate_report(d, &date, e, None);
        let (verdict, why) = if !r.breaches.is_empty() {
            ("BREACH".to_string(), r.breaches.join("; "))
        } else if !r.not_checkable.is_empty() {
            (format!("NOT CHECKABLE {}", r.not_checkable.join(" ")), r.stops.iter().filter(|x| x.contains("NOT CHECKABLE")).cloned().collect::<Vec<_>>().join("; "))
        } else {
            ("PASS".to_string(), String::new())
        };
        let cleared = verdict != "PASS" && exists(&format!("trading/algo/CLEARED-{date}"))?;
        out.push(GateDay { date, verdict, why, cleared });
    }
    Ok(out)
}

/// The record of the known correct verdicts (`date,verdict`): our own words only, no broker value.
pub const GATE_RECORD_FILE: &str = "trading/algo/gate-record.csv";
pub const GATE_RECORD_HEADER: &str = "date,verdict";

/// The replay test: each date of the record against the verdict of today's code. One line for each difference; a date after the last date of the record
/// is new, not a difference. A record that cannot be read as such is an error.
pub fn gate_differences(days: &[GateDay], record: &str) -> Result<Vec<String>, String> {
    let mut rows = record.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if rows.next() != Some(GATE_RECORD_HEADER) {
        return Err(format!("{GATE_RECORD_FILE}: the header is not '{GATE_RECORD_HEADER}'"));
    }
    let mut known = std::collections::BTreeMap::<&str, &str>::new();
    for l in rows {
        let (date, v) = l.split_once(',').filter(|(d, _)| crate::trading::calendar::parse_iso(d).is_some()).ok_or_else(|| format!("{GATE_RECORD_FILE}: the row '{l}' is not '{GATE_RECORD_HEADER}'"))?;
        if known.insert(date, v).is_some() {
            return Err(format!("{GATE_RECORD_FILE}: {date} is in the file twice"));
        }
    }
    let last = *known.keys().last().ok_or_else(|| format!("{GATE_RECORD_FILE}: no row"))?;
    let mut out = vec![];
    for (date, want) in &known {
        match days.iter().find(|x| x.date == *date) {
            None => out.push(format!("{date}: the record says {want}, the gate does not look at this date")),
            Some(x) if x.verdict != *want => out.push(format!("{date}: the record says {want}, the gate says {}", x.verdict)),
            Some(_) => {}
        }
    }
    out.extend(days.iter().filter(|x| x.date.as_str() < last && !known.contains_key(x.date.as_str())).map(|x| format!("{}: the gate says {}, the record has no row", x.date, x.verdict)));
    Ok(out)
}

// ---------------------------------------------------------------- the stop record of a day (control 4, item 2)

/// The name of a stop marker starts with this. A marker is a watchlist of the paper account with no symbol (`POST /v2/watchlists`, not an order):
/// `fa-stop-<sleeve or account>-<New York date>`. The local journal does not go to the next container; the marker does (Quality and Risk,
/// 2026-12-16). Markers are never deleted: they are the record.
pub const STOP_MARKER_PREFIX: &str = "fa-stop-";
/// The scope of the account stops: a marker of this scope stops every sleeve for the day.
pub const ACCOUNT_SCOPE: &str = "account";
/// The committed record of the stops of the days before the markers (from the logs of the firings). Only Quality and Risk merges a change.
pub const STOPS_FILE: &str = "trading/algo/stops.toml";
/// Writes of a marker before the run gives up (each write is checked with a read of the list).
pub const STOP_MARKER_TRIES: usize = 3;

/// One stop of a day: its scope (a sleeve, or `account`), its New York date and its New York second of that day, and its source.
#[derive(Debug, Clone, PartialEq)]
pub struct StopMark {
    pub scope: String,
    pub date: String,
    pub second: i64,
    pub source: String,
}

/// The name of the marker of a stop.
pub fn stop_marker_name(scope: &str, date: &str) -> String {
    format!("{STOP_MARKER_PREFIX}{scope}-{date}")
}

fn stop_scope_ok(scope: &str) -> bool {
    scope == ACCOUNT_SCOPE || KNOWN_SLEEVES.contains(&scope)
}

/// The stop markers of `GET /v2/watchlists` (a list of `{id, account_id, name, created_at, updated_at}`). Other watchlists are not ours and are
/// skipped. A reply that is not a list, or a marker with a bad name or no readable `created_at`, is an error (fail closed). The time is
/// `created_at`, and its New York date must be the date of the name.
pub fn parse_stop_markers(v: &Value) -> Result<Vec<StopMark>, String> {
    let list = v.as_array().ok_or("the watchlists: the reply is not a list")?;
    let mut out = vec![];
    for w in list {
        let name = w["name"].as_str().ok_or("the watchlists: an entry has no name")?;
        let Some(rest) = name.strip_prefix(STOP_MARKER_PREFIX) else { continue };
        let bad = || format!("the stop marker '{name}' is not {STOP_MARKER_PREFIX}<sleeve or {ACCOUNT_SCOPE}>-<YYYY-MM-DD> with a created_at of that New York date (fail closed)");
        let (scope, date) = rest.len().checked_sub(11).and_then(|k| Some((rest.get(..k)?, rest.get(k..)?.strip_prefix('-')?))).ok_or_else(bad)?;
        if !stop_scope_ok(scope) || crate::trading::calendar::parse_iso(date).is_none() {
            return Err(bad());
        }
        let utc = w["created_at"].as_str().and_then(crate::market::alpaca::parse_rfc3339).ok_or_else(bad)?;
        let (d, second) = crate::market::alpaca::ny_day(utc);
        if d != date {
            return Err(bad());
        }
        out.push(StopMark { scope: scope.into(), date: date.into(), second, source: format!("marker {name}") });
    }
    Ok(out)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StopsFile {
    #[serde(default)]
    stop: Vec<StopEntry>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StopEntry {
    date: String,
    sleeve: String,
    /// New York time of the stop, `HH:MM` or `HH:MM:SS`.
    time: String,
    reason: String,
    by_whom: String,
}

/// The stops of `trading/algo/stops.toml`. An unknown field, a bad date or time, an unknown sleeve or an empty reason or name is an error
/// (fail closed: no run starts and the report has a BREACH).
pub fn parse_stops_file(text: &str) -> Result<Vec<StopMark>, String> {
    let list = toml::from_str::<StopsFile>(text).map_err(|e| format!("{STOPS_FILE}: {e}"))?.stop;
    let mut out = vec![];
    for x in list {
        let bad = |what: &str| format!("{STOPS_FILE}: the stop of {} for {}: {what} (fail closed)", x.date, x.sleeve);
        if crate::trading::calendar::parse_iso(&x.date).is_none() {
            return Err(bad("the date is not YYYY-MM-DD"));
        }
        if !stop_scope_ok(&x.sleeve) {
            return Err(bad(&format!("the sleeve is not one of {KNOWN_SLEEVES:?} or {ACCOUNT_SCOPE}")));
        }
        let parts: Vec<Option<i64>> = x.time.split(':').map(|p| (p.len() == 2).then(|| p.parse::<i64>().ok()).flatten()).collect();
        let second = match parts.as_slice() {
            [Some(h), Some(m)] if *h < 24 && *m < 60 => h * 3600 + m * 60,
            [Some(h), Some(m), Some(s)] if *h < 24 && *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
            _ => return Err(bad("the time is not HH:MM or HH:MM:SS (New York)")),
        };
        if x.reason.trim().is_empty() || x.by_whom.trim().is_empty() {
            return Err(bad("the reason and by_whom must not be empty"));
        }
        out.push(StopMark { scope: x.sleeve, date: x.date, second, source: STOPS_FILE.into() });
    }
    Ok(out)
}

/// The first stop of `date` that holds sleeve `sleeve`: its own stop or an account stop.
pub fn stop_mark_for<'a>(marks: &'a [StopMark], sleeve: &str, date: &str) -> Option<&'a StopMark> {
    marks.iter().filter(|m| m.date == date && (m.scope == sleeve || m.scope == ACCOUNT_SCOPE)).min_by_key(|m| m.second)
}

/// The refusal of a start of `sleeve` when a stop of today holds it (no order that opens or adds; a close of 6 e or 6 f, or by a person, may run).
pub fn stop_mark_refusal(marks: &[StopMark], sleeve: &str, today: &str) -> Option<String> {
    stop_mark_for(marks, sleeve, today).map(|m| format!("a stop of {} at {:02}:{:02}:{:02} New York today ({}) holds sleeve {sleeve} for the rest of the day: no order that opens or adds (control 4)", m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source))
}

/// One call of the paper API: `(method, path, body)` to the JSON reply or an error text.
pub type PaperCall<'a> = dyn FnMut(Method, &str, Option<&str>) -> Result<Value, String> + 'a;

/// Write the marker of a stop of `scope` on `date`, then read the list and confirm it. A write that the broker refuses because the name is used
/// (HTTP 422: a second firing of the same day) counts as written when the list shows the marker. At most `STOP_MARKER_TRIES` tries; `Err` when the
/// marker is still not confirmed (the caller stays stopped and writes the ALERT line).
pub fn write_stop_marker(call: &mut PaperCall, scope: &str, date: &str) -> Result<(), String> {
    let body = json!({ "name": stop_marker_name(scope, date) }).to_string();
    let mut last = String::new();
    for _ in 0..STOP_MARKER_TRIES {
        let posted = call(Method::Post, "/v2/watchlists", Some(&body));
        match call(Method::Get, "/v2/watchlists", None).and_then(|v| parse_stop_markers(&v)) {
            Ok(m) if m.iter().any(|x| x.scope == scope && x.date == date) => return Ok(()),
            Ok(_) => last = posted.err().unwrap_or_else(|| "the marker is not in the list after the write".into()),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The ALERT line of a marker that was not written (Quality and Risk sends it on the day).
pub fn stop_marker_alert(scope: &str, now_secs: i64, why: &str) -> String {
    let (d, s) = crate::market::alpaca::ny_day(now_secs);
    format!("ALERT STOP MARKER NOT WRITTEN {scope} {d} {:02}:{:02}:{:02} New York: {why}", s / 3600, s % 3600 / 60, s % 60)
}

/// The journal side of `start_day_cash_flow` with the replace chains of the broker: `journal` is `client id -> (cash, filled qty, average price)`.
/// The journal's fills of a chain are its raw views (a replacement carries the earlier fill), so they pass `follow_replace_chains` like the
/// broker's. Returns the client ids to compare (those of the journal and every order of a chain that has one of them) and the journal's cash.
fn journal_cash_by_chain(chains: &[Value], journal: &std::collections::BTreeMap<&str, (f64, f64, f64)>) -> Result<(HashSet<String>, f64), String> {
    let cid = |o: &Value| o["client_order_id"].as_str().unwrap_or("").to_string();
    let mut ids: HashSet<String> = journal.keys().map(|k| k.to_string()).collect();
    loop {
        let before = ids.len();
        for o in chains {
            let Some(p) = chains.iter().find(|p| o["replaces"].as_str().is_some_and(|r| p["id"].as_str() == Some(r))) else { continue };
            let (a, b) = (cid(o), cid(p));
            if ids.contains(&a) || ids.contains(&b) {
                ids.extend([a, b]);
            }
        }
        if ids.len() == before {
            break;
        }
    }
    let mut list = chains.to_vec();
    let mut in_chain = HashSet::new();
    for o in &mut list {
        let id = cid(o);
        let (fq, avg) = journal.get(id.as_str()).map_or((0.0, 0.0), |x| (x.1, x.2));
        o["filled_qty"] = json!(format!("{fq}"));
        o["filled_avg_price"] = json!(format!("{avg}"));
        in_chain.insert(id);
    }
    let chain_cash: f64 = follow_replace_chains(list)?
        .iter()
        .map(|o| {
            let sign = if o["side"] == "buy" { 1.0 } else { -1.0 };
            -sign * num(&o["filled_qty"]).unwrap_or(0.0) * num(&o["filled_avg_price"]).unwrap_or(0.0) * order_mult(o["symbol"].as_str().unwrap_or("")) as f64
        })
        .sum();
    let single_cash: f64 = journal.iter().filter(|(id, _)| !in_chain.contains(**id)).map(|(_, x)| x.0).sum();
    Ok((ids, single_cash + chain_cash))
}

/// The cash flow of today at the start of a run. The broker's fills are the record. The local journal is a second record, but only of the orders
/// that it knows: a new cloud container of a later firing has the fills of its own firing only. So the journal is compared with the broker's fills
/// of the SAME client ids (`broker_cf_of_journal_ids`), and a lower journal figure (a larger loss) lowers the broker's day cash flow by the
/// difference. A journal with no fill of today is no record: the broker's cash flow is used alone.
/// Before 2026-12-04 the lower of the two whole figures was used also with no journal fill (a positive cash flow became 0: a false stop); until
/// 2026-12-08 it was used with a partial journal (2026-12-08, spy-a firing C: the journal had only the last buy, the broker the whole day
/// with a small gain; the minimum dropped the fills of firings A and B: a false stop).
pub fn start_day_cash_flow(broker_cf: f64, broker_cf_of_journal_ids: f64, journal_cf: f64, journal_has_fills: bool) -> f64 {
    if journal_has_fills {
        broker_cf + (journal_cf - broker_cf_of_journal_ids).min(0.0)
    } else {
        broker_cf
    }
}

/// Is this a Claude Code or cloud session (the variable `CLAUDECODE` or `CCR_*`)?
pub fn in_session(env: &OrderEnv) -> bool {
    env.vars.iter().any(|v| v == "CLAUDECODE" || v.starts_with("CCR_"))
}

/// May `--send` run here? A task name that is given must be the approved command. In a session the approved task is the only way: no other
/// argument and no host file is needed (the session has none). On the laptop and the order host the order host file rule stays.
/// `tasks` reads the committed file. `today` is the New York date.
pub fn check_send_permission(env: &OrderEnv, repo: &Path, task: Option<&TaskRequest>, tasks: impl FnOnce(&Path) -> Result<String, String>, today: &str) -> Result<(), String> {
    if task.is_some() && in_session(env) && env.entrypoint.as_deref() != Some(SCHEDULED_ENTRYPOINT) {
        return Err(format!("the order task sends only from a scheduled firing (CLAUDE_CODE_ENTRYPOINT={SCHEDULED_ENTRYPOINT}); this session is not one"));
    }
    match task {
        Some(req) => {
            let text = tasks(&repo.join(ORDER_TASKS_FILE))?;
            check_order_task(req, &parse_order_tasks(&text)?, today)?;
        }
        None if in_session(env) => return Err(format!("{SESSION_REFUSAL}. In a session only the approved order task may send: add --order-task NAME with the arguments of {ORDER_TASKS_FILE}")),
        None => {}
    }
    if in_session(env) {
        Ok(())
    } else {
        check_order_host(env, repo)
    }
}

/// May `fa algo close` run here? A person runs it by hand: never in a scheduled firing (`CLAUDE_CODE_ENTRYPOINT=remote_trigger`), also not a dry run.
/// `--send` keeps the rule of a run: never in a Claude Code or cloud session, and only on a machine with the order host file.
pub fn check_close_permission(env: &OrderEnv, repo: &Path, send: bool) -> Result<(), String> {
    if env.entrypoint.as_deref() == Some(SCHEDULED_ENTRYPOINT) {
        return Err(format!("fa algo close is run by a person by hand, never from a scheduled firing (CLAUDE_CODE_ENTRYPOINT={SCHEDULED_ENTRYPOINT})"));
    }
    if !send {
        return Ok(());
    }
    if in_session(env) {
        return Err(format!("{SESSION_REFUSAL}: a person runs fa algo close --send on the laptop or the order host"));
    }
    check_order_host(env, repo)
}

/// The committed kill file of the repo checkout (`FA_REPO`).
pub fn kill_path(repo: &Path) -> PathBuf {
    repo.join(KILL_FILE)
}

// ---------------------------------------------------------------- the log of the firing (stdout)

/// The text with the value of each `account_number` field taken out (a reply that is copied into an error text). The program never keeps the
/// number; this is the second guard.
pub fn strip_account_numbers(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find("account_number") {
        let (head, tail) = rest.split_at(i + "account_number".len());
        out.push_str(head);
        let skip = tail.find(|c: char| c.is_ascii_alphanumeric()).unwrap_or(tail.len());
        if skip > 6 || skip >= tail.len() {
            rest = tail;
            continue;
        }
        out.push_str(&tail[..skip]);
        let value = tail[skip..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(tail.len() - skip);
        out.push_str("***");
        rest = &tail[skip + value..];
    }
    out.push_str(rest);
    out
}

/// A writer for a journal that also prints each complete line to `out` with the prefix `JOURNAL ` (the transcript of a cloud firing is its log,
/// control 7). The printed line has the keys and any account number taken out. The inner writer gets the line as it is.
pub struct JournalTee {
    inner: Box<dyn Write>,
    out: Box<dyn Write>,
    secrets: Vec<String>,
    partial: Vec<u8>,
}

/// The prefix of each printed journal line.
pub const JOURNAL_PREFIX: &str = "JOURNAL ";

impl JournalTee {
    pub fn new(inner: Box<dyn Write>, out: Box<dyn Write>, secrets: Vec<String>) -> JournalTee {
        JournalTee { inner, out, secrets, partial: vec![] }
    }
    fn emit(&mut self, line: &str) {
        let refs: Vec<&str> = self.secrets.iter().map(String::as_str).collect();
        let text = scrub_all(&strip_account_numbers(line), &refs);
        let _ = writeln!(self.out, "{JOURNAL_PREFIX}{text}");
        let _ = self.out.flush();
    }
}

impl Write for JournalTee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.partial.extend_from_slice(&buf[..n]);
        while let Some(i) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=i).collect();
            let text = String::from_utf8_lossy(&line[..line.len() - 1]).to_string();
            if !text.trim().is_empty() {
                self.emit(&text);
            }
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The start gate without the paper keys (no request is possible): the New York hours rule, weekdays 09:30 to 16:00.
/// A holiday is not known without the clock. `Some(text)` means closed.
pub fn ny_hours_gate(utc_secs: i64) -> Option<String> {
    let (date, tod) = crate::market::alpaca::ny_day(utc_secs);
    let weekend = crate::trading::calendar::parse_iso(&date).is_some_and(|d| crate::trading::calendar::weekday(d) >= 5);
    if weekend || !(9 * 3600 + 30 * 60..16 * 3600).contains(&tod) {
        return Some(format!("market closed (New York hours rule, weekdays 09:30 to 16:00; holidays are not known without the clock): it is {date} {:02}:{:02} New York", tod / 3600, tod % 3600 / 60));
    }
    None
}

// ---------------------------------------------------------------- the market clock (read only)

/// The result of `GET /v2/clock` on the paper host constant.
#[derive(Debug, Clone, PartialEq)]
pub enum Clock {
    Open,
    Closed { next_open: String },
}

/// Reads the market clock (a read, no order). It fails closed: any error is an `Err`, and the caller refuses to start.
pub fn read_clock(t: &mut dyn Transport) -> Result<Clock, String> {
    let url = paper_url("/v2/clock")?;
    let r = t.send(Method::Get, &url, None).map_err(|e| format!("the market clock call failed: {e}"))?;
    if !(200..300).contains(&r.status) {
        return Err(format!("the market clock call gave HTTP {}", r.status));
    }
    let v: Value = serde_json::from_str(&r.body).map_err(|_| "the market clock reply is not JSON".to_string())?;
    match v["is_open"].as_bool() {
        Some(true) => Ok(Clock::Open),
        Some(false) => Ok(Clock::Closed { next_open: v["next_open"].as_str().unwrap_or("unknown").to_string() }),
        None => Err("the market clock reply has no is_open field".into()),
    }
}

/// The start gate of `fa algo run`: `Ok(None)` the market is open, `Ok(Some(text))` it is closed (print the text, exit 0, no loop),
/// `Err` the clock could not be read (refuse to start).
pub fn market_gate(t: &mut dyn Transport) -> Result<Option<String>, String> {
    Ok(match read_clock(t)? {
        Clock::Open => None,
        Clock::Closed { next_open } => Some(format!("market closed (Alpaca clock): next open {next_open}")),
    })
}

/// The stop markers of a test broker (`/v2/watchlists`): the list, a failed read, a failed write. A write of a name that exists gets HTTP 422 (the
/// reply of the broker for a used name, documentation of `POST /v2/watchlists`). `created_at` is the date of the name at `time` UTC.
#[cfg(test)]
pub mod marker_mock {
    use super::{json, Method, Reply, Value};

    #[derive(Debug, Clone)]
    pub struct Markers {
        /// `(name, created_at)`.
        pub list: Vec<(String, String)>,
        pub get_fails: bool,
        pub post_fails: bool,
        pub posts: usize,
        pub time: String,
    }

    impl Default for Markers {
        fn default() -> Markers {
            Markers { list: vec![], get_fails: false, post_fails: false, posts: 0, time: "16:00:00".into() }
        }
    }

    impl Markers {
        /// The reply of a watchlist call; `None` for any other path.
        pub fn reply(&mut self, method: Method, path: &str, body: Option<&str>) -> Option<Reply> {
            if !path.starts_with("/v2/watchlists") {
                return None;
            }
            let r = |status: u16, body: String| Some(Reply { status, body });
            match method {
                Method::Get if self.get_fails => r(500, "{\"message\":\"internal error\"}".into()),
                Method::Get => r(200, Value::Array(self.list.iter().map(|(n, c)| json!({"id": format!("wl-{n}"), "account_id": "acct-test", "name": n, "created_at": c, "updated_at": c})).collect()).to_string()),
                Method::Post => {
                    self.posts += 1;
                    if self.post_fails {
                        return r(500, "{\"message\":\"internal error\"}".into());
                    }
                    let name = serde_json::from_str::<Value>(body.unwrap_or("{}")).ok().and_then(|v| v["name"].as_str().map(String::from)).unwrap_or_default();
                    if self.list.iter().any(|(n, _)| *n == name) {
                        return r(422, "{\"message\":\"watchlist name already used\"}".into());
                    }
                    let created = format!("{}T{}Z", name.get(name.len().saturating_sub(10)..).unwrap_or(""), self.time);
                    self.list.push((name.clone(), created.clone()));
                    r(200, json!({"id": format!("wl-{name}"), "name": name, "created_at": created}).to_string())
                }
                _ => r(405, "{}".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::algo::engine::{Config, Engine};
    use crate::trading::algo::{Intent, Strategy};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());
    const T0: i64 = 1_790_000_000_000; // 2026-09-21 10:13:20 New York, a Monday
    const ACCOUNT_NUMBER: &str = "PASECRETNUMBER999";
    /// The requests of a start on a flat account: the account, the stop markers, the calendar, the portfolio history, the positions, the orders (the
    /// history), the option events, the open orders.
    const START_REQUESTS: usize = 8;
    const KEY: &str = "KEYIDVALUE123";
    const SECRET: &str = "SECRETVALUE456";

    #[derive(Clone, Debug)]
    struct Req {
        method: Method,
        url: String,
        body: Option<String>,
    }

    struct Ord1 {
        id: String,
        cid: String,
        side: String,
        qty: i64,
        limit: String,
        status: String,
    }

    struct World {
        pos: i64,
        cash: f64,
        equity: f64,
        status: &'static str,
        orders: Vec<Ord1>,
        /// A new order fills at once.
        fill: bool,
        /// An open order fills at its next read.
        fill_on_get: bool,
        post_override: Option<Result<(u16, String), String>>,
        /// The body of every read of one order (a wrong reply).
        get_override: Option<String>,
        fail_all: bool,
        clock_open: bool,
        /// The reply of `GET /v2/account/portfolio/history` (status, body).
        history: (u16, String),
        /// The reply of the list of all orders of `status=all` (a test sets it); else the orders of the world.
        all_override: Option<String>,
        /// Orders that appear at the broker when the next POST arrives (another process sent them).
        on_post: Vec<Ord1>,
        /// The close of the day in the reply of `GET /v2/calendar` (`None`: the call fails).
        calendar_close: Option<String>,
        /// The cancel race: a DELETE of an open order finds it filled (the fill arrived first).
        fill_on_cancel: bool,
        /// The equity of the day before (`None`: the equity now).
        last_equity: Option<f64>,
        /// Every request gets this HTTP status (for example 429).
        status_all: Option<u16>,
        /// The `lastday_price` of the held SPY position (the close of the day before).
        lastday: String,
        /// The market value of one held SPY share.
        value_per_share: f64,
        markers: super::marker_mock::Markers,
    }

    fn world() -> Rc<RefCell<World>> {
        Rc::new(RefCell::new(World { pos: 0, cash: 100_000.0, equity: 100_000.0, status: "ACTIVE", orders: vec![], fill: true, fill_on_get: false, post_override: None, get_override: None, fail_all: false, clock_open: true, on_post: vec![], calendar_close: Some("16:00".into()), fill_on_cancel: false, last_equity: None, status_all: None, history: (200, json!({"timestamp": [1, 2, 3, 4], "equity": [99_000.0, 100_000.0, null, 100_000.0], "timeframe": "1D"}).to_string()), all_override: None, lastday: "699.00".into(), value_per_share: 700.0, markers: Default::default() }))
    }

    struct Mock {
        log: Rc<RefCell<Vec<Req>>>,
        w: Rc<RefCell<World>>,
    }

    fn order_json(o: &Ord1) -> String {
        let filled = o.status == "filled";
        json!({"id": o.id, "client_order_id": o.cid, "status": o.status, "symbol": "SPY", "side": o.side, "qty": o.qty.to_string(), "type": "limit", "time_in_force": "day", "limit_price": o.limit,
               "filled_qty": if filled { o.qty.to_string() } else { "0".into() }, "filled_avg_price": if filled { json!(o.limit) } else { Value::Null }, "submitted_at": "2026-09-21T14:13:20Z", "account_number": ACCOUNT_NUMBER})
        .to_string()
    }

    impl Transport for Mock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
            self.log.borrow_mut().push(Req { method, url: url.to_string(), body: body.map(String::from) });
            let mut w = self.w.borrow_mut();
            if w.fail_all {
                return Err(format!("connection reset (headers {KEY} {SECRET})"));
            }
            if let Some(code) = w.status_all {
                return Ok(Reply { status: code, body: "{\"message\":\"too many requests\"}".into() });
            }
            let path = url.strip_prefix(PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            if let Some(r) = w.markers.reply(method, &path, body) {
                return Ok(r);
            }
            let ok = |b: String| Ok(Reply { status: 200, body: b });
            match (method, path.as_str()) {
                (Method::Get, "/v2/clock") => ok(json!({"is_open": w.clock_open, "next_open": "2026-09-22T09:30:00-04:00"}).to_string()),
                (Method::Get, "/v2/account") => ok(json!({"status": w.status, "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": w.equity.to_string(), "cash": w.cash.to_string(), "last_equity": w.last_equity.unwrap_or(w.equity).to_string(), "account_number": ACCOUNT_NUMBER}).to_string()),
                (Method::Get, "/v2/positions") => {
                    let list = if w.pos == 0 { vec![] } else { vec![json!({"symbol": "SPY", "qty": w.pos.to_string(), "market_value": (w.pos as f64 * w.value_per_share).to_string(), "avg_entry_price": "700.00", "lastday_price": w.lastday, "account_number": ACCOUNT_NUMBER})] };
                    ok(Value::Array(list).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => Ok(Reply { status: w.history.0, body: w.history.1.clone() }),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => ok("[]".into()),
                (Method::Get, p) if p.starts_with("/v2/calendar") => match &w.calendar_close {
                    Some(close) => {
                        let date = p.split("start=").nth(1).and_then(|r| r.split('&').next()).unwrap_or("");
                        ok(json!([{"date": date, "open": "09:30", "close": close}]).to_string())
                    }
                    None => Ok(Reply { status: 500, body: "{}".into() }),
                },
                (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(w.all_override.clone().unwrap_or_else(|| Value::Array(w.orders.iter().map(|o| serde_json::from_str(&order_json(o)).unwrap()).collect()).to_string())),
                (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(w.orders.iter().filter(|o| o.status == "accepted").map(|o| serde_json::from_str(&order_json(o)).unwrap()).collect()).to_string()),
                (Method::Post, "/v2/orders") => {
                    let extra = std::mem::take(&mut w.on_post);
                    w.orders.extend(extra);
                    if let Some(r) = w.post_override.clone() {
                        return r.map(|(status, body)| Reply { status, body });
                    }
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    let n = w.orders.len() + 1;
                    let (qty, side, fill) = (b["qty"].as_str().unwrap().parse::<i64>().unwrap(), b["side"].as_str().unwrap().to_string(), w.fill);
                    let o = Ord1 { id: format!("ord-{n}"), cid: b["client_order_id"].as_str().unwrap().into(), side: side.clone(), qty, limit: b["limit_price"].as_str().unwrap().into(), status: if fill { "filled".into() } else { "accepted".into() } };
                    if fill {
                        w.pos += if side == "buy" { qty } else { -qty };
                    }
                    let out = order_json(&o);
                    w.orders.push(o);
                    ok(out)
                }
                (Method::Get, p) if p.starts_with("/v2/orders:by_client_order_id") => {
                    let cid = p.split("client_order_id=").nth(1).unwrap_or("").to_string();
                    match w.orders.iter().find(|o| o.cid == cid) {
                        Some(o) => ok(order_json(o)),
                        None => Ok(Reply { status: 404, body: "{\"message\":\"order not found\"}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders/") => {
                    if let Some(b) = w.get_override.clone() {
                        return ok(b);
                    }
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let fill_on_get = w.fill_on_get;
                    let mut pos_change = 0;
                    let Some(o) = w.orders.iter_mut().find(|o| o.id == id) else { return Ok(Reply { status: 404, body: "{}".into() }) };
                    if fill_on_get && o.status == "accepted" {
                        o.status = "filled".into();
                        pos_change = if o.side == "buy" { o.qty } else { -o.qty };
                    }
                    let out = order_json(o);
                    w.pos += pos_change;
                    ok(out)
                }
                (Method::Delete, p) if p.starts_with("/v2/orders/") => {
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let race = w.fill_on_cancel;
                    let mut filled = 0;
                    if let Some(o) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") {
                        if race {
                            o.status = "filled".into();
                            filled = if o.side == "buy" { o.qty } else { -o.qty };
                        } else {
                            o.status = "canceled".into();
                        }
                    }
                    w.pos += filled;
                    Ok(Reply { status: 204, body: String::new() })
                }
                _ => Ok(Reply { status: 404, body: format!("no route {path}") }),
            }
        }
    }

    #[derive(Clone, Default)]
    struct Buf(Rc<RefCell<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Buf {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.borrow()).to_string()
        }
        fn lines(&self) -> Vec<Value> {
            self.text().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fa-paper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn inp(ms: i64, bid: f64, ask: f64) -> Input {
        Input { quote_ms: ms - 50, read_ms: ms, symbol: "SPY".into(), bid, ask, kind: "quote".into() }
    }

    struct Rig {
        h: PaperHook,
        buf: Buf,
        log: Rc<RefCell<Vec<Req>>>,
        w: Rc<RefCell<World>>,
        dir: PathBuf,
    }

    fn rig_with(name: &str, prior: &str, budget: usize, start: bool) -> Rig {
        let (w, log, buf, dir) = (world(), Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), prior, budget);
        if start {
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        }
        Rig { h, buf, log, w, dir }
    }

    fn rig(name: &str) -> Rig {
        rig_with(name, "", 60, true)
    }

    fn decide(h: &mut PaperHook, id: usize, side: Side, qty: i64, i: &Input) {
        h.decision(&DecisionCtx { id, side, qty, limit: None, pos_before: 0, input: i });
    }

    fn posts(r: &Rig) -> Vec<Req> {
        r.log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect()
    }

    fn live_host() -> String {
        let parts = ["api", "alpaca", "markets"];
        format!("https://{}", parts.join("."))
    }

    // ---- control 1: endpoint

    #[test]
    fn host_is_compared_exactly_and_the_url_is_built_from_the_constant() {
        assert_eq!(PAPER_HOST, "https://paper-api.alpaca.markets");
        assert!(host_is_paper("https://paper-api.alpaca.markets/v2/account"));
        assert!(host_is_paper("https://paper-api.alpaca.markets"));
        let live = live_host();
        for bad in [
            format!("{live}/v2/account"),
            "https://paper-api.alpaca.markets.evil.com/v2/account".to_string(),
            "https://paper-api.alpaca-markets.com/v2/account".to_string(),
            "https://paper-api.alpaca.markets@evil.com/v2/account".to_string(),
            "https://evil.com/paper-api.alpaca.markets".to_string(),
            "http://paper-api.alpaca.markets/v2/account".to_string(),
            "https://paper-api.alpaca.markets:8443/v2/account".to_string(),
            "https://PAPER-API.alpaca.markets/v2/account".to_string(),
            "https://paper-api.alpaca.markets\\@evil.com/".to_string(),
            "https://paper-api.alpaca.markets /v2".to_string(),
            "//paper-api.alpaca.markets/v2".to_string(),
        ] {
            assert!(!host_is_paper(&bad), "{bad}");
        }
        assert_eq!(paper_url("/v2/account").unwrap(), "https://paper-api.alpaca.markets/v2/account");
        for bad in ["//evil.com/v2/x", "/v1/x", "https://evil.com/v2/x", "/v2/x://evil", "v2/account", "/v2/a b"] {
            assert!(paper_url(bad).is_err(), "{bad}");
        }
        // The real transport refuses any other host before it makes a call (no network here).
        let mut t = RealTransport::new(PaperKeys { id: KEY.into(), secret: SECRET.into() });
        assert!(t.send(Method::Get, &format!("{live}/v2/account"), None).unwrap_err().contains("not on the paper host"));
    }

    #[test]
    fn a_base_url_setting_never_changes_the_order_host() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let var = crate::market::alpaca::TRADING_BASE_ENV;
        let old = std::env::var(var).ok();
        for (k, setting) in [("live", live_host()), ("lookalike", "https://paper-api.alpaca-markets.com".to_string())] {
            std::env::set_var(var, &setting);
            let mut r = rig(&format!("env-{k}"));
            decide(&mut r.h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
            let log = r.log.borrow();
            assert!(!log.is_empty() && log.iter().any(|q| q.method == Method::Post), "the order is sent");
            assert!(log.iter().all(|q| q.url.starts_with("https://paper-api.alpaca.markets/v2/")), "{log:?}");
            assert!(log.iter().all(|q| !q.url.contains(&setting) && !q.url.contains("evil")), "{log:?}");
        }
        match old {
            Some(v) => std::env::set_var(var, v),
            None => std::env::remove_var(var),
        }
    }

    #[test]
    fn a_redirect_is_not_followed_and_the_order_is_not_sent_again() {
        let mut r = rig("redirect");
        r.w.borrow_mut().post_override = Some(Ok((307, String::new())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "one POST only");
        assert!(r.log.borrow().iter().all(|q| q.url.starts_with(PAPER_HOST)));
        let l = r.buf.lines();
        assert!(l.iter().any(|v| v["kind"] == "paper_error" && v["error"].as_str().unwrap().contains("307")), "{l:?}");
        assert!(l.iter().any(|v| v["kind"] == "paper_refused"));
    }

    // ---- control 2: keys

    #[test]
    fn only_the_paper_variables_are_read() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp("keys");
        let (a, b) = (std::env::var(KEY_ID_VAR).ok(), std::env::var(SECRET_VAR).ok());
        std::env::remove_var(KEY_ID_VAR);
        std::env::remove_var(SECRET_VAR);
        // The data key variables (the cloud proxy key of a person) may be set: they are not used.
        assert!(PaperKeys::read(&dir).is_none());
        std::env::set_var(KEY_ID_VAR, "x-id-1234");
        assert!(PaperKeys::read(&dir).is_none(), "one variable is not enough");
        std::env::set_var(SECRET_VAR, "x-secret-1234");
        assert!(PaperKeys::read(&dir).is_some());
        for (k, v) in [(KEY_ID_VAR, a), (SECRET_VAR, b)] {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }

    #[test]
    fn without_send_or_without_keys_no_request_is_possible() {
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        // No --send: the keys are not used, the mode has no transport.
        let m = choose_mode(false, Some(PaperKeys { id: KEY.into(), secret: SECRET.into() }), boom).unwrap();
        assert!(matches!(m, Mode::DryRun));
        // --send without the keys: refused, no transport.
        let e = choose_mode(true, None, boom).err().unwrap();
        assert!(e.contains(KEY_ID_VAR) && e.contains("No request was made"), "{e}");
        // A dry run over decisions and a stop: no transport, so no request; the order is journaled as "would send".
        let buf = Buf::default();
        let dir = tmp("dry");
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60);
        assert!(!h.is_send());
        assert!(h.start_dry()[0].contains("DRY RUN"));
        decide(&mut h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
        h.stop(Stop::Until, &inp(T0 + 5000, 100.2, 100.3), None);
        h.finish();
        let l = buf.lines();
        assert!(l.iter().any(|v| v["kind"] == "paper_would_send" && v["request"]["limit_price"] == "100.10" && v["request"]["qty"] == "1"));
        assert!(l.iter().filter(|v| v["kind"] == "paper_intent").all(|v| v["dry_run"] == true));
        assert!(l.iter().any(|v| v["kind"] == "paper_stop" && v["dry_run"] == true && v["position_kept_qty"] == 1), "the stop keeps the position");
        assert_eq!(l.iter().filter(|v| v["kind"] == "paper_would_send").count(), 1, "no close order");
        assert!(!buf.text().contains(PAPER_HOST) || buf.text().contains("\"host\""), "only the host note");
    }

    #[test]
    fn a_send_run_with_the_kill_file_makes_no_post() {
        let mut r = rig("kill-no-post");
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_refused" && v["reasons"][0].as_str().unwrap().contains("kill file")));
    }

    #[test]
    fn the_account_check_refuses_a_bad_account_before_any_order() {
        for status in ["ACCOUNT_CLOSED", "SUBMITTED", ""] {
            let mut r = rig_with("acct-bad", "", 60, false);
            r.w.borrow_mut().status = Box::leak(status.to_string().into_boxed_str());
            let e = r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err();
            assert!(e.contains("paper: no"), "{e}");
            assert_eq!(r.h.paper_check, "no");
            assert!(posts(&r).is_empty());
        }
        // The account must also answer: an API error is "paper: no".
        let mut r = rig_with("acct-down", "", 60, false);
        r.w.borrow_mut().fail_all = true;
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).is_err());
        assert_eq!(r.h.paper_check, "no");
        // A good account: yes, and no account number or key in the lines, the journal or the peak file.
        let mut r = rig_with("acct-ok", "", 60, false);
        let lines = r.h.start(T0, Ok(2e9), &r.dir.join("peak.json")).unwrap();
        assert_eq!(r.h.paper_check, "yes");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.finish();
        let all = format!("{}{}{}", lines.join("\n"), r.buf.text(), std::fs::read_to_string(r.dir.join("peak.json")).unwrap());
        for secret in [ACCOUNT_NUMBER, KEY, SECRET] {
            assert!(!all.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn a_secret_in_an_error_text_is_taken_out() {
        let mut r = rig("scrub");
        r.w.borrow_mut().post_override = Some(Err(format!("connection reset (headers {KEY} {SECRET})")));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        let t = r.buf.text();
        assert!(t.contains("paper_error") && t.contains("***"));
        assert!(!t.contains(KEY) && !t.contains(SECRET));
    }

    #[test]
    fn start_refuses_a_held_position_open_orders_and_a_sleeve_stop() {
        let mut r = rig_with("held", "", 60, false);
        r.w.borrow_mut().pos = 3;
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("holds 3"));
        let mut r = rig_with("openord", "", 60, false);
        r.w.borrow_mut().orders.push(Ord1 { id: "o9".into(), cid: "x".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("open orders"));
        // No liquidity figure: the limit cannot be checked, so the run is refused (fail closed).
        let mut r = rig_with("noadv", "", 60, false);
        assert!(r.h.start(T0, Err("no bars".into()), &r.dir.join("peak.json")).unwrap_err().contains("liquidity"));
        // The sleeve stop: a peak file with a peak 12% above the equity.
        let dir = tmp("peak");
        let p = dir.join("peak.json");
        std::fs::write(&p, "{\"peak_equity\": 113636.4}").unwrap();
        assert!(sleeve_peak(&p, 100_000.0, 0.0).unwrap_err().contains("sleeve stop"));
        assert!(sleeve_peak(&p, 105_000.0, 0.0).is_ok());
        std::fs::write(&p, "garbage").unwrap();
        assert!(sleeve_peak(&p, 105_000.0, 0.0).is_err(), "an unreadable file refuses");
        assert_eq!(sleeve_peak(&dir.join("new.json"), 50_000.0, 0.0).unwrap(), 50_000.0);
        // The peak of the broker history counts when no file exists (a new container): 12% below it refuses, 5% below passes.
        assert!(sleeve_peak(&dir.join("fresh.json"), 100_000.0, 113_636.4).unwrap_err().contains("sleeve stop"));
        assert_eq!(sleeve_peak(&dir.join("fresh2.json"), 100_000.0, 105_000.0).unwrap(), 105_000.0);
    }

    // ---- control 3: limits

    fn good_facts() -> Facts {
        Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), position_qty: Some(0), adv: Some(1e9), budget_left: 50, ..Facts::default() }
    }
    fn buy1(px: f64) -> OrderReq {
        OrderReq { instrument: Instrument::Stock, symbol: "SPY".into(), side: Side::Buy, qty: 1, limit: px }
    }

    #[test]
    fn the_limit_constant_is_the_paper_table() {
        assert_eq!((LIMITS.gross_pct, LIMITS.position_entry_pct, LIMITS.position_market_pct, LIMITS.issuer_pct, LIMITS.adv_pct), (100.0, 10.0, 15.0, 15.0, 1.0));
        assert_eq!((LIMITS.day_loss_pct, LIMITS.sleeve_stop_pct, LIMITS.order_pct), (2.0, 10.0, 5.0));
        assert_eq!((LIMITS.orders_per_day, LIMITS.orders_per_min, LIMITS.max_qty), (10, 6, 1));
    }

    #[test]
    fn each_limit_refuses_and_a_missing_fact_refuses() {
        assert!(check_order(&buy1(700.0), &good_facts(), true).0.is_empty());
        let refuses = |f: Facts, req: OrderReq, word: &str| {
            let (no, _) = check_order(&req, &f, true);
            assert!(no.iter().any(|m| m.contains(word)), "{word}: {no:?}");
        };
        // 5% of the capital for one order, 10% at entry (a small capital), gross, liquidity, cash.
        refuses(Facts { capital: Some(10_000.0), ..good_facts() }, buy1(700.0), "one order");
        refuses(Facts { capital: Some(1_000.0), cash: Some(1e6), ..good_facts() }, buy1(700.0), "one position at entry");
        refuses(Facts { gross: Some(100_000.0), ..good_facts() }, buy1(700.0), "gross exposure");
        refuses(Facts { adv: Some(50_000.0), ..good_facts() }, buy1(700.0), "liquidity");
        // A missing fact refuses in a real run.
        refuses(Facts { capital: None, ..good_facts() }, buy1(700.0), "capital is not known");
        refuses(Facts { cash: None, ..good_facts() }, buy1(700.0), "cash is not known");
        refuses(Facts { gross: None, ..good_facts() }, buy1(700.0), "gross exposure is not known");
        refuses(Facts { adv: None, ..good_facts() }, buy1(700.0), "dollar volume is not known");
        refuses(Facts { position_qty: None, ..good_facts() }, buy1(700.0), "position is not known");
        // In a dry run a missing fact is listed, not a refusal.
        let (no, skipped) = check_order(&buy1(700.0), &Facts { capital: None, cash: None, gross: None, adv: None, budget_left: 1, position_qty: Some(0), ..Facts::default() }, false);
        assert!(no.is_empty() && skipped.len() >= 3, "{no:?} {skipped:?}");
        // The size cap of step A.
        refuses(good_facts(), OrderReq { qty: 2, ..buy1(700.0) }, "outside 1..=1");
        refuses(Facts { position_qty: Some(1), ..good_facts() }, buy1(700.0), "position would be 2");
    }

    #[test]
    fn the_hook_reads_the_account_for_each_order_and_refuses_when_it_cannot() {
        let mut r = rig("failclosed");
        // The account call fails after the start: capital is unknown, the order is refused and no POST is made.
        r.w.borrow_mut().fail_all = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        let l = r.buf.lines();
        let refused = l.iter().find(|v| v["kind"] == "paper_refused").expect("refused");
        assert!(refused["reasons"].to_string().contains("cannot check"), "{refused}");
    }

    // ---- control 4: stops

    #[test]
    fn the_stop_cancels_open_orders_keeps_the_position_and_sends_no_new_order() {
        let mut r = rig("stop");
        r.w.borrow_mut().fill = false; // the entry stays open
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // The position is 1 share at the broker (an earlier fill).
        r.w.borrow_mut().pos = 1;
        let before = r.log.borrow().len();
        r.h.stop(Stop::MaxLoss, &inp(T0 + 5000, 99.0, 99.1), None);
        {
            let log = r.log.borrow();
            assert!(log[before..].iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")), "the open order is cancelled");
            assert!(log[before..].iter().all(|q| q.method != Method::Post), "no new POST after the stop");
        }
        assert_eq!(r.w.borrow().orders[0].status, "canceled");
        assert_eq!(r.w.borrow().pos, 1, "the position is kept");
        // The log line: the position that is kept, no account number.
        let l = r.buf.lines();
        let stop = l.iter().find(|v| v["kind"] == "paper_stop").expect("stop line");
        // The position that the sleeve keeps is its own ledger (0: its entry did not fill), not the broker total of all sleeves (1).
        assert_eq!((stop["reason"].as_str(), stop["position_kept_qty"].as_i64(), stop["broker_total_qty"].as_i64(), stop["cancelled"].as_i64()), (Some("max loss"), Some(0), Some(1), Some(1)));
        assert!(stop.get("position_kept_avg_entry_price").is_some());
        assert!(!r.buf.text().contains(ACCOUNT_NUMBER));
        // After the stop no decision sends an order, whatever the facts.
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 6000, 99.0, 99.1));
        assert!(posts(&r).len() == 1 && r.buf.text().contains("the run is stopped"));
    }

    #[test]
    fn a_loss_stop_through_the_engine_keeps_the_broker_position() {
        struct Once;
        impl Strategy for Once {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 { vec![Intent { side: Side::Buy, qty: 50, limit: None }] } else { vec![] }
            }
        }
        let r = rig("engine");
        let (w, log, buf) = (r.w.clone(), r.log.clone(), r.buf.clone());
        let cfg = Config { max_pos: 1, long_only: true, max_loss: 0.05, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: r.dir.join("STOP"), kill_file: None, feed: "test".into() };
        let mut e = Engine::new(cfg, Once, None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1000, 100.0, 100.1))); // the simulator fills 1 share (not 50)
        assert_eq!(w.borrow().pos, 1);
        assert!(!e.on_input(&inp(T0 + 2000, 99.0, 99.1))); // the simulator loss stop
        let s = e.finish();
        assert_eq!(s.stop.label(), "max loss");
        assert_eq!(w.borrow().pos, 1, "the position at the broker is kept: a person closes it");
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 1, "the entry only: no close order at the stop");
        assert!(posts[0].body.as_ref().unwrap().contains("\"qty\":\"1\""), "the size 50 is cut to 1");
        // The journal has the pair of the entry: the order, the broker reply and the simulator fill side by side.
        let pair = buf.lines().into_iter().find(|v| v["kind"] == "paper_pair").expect("pair");
        assert_eq!(pair["broker"]["status"], "filled");
        assert_eq!(pair["simulator"]["kind"], "fill");
        assert!(pair["request"]["client_order_id"].is_string() && pair["decision"]["bid"] == 100.0);
        // The stop line has the position that is kept and the simulator close (the simulator flattens its own position for its P&L).
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["position_kept_qty"] == 1 && v["simulator_close"]["why"] == "max loss"));
    }

    #[test]
    fn the_broker_loss_stop_asks_the_engine_to_stop() {
        let mut r = rig("lossstop");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().is_none());
        r.h.day_loss_limit = 0.5; // the fill was at 100.10
        r.h.poll(&inp(T0 + 1000, 99.7, 99.9)); // mid 99.8: -0.30
        assert!(r.h.stop_request().is_none());
        r.h.poll(&inp(T0 + 2000, 99.4, 99.6)); // mid 99.5: -0.60
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    // ---- control 5: ids

    #[test]
    fn client_order_ids_are_unique_short_journaled_and_never_repeated() {
        let mut r = rig("ids");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 1000, 100.2, 100.3));
        let ids: Vec<String> = r.buf.lines().iter().filter(|v| v["kind"] == "paper_intent").map(|v| v["client_order_id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert!(ids.iter().all(|i| i.len() <= 128 && i.starts_with("fa-2026-09-21-demo-SPY-")), "{ids:?}");
        // A restart: the journal of the day is the prior text. The counter goes on and the old ids stay in the set.
        let mut r2 = rig_with("ids2", &r.buf.text(), 60, true);
        decide(&mut r2.h, 0, Side::Buy, 1, &inp(T0 + 60_000, 100.0, 100.1));
        let new_id = r2.buf.lines().iter().find(|v| v["kind"] == "paper_intent").unwrap()["client_order_id"].as_str().unwrap().to_string();
        assert!(!ids.contains(&new_id), "{new_id}");
        // If the counter were reset, the id would be in the journal already: refused, not sent.
        let mut r3 = rig_with("ids3", &r.buf.text(), 60, true);
        r3.h.counter = 0;
        decide(&mut r3.h, 0, Side::Buy, 1, &inp(T0 + 60_000, 100.0, 100.1));
        assert!(posts(&r3).is_empty());
        assert!(r3.buf.lines().iter().any(|v| v["kind"] == "paper_refused" && v["reasons"].to_string().contains("in the journal already")));
    }

    #[test]
    fn a_failed_send_reads_the_order_by_its_client_id_and_never_retries() {
        let mut r = rig("timeout");
        r.w.borrow_mut().post_override = Some(Err("timeout".into()));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        assert!(r.log.borrow().iter().any(|q| q.url.contains("orders:by_client_order_id?client_order_id=fa-2026-09-21-demo-SPY-0001")));
    }

    #[test]
    fn three_api_errors_in_a_row_end_the_run() {
        let mut r = rig("errors");
        r.w.borrow_mut().fail_all = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1)); // each order reads the account and the positions: two errors each
        assert!(r.h.stop_request().unwrap().contains("3 API errors in a row"));
    }

    // ---- control 6: caps

    #[test]
    fn orders_are_day_limit_orders_with_the_quote_as_the_limit() {
        let mut r = rig("shape");
        decide(&mut r.h, 0, Side::Buy, 50, &inp(T0, 100.0, 100.1));
        let b: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["type"].as_str(), b["time_in_force"].as_str(), b["qty"].as_str(), b["limit_price"].as_str(), b["side"].as_str(), b["symbol"].as_str()), (Some("limit"), Some("day"), Some("1"), Some("100.10"), Some("buy"), Some("SPY")));
        assert!(b.get("order_class").is_none() && b.get("extended_hours").is_none() && b.get("stop_price").is_none());
        // The sell goes at the bid.
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 5000, 100.2, 100.3));
        let s: Value = serde_json::from_str(posts(&r)[1].body.as_ref().unwrap()).unwrap();
        assert_eq!((s["side"].as_str(), s["limit_price"].as_str()), (Some("sell"), Some("100.20")));
    }

    #[test]
    fn no_option_and_no_other_symbol() {
        for s in ["SPY261218C00600000", "SPY 261218C00600000", "SPY251219P00600000", "spy", "QQQ", "SPY1", ""] {
            let (no, _) = check_order(&OrderReq { symbol: s.into(), ..buy1(700.0) }, &good_facts(), true);
            assert!(!no.is_empty(), "'{s}' was not refused");
        }
        assert!(is_stock_symbol("SPY") && is_stock_symbol("BRK.B") && !is_stock_symbol("SPY261218C00600000"));
        let a = |s: &str| crate::trading::algo::cli::parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert!(a("--strategy demo --broker alpaca-paper --symbol SPY261218C00600000").is_err());
        assert!(a("--strategy demo --broker alpaca-paper --symbol QQQ").is_err());
        assert!(a("--strategy demo --broker alpaca-paper --symbol SPY").is_ok());
        assert!(a("--strategy demo --broker alpaca-live").is_err());
        assert!(a("--strategy demo --send").is_err(), "--send needs the broker");
    }

    #[test]
    fn no_margin_the_order_value_must_be_inside_the_cash() {
        let (no, _) = check_order(&buy1(700.0), &Facts { cash: Some(699.99), ..good_facts() }, true);
        assert!(no.iter().any(|m| m.contains("no margin")), "{no:?}");
        assert!(check_order(&buy1(700.0), &Facts { cash: Some(700.0), ..good_facts() }, true).0.is_empty());
        let mut r = rig("cash");
        r.w.borrow_mut().cash = 50.0;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
    }

    #[test]
    fn at_most_six_orders_a_minute_and_ten_a_day_and_the_budget() {
        let f = |t: usize, m: usize| Facts { orders_today: t, orders_last_min: m, ..good_facts() };
        // An order and its possible cancel must both fit: 8 lets one more go (9, and 10 with its cancel); 9 and 10 refuse.
        assert!(check_order(&buy1(700.0), &f(8, 5), true).0.is_empty());
        assert!(check_order(&buy1(700.0), &f(9, 0), true).0.iter().any(|m| m.contains("9 orders today") && m.contains("cap reached")));
        assert!(check_order(&buy1(700.0), &f(10, 0), true).0.iter().any(|m| m.contains("orders today")));
        assert!(check_order(&buy1(700.0), &f(0, 6), true).0.iter().any(|m| m.contains("last minute")));
        let sell = OrderReq { side: Side::Sell, ..buy1(700.0) };
        let held = Facts { position_qty: Some(1), ..f(10, 6) };
        assert!(check_order(&sell, &held, true).0.len() == 2, "no exception for any order");
        // Through the hook: ten real orders in the journal of the day.
        let prior: String = (1..=10).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"old-{n}\",\"t_ms\":{}}}\n", T0 - 3_600_000)).collect();
        let mut r = rig_with("daycap", &prior, 60, true);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("orders today"));
        // Six orders in the last minute from the journal.
        let prior: String = (1..=6).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"old-{n}\",\"t_ms\":{}}}\n", T0 - 10_000)).collect();
        let mut r = rig_with("mincap", &prior, 60, true);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("last minute"));
        // The request budget: the shared budget of the minute.
        let mut b = Budget::new(2);
        assert!(b.take(T0) && b.take(T0 + 1) && !b.take(T0 + 2) && b.take(T0 + 61_000));
        let mut r = rig_with("budget", "", START_REQUESTS, true); // the start used all of the budget
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(posts(&r).is_empty());
    }

    // ---- control 7: journal

    #[test]
    fn the_order_journal_is_under_the_ignored_folder_and_each_line_has_the_time() {
        let p = journal_path(Path::new("/repo/data/processed/algo"), "2026-09-21", "demo", "spy-a");
        assert_eq!(p, Path::new("/repo/data/processed/algo/2026-09-21/demo-spy-a-orders.jsonl"));
        // Each sleeve has its own file; the report also reads the old file of step A.
        assert_eq!(journal_path(Path::new("/r"), "2026-09-21", "demo", "spy-opt-b"), Path::new("/r/2026-09-21/demo-spy-opt-b-orders.jsonl"));
        let all = journal_paths(Path::new("/r"), "2026-09-21", "demo");
        assert_eq!(all.len(), 3);
        assert!(all.contains(&PathBuf::from("/r/2026-09-21/demo-orders.jsonl")) && all.iter().all(|p| p.starts_with("/r/2026-09-21")));
        let gi = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.gitignore")).unwrap();
        assert!(gi.lines().any(|l| l.trim() == "data/processed/"), "data/processed/ is not ignored");
        let mut r = rig("journal");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.finish();
        let l = r.buf.lines();
        assert!(l.iter().all(|v| v["t_ms"].is_i64()));
        let pos = |k: &str| l.iter().position(|v| v["kind"] == k).unwrap();
        assert!(pos("paper_intent") < pos("paper_order"), "the intent is written before the call");
        assert_eq!(l.iter().find(|v| v["kind"] == "paper_order").unwrap()["broker"]["filled_avg_price"], "100.10");
    }

    // ---- control 8: long only

    #[test]
    fn a_sell_that_makes_the_position_negative_is_refused() {
        let sell = OrderReq { side: Side::Sell, ..buy1(700.0) };
        let (no, _) = check_order(&sell, &Facts { position_qty: Some(0), ..good_facts() }, true);
        assert!(no.iter().any(|m| m.contains("negative")), "{no:?}");
        assert!(check_order(&sell, &Facts { position_qty: Some(1), open_sell_qty: 1, ..good_facts() }, true).0.iter().any(|m| m.contains("negative")));
        assert!(check_order(&sell, &Facts { position_qty: Some(1), ..good_facts() }, true).0.is_empty());
        let mut r = rig("short");
        decide(&mut r.h, 0, Side::Sell, 50, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("negative"));
    }

    // ---- the clock gate

    #[test]
    fn the_market_clock_gate_open_closed_and_failed() {
        let mk = |open: bool| {
            let r = rig_with("clock", "", 60, false);
            r.w.borrow_mut().clock_open = open;
            (Mock { log: r.log.clone(), w: r.w.clone() }, r)
        };
        let (mut t, r) = mk(true);
        assert_eq!(market_gate(&mut t).unwrap(), None);
        assert_eq!(r.log.borrow().len(), 1);
        assert_eq!(r.log.borrow()[0].url, "https://paper-api.alpaca.markets/v2/clock");
        assert_eq!(r.log.borrow()[0].method, Method::Get);
        let (mut t, _r) = mk(false);
        assert_eq!(market_gate(&mut t).unwrap().unwrap(), "market closed (Alpaca clock): next open 2026-09-22T09:30:00-04:00");
        // A failing call, an HTTP error and a reply with no is_open all refuse (fail closed).
        let (mut t, r) = mk(true);
        r.w.borrow_mut().fail_all = true;
        assert!(market_gate(&mut t).unwrap_err().contains("clock call failed"));
        struct Fixed(u16, &'static str);
        impl Transport for Fixed {
            fn send(&mut self, _m: Method, _u: &str, _b: Option<&str>) -> Result<Reply, String> {
                Ok(Reply { status: self.0, body: self.1.into() })
            }
        }
        assert!(market_gate(&mut Fixed(401, "{}")).unwrap_err().contains("HTTP 401"));
        assert!(market_gate(&mut Fixed(200, "{\"next_open\": \"x\"}")).unwrap_err().contains("no is_open"));
        assert!(market_gate(&mut Fixed(200, "not json")).is_err());
    }

    // ---- round 2: the replies of the server are checked

    fn good_reply() -> Value {
        json!({"id": "x1", "client_order_id": "fa-2026-09-21-demo-SPY-0001", "symbol": "SPY", "side": "buy", "qty": "1", "type": "limit", "time_in_force": "day", "limit_price": "100.10", "status": "accepted", "filled_qty": "0", "filled_avg_price": null})
    }

    fn send_with_reply(name: &str, reply: Value) -> Rig {
        let mut r = rig(name);
        r.w.borrow_mut().post_override = Some(Ok((200, reply.to_string())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r
    }

    #[test]
    fn a_reply_that_does_not_match_the_request_marks_the_order_failed_and_stops_the_run() {
        let r = send_with_reply("reply-good", good_reply());
        assert!(r.h.stop_request().is_none(), "the good reply is accepted");
        assert_eq!(r.h.tracked[0].broker_id.as_deref(), Some("x1"));
        for (field, bad) in [("client_order_id", json!("other")), ("symbol", json!("QQQ")), ("side", json!("sell")), ("qty", json!("2")), ("limit_price", json!("100.20")), ("type", json!("market")), ("time_in_force", json!("gtc")), ("id", json!(""))] {
            let mut v = good_reply();
            v[field] = bad;
            // A reply with no id is read again by the client id: the broker has no such order, so it fails too.
            let r = send_with_reply(&format!("reply-{field}"), v);
            let why = r.h.stop_request().unwrap_or_else(|| panic!("{field}: the run was not stopped"));
            assert!(why.contains("does not match") || why.contains("no order id"), "{field}: {why}");
            assert_eq!(r.h.tracked[0].status, "refused", "{field}");
            assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "reply check"), "{field}");
        }
    }

    #[test]
    fn a_filled_quantity_above_the_order_or_negative_or_not_whole_is_refused() {
        let filled = |fq: Value, avg: Value| {
            let mut v = good_reply();
            v["filled_qty"] = fq;
            v["filled_avg_price"] = avg;
            v["status"] = json!("filled");
            v
        };
        let ok = send_with_reply("fq-ok", filled(json!("1"), json!("100.10")));
        assert!(ok.h.stop_request().is_none());
        assert_eq!(ok.h.broker_pos, 1);
        for (name, v) in [("above", filled(json!("2"), json!("100.10"))), ("fraction", filled(json!("0.5"), json!("100.10"))), ("negative", filled(json!("-1"), json!("100.10"))), ("text", filled(json!("many"), json!("100.10"))), ("no price", filled(json!("1"), Value::Null)), ("zero price", filled(json!("1"), json!("0")))] {
            let r = send_with_reply(&format!("fq-{name}"), v);
            assert!(r.h.stop_request().is_some(), "{name}: not refused");
            assert_eq!(r.h.broker_pos, 0, "{name}: the position must not move");
        }
    }

    #[test]
    fn a_reply_with_no_id_is_read_by_the_client_id_so_no_open_order_is_untracked() {
        let mut r = rig("noid");
        r.w.borrow_mut().on_post.push(Ord1 { id: "pre-1".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: "accepted".into() });
        let mut v = good_reply();
        v.as_object_mut().unwrap().remove("id");
        r.w.borrow_mut().post_override = Some(Ok((200, v.to_string())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().is_none());
        assert_eq!(r.h.tracked[0].broker_id.as_deref(), Some("pre-1"), "the open order is tracked");
        assert!(r.log.borrow().iter().any(|q| q.url.contains("orders:by_client_order_id")));
    }

    #[test]
    fn a_status_read_for_another_order_or_with_a_bad_fill_stops_the_run() {
        for (name, body) in [("other id", {
            let mut v = good_reply();
            v["id"] = json!("ord-9");
            v
        }), ("other client id", {
            let mut v = good_reply();
            v["id"] = json!("ord-1");
            v["client_order_id"] = json!("zzz");
            v
        }), ("fill above", {
            let mut v = good_reply();
            v["id"] = json!("ord-1");
            v["filled_qty"] = json!("5");
            v["filled_avg_price"] = json!("100.1");
            v
        })] {
            let mut r = rig(&format!("status-{name}"));
            r.w.borrow_mut().fill = false;
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
            assert!(r.h.stop_request().is_none());
            r.w.borrow_mut().get_override = Some(body.to_string());
            r.h.poll(&inp(T0 + 3000, 100.0, 100.1));
            assert!(r.h.stop_request().is_some(), "{name}");
            assert_eq!(r.h.broker_pos, 0, "{name}");
        }
    }

    #[test]
    fn the_cancels_at_a_stop_skip_the_budget_and_the_error_count() {
        // The start used the whole budget: a normal call would be refused.
        let prior = json!({"kind": "paper_intent", "dry_run": false, "client_order_id": "fa-2026-09-21-demo-SPY-0009", "t_ms": T0 - 3_600_000}).to_string();
        let mut r = rig_with("critical", &prior, START_REQUESTS, true);
        r.w.borrow_mut().orders.push(Ord1 { id: "o9".into(), cid: "fa-2026-09-21-demo-SPY-0009".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert!(r.log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/o9")), "the cancel was sent");
        assert_eq!(r.w.borrow().orders[0].status, "canceled");
        // The calls at the stop do not wait for the budget, but they count in it (the sleeve's 100 a minute).
        assert!(r.h.budget.times.len() > START_REQUESTS, "the stop calls are counted: {}", r.h.budget.times.len());
        // Failing calls at the stop do not count as API errors.
        let mut r = rig("critical-errors");
        r.w.borrow_mut().fail_all = true;
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert_eq!(r.h.api_errors, 0);
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn an_exit_with_no_stop_cancels_the_open_orders() {
        let mut r = rig("abnormal");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        let (h, log, w, buf) = (r.h, r.log.clone(), r.w.clone(), r.buf.clone());
        drop(h); // an Err path or an unwind: no stop() was called
        assert!(log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")));
        assert_eq!(w.borrow().orders[0].status, "canceled");
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["reason"] == "abnormal exit"));
        // After a normal stop, the drop sends nothing more.
        let mut r = rig("normal-drop");
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let n = r.log.borrow().len();
        let log = r.log.clone();
        drop(r.h);
        assert_eq!(log.borrow().len(), n);
    }

    #[test]
    fn a_restart_keeps_the_day_pnl_from_the_journal() {
        let line = |kind: &str, cid: &str, side: &str, avg: &str| json!({"kind": kind, "client_order_id": cid, "broker": {"side": side, "filled_qty": "1", "filled_avg_price": avg}}).to_string();
        // A buy at 100 (seen twice: the later line replaces the first) and a sell at 98.5: -1.5 USD.
        let prior = [line("paper_order", "a", "buy", "100"), line("paper_status", "a", "buy", "100"), line("paper_status", "b", "sell", "98.5")].join("\n");
        let mut r = rig_with("restart-pnl", &prior, 60, true);
        assert!((r.h.day_pnl() - -1.5).abs() < 1e-9, "{}", r.h.day_pnl());
        r.h.day_loss_limit = 1.0;
        r.h.poll(&inp(T0, 100.0, 100.1));
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    #[test]
    fn one_failed_send_counts_once_in_the_error_count() {
        let mut r = rig("count-once");
        r.w.borrow_mut().post_override = Some(Err("timeout".into()));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(r.h.api_errors, 1, "the POST counts once; the read by client id (404) does not count");
    }

    // ---- round 3: cancel only our own orders; the falling fill; the paths

    #[test]
    fn a_refused_start_with_an_open_order_that_is_not_ours_sends_no_cancel() {
        let mut r = rig_with("foreign-start", "", 60, false);
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        assert!(r.h.start(T0, Ok(1e9), &r.dir.join("peak.json")).unwrap_err().contains("open orders"));
        // The hook is dropped (and a stop is asked): nothing is cancelled, because start() did not complete.
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let (log, w) = (r.log.clone(), r.w.clone());
        drop(r.h);
        assert!(log.borrow().iter().all(|q| q.method != Method::Delete), "no DELETE: {:?}", log.borrow());
        assert_eq!(w.borrow().orders[0].status, "accepted");
    }

    #[test]
    fn a_stop_cancels_only_the_orders_that_this_program_sent() {
        let mut r = rig("ours-only");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1)); // ord-1, ours
        // The person's own order, and an order with our prefix that is not in the journal.
        for (id, cid) in [("p1", "person-own-order"), ("p2", "fa-2026-09-21-demo-SPY-0099")] {
            r.w.borrow_mut().orders.push(Ord1 { id: id.into(), cid: cid.into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "accepted".into() });
        }
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        let w = r.w.borrow();
        let status = |id: &str| w.orders.iter().find(|o| o.id == id).unwrap().status.clone();
        assert_eq!((status("ord-1").as_str(), status("p1").as_str(), status("p2").as_str()), ("canceled", "accepted", "accepted"));
        assert_eq!(r.log.borrow().iter().filter(|q| q.method == Method::Delete).count(), 1);
    }

    #[test]
    fn a_status_read_that_falls_from_filled_1_to_filled_0_is_refused_and_stops_the_run() {
        let mut reply = good_reply();
        reply["status"] = json!("partially_filled"); // still open for the program
        reply["filled_qty"] = json!("1");
        reply["filled_avg_price"] = json!("100.10");
        let mut r = send_with_reply("fall", reply);
        assert!(r.h.stop_request().is_none());
        assert_eq!(r.h.broker_pos, 1);
        let mut back = good_reply();
        back["id"] = json!("x1");
        back["status"] = json!("partially_filled");
        back["filled_qty"] = json!("0");
        r.w.borrow_mut().get_override = Some(back.to_string());
        r.h.poll(&inp(T0 + 3000, 100.0, 100.1));
        assert!(r.h.stop_request().unwrap().contains("fell from 1 to 0"));
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "status check"));
    }

    #[test]
    fn the_inside_the_repo_check_resolves_dots_symlinks_and_relative_paths() {
        let dir = tmp("canon");
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join("other")).unwrap();
        let mk = |file: PathBuf| OrderEnv { vars: vec![], host_file: Some(file), hostname: "laptop-7".into(), windows: false, entrypoint: None };
        // The file exists inside the repo; the repo is named with "..".
        let inside = repo.join("sub").join("order-host");
        std::fs::write(&inside, "laptop-7\n").unwrap();
        let dotted = dir.join("other").join("..").join("repo");
        assert!(check_order_host(&mk(inside.clone()), &dotted).unwrap_err().contains("inside the repo"));
        // The file path has ".." too, and the file does not exist yet (its parent does).
        let new_file = dir.join("other").join("..").join("repo").join("sub").join("new-order-host");
        assert!(check_order_host(&mk(new_file), &repo).unwrap_err().contains("inside the repo"));
        // A relative repo path.
        let cwd = std::env::current_dir().unwrap();
        // Relative to the current folder: go up to the root, then down to the repo.
        let mut rel = PathBuf::new();
        for _ in cwd.components().filter(|c| matches!(c, std::path::Component::Normal(_))) {
            rel.push("..");
        }
        for c in canonical(&repo).components().filter(|c| matches!(c, std::path::Component::Normal(_))) {
            rel.push(c);
        }
        assert!(rel.is_relative() && check_order_host(&mk(inside.clone()), &rel).unwrap_err().contains("inside the repo"), "{}", rel.display());
        // A symlink to the repo.
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&repo, &link).unwrap();
            let via = link.join("sub").join("order-host");
            assert!(check_order_host(&mk(via), &repo).unwrap_err().contains("inside the repo"));
        }
        // A file outside the repo is fine, and `canonical` keeps the missing tail.
        let outside = dir.join("other").join("order-host");
        std::fs::write(&outside, "laptop-7\n").unwrap();
        assert!(check_order_host(&mk(outside), &repo).is_ok());
        assert!(canonical(&dir.join("nope").join("deeper")).ends_with("nope/deeper") || cfg!(windows));
    }

    // ---- round 2: where an order run may start

    fn host_env(name: &str, file_text: Option<&str>, vars: &[&str]) -> (OrderEnv, PathBuf) {
        let dir = tmp(name);
        let file = dir.join("home").join(".config").join("fa").join("order-host");
        if let Some(t) = file_text {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, t).unwrap();
        }
        (OrderEnv { vars: vars.iter().map(|s| s.to_string()).collect(), host_file: Some(file), hostname: "laptop-7".into(), windows: false, entrypoint: None }, dir.join("repo"))
    }

    #[test]
    fn send_is_refused_in_a_claude_code_or_cloud_session() {
        for var in ["CLAUDECODE", "CCR_SESSION_PROFILE", "CCR_X"] {
            // The host file is right: the session check refuses anyway.
            let (env, repo) = host_env(&format!("cloud-{var}"), Some("laptop-7\n"), &["PATH", var]);
            let e = check_order_host(&env, &repo).unwrap_err();
            assert_eq!(e, "orders are sent only from the laptop or the order host, not from a Claude Code or cloud session");
        }
        let (env, repo) = host_env("not-cloud", Some("laptop-7\n"), &["PATH", "CLAUDE_CODE_X", "CCRX"]);
        assert!(check_order_host(&env, &repo).is_ok(), "only CLAUDECODE and CCR_* count");
    }

    #[test]
    fn send_needs_the_order_host_file_with_this_host_name() {
        let (env, repo) = host_env("hostfile-missing", None, &["PATH"]);
        let e = check_order_host(&env, &repo).unwrap_err();
        assert!(e.contains("is missing") && e.contains("mkdir -p ~/.config/fa && echo laptop-7 > ~/.config/fa/order-host"), "{e}");
        let (env, repo) = host_env("hostfile-other", Some("another-box\n"), &["PATH"]);
        assert!(check_order_host(&env, &repo).unwrap_err().contains("not the host name of this machine"));
        let (env, repo) = host_env("hostfile-empty", Some(""), &["PATH"]);
        assert!(check_order_host(&env, &repo).is_err());
        let (env, repo) = host_env("hostfile-ok", Some("laptop-7\nsecond line is ignored\n"), &["PATH"]);
        assert!(check_order_host(&env, &repo).is_ok());
        // The file must be outside the repo.
        let (mut env, _) = host_env("hostfile-inside", Some("laptop-7\n"), &["PATH"]);
        let repo = env.host_file.clone().unwrap().parent().unwrap().to_path_buf();
        assert!(check_order_host(&env, &repo).unwrap_err().contains("inside the repo"));
        env.host_file = None;
        assert!(check_order_host(&env, Path::new("/x")).is_err());
        // The Windows command.
        let (mut env, _) = host_env("hostfile-win", None, &[]);
        env.windows = true;
        assert!(order_host_command(&env).contains("%APPDATA%"));
    }

    #[test]
    fn without_the_paper_keys_the_start_gate_uses_the_new_york_hours_and_no_request() {
        assert_eq!(ny_hours_gate(T0 / 1000), None, "Monday 10:13 New York");
        let sat = ny_hours_gate(T0 / 1000 + 5 * 86_400).unwrap();
        assert!(sat.contains("holidays are not known without the clock") && sat.contains("2026-09-26"), "{sat}");
        assert!(ny_hours_gate(T0 / 1000 - 44 * 60 - 20).is_some(), "09:29:00 is before the open");
        assert!(ny_hours_gate(T0 / 1000 - 43 * 60 - 20).is_none(), "09:30:00 is open");
        assert!(ny_hours_gate(T0 / 1000 + 5 * 3600 + 46 * 60 + 39).is_none(), "15:59:59 is open");
        assert!(ny_hours_gate(T0 / 1000 + 5 * 3600 + 46 * 60 + 40).is_some(), "16:00:00 is closed");
    }

    // ---- the cloud order task: what permits --send in a session

    const TASKS: &str = r#"
[[task]]
name = "paper-spy-step-a"
owner_word = "2026-11-30"
end = "2026-12-31"
strategy = "demo"
symbol = "SPY"
broker = "alpaca-paper"
latest_until = "11:55"
poll_secs = 5
sleeve = "spy-a"
"#;

    fn task_req<'a>() -> TaskRequest<'a> {
        TaskRequest { name: "paper-spy-step-a", strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "11:55", instrument: Instrument::Stock, sleeve: "spy-a" }
    }

    fn read_tasks(_: &Path) -> Result<String, String> {
        Ok(TASKS.to_string())
    }

    #[test]
    fn the_contract_list_host_of_the_data_module_is_the_paper_host_of_the_order_code() {
        // The data module never calls the order code (the score of the portfolio reaches market/alpaca.rs), so the
        // two constants are separate: this test keeps them equal.
        assert_eq!(crate::market::alpaca::TRADING_BASE, PAPER_HOST);
        assert_eq!(exact_host("https://paper-api.alpaca.markets/v2/orders"), Some("paper-api.alpaca.markets"));
        assert_eq!(exact_host("https://paper-api.alpaca.markets@evil.example/v2"), None);
    }

    #[test]
    fn the_committed_order_task_file_has_the_three_approved_entries() {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ORDER_TASKS_FILE)).unwrap();
        let want = OrderTask { name: "paper-spy-step-a".into(), owner_word: "2026-11-30".into(), end: "2026-12-31".into(), strategy: "demo".into(), symbol: "SPY".into(), broker: "alpaca-paper".into(), latest_until: Some("15:55".into()), window_reason: None, flat_at_close: false, poll_secs: 5.0, instrument: "stock".into(), sleeve: "spy-a".into(), first_build_date: None, report: None };
        let b = OrderTask { name: "paper-spy-option-b".into(), instrument: "option".into(), sleeve: "spy-opt-b".into(), ..want.clone() };
        let c = OrderTask { name: "paper-dcf-stocks".into(), end: "2027-03-02".into(), strategy: STRATEGY_TARGETS.into(), symbol: String::new(), sleeve: SLEEVE_DCF.into(), first_build_date: Some("2026-12-08".into()), ..want.clone() };
        assert_eq!(parse_order_tasks(&text).unwrap(), vec![want, b, c]);
        assert!(parse_order_tasks("task = 5").is_err());
        assert!(parse_order_tasks("").unwrap().is_empty());
    }

    #[test]
    fn a_session_send_is_refused_without_the_task_name_or_with_other_arguments_or_after_the_end_date() {
        let (mut env, repo) = host_env("task-session", None, &["PATH", "CLAUDECODE"]);
        env.entrypoint = Some("remote_trigger".into());
        let check = |r: &TaskRequest, today: &str| check_send_permission(&env, &repo, Some(r), read_tasks, today);
        // Refused without the task name (also with CCR_* alone).
        let e = check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").unwrap_err();
        assert!(e.starts_with(SESSION_REFUSAL) && e.contains("--order-task"), "{e}");
        let (mut ccr, repo2) = host_env("task-ccr", None, &["PATH", "CCR_SESSION_PROFILE"]);
        ccr.entrypoint = Some("remote_trigger".into());
        assert!(check_send_permission(&ccr, &repo2, None, read_tasks, "2026-11-30").is_err());
        // Refused with another name, symbol, strategy, broker, poll time or end time.
        let other = |f: &dyn Fn(&mut TaskRequest)| {
            let mut r = task_req();
            f(&mut r);
            check(&r, "2026-11-30").unwrap_err()
        };
        assert!(other(&|r| r.name = "paper-qqq").contains("no such task"));
        assert!(other(&|r| r.symbol = "QQQ").contains("--symbol is QQQ"));
        assert!(other(&|r| r.strategy = "other").contains("--strategy is other"));
        assert!(other(&|r| r.broker = None).contains("--broker is not set"));
        assert!(other(&|r| r.broker = Some("alpaca-live")).contains("--broker"));
        assert!(other(&|r| r.poll_secs = 1.0).contains("--poll-secs is 1"));
        assert!(other(&|r| r.until = "11:56").contains("--until is 11:56, the task allows at most 11:55"));
        assert!(other(&|r| r.until = "15:55").contains("--until"), "the default --until is too late");
        assert!(other(&|r| r.until = "late").contains("--until"));
        // Refused after the end date (and before the owner word).
        let e = check(&task_req(), "2027-01-01").unwrap_err();
        assert!(e.contains("ended on 2026-12-31"), "{e}");
        assert!(check(&task_req(), "2026-11-29").unwrap_err().contains("after today"));
        // The file is unreadable or has no such entry: refused.
        assert!(check_send_permission(&env, &repo, Some(&task_req()), |_| Err("missing".into()), "2026-11-30").is_err());
        assert!(check_send_permission(&env, &repo, Some(&task_req()), |_| Ok(String::new()), "2026-11-30").unwrap_err().contains("no such task"));
        // The exact command is accepted in a session (no host file is needed), also on the last day.
        assert!(check(&task_req(), "2026-11-30").is_ok());
        assert!(check(&task_req(), "2026-12-31").is_ok());
        assert!(check(&TaskRequest { until: "10:30", ..task_req() }, "2026-12-01").is_ok(), "an earlier end time is allowed");
    }

    #[test]
    fn on_the_laptop_the_order_host_file_rule_stays_with_or_without_the_task() {
        let (env, repo) = host_env("task-laptop-nofile", None, &["PATH"]);
        let e = check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").unwrap_err();
        assert!(e.contains("mkdir"), "{e}");
        let e = check_send_permission(&env, &repo, Some(&task_req()), read_tasks, "2026-11-30").unwrap_err();
        assert!(e.contains("mkdir"), "a valid task name does not replace the host file: {e}");
        let (env, repo) = host_env("task-laptop-file", Some("laptop-7\n"), &["PATH"]);
        assert!(check_send_permission(&env, &repo, None, read_tasks, "2026-11-30").is_ok());
        // A task name that is given must be right on the laptop too.
        assert!(check_send_permission(&env, &repo, Some(&TaskRequest { symbol: "QQQ", ..task_req() }), read_tasks, "2026-11-30").is_err());
        assert!(check_send_permission(&env, &repo, Some(&task_req()), read_tasks, "2027-02-01").is_err());
    }

    #[test]
    fn the_approved_task_in_a_session_reaches_the_account_check_and_other_commands_make_no_request() {
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut env, _) = host_env("task-plan", None, &["PATH", "CLAUDECODE", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let exact = "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send --order-task paper-spy-step-a";
        let (w, log, dir) = (world(), Rc::new(RefCell::new(vec![])), tmp("task-plan"));
        let (log2, w2) = (log.clone(), w.clone());
        let mode = plan_mode(&opts(exact), &repo, &env, "2026-11-30", || Some(PaperKeys::new(KEY, SECRET)), move |_k| Box::new(Mock { log: log2, w: w2 })).unwrap().unwrap();
        assert!(log.borrow().is_empty(), "choosing the mode makes no request");
        // Then the account check runs (a mock transport): the first request is the account.
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        assert_eq!((h.paper_check.as_str(), log.borrow()[0].url.as_str()), ("yes", "https://paper-api.alpaca.markets/v2/account"));
        // The same command without the task name, with another poll time, with a late end time or after the end date: refused, no key read, no transport.
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        for (cmd, day, word) in [
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send", "2026-11-30", "--order-task"),
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 2 --until 11:55 --send --order-task paper-spy-step-a", "2026-11-30", "--poll-secs"),
            ("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 15:56 --send --order-task paper-spy-step-a", "2026-11-30", "--until"),
            (exact, "2027-01-01", "ended on"),
        ] {
            let e = plan_mode(&opts(cmd), &repo, &env, day, no_keys, boom).err().unwrap_or_else(|| panic!("not refused: {cmd}"));
            assert!(e.contains(word), "{cmd}: {e}");
        }
        // Without --send the run is a rehearsal: the same task check (an ended task is refused), and no key and no transport.
        let e = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2027-01-01", no_keys, boom).err().unwrap();
        assert!(e.contains("ended on"), "{e}");
        let m = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2026-11-30", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }

    #[test]
    fn the_firing_command_of_the_dcf_task_passes_the_task_check_only_with_the_task_poll_time() {
        // 2026-12-07: the three dcf-stocks firings ran without --poll-secs 5; the default 2 s is not the task value, so the run stopped
        // with exit 64 before any request. The firing text must carry --poll-secs 5.
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut env, _) = host_env("dcf-cmd", None, &["PATH", "CLAUDECODE", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        let old = "--strategy targets --broker alpaca-paper --send --order-task paper-dcf-stocks --until 11:48";
        let e = plan_mode(&opts(old), &repo, &env, "2026-12-08", no_keys, boom).err().expect("the old firing command is refused");
        assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
        let fixed = "--strategy targets --broker alpaca-paper --poll-secs 5 --send --order-task paper-dcf-stocks --until 11:48";
        // The fixed command passes the task check and reaches the key read (no keys here: refused at that step, no transport).
        let e = plan_mode(&opts(fixed), &repo, &env, "2026-12-08", || None, boom).err().expect("no keys: refused");
        assert!(e.starts_with("--send needs ALPACA_PAPER_KEY_ID"), "{e}");
        // The dry run is a rehearsal: the same commands without --send give the same task check, in any session, with no key and no transport.
        let (mut cli, _) = host_env("dcf-cmd-dry", None, &["PATH", "CLAUDECODE"]);
        cli.entrypoint = Some("cli".into());
        let e = plan_mode(&opts(&old.replace(" --send", "")), &repo, &cli, "2026-12-08", no_keys, boom).err().expect("the dry run of the old command is refused");
        assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
        let m = plan_mode(&opts(&fixed.replace(" --send", "")), &repo, &cli, "2026-12-08", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }

    #[test]
    fn the_order_task_sends_only_from_a_scheduled_firing() {
        use crate::trading::algo::cli::{parse_opts, plan_mode};
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let opts = |s: &str| parse_opts(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap();
        let exact = "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --send --order-task paper-spy-step-a";
        let no_keys = || -> Option<PaperKeys> { panic!("the keys were read before the permission check") };
        let boom = |_k: PaperKeys| -> Box<dyn Transport> { panic!("a transport was made") };
        for entry in [None, Some(""), Some("remote"), Some("cli")] {
            let (mut env, _) = host_env("task-entry", None, &["PATH", "CLAUDECODE"]);
            env.entrypoint = entry.map(String::from);
            let e = plan_mode(&opts(exact), &repo, &env, "2026-11-30", no_keys, boom).err().unwrap_or_else(|| panic!("not refused: {entry:?}"));
            assert_eq!(e, "the order task sends only from a scheduled firing (CLAUDE_CODE_ENTRYPOINT=remote_trigger); this session is not one", "{entry:?}");
        }
        // remote_trigger: accepted, the account check follows (mock).
        let (mut env, _) = host_env("task-entry-ok", None, &["PATH", "CCR_SESSION_PROFILE"]);
        env.entrypoint = Some("remote_trigger".into());
        let (w, log, dir) = (world(), Rc::new(RefCell::new(vec![])), tmp("task-entry-ok"));
        let (log2, w2) = (log.clone(), w.clone());
        let mode = plan_mode(&opts(exact), &repo, &env, "2026-11-30", || Some(PaperKeys::new(KEY, SECRET)), move |_k| Box::new(Mock { log: log2, w: w2 })).unwrap().unwrap();
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        assert_eq!(log.borrow()[0].url.as_str(), "https://paper-api.alpaca.markets/v2/account");
        // A dry run with the task name and no entry point stays a dry run.
        let (env, _) = host_env("task-entry-dry", None, &["PATH", "CLAUDECODE"]);
        let m = plan_mode(&opts(&exact.replace(" --send", "")), &repo, &env, "2026-11-30", no_keys, boom).unwrap();
        assert!(matches!(m, Some(Mode::DryRun)));
    }

    // ---- the state from the broker at each start

    fn our_order(w: &Rc<RefCell<World>>, date: &str, n: usize, side: &str, status: &str) {
        w.borrow_mut().orders.push(Ord1 { id: format!("old-{date}-{n}"), cid: format!("fa-{date}-demo-SPY-{n:04}"), side: side.into(), qty: 1, limit: "700.00".into(), status: status.into() });
    }

    fn started(r: &mut Rig) -> Result<Vec<String>, String> {
        r.h.start(T0, Ok(2.0e9), &r.dir.join("peak.json"))
    }

    #[test]
    fn the_counter_the_cap_and_the_next_id_come_from_the_broker_when_the_journal_is_empty() {
        let mut r = rig_with("state-today", "", 60, false);
        // Today (2026-09-21): three of our orders, the largest counter 3. Noise: another day, and an order of a person.
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        our_order(&r.w, "2026-09-21", 2, "sell", "filled");
        our_order(&r.w, "2026-09-21", 3, "buy", "canceled");
        our_order(&r.w, "2026-09-18", 7, "buy", "canceled");
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "canceled".into() });
        started(&mut r).unwrap();
        assert_eq!((r.h.counter, r.h.orders_today), (3, 4), "the old day and the person's order do not count; the cancelled order counts twice (the order and its cancel)");
        assert!(r.h.day_pnl().abs() < 1e-9, "a buy and a sell at the same price: no P&L");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        let body: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!(body["client_order_id"], "fa-2026-09-21-demo-SPY-0004", "the next id follows the largest counter at the broker");
        // The start line of the journal names the state.
        let l = r.buf.lines();
        let start = l.iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert_eq!((start["orders_today_at_broker"].as_i64(), start["next_counter"].as_i64()), (Some(3), Some(4)));
        // The local journal stays a second record: its higher counter and count win.
        let prior: String = (1..=5).map(|n| format!("{{\"kind\":\"paper_intent\",\"dry_run\":false,\"client_order_id\":\"fa-2026-09-21-demo-SPY-{n:04}\",\"t_ms\":{}}}\n", T0 - 3_600_000)).collect();
        let mut r2 = rig_with("state-journal", &prior, 60, false);
        our_order(&r2.w, "2026-09-21", 1, "buy", "filled");
        r2.w.borrow_mut().pos = 1;
        started(&mut r2).unwrap();
        assert_eq!((r2.h.counter, r2.h.orders_today), (5, 5));
    }

    #[test]
    fn the_ten_a_day_cap_counts_the_orders_at_the_broker() {
        let mut r = rig_with("state-cap", "", 60, false);
        // A cancel counts as an order: 5 orders that were cancelled are 10 in all.
        for n in 1..=5 {
            our_order(&r.w, "2026-09-21", n, "buy", "canceled");
        }
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 120_000, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("10 orders today"), "{}", r.buf.text());
        // Eight are not a refusal (the ninth order and its possible cancel fit); the broker count is the base even for orders with no fill.
        let mut r = rig_with("state-cap9", "", 60, false);
        for n in 1..=8 {
            our_order(&r.w, "2026-09-21", n, "buy", "expired");
        }
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 120_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
    }

    #[test]
    fn the_day_loss_stop_uses_the_fills_at_the_broker() {
        // We bought 1 share today at 700 (a fill at the broker), and the account holds it.
        let mut r = rig_with("state-pnl", "", 60, false);
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        r.w.borrow_mut().pos = 1;
        started(&mut r).unwrap();
        assert_eq!(r.h.start_position(), Some((1, 700.0)));
        r.h.day_loss_limit = 40.0;
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1)); // mid 700: 0
        assert!(r.h.stop_request().is_none());
        r.h.poll(&inp(T0 + 2000, 659.0, 659.2)); // mid 659.1: -40.9
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"));
    }

    #[test]
    fn a_position_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_sell_it() {
        let mut r = rig_with("state-continue", "", 60, false);
        our_order(&r.w, "2026-09-18", 1, "buy", "filled"); // an earlier day: the same position
        r.w.borrow_mut().pos = 1;
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("continues it")), "{lines:?}");
        assert_eq!(r.h.start_position(), Some((1, 700.0)));
        assert_eq!(r.h.broker_pos, 1);
        assert!(r.h.stop_request().is_none());
        // The P&L of today starts from the close of the day before (699): a mid of 700 is +1.
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1));
        assert!((r.h.day_pnl() - 1.0).abs() < 1e-9, "{}", r.h.day_pnl());
        // The demo rule may sell it: the sell goes out. A buy would break the cap of step A (long only stays).
        decide(&mut r.h, 0, Side::Sell, 1, &inp(T0 + 2000, 700.2, 700.3));
        let b: Value = serde_json::from_str(posts(&r)[0].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str(), b["limit_price"].as_str()), (Some("sell"), Some("700.20")));
        assert_eq!(r.w.borrow().pos, 0);
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 3000, 700.2, 700.3));
        assert_eq!(posts(&r).len(), 1, "a second sell would make the position negative");
        // A buy of a second share is refused by the cap (the run continues 1 share at most).
        let mut r2 = rig_with("state-continue2", "", 60, false);
        our_order(&r2.w, "2026-09-18", 1, "buy", "filled");
        r2.w.borrow_mut().pos = 1;
        started(&mut r2).unwrap();
        decide(&mut r2.h, 0, Side::Buy, 1, &inp(T0 + 2000, 700.2, 700.3));
        assert!(posts(&r2).is_empty() && r2.buf.text().contains("position would be 2"));
    }

    #[test]
    fn a_position_that_is_not_ours_refuses_the_start_and_sends_and_cancels_nothing() {
        // (held, our orders as (date, side, status))
        type Case<'a> = (&'a str, i64, Vec<(&'a str, &'a str, &'a str)>);
        let cases: [Case; 5] = [
            ("none of ours", 1, vec![]),
            ("more than step A", 2, vec![("2026-09-18", "buy", "filled"), ("2026-09-21", "buy", "filled")]),
            ("a difference", 1, vec![("2026-09-18", "buy", "filled"), ("2026-09-21", "buy", "filled")]),
            ("a short", -1, vec![("2026-09-21", "sell", "filled")]),
            ("ours never filled", 1, vec![("2026-09-21", "buy", "canceled")]),
        ];
        for (name, held, orders) in cases {
            let mut r = rig_with(&format!("notours-{name}"), "", 60, false);
            for (n, (date, side, status)) in orders.iter().enumerate() {
                our_order(&r.w, date, n + 1, side, status);
            }
            // An open order of ours: it is not cancelled by a refused start.
            our_order(&r.w, "2026-09-21", 9, "buy", "accepted");
            r.w.borrow_mut().pos = held;
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("position not ours: tell the Head of Staff"), "{name}: {e}");
            assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_start_refused"), "{name}");
            r.h.stop(Stop::Kill, &inp(T0 + 1000, 100.0, 100.1), None);
            let (log, w) = (r.log.clone(), r.w.clone());
            drop(r.h);
            assert!(log.borrow().iter().all(|q| q.method == Method::Get), "{name}: only reads: {:?}", log.borrow().iter().filter(|q| q.method != Method::Get).collect::<Vec<_>>());
            assert_eq!(w.borrow().pos, held, "{name}: the position is kept");
            assert_eq!(w.borrow().orders.last().unwrap().status, "accepted", "{name}: nothing is cancelled");
        }
        // G5: a position of ours that a person closed by hand (no prefix) is a difference of the ledger too: refused (before G5 a flat account passed).
        let mut r = rig_with("notours-closed", "", 60, false);
        our_order(&r.w, "2026-09-18", 1, "buy", "filled");
        assert!(started(&mut r).unwrap_err().contains("position not ours"));
        let mut r = rig_with("notours-today-flat", "", 60, false);
        our_order(&r.w, "2026-09-21", 1, "buy", "filled");
        assert!(started(&mut r).unwrap_err().contains("position not ours"));
    }

    #[test]
    fn the_sleeve_peak_comes_from_the_broker_history_and_a_missing_history_refuses() {
        // The largest point is 120000: the equity 100000 is 16.7% below it.
        let mut r = rig_with("peak-stop", "", 60, false);
        r.w.borrow_mut().history = (200, json!({"equity": [110_000.0, 120_000.0, null, 100_000.0]}).to_string());
        assert!(started(&mut r).unwrap_err().contains("sleeve stop"));
        assert!(posts(&r).is_empty());
        // 5% below the peak passes, and the null point is skipped.
        let mut r = rig_with("peak-ok", "", 60, false);
        r.w.borrow_mut().history = (200, json!({"equity": [null, 105_000.0, 100_000.0]}).to_string());
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("sleeve peak 105000.00")), "{lines:?}");
        assert_eq!(std::fs::read_to_string(r.dir.join("peak.json")).unwrap().trim(), "{\"peak_equity\":105000.0}");
        // The history cannot be read: refuse (fail closed).
        for (name, reply) in [("http", (500, "{}".to_string())), ("empty", (200, "{}".to_string())), ("all null", (200, json!({"equity": [null, null]}).to_string())), ("text", (200, "nonsense".to_string())), ("bad point", (200, json!({"equity": [100_000.0, "x"]}).to_string())), ("negative", (200, json!({"equity": [100_000.0, -5.0]}).to_string())), ("only zero", (200, json!({"equity": [0.0, 0.0]}).to_string()))] {
            let mut r = rig_with(&format!("peak-{name}"), "", 60, false);
            r.w.borrow_mut().history = reply;
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("portfolio history"), "{name}: {e}");
            assert!(r.log.borrow().iter().all(|q| q.method == Method::Get), "{name}");
        }
        assert_eq!(parse_history_peak(&json!({"equity": [1.5, 3.0, null, 2.0]})).unwrap(), 3.0);
        // The real reply of a paper account (2026-11-30): zeros before the account had money, then 100000.
        let real = json!({"timestamp": [1, 2, 3, 4], "equity": [0.0, 0.0, 100_000.0, 100_000.0], "profit_loss": [0.0, 0.0, 0.0, 0.0], "base_value": 100_000.0, "timeframe": "1D"});
        assert_eq!(parse_history_peak(&real).unwrap(), 100_000.0);
    }

    #[test]
    fn a_full_page_of_orders_refuses_because_the_list_may_be_cut() {
        let mut r = rig_with("full-page", "", 60, false);
        // A full page with no time: the next page cannot be asked for.
        let page: Vec<Value> = (0..MAX_ORDER_LIST).map(|n| json!({"client_order_id": format!("person-{n}"), "symbol": "SPY", "side": "buy", "status": "filled"})).collect();
        r.w.borrow_mut().all_override = Some(Value::Array(page).to_string());
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("order history") && e.contains("full page"), "{e}");
        // A full page that the next read gives again (the mock ignores `after`): no new order, so the history is not known.
        let mut r = rig_with("full-page-2", "", 60, false);
        let page: Vec<Value> = (0..MAX_ORDER_LIST).map(|n| json!({"id": format!("p{n}"), "client_order_id": format!("person-{n}"), "symbol": "SPY", "side": "buy", "status": "canceled", "submitted_at": "2026-09-18T14:00:00Z"})).collect();
        r.w.borrow_mut().all_override = Some(Value::Array(page).to_string());
        assert!(started(&mut r).unwrap_err().contains("brought no new order"));
    }

    // ---- two processes at the same time

    #[test]
    fn an_order_of_another_process_between_the_start_and_the_send_stops_the_run_and_is_not_adopted() {
        // (an open order, or an order of ours today that this process did not send) appears after the start.
        for (name, status) in [("open", "accepted"), ("filled", "filled")] {
            let mut r = rig(&format!("twoproc-{name}"));
            // The second process read the same counter and sent ...-0001 first.
            r.w.borrow_mut().orders.push(Ord1 { id: "other-1".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: status.into() });
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
            assert!(posts(&r).is_empty(), "{name}: no POST");
            let why = r.h.stop_request().unwrap_or_else(|| panic!("{name}: the run was not stopped"));
            assert!(why.contains("another process"), "{name}: {why}");
            assert!(r.h.tracked.iter().all(|t| t.broker_id.is_none()), "{name}: nothing adopted");
            assert!(!r.buf.text().contains("\"kind\":\"paper_intent\""), "{name}: no intent is written for a refused send");
        }
        // The same view as the broker: our own earlier order does not stop the run.
        let mut r = rig("twoproc-same");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        decide(&mut r.h, 1, Side::Sell, 1, &inp(T0 + 2000, 100.2, 100.3));
        assert_eq!(posts(&r).len(), 2);
        assert!(r.h.stop_request().is_none());
        // An order of a person (not our prefix) is not ours: the open one stops the run (it is not ours to adopt), a closed one does not.
        let mut r = rig("twoproc-person");
        r.w.borrow_mut().orders.push(Ord1 { id: "p1".into(), cid: "person-own-order".into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "filled".into() });
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // When the check cannot read the broker, the order is refused (fail closed).
        let mut r = rig("twoproc-unread");
        r.w.borrow_mut().all_override = Some("not a list".into());
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("cannot check the orders of today"));
    }

    #[test]
    fn a_refused_client_id_stops_the_run_and_the_existing_order_is_not_adopted() {
        for code in [422u16, 409] {
            let mut r = rig(&format!("dup-{code}"));
            r.w.borrow_mut().post_override = Some(Ok((code, "{\"message\":\"client_order_id must be unique\"}".into())));
            // An order with this id exists at the broker (it appears when the POST arrives): the lookup must not be used.
            r.w.borrow_mut().on_post.push(Ord1 { id: "o-x".into(), cid: "fa-2026-09-21-demo-SPY-0001".into(), side: "buy".into(), qty: 1, limit: "100.10".into(), status: "accepted".into() });
            decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
            assert_eq!(posts(&r).len(), 1);
            assert!(r.h.stop_request().unwrap().contains("not adopted"), "{code}");
            assert!(r.h.tracked.iter().all(|t| t.broker_id.is_none()));
            assert!(r.log.borrow().iter().all(|q| !q.url.contains("by_client_order_id")), "{code}: no lookup");
        }
    }

    #[test]
    fn the_journal_tee_takes_out_a_key_and_an_account_number_itself() {
        let (inner, out) = (Buf::default(), Buf::default());
        let mut tee = JournalTee::new(Box::new(inner.clone()), Box::new(out.clone()), vec![KEY.into(), SECRET.into()]);
        // A line that arrives in two writes, and a second line in the same write as the end of the first.
        write!(tee, "{{\"a\":\"{KEY}\",\"account_number\":\"{ACCOUNT_NUMBER}\",").unwrap();
        write!(tee, "\"b\":\"{SECRET}\"}}\n{{\"c\":1}}\n").unwrap();
        tee.flush().unwrap();
        let printed = out.text();
        assert_eq!(printed.lines().count(), 2, "{printed}");
        assert!(printed.lines().all(|l| l.starts_with(JOURNAL_PREFIX)));
        for secret in [KEY, SECRET, ACCOUNT_NUMBER] {
            assert!(!printed.contains(secret), "{secret} leaked: {printed}");
        }
        assert!(printed.contains("\"account_number\":\"***\""), "{printed}");
        // The inner journal keeps the line as it was written.
        assert!(inner.text().contains(KEY) && inner.text().contains(ACCOUNT_NUMBER));
    }

    // ---- the kill file on main

    #[test]
    fn the_committed_kill_file_refuses_an_order_and_stops_a_run_at_its_next_input() {
        struct Once;
        impl Strategy for Once {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 + 1000 { vec![Intent { side: Side::Buy, qty: 1, limit: None }] } else { vec![] }
            }
        }
        let mut r = rig_with("kill-main", "", 60, false);
        r.w.borrow_mut().fill = false; // the entry stays open
        started(&mut r).unwrap();
        let kill = r.dir.join("repo").join("trading").join("algo").join("KILL");
        std::fs::create_dir_all(kill.parent().unwrap()).unwrap();
        let (w, log, buf) = (r.w.clone(), r.log.clone(), r.buf.clone());
        let hook = r.h.with_kill_file(kill.clone());
        let cfg = Config { max_pos: 1, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: r.dir.join("STOP"), kill_file: Some(kill.clone()), feed: "test".into() };
        let mut e = Engine::new(cfg, Once, None).with_hook(Box::new(hook));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1000, 100.0, 100.1)), "the entry is sent");
        assert_eq!(log.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        std::fs::write(&kill, "stop").unwrap();
        assert!(!e.on_input(&inp(T0 + 2000, 100.0, 100.1)), "the run stops at its next input");
        let s = e.finish();
        std::fs::remove_file(&kill).unwrap();
        assert_eq!(s.stop.label(), "kill file");
        assert!(log.borrow().iter().any(|q| q.method == Method::Delete && q.url.ends_with("/v2/orders/ord-1")), "our open order is cancelled");
        assert_eq!(log.borrow().iter().filter(|q| q.method == Method::Post).count(), 1, "no new order after the kill file");
        assert_eq!(w.borrow().orders[0].status, "canceled");
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_stop" && v["reason"] == "kill file"));
        // The hook alone refuses an order while the file exists.
        let mut r = rig_with("kill-main-hook", "", 60, false);
        let kill = r.dir.join("KILL");
        started(&mut r).unwrap();
        let (log, buf) = (r.log.clone(), r.buf.clone());
        let mut h = r.h.with_kill_file(kill.clone());
        std::fs::write(&kill, "stop").unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        assert!(log.borrow().iter().all(|q| q.method != Method::Post));
        assert!(buf.text().contains("the kill file") && buf.text().contains("KILL"));
    }

    // ---- the log of the firing on stdout

    #[test]
    fn each_journal_line_is_also_printed_with_the_prefix_and_without_a_key_or_an_account_number() {
        let (w, log, buf, out, dir) = (world(), Rc::new(RefCell::new(vec![])), Buf::default(), Buf::default(), tmp("tee"));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let sink = JournalTee::new(Box::new(buf.clone()), Box::new(out.clone()), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(sink), "", 60);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0 + 1000, 100.0, 100.1));
        // A failed send whose error text holds a key and an account number: it is taken out of the printed line.
        w.borrow_mut().post_override = Some(Ok((403, format!("{{\"message\":\"no\",\"account_number\":\"{ACCOUNT_NUMBER}\",\"key\":\"{KEY}\"}}"))));
        decide(&mut h, 1, Side::Sell, 1, &inp(T0 + 2000, 100.2, 100.3));
        h.stop(Stop::Until, &inp(T0 + 3000, 100.2, 100.3), None);
        h.finish();
        let printed = out.text();
        let lines: Vec<&str> = printed.lines().collect();
        assert!(lines.len() >= 6, "{printed}");
        assert!(lines.iter().all(|l| l.starts_with("JOURNAL {")), "{printed}");
        for kind in ["paper_start", "paper_intent", "paper_order", "paper_error", "paper_stop", "paper_end"] {
            assert!(lines.iter().any(|l| l.contains(&format!("\"kind\":\"{kind}\""))), "{kind} was not printed: {printed}");
        }
        for secret in [ACCOUNT_NUMBER, KEY, SECRET] {
            assert!(!printed.contains(secret), "{secret} leaked to stdout");
        }
        // The same lines as in the journal (without the prefix), and each printed line is valid JSON.
        assert_eq!(lines.len(), buf.text().lines().count());
        for l in &lines {
            serde_json::from_str::<Value>(l.strip_prefix(JOURNAL_PREFIX).unwrap()).unwrap();
        }
        // The simulator lines of the engine (decision, fill, stop) go through the same writer.
        let eout = Buf::default();
        let tee = JournalTee::new(Box::new(Buf::default()), Box::new(eout.clone()), vec![KEY.into()]);
        let cfg = Config { max_pos: 100, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: dir.join("STOP"), kill_file: None, feed: "test".into() };
        struct Buy;
        impl Strategy for Buy {
            fn name(&self) -> &'static str {
                "demo"
            }
            fn params(&self) -> String {
                String::new()
            }
            fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
                if i.read_ms == T0 { vec![Intent { side: Side::Buy, qty: 1, limit: None }] } else { vec![] }
            }
        }
        let mut e = Engine::new(cfg, Buy, Some(Box::new(tee)));
        e.on_input(&inp(T0, 100.0, 100.1));
        e.on_input(&inp(T0 + 1000, 100.0, 100.1));
        e.finish();
        let t = eout.text();
        for kind in ["decision", "fill", "stop"] {
            assert!(t.lines().any(|l| l.starts_with("JOURNAL {") && l.contains(&format!("\"kind\":\"{kind}\""))), "{kind}: {t}");
        }
        assert_eq!(strip_account_numbers("{\"account_number\":\"PA123XYZ\",\"x\":1}"), "{\"account_number\":\"***\",\"x\":1}");
        assert_eq!(strip_account_numbers("no number here"), "no number here");
        assert_eq!(strip_account_numbers("a account_number: null, b"), "a account_number: ***, b");
    }

    // ---- the read-only dry-run state

    #[test]
    fn a_dry_run_reads_the_state_with_get_only_and_prints_a_summary_without_the_account_number() {
        let (w, log) = (world(), Rc::new(RefCell::new(vec![])));
        our_order(&w, "2026-09-21", 1, "buy", "filled");
        our_order(&w, "2026-09-21", 2, "sell", "filled");
        let mut t = GetOnly(Box::new(Mock { log: log.clone(), w: w.clone() }));
        let lines = dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).unwrap();
        let text = lines.join("\n");
        assert!(text.contains("paper: yes, equity 100000.00 USD") && text.contains("SPY position: flat") && text.contains("our orders of today at the broker: 2 (net filled 0, largest counter 2)"), "{text}");
        assert!(text.contains("sleeve peak 100000.00 USD"), "{text}");
        assert!(!text.contains(ACCOUNT_NUMBER));
        assert!(log.borrow().iter().all(|q| q.method == Method::Get && q.url.starts_with(PAPER_HOST)));
        // A position that is not ours is reported, not refused (a dry run).
        w.borrow_mut().pos = 1;
        let text = dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).unwrap().join("\n");
        assert!(text.contains("NOT OURS") && text.contains("position not ours: tell the Head of Staff"), "{text}");
        // The read-only transport refuses a POST and a DELETE before they leave.
        for m in [Method::Post, Method::Delete] {
            let before = log.borrow().len();
            assert!(t.send(m, "https://paper-api.alpaca.markets/v2/orders", Some("{}")).unwrap_err().contains("GET only"));
            assert_eq!(log.borrow().len(), before, "nothing went to the inner transport");
        }
        // A history that cannot be read: the report says so.
        w.borrow_mut().history = (500, "{}".into());
        assert!(dry_state_report(&mut t, "SPY", "demo", T0 / 1000, &[]).is_err());
    }

    // ---- small parts

    #[test]
    fn parsers_and_helpers_fixed_answers() {
        let acct = json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000.5", "cash": "90000"});
        assert_eq!(parse_paper_account(&acct).unwrap(), Account { equity: 100000.5, cash: 90000.0, last_equity: None });
        let with_base = json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000", "cash": "90000", "last_equity": "102100"});
        let a = parse_paper_account(&with_base).unwrap();
        assert_eq!(a.last_equity, Some(102100.0));
        assert!(account_loss_stop(&a).unwrap().contains("account daily loss stop"), "2,100 USD is over 2% of 20% of 102,100 (408.40)");
        assert!(account_loss_stop(&Account { last_equity: Some(100_400.0), ..a.clone() }).is_none(), "400 USD is below 2% of 20% of 100,400 (401.60)");
        assert!(parse_paper_account(&json!({"status": "ACTIVE", "equity": "1", "cash": "1"})).is_err(), "no block flags");
        assert!(parse_paper_account(&json!({"status": "ACTIVE", "trading_blocked": true, "account_blocked": false, "equity": "1", "cash": "1"})).is_err());
        let pos = json!([{"symbol": "SPY", "qty": "2", "market_value": "1400"}, {"symbol": "QQQ", "qty": "-1", "market_value": "-500"}]);
        assert_eq!(parse_positions(&pos, "SPY").unwrap(), (2, 1900.0));
        assert!(parse_positions(&json!({"x": 1}), "SPY").is_err());
        let bars: Vec<(f64, f64)> = (0..25).map(|i| (100.0 + i as f64, 1000.0)).collect();
        // The last 20 closes are 105..=124: mean 114.5, times 1000.
        assert!((adv_dollars(&bars).unwrap() - 114_500.0).abs() < 1e-6);
        assert!(adv_dollars(&bars[..19]).is_err());
        assert!(!host_name().is_empty());
        assert_eq!(cents(100.104), 100.1);
    }

    // ================================================================ step B: one long SPY call (fixtures made by hand, no real quote)

    /// T0 is Monday 2026-09-21 10:13:20 New York. 21 days later is Monday 2026-10-12; its last trading day before the expiry is Friday 2026-10-09.
    const OSYM: &str = "SPY261012C00700000";
    const OTHER_SYM: &str = "SPY261016C00705000";

    fn contract(sym: &str, oi: Option<f64>) -> crate::market::alpaca::ContractInfo {
        let o = option::parse_occ(sym).unwrap();
        crate::market::alpaca::ContractInfo { symbol: sym.into(), expiry: o.expiry, call: o.call, strike: o.strike, open_interest: oi }
    }

    fn quote(sym: &str, bid: Option<f64>, ask: Option<f64>, age: i64) -> crate::market::alpaca::ChainItem {
        crate::market::alpaca::ChainItem { symbol: sym.into(), bid, ask, quote_t: Some(T0 / 1000 - age), ..Default::default() }
    }

    #[derive(Default)]
    struct FixtureFeed {
        contracts: Vec<crate::market::alpaca::ContractInfo>,
        quotes: Rc<RefCell<Vec<crate::market::alpaca::ChainItem>>>,
        reads: Rc<RefCell<usize>>,
        /// A test sets it: each read of quotes fails.
        fail_quotes: Rc<std::cell::Cell<bool>>,
        /// The strike range of each request of the contract list, and the number of symbols of each request of snapshots.
        ranges: Rc<RefCell<Vec<(f64, f64)>>>,
        quote_reqs: Rc<RefCell<Vec<usize>>>,
    }

    impl OptionFeed for FixtureFeed {
        fn contracts(&mut self, _u: &str, _from: &str, _to: &str, a: f64, b: f64) -> Result<Vec<crate::market::alpaca::ContractInfo>, String> {
            *self.reads.borrow_mut() += 1;
            self.ranges.borrow_mut().push((a, b));
            Ok(self.contracts.clone())
        }
        fn quotes(&mut self, symbols: &[String]) -> Result<Vec<crate::market::alpaca::ChainItem>, String> {
            *self.reads.borrow_mut() += 1;
            self.quote_reqs.borrow_mut().push(symbols.len());
            if self.fail_quotes.get() {
                return Err("the feed is down".into());
            }
            Ok(self.quotes.borrow().iter().filter(|q| symbols.contains(&q.symbol)).cloned().collect())
        }
    }

    fn base_contracts() -> Vec<crate::market::alpaca::ContractInfo> {
        // From 2026-09-21: 261002 is 11 days, 261012 is 21 days, 261023 is 32 days, 261106 is 46 days (outside).
        let mut v = vec![];
        for e in ["261002", "261012", "261023", "261106"] {
            for k in [699_000, 700_000, 701_000] {
                v.push(contract(&format!("SPY{e}C{k:08}"), Some(900.0)));
            }
            v.push(contract(&format!("SPY{e}P00700000"), Some(900.0)));
        }
        v
    }

    struct OOrd {
        id: String,
        cid: String,
        symbol: String,
        side: String,
        qty: i64,
        limit: String,
        status: String,
        avg: Option<String>,
    }

    struct OWorld {
        pos: i64,
        avg_entry: f64,
        extra_positions: Vec<(String, i64)>,
        cash: f64,
        equity: f64,
        orders: Vec<OOrd>,
        notices: Vec<Value>,
        reply_symbol: Option<&'static str>,
        /// The days of `GET /v2/calendar`: `(date, close)`. `None`: the call fails (HTTP 500).
        calendar: Option<Vec<(String, String)>>,
        /// A new order stays open (`accepted`) until a test fills it.
        hold: bool,
        /// A PATCH times out: `Some(true)` after the broker made the replacement, `Some(false)` before.
        patch_timeout: Option<bool>,
        /// A POST with this client id loses a race: another process sent a sell with this id a moment before, so the broker keeps that order and
        /// refuses this one (HTTP `race_status`: 422, or 409).
        race_cid: Option<String>,
        race_status: u16,
        /// The `submitted_at` of each order of the mock (a takeover test sets a fresh time so the 5-minute reprice rule is tested).
        submitted_at: String,
        markers: super::marker_mock::Markers,
    }

    /// The weekdays from 2026-09-01 to 2027-03-31 with the close 16:00 and no holiday (an invented calendar for the fixtures).
    fn plain_calendar() -> Vec<(String, String)> {
        let (a, b) = (crate::trading::calendar::parse_iso("2026-09-01").unwrap(), crate::trading::calendar::parse_iso("2027-03-31").unwrap());
        (a..=b).filter(|d| crate::trading::calendar::weekday(*d) < 5).map(|d| (crate::trading::calendar::iso(d), "16:00".to_string())).collect()
    }

    fn oorder_json(o: &OOrd, w: &OWorld) -> String {
        let filled = o.status == "filled";
        json!({"id": o.id, "client_order_id": o.cid, "status": o.status, "symbol": w.reply_symbol.unwrap_or(&o.symbol), "asset_class": "us_option", "position_intent": if o.side == "buy" { "buy_to_open" } else { "sell_to_close" },
               "side": o.side, "qty": o.qty.to_string(), "type": "limit", "time_in_force": "day", "limit_price": o.limit,
               "filled_qty": if filled { o.qty.to_string() } else { "0".into() }, "filled_avg_price": if filled { json!(o.avg.clone().unwrap_or(o.limit.clone())) } else { Value::Null }, "submitted_at": w.submitted_at, "account_number": ACCOUNT_NUMBER})
        .to_string()
    }

    struct OMock {
        log: Rc<RefCell<Vec<Req>>>,
        w: Rc<RefCell<OWorld>>,
    }

    impl Transport for OMock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
            self.log.borrow_mut().push(Req { method, url: url.to_string(), body: body.map(String::from) });
            let mut w = self.w.borrow_mut();
            let path = url.strip_prefix(PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            if let Some(r) = w.markers.reply(method, &path, body) {
                return Ok(r);
            }
            let ok = |b: String| Ok(Reply { status: 200, body: b });
            match (method, path.as_str()) {
                (Method::Get, "/v2/account") => ok(json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": w.equity.to_string(), "cash": w.cash.to_string(), "last_equity": w.equity.to_string(), "account_number": ACCOUNT_NUMBER}).to_string()),
                (Method::Get, "/v2/positions") => {
                    let mut list = vec![];
                    if w.pos != 0 {
                        list.push(json!({"symbol": OSYM, "asset_class": "us_option", "qty": w.pos.to_string(), "market_value": (w.pos as f64 * w.avg_entry * 100.0).to_string(), "avg_entry_price": w.avg_entry.to_string(), "lastday_price": "9.50"}));
                    }
                    for (s, q) in &w.extra_positions {
                        if option::parse_occ(s).is_some() {
                            list.push(json!({"symbol": s, "asset_class": "us_option", "qty": q.to_string(), "market_value": "500", "avg_entry_price": "5"}));
                        } else {
                            list.push(json!({"symbol": s, "asset_class": "us_equity", "qty": q.to_string(), "market_value": (*q as f64 * 700.0).to_string(), "avg_entry_price": "700", "lastday_price": "699"}));
                        }
                    }
                    ok(Value::Array(list).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => ok(json!({"timestamp": [1, 2], "equity": [99_000.0, 100_000.0]}).to_string()),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => {
                    // Only the activity types that the request asks for.
                    let types = p.split("activity_types=").nth(1).and_then(|r| r.split('&').next()).unwrap_or("").to_string();
                    ok(Value::Array(w.notices.iter().filter(|n| types.split(',').any(|t| n["activity_type"] == t)).cloned().collect()).to_string())
                }
                (Method::Get, p) if p.starts_with("/v2/calendar") => {
                    let param = |k: &str| p.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
                    let (start, end) = (param("start"), param("end"));
                    match &w.calendar {
                        Some(days) => ok(Value::Array(days.iter().filter(|(d, _)| *d >= start && *d <= end).map(|(d, c)| json!({"date": d, "open": "09:30", "close": c, "session_open": "0930", "session_close": "1600"})).collect()).to_string()),
                        None => Ok(Reply { status: 500, body: "{\"message\":\"calendar down\"}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(Value::Array(w.orders.iter().map(|o| serde_json::from_str(&oorder_json(o, &w)).unwrap()).collect()).to_string()),
                (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(w.orders.iter().filter(|o| o.status == "accepted").map(|o| serde_json::from_str(&oorder_json(o, &w)).unwrap()).collect()).to_string()),
                (Method::Post, "/v2/orders") => {
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    if let Some(rc) = w.race_cid.clone().filter(|rc| Some(rc.as_str()) == b["client_order_id"].as_str()) {
                        let n = w.orders.len() + 1;
                        let other = OOrd { id: format!("ord-{n}"), cid: rc, symbol: b["symbol"].as_str().unwrap().into(), side: "sell".into(), qty: 1, limit: b["limit_price"].as_str().unwrap().into(), status: "accepted".into(), avg: None };
                        w.orders.push(other);
                        return Ok(Reply { status: w.race_status, body: "{\"code\":40010001,\"message\":\"client_order_id must be unique\"}".into() });
                    }
                    // The broker refuses a client id that it knows (HTTP 422): two processes that make the same id cannot both send it.
                    if w.orders.iter().any(|o| Some(o.cid.as_str()) == b["client_order_id"].as_str()) {
                        return Ok(Reply { status: 422, body: "{\"code\":40010001,\"message\":\"client_order_id must be unique\"}".into() });
                    }
                    let (qty, side) = (b["qty"].as_str().unwrap().parse::<i64>().unwrap(), b["side"].as_str().unwrap().to_string());
                    let hold = w.hold;
                    let o = OOrd { id: format!("ord-{}", w.orders.len() + 1), cid: b["client_order_id"].as_str().unwrap().into(), symbol: b["symbol"].as_str().unwrap().into(), side: side.clone(), qty, limit: b["limit_price"].as_str().unwrap().into(), status: if hold { "accepted".into() } else { "filled".into() }, avg: None };
                    if !hold {
                        let sign = if side == "buy" { 1 } else { -1 };
                        let limit: f64 = o.limit.parse().unwrap();
                        if option::parse_occ(&o.symbol).is_some() {
                            w.avg_entry = if side == "buy" { limit } else { w.avg_entry };
                            w.pos += sign * qty;
                            w.cash -= sign as f64 * qty as f64 * limit * 100.0;
                        } else {
                            // A stock order (the sleeve spy-a on the same account as spy-opt-b).
                            w.cash -= sign as f64 * qty as f64 * limit;
                            match w.extra_positions.iter_mut().find(|(s, _)| *s == o.symbol) {
                                Some(p) => p.1 += sign * qty,
                                None => w.extra_positions.push((o.symbol.clone(), sign * qty)),
                            }
                            w.extra_positions.retain(|p| p.1 != 0);
                        }
                    }
                    let out = oorder_json(&o, &w);
                    w.orders.push(o);
                    ok(out)
                }
                (Method::Get, p) if p.starts_with("/v2/orders/") => {
                    let id = p.trim_start_matches("/v2/orders/");
                    match w.orders.iter().find(|o| o.id == id) {
                        Some(o) => ok(oorder_json(o, &w)),
                        None => Ok(Reply { status: 404, body: "{}".into() }),
                    }
                }
                (Method::Get, p) if p.starts_with("/v2/orders:by_client_order_id") => {
                    let cid = p.split("client_order_id=").nth(1).unwrap_or("").to_string();
                    match w.orders.iter().find(|o| o.cid == cid) {
                        Some(o) => ok(oorder_json(o, &w)),
                        None => Ok(Reply { status: 404, body: "{\"message\":\"order not found\"}".into() }),
                    }
                }
                (Method::Patch, _) if w.patch_timeout == Some(false) => Err("operation timed out".into()),
                (Method::Patch, p) if p.starts_with("/v2/orders/") => {
                    // A replacement: the old order is `replaced`, a new one (a new id, the new client id and limit) works on.
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    let b: Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
                    let n = w.orders.len() + 1;
                    let Some(old) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") else { return Ok(Reply { status: 422, body: "{}".into() }) };
                    old.status = "replaced".into();
                    let o = OOrd { id: format!("ord-{n}"), cid: b["client_order_id"].as_str().unwrap().into(), symbol: old.symbol.clone(), side: old.side.clone(), qty: old.qty, limit: b["limit_price"].as_str().unwrap().into(), status: "accepted".into(), avg: None };
                    let out = oorder_json(&o, &w);
                    w.orders.push(o);
                    if w.patch_timeout == Some(true) {
                        return Err("operation timed out".into());
                    }
                    ok(out)
                }
                (Method::Delete, p) => {
                    let id = p.trim_start_matches("/v2/orders/").to_string();
                    if let Some(o) = w.orders.iter_mut().find(|o| o.id == id && o.status == "accepted") {
                        o.status = "canceled".into();
                    }
                    Ok(Reply { status: 204, body: String::new() })
                }
                _ => Ok(Reply { status: 404, body: format!("no route {path}") }),
            }
        }
    }

    struct ORig {
        h: PaperHook,
        buf: Buf,
        log: Rc<RefCell<Vec<Req>>>,
        w: Rc<RefCell<OWorld>>,
        quotes: Rc<RefCell<Vec<crate::market::alpaca::ChainItem>>>,
        dir: PathBuf,
        /// The clock of the option reads (UTC seconds): the time at which a snapshot read returns.
        clock: Rc<std::cell::Cell<i64>>,
        fail_quotes: Rc<std::cell::Cell<bool>>,
        ranges: Rc<RefCell<Vec<(f64, f64)>>>,
        quote_reqs: Rc<RefCell<Vec<usize>>>,
    }

    fn oworld() -> Rc<RefCell<OWorld>> {
        Rc::new(RefCell::new(OWorld { pos: 0, avg_entry: 0.0, extra_positions: vec![], cash: 100_000.0, equity: 1_000_000.0, orders: vec![], notices: vec![], reply_symbol: None, calendar: Some(plain_calendar()), hold: false, patch_timeout: None, race_cid: None, race_status: 422, submitted_at: "2026-09-21T14:13:20Z".into(), markers: Default::default() }))
    }

    fn orig_with(name: &str, contracts: Vec<crate::market::alpaca::ContractInfo>, quotes: Vec<crate::market::alpaca::ChainItem>, w: Rc<RefCell<OWorld>>, start: bool) -> (ORig, Result<Vec<String>, String>) {
        orig_build(name, contracts, quotes, w, start, false, T0)
    }

    /// The same, for a close-only run when `close_only`, started at `start_ms`.
    fn orig_build(name: &str, contracts: Vec<crate::market::alpaca::ContractInfo>, quotes: Vec<crate::market::alpaca::ChainItem>, w: Rc<RefCell<OWorld>>, start: bool, close_only: bool, start_ms: i64) -> (ORig, Result<Vec<String>, String>) {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let quotes = Rc::new(RefCell::new(quotes));
        let reads = Rc::new(RefCell::new(0));
        let (clock, fail_quotes) = (Rc::new(std::cell::Cell::new(T0 / 1000)), Rc::new(std::cell::Cell::new(false)));
        let c = clock.clone();
        let (ranges, quote_reqs) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
        let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 600)
            .with_sleeve(SLEEVE_OPTION)
            .with_options(Box::new(FixtureFeed { contracts, quotes: quotes.clone(), reads: reads.clone(), fail_quotes: fail_quotes.clone(), ranges: ranges.clone(), quote_reqs: quote_reqs.clone() }))
            .with_task_end(Some("2026-12-31".into()))
            .with_clock(Box::new(move || c.get()));
        if close_only {
            h = h.with_close_only();
        }
        clock.set(start_ms / 1000);
        let started = if start { h.start(start_ms, Ok(2.0e9), &dir.join("peak.json")) } else { Ok(vec![]) };
        (ORig { h, buf, log, w, quotes, dir, clock, fail_quotes, ranges, quote_reqs }, started)
    }

    fn orig(name: &str) -> ORig {
        let (r, s) = orig_with(name, base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        r
    }

    fn oposts(r: &ORig) -> Vec<Req> {
        r.log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect()
    }

    fn spy(ms: i64) -> Input {
        inp(ms, 700.0, 700.1)
    }

    fn refusal_text(r: &ORig) -> String {
        r.buf.lines().iter().filter(|v| v["kind"] == "paper_refused").map(|v| v["reasons"].to_string()).collect::<Vec<_>>().join(" | ")
    }

    // ---- the entry and the contract

    #[test]
    fn step_b_buys_one_call_nearest_21_days_at_the_money_with_a_limit_at_the_ask() {
        let mut r = orig("b-entry");
        decide(&mut r.h, 0, Side::Buy, 50, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        // 21 days after 2026-09-21 is 2026-10-12; the strike nearest to the SPY mid 700.05 is 700.
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["qty"].as_str().unwrap(), b["type"].as_str().unwrap(), b["time_in_force"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), (OSYM, "buy", "1", "limit", "day", "10.40"));
        assert!(b["client_order_id"].as_str().unwrap().contains("-demo-SPYOPT-"), "{b}");
        assert!(b.get("legs").is_none() && b.get("order_class").is_none(), "no multi-leg order");
        assert!(r.log.borrow().iter().all(|q| !q.url.contains("exercise")), "the program never exercises");
        let l = r.buf.lines();
        let c = l.iter().find(|v| v["kind"] == "paper_contract").unwrap();
        assert_eq!((c["price_source"].as_str().unwrap(), c["open_interest"].as_f64().unwrap(), c["open_interest_source"].as_str().unwrap().starts_with("the contract list")), ("indicative", 900.0, true));
        // The day P&L marks the long call at its bid (control 6 e): -1040 USD paid, bid 10.00 x 100 = 1000 USD.
        let i = spy(T0 + 5000);
        r.h.poll(&i);
        assert!((r.h.day_pnl() - (-40.0)).abs() < 1e-6, "{}", r.h.day_pnl());
    }

    #[test]
    fn the_expiry_choice_and_the_window_of_control_6_d() {
        // No contract at 21 days: the nearest inside 7 to 45 wins (11 days is 10 away, 32 days is 11 away).
        let no21: Vec<_> = base_contracts().into_iter().filter(|c| !c.symbol.starts_with("SPY261012")).collect();
        let (mut r, s) = orig_with("b-no21", no21, vec![quote("SPY261002C00700000", Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("SPY261002C00700000"));
        // Only 5 days and 46 days: refused, no request for an order.
        let far: Vec<_> = vec![contract("SPY260926C00700000", Some(900.0)), contract("SPY261106C00700000", Some(900.0))];
        let (mut r, s) = orig_with("b-far", far, vec![], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("7 to 45"), "{}", refusal_text(&r));
    }

    // ---- control 6 a

    #[test]
    fn control_6_a_one_long_call_only_one_position_no_put_no_short_no_second_contract() {
        let f = Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), position_qty: Some(0), adv: Some(1e9), budget_left: 50, option_positions: Some(0), ..Facts::default() };
        let buy = |sym: &str, q: i64| OrderReq { instrument: Instrument::Option, symbol: sym.into(), side: Side::Buy, qty: q, limit: 10.0 };
        assert!(check_order(&buy(OSYM, 1), &f, true).0.is_empty());
        for (sym, word) in [("SPY261012P00700000", "not a call"), ("SPXW261012C07000000", "not a call"), ("QQQ261012C00500000", "not a call"), ("SPY", "not a call"), ("SPY1261012C00700000", "not a call")] {
            assert!(check_order(&buy(sym, 1), &f, true).0.iter().any(|m| m.contains(word)), "{sym}");
        }
        assert!(check_order(&buy(OSYM, 2), &f, true).0.iter().any(|m| m.contains("outside 1..=1")));
        // A second option position (any contract) refuses; the count must be known.
        assert!(check_order(&buy(OSYM, 1), &Facts { option_positions: Some(1), ..f.clone() }, true).0.iter().any(|m| m.contains("at most one")));
        assert!(check_order(&buy(OSYM, 1), &Facts { option_positions: None, ..f.clone() }, true).0.iter().any(|m| m.contains("number of option positions is not known")));
        // No short leg: a sell with no position is refused, and so is a sell of 2.
        let sell = OrderReq { side: Side::Sell, ..buy(OSYM, 1) };
        assert!(check_order(&sell, &Facts { position_qty: Some(0), ..f.clone() }, true).0.iter().any(|m| m.contains("negative")));
        assert!(check_order(&sell, &Facts { position_qty: Some(1), ..f.clone() }, true).0.is_empty());
        // Through the hook: an account that holds another option position refuses the entry and sends nothing.
        let w = oworld();
        w.borrow_mut().extra_positions.push((OTHER_SYM.into(), 1));
        let (mut r, s) = orig_with("b-6a-hook", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        assert!(s.unwrap_err().contains("position not ours"), "the start refuses a position that no order of ours made");
        r.h.stop(Stop::Until, &spy(T0), None);
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn a_second_entry_while_a_position_is_open_is_refused_through_the_hook() {
        let mut r = orig("b-6a-second");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 10_000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("would be 2") || refusal_text(&r).contains("at most one"), "{}", refusal_text(&r));
    }

    // ---- control 6 b

    #[test]
    fn control_6_b_the_max_loss_is_the_debit_times_100_and_must_be_inside_the_cap_and_the_cash() {
        let f = Facts { capital: Some(100_000.0), cash: Some(100_000.0), sleeve_cash: Some(100_000.0), gross: Some(0.0), account_gross: Some(0.0), account_equity: Some(1e6), position_qty: Some(0), adv: Some(1e9), budget_left: 50, option_positions: Some(0), ..Facts::default() };
        let buy = |limit: f64| OrderReq { instrument: Instrument::Option, symbol: OSYM.into(), side: Side::Buy, qty: 1, limit };
        // 5% of 100,000 is 5,000 USD: a debit of 50.00 is 5,000 (allowed), 50.01 is over.
        assert!(check_order(&buy(50.0), &f, true).0.is_empty());
        assert!(check_order(&buy(50.01), &f, true).0.iter().any(|m| m.contains("one order") && m.contains("5001.00")));
        // The cash, not the buying power: 1,000 USD of cash refuses a debit of 10.40 (1,040 USD).
        let no = check_order(&buy(10.4), &Facts { cash: Some(1_000.0), ..f.clone() }, true).0;
        assert!(no.iter().any(|m| m.contains("no margin") && m.contains("1040.00")), "{no:?}");
        assert!(check_order(&buy(10.4), &Facts { cash: Some(1_040.0), ..f.clone() }, true).0.is_empty());
        assert!(check_order(&buy(10.4), &Facts { cash: None, ..f.clone() }, true).0.iter().any(|m| m.contains("cash is not known")));
        // The gross exposure counts the debit x 100.
        assert!(check_order(&buy(10.4), &Facts { gross: Some(99_000.0), ..f.clone() }, true).0.iter().any(|m| m.contains("gross exposure")));
        // The 10% position limit uses the debit x 100 too: sleeve 8,000 USD, debit 1,040 USD is 13% (the order cap fires as well).
        assert!(check_order(&buy(10.4), &Facts { capital: Some(8_000.0), ..f.clone() }, true).0.iter().any(|m| m.contains("one position at entry")));
        // The debit is not known (no ask): refused by the quote check, and no order goes out.
        let (mut r, s) = orig_with("b-6b-noask", base_contracts(), vec![quote(OSYM, Some(10.0), None, 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("no ask"), "{}", refusal_text(&r));
        // Through the hook: a cash of 1,000 USD refuses the entry.
        let w = oworld();
        w.borrow_mut().cash = 1_000.0;
        let (mut r, s) = orig_with("b-6b-cash", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("no margin"), "{}", refusal_text(&r));
    }

    // ---- control 6 c

    #[test]
    fn control_6_c_each_quote_refusal_sends_nothing_and_says_why() {
        let mut cases: Vec<(&str, Vec<crate::market::alpaca::ChainItem>, Option<f64>, &str)> = vec![
            ("missing", vec![], Some(900.0), "missing"),
            ("crossed", vec![quote(OSYM, Some(10.5), Some(10.4), 2)], Some(900.0), "crossed"),
            ("stale", vec![quote(OSYM, Some(10.0), Some(10.4), 16)], Some(900.0), "16 s old"),
            ("wide", vec![quote(OSYM, Some(9.0), Some(11.0), 2)], Some(900.0), "spread"),
            ("low-oi", vec![quote(OSYM, Some(10.0), Some(10.4), 2)], Some(499.0), "below 500"),
            ("no-oi", vec![quote(OSYM, Some(10.0), Some(10.4), 2)], None, "not known"),
        ];
        for (name, quotes, oi, word) in cases.drain(..) {
            let mut contracts = base_contracts();
            for c in contracts.iter_mut() {
                c.open_interest = oi;
            }
            let (mut r, s) = orig_with(&format!("b-6c-{name}"), contracts, quotes, oworld(), true);
            s.unwrap();
            decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
            assert!(oposts(&r).is_empty(), "{name}: an order was sent");
            assert!(refusal_text(&r).contains(word), "{name}: {}", refusal_text(&r));
        }
        // The limit is never above the ask: an ask of 10.409 gives 10.40.
        let (mut r, s) = orig_with("b-6c-limit", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.409), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("\"limit_price\":\"10.40\""));
        // An open interest on the snapshot is used before the contract list.
        let mut with_oi = quote(OSYM, Some(10.0), Some(10.4), 2);
        with_oi.open_interest = Some(777.0);
        let (mut r, s) = orig_with("b-6c-snap-oi", base_contracts(), vec![with_oi], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(r.buf.lines().iter().find(|v| v["kind"] == "paper_contract").unwrap()["open_interest"], 777.0);
    }

    // ---- the close and control 6 e

    #[test]
    fn the_sell_rule_closes_the_call_with_a_limit_at_the_bid_and_a_wrong_reply_symbol_stops_the_run() {
        let mut r = orig("b-close");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // A bid of 11.00 on the tick: the limit is the bid. A bid between two ticks (11.003) is rounded UP, never below the bid.
        *r.quotes.borrow_mut() = vec![quote(OSYM, Some(11.0), Some(11.6), 1)];
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        let p = oposts(&r);
        assert_eq!(p.len(), 2);
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap()), (OSYM, "sell", "11.00", "day"));
        let mut r5 = orig("b-close-off-tick");
        decide(&mut r5.h, 0, Side::Buy, 1, &spy(T0));
        *r5.quotes.borrow_mut() = vec![quote(OSYM, Some(11.003), Some(11.6), 1)];
        decide(&mut r5.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        assert!(oposts(&r5)[1].body.as_deref().unwrap().contains("\"limit_price\":\"11.01\""), "{:?}", oposts(&r5)[1].body);
        assert_eq!(r.w.borrow().pos, 0);
        // A close with no bid sends nothing (a person closes it).
        let mut r2 = orig("b-close-nobid");
        decide(&mut r2.h, 0, Side::Buy, 1, &spy(T0));
        *r2.quotes.borrow_mut() = vec![quote(OSYM, None, Some(11.6), 1)];
        decide(&mut r2.h, 1, Side::Sell, 1, &spy(T0 + 60_000));
        assert_eq!(oposts(&r2).len(), 1);
        assert!(refusal_text(&r2).contains("no bid"), "{}", refusal_text(&r2));
        // A sell with no position of ours is refused as a short.
        let mut r3 = orig("b-close-flat");
        decide(&mut r3.h, 0, Side::Sell, 1, &spy(T0));
        assert!(oposts(&r3).is_empty() && refusal_text(&r3).contains("no option contract"), "{}", refusal_text(&r3));
        // The reply check compares the option symbol.
        let mut r4 = orig("b-reply-symbol");
        r4.w.borrow_mut().reply_symbol = Some(OTHER_SYM);
        decide(&mut r4.h, 0, Side::Buy, 1, &spy(T0));
        assert!(r4.h.stop_request().unwrap().contains("symbol"), "{:?}", r4.h.stop_request());
    }

    /// UTC milliseconds of a New York time on a date of the fixtures (daylight time until 2026-11-01, UTC-4).
    fn ny_ms(date: &str, hh: i64, mm: i64) -> i64 {
        (crate::trading::calendar::parse_iso(date).unwrap() as i64 * 86_400 + (hh + 4) * 3600 + mm * 60) * 1000
    }

    #[test]
    fn control_6_e_the_alert_starts_at_the_first_loop_of_the_last_two_trading_days_and_repeats_in_each_loop() {
        let mut r = orig("b-6e-alert");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // The expiry is Monday 2026-10-12: the last trading day before it is Friday 10-09, and the one before is Thursday 10-08. The task ends at 11:55,
        // so the line must be there before noon: from the first loop of 10-08, whatever the time.
        r.h.poll(&spy(ny_ms("2026-10-07", 15, 59)));
        assert!(r.buf.lines().iter().all(|v| v["kind"] != "paper_alert"), "no alert before the last two trading days");
        for k in 0..3 {
            r.h.poll(&spy(ny_ms("2026-10-08", 9, 31) + k * 5_000));
        }
        let alerts: Vec<Value> = r.buf.lines().into_iter().filter(|v| v["kind"] == "paper_alert").collect();
        assert_eq!(alerts.len(), 3, "one ALERT line in each loop");
        let a0 = alerts[0]["alert"].as_str().unwrap();
        assert!(a0.starts_with("ALERT:") && a0.contains("never exercises") && a0.contains("before 15:00 New York on 2026-10-09") && !a0.contains("PAST"), "{a0}");
        r.h.poll(&spy(ny_ms("2026-10-09", 9, 31)));
        assert_eq!(r.buf.lines().iter().filter(|v| v["kind"] == "paper_alert").count(), 4, "and on the last day, before noon");
        r.h.poll(&spy(ny_ms("2026-10-09", 15, 1)));
        let last = r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_alert").unwrap();
        assert!(last["alert"].as_str().unwrap().contains("PAST"), "{last}");
    }

    #[test]
    fn control_6_e_a_holiday_moves_the_alert_and_an_early_close_moves_the_deadline() {
        // The calendar of the fixture: 2026-12-25 is a holiday and 2026-12-24 closes at 13:00. A contract that expires on Monday 2026-12-28 has the last
        // trading day 2026-12-24 (not 12-25, which the weekday rule would give), and the person closes before 12:00 that day (one hour before the close).
        let sym = "SPY261228C00700000";
        let mut cal = plain_calendar();
        cal.retain(|(d, _)| d != "2026-12-25");
        cal.iter_mut().for_each(|(d, c)| {
            if d == "2026-12-24" {
                *c = "13:00".into();
            }
        });
        let w = oworld();
        w.borrow_mut().calendar = Some(cal);
        let contracts = vec![contract(sym, Some(900.0)), contract("SPY261228C00699000", Some(900.0))];
        let (mut r, s) = orig_with("b-6e-holiday", contracts, vec![quote(sym, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        // The position is bought on 2026-12-08, 20 days before the expiry. In December New York is on standard time (UTC-5): one hour more than `ny_ms`.
        let std_ms = |date: &str, hh: i64, mm: i64| ny_ms(date, hh, mm) + 3600 * 1000;
        let day = std_ms("2026-12-08", 10, 0);
        r.clock.set(day / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(day / 1000 - 2);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(day, 700.0, 700.1));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        r.h.poll(&inp(std_ms("2026-12-22", 10, 0), 700.0, 700.1));
        assert!(r.buf.lines().iter().all(|v| v["kind"] != "paper_alert"), "12-22 is three trading days before the expiry");
        r.h.poll(&inp(std_ms("2026-12-23", 9, 31), 700.0, 700.1));
        let a = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_alert").expect("the first loop of the second-to-last trading day (12-23)");
        assert!(a["alert"].as_str().unwrap().contains("before 12:00 New York on 2026-12-24"), "{a}");
        r.h.poll(&inp(std_ms("2026-12-24", 13, 1), 700.0, 700.1));
        assert!(r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_alert").unwrap()["alert"].as_str().unwrap().contains("PAST"));
    }

    #[test]
    fn control_6_e_a_position_that_no_order_of_ours_made_and_a_notice_are_stops() {
        let mut r = orig("b-6e-unknown");
        r.w.borrow_mut().extra_positions.push((OTHER_SYM.into(), 1));
        r.h.poll(&spy(T0 + 11_000));
        assert!(r.h.stop_request().unwrap().contains("no order of ours made"), "{:?}", r.h.stop_request());
        // A notice: refused at the start, and a stop in the run.
        let w = oworld();
        w.borrow_mut().notices.push(json!({"activity_type": "OPASN", "date": "2026-09-20", "symbol": OTHER_SYM, "qty": "1"}));
        let (_, s) = orig_with("b-6e-notice-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("exercise or assignment"), "start");
        let mut r = orig("b-6e-notice-run");
        r.w.borrow_mut().notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-21", "symbol": OTHER_SYM, "qty": "1"}));
        r.h.poll(&spy(T0 + 301_000));
        assert!(r.h.stop_request().unwrap().contains("exercise or assignment"), "{:?}", r.h.stop_request());
        // An expiry (OPEXP) is a notice too: at the start and in the run (the read asks for it; the mock gives only the types that are asked for).
        let w = oworld();
        w.borrow_mut().notices.push(json!({"activity_type": "OPEXP", "date": "2026-09-20", "symbol": OTHER_SYM, "qty": "1"}));
        let (_, s) = orig_with("b-6e-opexp-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("expiry, exercise or assignment"), "start");
        let mut r = orig("b-6e-opexp-run");
        r.w.borrow_mut().notices.push(json!({"activity_type": "OPEXP", "date": "2026-09-21", "symbol": OTHER_SYM, "qty": "1"}));
        r.h.poll(&spy(T0 + 301_000));
        assert!(r.h.stop_request().is_some_and(|s| s.contains("expiry, exercise or assignment")), "{:?}", r.h.stop_request());
    }

    #[test]
    fn control_6_e_the_daily_stop_marks_a_long_option_at_its_bid_and_at_zero_with_no_bid() {
        // Debit 25.00 x 100 = 2,500 USD (inside the 5% cap). Bid 24.00 marks it at 2,400: P&L -100. With no bid the mark is zero: -2,500, below -2,000.
        let w = oworld();
        let (mut r, s) = orig_with("b-6e-mark", base_contracts(), vec![quote(OSYM, Some(24.0), Some(25.0), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 5_000));
        assert!((r.h.day_pnl() + 100.0).abs() < 1e-6 && r.h.stop_request().is_none(), "{}", r.h.day_pnl());
        *r.quotes.borrow_mut() = vec![quote(OSYM, None, Some(25.0), 1)];
        r.h.poll(&spy(T0 + 10_000));
        assert!((r.h.day_pnl() + 2500.0).abs() < 1e-6, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().unwrap().contains("daily loss stop"), "{:?}", r.h.stop_request());
    }

    // ---- the other controls on the option branch

    #[test]
    fn the_kill_file_the_other_process_and_the_cap_apply_to_the_option_branch() {
        let mut r = orig("b-kill");
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("kill file"));
        // An open option order that this process did not send stops the run before the POST.
        let mut r = orig("b-other");
        r.w.borrow_mut().orders.push(OOrd { id: "x-1".into(), cid: "fa-2026-09-21-demo-SPYOPT-0009".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "accepted".into(), avg: None });
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(r.h.stop_request().unwrap().contains("another process"), "{:?}", r.h.stop_request());
        // The cap of 10 orders a day counts the option orders at the broker.
        let w = oworld();
        for n in 1..=5 {
            w.borrow_mut().orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-21-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "canceled".into(), avg: None });
        }
        let (mut r, s) = orig_with("b-cap", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("10 orders today"), "{}", refusal_text(&r));
    }

    #[test]
    fn a_call_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_close_it() {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("b-continue", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        assert_eq!(r.h.start_position(), Some((1, 9.0)));
        decide(&mut r.h, 0, Side::Sell, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        assert!(p[0].body.as_deref().unwrap().contains("\"side\":\"sell\""));
        // The same call with no order of ours behind it is not ours.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
        }
        let (_, s) = orig_with("b-not-ours", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn a_dry_run_of_step_b_names_the_contract_makes_no_order_request_and_previews_the_checks() {
        let log = Rc::new(RefCell::new(0));
        let quotes = Rc::new(RefCell::new(vec![quote(OSYM, Some(10.0), Some(10.4), 2)]));
        let feed = FixtureFeed { contracts: base_contracts(), quotes, reads: log.clone(), ..Default::default() };
        let buf = Buf::default();
        let dir = tmp("b-dry");
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60).with_options(Box::new(feed)).with_clock(Box::new(|| T0 / 1000));
        h.start_dry();
        h.poll(&spy(T0));
        decide(&mut h, 0, Side::Buy, 1, &spy(T0));
        h.finish();
        let l = buf.lines();
        let pre = l.iter().find(|v| v["kind"] == "paper_option_preview").unwrap();
        assert_eq!((pre["symbol"].as_str().unwrap(), pre["price_source"].as_str().unwrap(), pre["max_loss"].as_f64().unwrap()), (OSYM, "indicative", 1040.0));
        assert!(l.iter().any(|v| v["kind"] == "paper_would_send" && v["request"]["symbol"] == OSYM && v["request"]["limit_price"] == "10.40"));
        assert!(!h.is_send());
    }

    // ---- the admission, the envelope, the report

    fn envelope_text() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ENVELOPE_FILE)).unwrap()
    }

    fn tasks_text() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ORDER_TASKS_FILE)).unwrap()
    }

    #[test]
    fn every_committed_task_is_admitted_by_the_committed_envelope() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let tasks = parse_order_tasks(&tasks_text()).unwrap();
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["paper-spy-step-a", "paper-spy-option-b", "paper-dcf-stocks"]);
        for t in &tasks {
            admit(t, &env, "2026-11-30").unwrap_or_else(|e| panic!("{e}"));
        }
        // The same through the start check and the report of `fa algo admit`.
        let read = |p: &Path| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(p.strip_prefix("/x").unwrap())).map_err(|e| e.to_string());
        admit_send(Path::new("/x"), Some("paper-spy-option-b"), "2026-11-30", &read).unwrap();
        let (lines, all) = admit_report(Path::new("."), &envelope_text(), &tasks_text(), "2026-11-30", &mut |f| panic!("no task names a report: {f}")).unwrap();
        assert!(all && lines.len() == 4 && lines[3].contains("paper-dcf-stocks") && lines[3].ends_with("admitted"), "{lines:?}");
    }

    #[test]
    fn a_task_outside_the_envelope_is_refused_for_each_field() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let base = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        let bad = |t: OrderTask, today: &str, word: &str| {
            let e = admit(&t, &env, today).unwrap_err();
            assert!(e.contains("NOT admitted") && e.contains(word), "{word}: {e}");
        };
        bad(OrderTask { broker: "alpaca-live".into(), ..base.clone() }, "2026-11-30", "broker");
        bad(OrderTask { symbol: "QQQ".into(), ..base.clone() }, "2026-11-30", "underlying QQQ");
        let step_a = parse_order_tasks(&tasks_text()).unwrap().remove(0);
        bad(OrderTask { symbol: "QQQ".into(), ..step_a.clone() }, "2026-11-30", "symbol QQQ");
        // The sleeve: unknown, a sleeve that is not built (its fields cannot be checked), and an instrument that the sleeve does not allow.
        bad(OrderTask { sleeve: "nope".into(), ..base.clone() }, "2026-11-30", "sleeve 'nope' is not in the envelope");
        bad(OrderTask { sleeve: "dcf-stocks".into(), ..step_a.clone() }, "2026-11-30", "the strategy targets runs the sleeve dcf-stocks only");
        bad(OrderTask { sleeve: "dcf-stocks".into(), instrument: "option".into(), ..step_a.clone() }, "2026-11-30", "instrument option is not in the instruments");
        bad(OrderTask { sleeve: "spy-a".into(), ..base.clone() }, "2026-11-30", "instrument option is not in the instruments");
        bad(OrderTask { sleeve: "spy-opt-b".into(), ..step_a.clone() }, "2026-11-30", "instrument stock is not in the instruments");
        bad(OrderTask { instrument: "future".into(), ..base.clone() }, "2026-11-30", "instrument");
        bad(OrderTask { latest_until: Some("15:56".into()), ..base.clone() }, "2026-11-30", "latest_until");
        assert!(admit(&OrderTask { latest_until: Some("15:55".into()), ..base.clone() }, &env, "2026-11-30").is_ok());
        bad(base.clone(), "2027-01-01", "in the past");
        assert!(admit(&base, &env, "2026-12-31").is_ok(), "the end day itself is inside");
        assert!(admit(&OrderTask { end: "2027-03-01".into(), ..base.clone() }, &env, "2026-11-30").is_ok());
        bad(OrderTask { end: "2027-03-03".into(), ..base.clone() }, "2026-11-30", "lives 93 days");
        assert!(admit(&OrderTask { end: "2027-03-02".into(), ..base.clone() }, &env, "2026-11-30").is_ok(), "92 days is the longest life");
        bad(OrderTask { end: "2026-11-29".into(), ..base.clone() }, "2026-11-28", "before the owner word");
        bad(OrderTask { owner_word: "nonsense".into(), ..base.clone() }, "2026-11-30", "not a date");
        bad(OrderTask { poll_secs: 0.0, ..base.clone() }, "2026-11-30", "poll_secs");
        let no_options = envelope_text().replace("allowed = true", "allowed = false");
        assert!(admit(&base, &parse_envelope(&no_options).unwrap(), "2026-11-30").unwrap_err().contains("options are not allowed"));
    }

    #[test]
    fn the_code_refuses_to_start_when_a_limit_of_the_envelope_and_of_the_code_differ() {
        let text = envelope_text();
        assert!(check_envelope_constants(&parse_envelope(&text).unwrap()).is_ok(), "the committed envelope equals the constants");
        let changes: [(&str, &str, &str); 34] = [
            ("host = \"https://paper-api.alpaca.markets\"", "host = \"https://example.com\"", "account.host"),
            ("version = 3", "version = 2", "version"),
            ("paper_only = true", "paper_only = false", "account.paper_only"),
            ("max_life_days = 92", "max_life_days = 93", "task.max_life_days"),
            ("latest_until_new_york = \"15:55\"", "latest_until_new_york = \"15:45\"", "task.latest_until_new_york"),
            ("earliest_new_york = \"09:35\"", "earliest_new_york = \"09:30\"", "task.earliest_new_york"),
            ("no_new_position_after_new_york = \"15:45\"", "no_new_position_after_new_york = \"15:50\"", "task.no_new_position_after_new_york"),
            ("order_types = [\"limit\"]", "order_types = [\"limit\", \"market\"]", "task.order_types"),
            ("time_in_force = [\"day\"]", "time_in_force = [\"day\", \"gtc\"]", "task.time_in_force"),
            ("brokers = [\"alpaca-paper\"]", "brokers = [\"alpaca-paper\", \"x\"]", "task.brokers"),
            ("symbols = [\"SPY\"]", "symbols = [\"SPY\", \"QQQ\"]", "sleeve spy-a symbols"),
            ("max_qty = 1 ", "max_qty = 2 ", "sleeve spy-a max_qty"),
            ("long_only = true              # control 8", "long_only = false             # control 8", "stock.long_only"),
            ("max_orders_per_day = 10", "max_orders_per_day = 11", "caps.max_orders_per_day"),
            ("max_orders_per_minute = 6", "max_orders_per_minute = 7", "caps.max_orders_per_minute"),
            ("max_requests_per_minute_per_sleeve = 60 ", "max_requests_per_minute_per_sleeve = 70 ", "caps.max_requests_per_minute_per_sleeve"),
            ("max_order_pct_of_sleeve = 5.0", "max_order_pct_of_sleeve = 6.0", "caps.max_order_pct_of_sleeve"),
            ("margin = false", "margin = true", "caps.margin"),
            ("daily_loss_pct = 2.0", "daily_loss_pct = 3.0", "stops.daily_loss_pct"),
            ("sleeve_drawdown_pct = 10.0", "sleeve_drawdown_pct = 12.0", "stops.sleeve_drawdown_pct"),
            ("max_api_errors = 3", "max_api_errors = 4", "stops.max_api_errors"),
            ("underlyings = [\"SPY\"]", "underlyings = [\"SPY\", \"QQQ\"]", "options.underlyings"),
            ("max_contracts = 1", "max_contracts = 2", "options.max_contracts"),
            ("max_open_positions = 1 ", "max_open_positions = 2 ", "options.max_open_positions"),
            ("multi_leg = false", "multi_leg = true", "options.multi_leg"),
            ("exercise_by_program = false", "exercise_by_program = true", "options.exercise_by_program"),
            ("limit_at_most_ask = true", "limit_at_most_ask = false", "options.limit_at_most_ask"),
            ("max_quote_age_secs = 15", "max_quote_age_secs = 30", "options.max_quote_age_secs"),
            ("max_spread_pct_of_mid = 10.0", "max_spread_pct_of_mid = 20.0", "options.max_spread_pct_of_mid"),
            ("min_open_interest = 500", "min_open_interest = 100", "options.min_open_interest"),
            ("min_days_to_expiry = 7 ", "min_days_to_expiry = 1 ", "options.min_days_to_expiry"),
            ("max_days_to_expiry = 45", "max_days_to_expiry = 90", "options.max_days_to_expiry"),
            ("close_before_new_york = \"15:00\"", "close_before_new_york = \"15:30\"", "options.close_before_new_york"),
            ("alert_last_trading_days = 2 ", "alert_last_trading_days = 1 ", "options.alert_last_trading_days"),
        ];
        for (from, to, name) in changes {
            assert!(text.contains(from), "the fixture text '{from}' is not in the envelope");
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name) && e.contains("no run starts"), "{name}: {e}");
        }
        // Control 6 g: the keys of the sleeve dcf-stocks (each once in the envelope).
        for (from, to, name) in [
            ("order_day_cap_per_name = 2", "order_day_cap_per_name = 3", "order_day_cap_per_name"),
            ("order_day_cap_extra = 4", "order_day_cap_extra = 5", "order_day_cap_extra"),
            ("order_day_cap_max = 44", "order_day_cap_max = 45", "order_day_cap_max"),
            ("order_day_extra_market_days = 3", "order_day_extra_market_days = 4", "order_day_extra_market_days"),
            ("rebalance_spread_max_market_days = 4", "rebalance_spread_max_market_days = 5", "rebalance_spread_max_market_days"),
            ("fraction_decimals = 4", "fraction_decimals = 6", "fraction_decimals"),
            ("max_names = 20", "max_names = 25", "max_names"),
            ("max_name_pct_at_rebalance = 5.0", "max_name_pct_at_rebalance = 6.0", "max_name_pct_at_rebalance"),
        ] {
            assert_eq!(text.matches(from).count(), 1, "{from}");
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        // The sleeve values (the second occurrence of a key is the sleeve spy-opt-b).
        let at = text.find("name = \"spy-opt-b\"").unwrap();
        let (head, tail) = text.split_at(at);
        for (from, to, name) in [("underlyings = [\"SPY\"]", "underlyings = [\"SPY\", \"QQQ\"]", "sleeve spy-opt-b underlyings"), ("capital_share_pct = 5.0", "capital_share_pct = 6.0", "sleeve spy-opt-b capital_share_pct"), ("instruments = [\"option\"]", "instruments = [\"option\", \"stock\"]", "sleeve spy-opt-b instruments")] {
            let e = check_envelope_constants(&parse_envelope(&format!("{head}{}", tail.replacen(from, to, 1))).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        for (from, to, name) in [("capital_share_pct = 15.0", "capital_share_pct = 7.0", "sleeve spy-a capital_share_pct"), ("instruments = [\"stock\"]", "instruments = [\"stock\", \"option\"]", "sleeve spy-a instruments")] {
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        // The shares together are at most the account; a sleeve of the code that is missing, or a name twice, is refused.
        let e = check_envelope_constants(&parse_envelope(&text.replace("capital_share_pct = 20.0", "capital_share_pct = 95.0")).unwrap()).unwrap_err();
        assert!(e.contains("the sum of the sleeve shares"), "{e}");
        let e = check_envelope_constants(&parse_envelope(&text.replacen("name = \"dcf-stocks\"", "name = \"spy-a\"", 1)).unwrap()).unwrap_err();
        assert!(e.contains("sleeve names"), "{e}");
        let e = check_envelope_constants(&parse_envelope(&text.replacen("name = \"spy-opt-b\"", "name = \"spy-opt-c\"", 1)).unwrap()).unwrap_err();
        assert!(e.contains("sleeve spy-opt-b: envelope missing"), "{e}");
        // The two flags that must stay true.
        for (from, to, name) in [("allowed = true", "allowed = false", "options.allowed"), ("max_loss_is_debit_x100 = true", "max_loss_is_debit_x100 = false", "options.max_loss_is_debit_x100")] {
            let e = check_envelope_constants(&parse_envelope(&text.replacen(from, to, 1)).unwrap()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        assert!(parse_envelope("version = 1").is_err());
    }

    // The fixtures of the report (made by hand). Today is 2026-09-21 (T0); the history has the two days before it.
    fn rep_order(n: usize, symbol: &str, side: Side, qty: i64, filled: i64, avg: f64, limit: f64, t: i64) -> ReportOrder {
        ReportOrder { cid: if option::parse_occ(symbol).is_some() { format!("fa-2026-09-21-spy-opt-b-demo-SPYOPT-{n:04}") } else { format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}") }, date: "2026-09-21".into(), symbol: symbol.into(), side, status: if filled > 0 { "filled".into() } else { "canceled".into() }, kind: "limit".into(), tif: "day".into(), qty, filled_qty: filled, qty_units: qty * UNITS_PER_SHARE, filled_units: filled * UNITS_PER_SHARE, filled_avg: avg, limit: Some(limit), submitted_secs: Some(T0 / 1000 + t) }
    }

    fn rep_data() -> ReportData {
        ReportData {
            now_secs: T0 / 1000,
            equity: Some(1_000_000.0),
            last_equity: Some(1_002_000.0),
            history: vec![("2026-09-17".into(), 1_000_000.0), ("2026-09-18".into(), 1_002_000.0)],
            orders: vec![rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 0), rep_order(2, OSYM, Side::Sell, 1, 1, 11.0, 11.0, 600)],
            positions: vec![],
            notices: vec![],
            prices: Default::default(),
            events: vec![],
            adjustments: vec![],
            targets: vec![],
            first_build_date: Some("2027-03-22".into()),
            benchmarks: vec![],
            price_errors: vec![],
            calendar: Default::default(),
            stop_marks: vec![],
        }
    }

    fn report_env() -> Envelope {
        parse_envelope(&envelope_text()).unwrap()
    }

    #[test]
    fn the_report_passes_a_clean_day_and_prints_the_pairs_and_the_spread_paid() {
        let journal = [
            json!({"kind": "paper_pair", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", "decision": {"bid": 10.0, "ask": 10.4}, "simulator": {"fill_price": 700.1}}).to_string(),
            json!({"kind": "paper_refused", "reasons": ["x"]}).to_string(),
        ]
        .join("\n");
        let r = evaluate_report(&rep_data(), "2026-09-21", &report_env(), Some(&journal));
        assert!(r.breaches.is_empty(), "{:?}", r.breaches);
        assert_eq!(r.verdict(), "RISK PASS");
        let text = r.lines.join("\n");
        assert!(text.contains("our orders 2 (filled 2") && text.contains("refused 1") && text.contains("simulator fill 700.1000") && text.contains("spread paid") && text.contains("indicative"), "{text}");
        // Without the journal: the broker fields only.
        let r = evaluate_report(&rep_data(), "2026-09-21", &report_env(), None);
        assert!(r.lines.join("\n").contains("broker fields only") && r.verdict() == "RISK PASS");
        // A date with no order passes too.
        assert_eq!(evaluate_report(&rep_data(), "2026-09-18", &report_env(), None).verdict(), "RISK PASS");
    }

    #[test]
    fn the_report_breaches_for_each_reason() {
        let e = report_env();
        let check = |d: ReportData, word: &str| {
            let r = evaluate_report(&d, "2026-09-21", &e, None);
            assert!(r.verdict().starts_with("RISK BREACH: ") && r.breaches.iter().any(|b| b.contains(word)), "{word}: {:?}", r.breaches);
        };
        let clean = rep_data;
        // More than 10 orders in a day.
        let mut d = clean();
        d.orders = (1..=11).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        check(d, "11 orders");
        // More than 6 orders inside 60 seconds.
        let mut d = clean();
        d.orders = (1..=7).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 5)).collect();
        check(d, "inside 60 seconds");
        // A market order, a gtc order, a put, another symbol, a quantity of 2.
        let mut d = clean();
        d.orders[0].kind = "market".into();
        check(d, "not limit");
        let mut d = clean();
        d.orders[0].tif = "gtc".into();
        check(d, "time in force");
        let mut d = clean();
        d.orders = vec![rep_order(1, "SPY261012P00700000", Side::Buy, 1, 0, 0.0, 10.4, 0)];
        check(d, "does not allow");
        let mut d = clean();
        d.orders = vec![rep_order(1, "QQQ", Side::Buy, 1, 0, 0.0, 10.4, 0)];
        check(d, "does not allow");
        let mut d = clean();
        d.orders[0].qty = 2;
        check(d, "quantity 2");
        // An order worth more than 5% of the sleeve capital: the sleeve has 5% of 1,002,000 USD = 50,100 USD, 5% of it is 2,505 USD; 60.00 x 100 = 6,000 USD.
        let mut d = clean();
        d.orders[0].limit = Some(60.0);
        check(d, "over 5%");
        // A short: a sell with no earlier buy.
        let mut d = clean();
        d.orders = vec![rep_order(1, OSYM, Side::Sell, 1, 1, 11.0, 11.0, 0)];
        check(d, "short position");
        // The daily loss: from 1,002,000 to 980,000 is 2.2%.
        let mut d = clean();
        d.equity = Some(980_000.0);
        check(d, "daily loss");
        // The sleeve stop: 10% below the peak.
        let mut d = clean();
        d.history = vec![("2026-09-18".into(), 1_200_000.0)];
        d.equity = Some(1_070_000.0);
        d.last_equity = Some(1_070_000.0);
        check(d, "sleeve stop");
        // An unreadable daily loss with orders.
        let mut d = clean();
        d.equity = None;
        check(d, "cannot be checked");
        // A notice, a position that no order of ours made, and our position that is gone.
        let mut d = clean();
        d.notices = vec!["2026-09-21".into()];
        check(d, "exercise or assignment");
        // A stock order in the option sleeve, an option order in the stock sleeve, an id of no sleeve, and a sleeve whose limits are not checkable.
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-spy-a-demo-SPYOPT-0001".into();
        check(d, "allows [\"stock\"]");
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-mystery-demo-SPY-0001".into();
        check(d, "no sleeve of the envelope");
        let mut d = clean();
        d.orders[0].cid = "fa-2026-09-21-dcf-stocks-demo-SPY-0001".into();
        check(d, "not an order day of 6 g");
        let mut d = clean();
        d.positions = vec![(OTHER_SYM.into(), UNITS_PER_SHARE)];
        check(d, "no order of ours made");
        let mut d = clean();
        d.orders.pop();
        check(d, "closed, exercised or assigned");
        // Several reasons are all in the last line.
        let mut d = clean();
        d.orders[0].kind = "market".into();
        d.notices = vec!["2026-09-21".into()];
        let v = evaluate_report(&d, "2026-09-21", &e, None).verdict();
        assert!(v.contains("not limit") && v.contains("exercise or assignment") && v.lines().count() == 1, "{v}");
    }

    #[test]
    fn the_gate_list_shows_each_date_and_the_record_finds_a_changed_verdict() {
        let e = report_env();
        // 09-18 has the first order; a notice on 09-21 is a breach.
        let mut d = rep_data();
        d.orders.push(ReportOrder { date: "2026-09-18".into(), cid: "fa-2026-09-18-demo-SPY-0001".into(), ..rep_order(1, "SPY", Side::Buy, 1, 0, 0.0, 700.0, 100) });
        d.history.push(("2026-09-18".into(), 1_000_000.0));
        let clean = gate_days(&d, &e, &mut |f| panic!("asked for {f}")).unwrap();
        assert_eq!(clean.iter().map(|x| (x.date.as_str(), x.verdict.as_str())).collect::<Vec<_>>(), [("2026-09-18", "PASS"), ("2026-09-19", "PASS"), ("2026-09-20", "PASS"), ("2026-09-21", "PASS")]);
        d.notices = vec!["2026-09-21".into()];
        let days = gate_days(&d, &e, &mut |_| Ok(false)).unwrap();
        assert!(days[3].blocks() && days[3].verdict == "BREACH" && days[3].why.contains("exercise or assignment") && !days[0].blocks(), "{days:?}");
        // The list and the gate of a start agree, with the CLEARED file and without it.
        for cleared in [false, true] {
            let days = gate_days(&d, &e, &mut |_| Ok(cleared)).unwrap();
            let gate = breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| Ok(cleared));
            assert_eq!(days.iter().any(GateDay::blocks), gate.is_err(), "cleared {cleared}");
        }
        assert!(gate_days(&d, &e, &mut |_| Err("git timed out".into())).is_err(), "fail closed");
        // The record: equal, a changed verdict, a missing row, a date that the gate does not look at, and a new date after the last row.
        let rec = |rows: &str| format!("# our own words\n{GATE_RECORD_HEADER}\n{rows}");
        assert!(gate_differences(&days, &rec("2026-09-18,PASS\n2026-09-19,PASS\n2026-09-20,PASS\n2026-09-21,BREACH\n")).unwrap().is_empty());
        assert!(gate_differences(&days, &rec("2026-09-18,PASS\n")).unwrap().is_empty(), "a later date is new");
        let diff = gate_differences(&days, &rec("2026-09-17,PASS\n2026-09-18,PASS\n2026-09-20,PASS\n2026-09-21,PASS\n")).unwrap();
        assert_eq!(diff.len(), 3, "{diff:?}");
        assert!(diff[0].starts_with("2026-09-17") && diff[1] == "2026-09-21: the record says PASS, the gate says BREACH" && diff[2].starts_with("2026-09-19"), "{diff:?}");
        for bad in ["", "date\n", "date,verdict\n", "date,verdict\nx,PASS\n", "date,verdict\n2026-09-18,PASS\n2026-09-18,PASS\n"] {
            assert!(gate_differences(&days, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_breach_blocks_the_start_until_the_cleared_file_is_on_main_and_an_unreadable_file_blocks_too() {
        let e = report_env();
        let mut d = rep_data();
        d.notices = vec!["2026-09-21".into()];
        let dates = scan_dates(&d);
        assert_eq!(dates.last().unwrap(), "2026-09-21");
        assert_eq!(dates[0], "2026-09-21", "the scan starts at the first order of ours (today in this data)");
        // A clean account: the file is never asked for.
        assert!(breach_gate(&rep_data(), &e, "spy-a", &scan_dates(&rep_data()), &mut |_| panic!("asked for a file")).is_ok());
        // A breach and no file: refused, and the text names the file.
        let mut asked = vec![];
        let err = breach_gate(&d, &e, "spy-a", &dates, &mut |f| {
            asked.push(f.to_string());
            Ok(false)
        })
        .unwrap_err();
        assert!(err.starts_with("RISK BREACH: ") && err.contains("trading/algo/CLEARED-2026-09-21") && err.contains("Quality and Risk"), "{err}");
        assert!(asked.iter().all(|f| f.starts_with("trading/algo/CLEARED-")));
        // The file is on main for each breaching date: the start may go.
        assert!(breach_gate(&d, &e, "spy-a", &dates, &mut |_| Ok(true)).is_ok());
        // A file that cannot be read: refused (fail closed).
        assert!(breach_gate(&d, &e, "spy-a", &dates, &mut |_| Err("git timed out".into())).unwrap_err().contains("git timed out"));
        // A breach does not age: one of 6, 10 and 40 days ago blocks the start too, until its own CLEARED file is on main.
        for (days_ago, date) in [(6, "2026-09-15"), (10, "2026-09-11"), (40, "2026-08-12")] {
            let mut old = rep_data();
            old.orders = (1..=11).map(|n| ReportOrder { date: date.into(), cid: format!("fa-{date}-demo-SPY-{n:04}"), ..rep_order(n, "SPY", Side::Buy, 1, 0, 0.0, 700.0, n as i64 * 100) }).collect();
            old.history.push((date.to_string(), 1_000_000.0));
            let dates = scan_dates(&old);
            assert_eq!(dates[0], date, "{days_ago} days ago: the scan starts at the first order");
            assert_eq!(dates.len(), days_ago + 1);
            let e1 = breach_gate(&old, &e, "spy-a", &dates, &mut |_| Ok(false)).unwrap_err();
            assert!(e1.contains(&format!("CLEARED-{date}")), "{days_ago} days ago: {e1}");
            // The file of another date does not clear it; its own file does.
            assert!(breach_gate(&old, &e, "spy-a", &dates, &mut |f| Ok(f != format!("trading/algo/CLEARED-{date}"))).is_err(), "{days_ago} days ago: the file of another date");
            assert!(breach_gate(&old, &e, "spy-a", &dates, &mut |f| Ok(f == format!("trading/algo/CLEARED-{date}"))).is_ok(), "{days_ago} days ago: its own file clears it");
        }
    }

    #[test]
    fn the_report_data_is_read_with_get_requests_only_and_our_orders_are_found() {
        struct Rec(Rc<RefCell<Vec<(Method, String)>>>);
        impl Transport for Rec {
            fn send(&mut self, m: Method, u: &str, _b: Option<&str>) -> Result<Reply, String> {
                self.0.borrow_mut().push((m, u.to_string()));
                let p = u.strip_prefix(PAPER_HOST).unwrap();
                let body = if p == "/v2/account" {
                    json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": "100000", "cash": "90000", "last_equity": "100200"})
                } else if p.starts_with("/v2/account/portfolio") {
                    json!({"timestamp": [1_790_000_000 - 86_400 * 3], "equity": [100_200.0]})
                } else if p.starts_with("/v2/orders") {
                    json!([{"client_order_id": "fa-2026-09-21-demo-SPYOPT-0001", "symbol": OSYM, "side": "buy", "status": "filled", "type": "limit", "time_in_force": "day", "qty": "1", "filled_qty": "1", "filled_avg_price": "10.4", "limit_price": "10.4", "submitted_at": "2026-09-21T14:13:20Z"},
                           {"client_order_id": "someone-else", "symbol": "AAPL", "side": "buy", "status": "filled"}])
                } else {
                    json!([])
                };
                Ok(Reply { status: 200, body: body.to_string() })
            }
        }
        let calls = Rc::new(RefCell::new(vec![]));
        let mut t = GetOnly(Box::new(Rec(calls.clone())));
        let mut get = |path: &str| -> Result<Value, String> { serde_json::from_str(&t.send(Method::Get, &paper_url(path)?, None)?.body).map_err(|e| e.to_string()) };
        let d = fetch_report_data(&mut get, T0 / 1000).unwrap();
        assert_eq!((d.orders.len(), d.orders[0].symbol.as_str(), d.last_equity, d.history.len()), (1, OSYM, Some(100_200.0), 1), "{d:?}");
        assert!(d.prices.spy_raw.is_empty());
        assert!(calls.borrow().iter().all(|(m, _)| *m == Method::Get));
        assert!(parse_report_orders(&Value::Array(vec![json!({"client_order_id": "x"}); MAX_ORDER_LIST])).is_err(), "a full page may be cut");
    }

    #[test]
    fn the_client_id_carries_the_sleeve_and_the_old_id_of_step_a_still_counts() {
        let mut r = orig("b-sleeve-id");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let b: Value = serde_json::from_str(oposts(&r)[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["client_order_id"], "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001");
        // The ids of the code: the old form (the sleeve spy-a) and the form with the sleeve are ours; another sleeve, strategy or tag is not.
        assert!(is_our_id("fa-2026-09-21-demo-SPY-0003", "demo", "SPY"), "the old id of step A");
        assert!(is_our_id("fa-2026-09-21-spy-a-demo-SPY-0003", "demo", "SPY"));
        assert!(is_our_id("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0003", "demo", "SPYOPT"));
        assert!(!is_our_id("fa-2026-09-21-spy-opt-b-demo-SPY-0003", "demo", "SPY"), "the sleeve of the option tag is not the stock sleeve");
        assert!(!is_our_id("fa-2026-09-21-dcf-stocks-demo-SPY-0003", "demo", "SPY"));
        assert!(!is_our_id("fa-2026-09-21-spy-a-other-SPY-0003", "demo", "SPY"));
        assert_eq!((sleeve_for(Instrument::Stock), sleeve_for(Instrument::Option)), ("spy-a", "spy-opt-b"));
        // A step A run with the sleeve counts today's orders of the old id: the cap of 10 holds across the two forms.
        let w = world();
        for n in 1..=5 {
            w.borrow_mut().orders.push(Ord1 { id: format!("o-{n}"), cid: format!("fa-2026-09-21-demo-SPY-{n:04}"), side: "buy".into(), qty: 1, limit: "100.00".into(), status: "canceled".into() });
        }
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp("a-sleeve-old"));
        let mut h = PaperHook::new(Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]), "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 600).with_sleeve(SLEEVE_STOCK);
        h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
        decide(&mut h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(log.borrow().iter().all(|q| q.method != Method::Post), "the 11th order of the day is refused");
        assert!(buf.text().contains("10 orders today"));
    }

    #[test]
    fn the_report_names_the_sleeve_of_each_id_and_prints_the_scorecard_and_the_reads() {
        let e = report_env();
        for (cid, want) in [("fa-2026-09-21-demo-SPY-0001", Some("spy-a")), ("fa-2026-09-21-spy-a-demo-SPY-0001", Some("spy-a")), ("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", Some("spy-opt-b")), ("fa-2026-09-21-dcf-stocks-x-0001", Some("dcf-stocks")), ("fa-2026-09-21-who-0001", None), ("x", None)] {
            assert_eq!(sleeve_of_cid(cid, &e).as_deref(), want, "{cid}");
        }
        let mut d = rep_data();
        let day = |k: i64| crate::trading::calendar::iso(crate::trading::calendar::parse_iso("2026-09-21").unwrap() + k as i32);
        d.prices = scorecard::Prices { spy_raw: vec![(day(0), 700.0)], spy_total: vec![(day(0), 700.0)], option_close: vec![(OSYM.to_string(), day(0), 10.0)], stock_close: vec![] };
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        let t = r.lines.join("\n");
        // The option sleeve: bought at 10.40, sold at 11.00 on the same day: closed, 60 USD up on 5,000 USD (5% of the account: the start equity is the history point 1,002,000 -> 50,100).
        assert!(t.contains("scorecard spy-opt-b: start 2026-09-21, start capital 50100.00 USD, 1 market days, 2 fills, 1 closed trades") && t.contains("trading days since the start 1, closed trades 1") && t.contains("safety read not due") && t.contains("decision read not due"), "{t}");
        assert!(t.contains("scorecard spy-a: no fill yet") && t.contains("sleeves with a record so far: 1") && t.contains("SPY total return"), "{t}");
        assert!(t.contains("sleeve spy-opt-b: 2 order(s)"), "{t}");
    }

    // ================================================================ gate G3 of step B: the findings

    // ---- MAJ 1: a refused second buy never replaces the held contract

    #[test]
    fn a_refused_second_buy_never_replaces_the_held_contract() {
        let other = "SPY261012C00701000";
        let (mut r, s) = orig_with("g3-second", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2), quote(other, Some(9.0), Some(9.4), 2)], oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1);
        // A second Buy decision at another spot (the strike 701 would be nearest): no new order, and the contract stays.
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 10_000, 700.95, 701.05));
        assert_eq!(oposts(&r).len(), 1, "no second order");
        assert!(refusal_text(&r).contains("at most one open option position"), "{}", refusal_text(&r));
        assert_eq!(r.h.opt.as_ref().unwrap().contract.as_ref().map(|c| c.0.as_str()), Some(OSYM), "the held contract is still the first");
        // The daily mark points at the first contract: bid 10.00 x 100 less the 1,040 USD paid.
        r.h.poll(&spy(T0 + 15_000));
        assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "{}", r.h.day_pnl());
        // And the exit sells the first contract.
        decide(&mut r.h, 2, Side::Sell, 1, &spy(T0 + 20_000));
        let p = oposts(&r);
        assert_eq!(p.len(), 2);
        assert!(p[1].body.as_deref().unwrap().contains(OSYM) && !p[1].body.as_deref().unwrap().contains(other), "{:?}", p[1].body);
    }

    #[test]
    fn a_buy_that_the_broker_refuses_does_not_set_the_contract() {
        // The cash is too small: the order is refused by the checks, so the run holds no contract (a later exit has nothing to close).
        let w = oworld();
        w.borrow_mut().cash = 500.0;
        let (mut r, s) = orig_with("g3-refused-buy", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(r.h.opt.as_ref().unwrap().contract.is_none(), "a refused order sets no contract");
    }

    // ---- MAJ 2: a cancel counts as an order

    #[test]
    fn a_cancel_counts_toward_the_ten_a_day_cap_at_run_time() {
        let mut r = rig("cancel-count");
        r.w.borrow_mut().fill = false;
        for k in 0..5i64 {
            let t = T0 + k * 40_000;
            decide(&mut r.h, k as usize, Side::Buy, 1, &inp(t, 100.0, 100.1));
            r.h.poll(&inp(t + 31_000, 100.0, 100.1)); // the order is open for 30 s: the TTL cancel
            r.h.poll(&inp(t + 33_000, 100.0, 100.1)); // the read of the cancelled order
            assert_eq!(r.h.orders_today, 2 * (k as usize + 1), "an order and its cancel");
        }
        assert_eq!(posts(&r).len(), 5);
        // 5 orders and 5 cancels are 10: the 6th order is refused.
        decide(&mut r.h, 5, Side::Buy, 1, &inp(T0 + 200_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 5, "no 6th order");
        assert!(r.buf.text().contains("10 orders today"), "{}", r.buf.text());
        assert_eq!(r.buf.lines().iter().filter(|v| v["kind"] == "paper_cancel").count(), 5);
    }

    #[test]
    fn the_cancels_of_a_stop_and_of_an_earlier_run_of_the_day_count_too() {
        // The cancels at a stop count (the number only matters for the report and a restart, but it must be counted).
        let mut r = rig("cancel-stop");
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(r.h.orders_today, 1);
        r.h.stop(Stop::Until, &inp(T0 + 1000, 100.0, 100.1), None);
        assert_eq!(r.h.orders_today, 2, "the cancel at the stop is counted");
        // A restart: the journal of the day has the order and its cancel, which are 2 of the cap.
        let prior = [json!({"kind": "paper_intent", "dry_run": false, "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "t_ms": T0}), json!({"kind": "paper_cancel", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "ok": true, "t_ms": T0 + 31_000}), json!({"kind": "paper_cancel", "dry_run": true})]
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60);
        assert_eq!(h.orders_today, 2);
    }

    #[test]
    fn the_report_counts_a_cancel_as_an_order() {
        let e = report_env();
        // 6 orders of which 5 were cancelled are 11 orders in all: over the cap of 10.
        let mut d = rep_data();
        d.orders = (1..=6).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        d.orders[0].status = "expired".into();
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert!(r.breaches.iter().any(|b| b.contains("6 orders and 5 cancels") && b.contains("11 in all")), "{:?}", r.breaches);
        // 5 orders of which 4 were cancelled are 9: no breach on the count.
        d.orders.truncate(5);
        let r = evaluate_report(&d, "2026-09-21", &e, None);
        assert!(r.breaches.iter().all(|b| !b.contains("cancels")), "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l.contains("sleeve spy-opt-b: 5 order(s) and 4 cancel(s)")), "{:?}", r.lines);
    }

    // ---- MAJ 4: the calendar, the expiry and the end of the task

    #[test]
    fn an_entry_needs_the_market_calendar_a_trading_day_for_the_expiry_and_an_expiry_inside_the_task() {
        // The calendar cannot be read: fail closed, no order.
        let w = oworld();
        w.borrow_mut().calendar = None;
        let (r, s) = orig_with("g3-cal-down", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        assert!(s.unwrap_err().contains("market calendar is not readable") , "the run does not start without the calendar");
        assert!(oposts(&r).is_empty());
        // The calendar fails after the start: the entry fails closed too (the held calendar has no expiry that is a trading day).
        let (mut r, s) = orig_with("g3-cal-down-later", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], oworld(), true);
        s.unwrap();
        r.h.opt.as_mut().unwrap().calendar = None;
        r.w.borrow_mut().calendar = None;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("market calendar is not readable") && refusal_text(&r).contains("fail closed"), "{}", refusal_text(&r));
        // The expiry is a holiday of the calendar (an invented one): refused.
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().retain(|(d, _)| d != "2026-10-12");
        let (mut r, s) = orig_with("g3-cal-holiday", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("not a trading day"), "{}", refusal_text(&r));
        // The expiry 2026-10-12 is after the end of the task 2026-10-09: refused. On the end day itself it is allowed.
        let mut r = orig("g3-end");
        r.h.task_end = Some("2026-10-09".into());
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("after the end 2026-10-09 of the order task"), "{}", refusal_text(&r));
        r.h.task_end = Some("2026-10-12".into());
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // No end date known: a real entry is refused.
        let mut r = orig("g3-no-end");
        r.h.task_end = None;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("end date of the order task is not known"), "{}", refusal_text(&r));
        // The calendar is a read on the paper host constant, with GET.
        let r = orig("g3-cal-url");
        let mut r = r;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let cal: Vec<Req> = r.log.borrow().iter().filter(|q| q.url.contains("/v2/calendar")).cloned().collect();
        // One read at the start, for the 45 days of the longest expiry; the entry uses it.
        assert_eq!(cal.len(), 1);
        assert!(cal[0].method == Method::Get && cal[0].url == "https://paper-api.alpaca.markets/v2/calendar?start=2026-09-07&end=2026-11-05", "{:?}", cal[0]);
    }

    // ---- the contract choice: the nearest strike inside the debit cap that passes control 6 c

    fn priced_chain() -> (Vec<crate::market::alpaca::ContractInfo>, Vec<crate::market::alpaca::ChainItem>) {
        let strikes = [(700_000, 10.0, 10.4), (701_000, 9.0, 9.4), (705_000, 3.8, 4.0), (708_000, 1.0, 2.0), (710_000, 2.3, 2.4)];
        let contracts = strikes.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes = strikes.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        (contracts, quotes)
    }

    #[test]
    fn the_strike_is_the_nearest_whose_debit_is_inside_the_cap_and_which_passes_control_6_c() {
        // The account is 100,000 USD: the sleeve is 5,000 USD and 5% of it is 250 USD. The strikes by distance: 700 (debit 1,040), 701 (940), 705 (400),
        // 708 (200, but a spread of 1.00 on a mid of 1.50 is over 10%), 710 (240). So 710 is the first that passes both.
        let (contracts, quotes) = priced_chain();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3-strike", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), ("SPY261012C00710000", "2.40"));
        // The sleeve capital is the base: with 1,000,000 USD the cap is 2,500 USD and the nearest strike (700, debit 1,040) is taken.
        let (contracts, quotes) = priced_chain();
        let (mut r, s) = orig_with("g3-strike-rich", contracts, quotes, oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r)[0].body.as_deref().unwrap().contains("SPY261012C00700000"));
        // No strike passes (the nearest has a stale quote, the others are over the cap): no order, and the text says why.
        let (contracts, mut quotes) = priced_chain();
        quotes.retain(|q| q.symbol != "SPY261012C00710000");
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3-strike-none", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        let t = refusal_text(&r);
        assert!(t.contains("no strike of the expiry 2026-10-12 passes") && t.contains("over 5% of the sleeve capital") && t.contains("spread") && t.contains("missing"), "{t}");
    }

    // ---- the capital basis: the sleeve capital for every percent limit

    #[test]
    fn the_percent_limits_use_the_sleeve_capital_not_the_account() {
        // Step A: the sleeve spy-a has 15% of the account. With 100,000 USD that is 15,000 USD, and 5% of it is 750 USD for one order.
        let mut r = rig_with("g3-cap-a", "", 60, false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_sleeve(SLEEVE_STOCK);
        started(&mut r).unwrap();
        assert!((r.h.day_loss_limit() - 300.0).abs() < 1e-9, "2% of the sleeve capital 15,000 is 300, not 2% of the account: {}", r.h.day_loss_limit());
        assert_eq!(r.h.facts.capital, Some(15_000.0));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 759.0, 759.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("one order"), "759.10 USD is over 750 USD: {}", r.buf.text());
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 1000, 749.8, 749.9));
        assert_eq!(posts(&r).len(), 1, "749.90 USD is inside 750 USD");
        // A small account: 10,000 USD gives a sleeve of 1,500 USD and a cap of 75 USD for one order: 100.10 USD is refused.
        let mut r = rig_with("g3-cap-small", "", 60, false);
        r.w.borrow_mut().equity = 10_000.0;
        r.w.borrow_mut().history = (200, json!({"equity": [9_900.0, 10_000.0]}).to_string());
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("one order"), "{}", r.buf.text());
        // Step B: the sleeve spy-opt-b has 5%: a 1,000,000 USD account gives 50,000 USD, a cap of 2,500 USD and a daily loss limit of 1,000 USD.
        let r = orig("g3-cap-b");
        assert_eq!(r.h.facts.capital, Some(50_000.0));
        assert!((r.h.day_loss_limit() - 1_000.0).abs() < 1e-9);
    }

    // ---- MIN: the journals, the fills, the quote age, the feed errors

    #[test]
    fn the_option_fills_of_the_journal_carry_the_multiplier_and_the_stock_fills_stay_out() {
        let prior = [
            json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "broker": {"symbol": "SPY", "side": "buy", "filled_qty": "1", "filled_avg_price": "700.00"}}),
            json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", "broker": {"symbol": OSYM, "side": "buy", "filled_qty": "1", "filled_avg_price": "10.40"}}),
            json!({"kind": "paper_status", "client_order_id": "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0002", "broker": {"symbol": OSYM, "side": "sell", "filled_qty": "1", "filled_avg_price": "11.00"}}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
        let feed = || FixtureFeed::default();
        // The option sleeve: -1,040 + 1,100 = +60 USD (each contract is 100 shares); the stock fill of spy-a does not enter.
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60).with_sleeve(SLEEVE_OPTION).with_options(Box::new(feed()));
        assert!((h.cash_flow - 60.0).abs() < 1e-9, "{}", h.cash_flow);
        // The stock sleeve: only the share, -700 USD.
        let h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), &prior, 60).with_sleeve(SLEEVE_STOCK);
        assert!((h.cash_flow + 700.0).abs() < 1e-9, "{}", h.cash_flow);
    }

    #[test]
    fn the_age_of_an_option_quote_is_measured_from_the_read_of_the_snapshot() {
        // The SPY quote was read at T0, and the snapshot read returns 20 s later: the option quote (2 s old at T0) is 22 s old then.
        let mut r = orig("g3-age");
        r.clock.set(T0 / 1000 + 20);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("22 s old"), "{}", refusal_text(&r));
        // 14 s later is inside 15 s, and the printed age is from the same read.
        r.clock.set(T0 / 1000 + 13);
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        assert_eq!(r.buf.lines().iter().rfind(|v| v["kind"] == "paper_contract").unwrap()["quote_age_secs"], 15);
        // The same for a close.
        let mut r = orig("g3-age-close");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.clock.set(T0 / 1000 + 30);
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 1000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("32 s old"), "{}", refusal_text(&r));
    }

    #[test]
    fn a_failed_read_of_the_option_feed_is_logged_counts_as_an_api_error_and_never_sets_the_mark_to_zero() {
        let mut r = orig("g3-feed-error");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 5_000));
        assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "mark 10.00: {}", r.h.day_pnl());
        r.fail_quotes.set(true);
        for k in 1..=2 {
            r.h.poll(&spy(T0 + 5_000 + k * 5_000));
            assert!((r.h.day_pnl() + 40.0).abs() < 1e-6, "the last mark stays: {}", r.h.day_pnl());
            assert!(r.h.stop_request().is_none());
        }
        let errors: Vec<Value> = r.buf.lines().into_iter().filter(|v| v["kind"] == "paper_error" && v["stage"] == "option mark").collect();
        assert_eq!(errors.len(), 2, "one logged line for each failed read");
        assert_eq!(errors[1]["feed_errors_in_a_row"], 2);
        // The third in a row ends the run.
        r.h.poll(&spy(T0 + 20_000));
        assert!(r.h.stop_request().unwrap().contains("3 reads of the option feed failed in a row"), "{:?}", r.h.stop_request());
        // A good read in between resets the count.
        let mut r = orig("g3-feed-error-reset");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.poll(&spy(T0 + 2_000)); // a good read sets the mark (before it the mark is zero and the daily stop would fire)
        r.fail_quotes.set(true);
        r.h.poll(&spy(T0 + 5_000));
        r.h.poll(&spy(T0 + 10_000));
        r.fail_quotes.set(false);
        r.h.poll(&spy(T0 + 15_000));
        r.fail_quotes.set(true);
        r.h.poll(&spy(T0 + 20_000));
        assert!(r.h.stop_request().is_none());
    }

    // ---- MIN: the day P&L of a dry run and of a send run

    #[test]
    fn a_dry_run_buy_of_one_share_gives_a_day_pnl_of_the_price_move_only() {
        let buf = Buf::default();
        let mut h = PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(buf.clone()), "", 60);
        h.start_dry();
        h.poll(&inp(T0, 100.0, 100.1));
        decide(&mut h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        // The simulated fill is at the limit 100.10. The mid is now 100.25: the day P&L is 0.15, not 100.25.
        h.poll(&inp(T0 + 5_000, 100.2, 100.3));
        assert!((h.day_pnl() - 0.15).abs() < 1e-9, "{}", h.day_pnl());
        h.finish();
        let end = buf.lines().into_iter().find(|v| v["kind"] == "paper_end").unwrap();
        assert!((end["broker_day_pnl"].as_f64().unwrap() - 0.15).abs() < 1e-9, "{end}");
        assert_eq!(end["broker_pos"], 1);
    }

    #[test]
    fn a_send_buy_of_one_share_filled_at_p_with_a_later_mid_m_gives_a_day_pnl_of_m_minus_p_only() {
        let mut r = rig("pnl-send");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // Filled at the limit P = 100.10 (the mock fills at the limit). The mid is now M = 100.25.
        r.h.poll(&inp(T0 + 5_000, 100.2, 100.3));
        assert!((r.h.day_pnl() - (100.25 - 100.10)).abs() < 1e-9, "{}", r.h.day_pnl());
        r.h.finish();
        let end = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_end").unwrap();
        assert!((end["broker_day_pnl"].as_f64().unwrap() - 0.15).abs() < 1e-9, "{end}");
    }

    // ---- MIN: the surviving mutants of the first gate

    #[test]
    fn m06_the_cap_is_by_sleeve_so_the_stock_orders_of_spy_a_do_not_count_in_the_option_sleeve() {
        // G5: each sleeve has its own cap of 10 a day. Ten orders of spy-a today leave the cap of spy-opt-b untouched.
        let stock_order = |w: &Rc<RefCell<OWorld>>, n: usize| w.borrow_mut().orders.push(OOrd { id: format!("s-{n}"), cid: format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), symbol: "SPY".into(), side: "buy".into(), qty: 1, limit: "700.00".into(), status: "expired".into(), avg: None });
        let w = oworld();
        (1..=10).for_each(|n| stock_order(&w, n));
        let (mut r, s) = orig_with("g3-m06", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        assert_eq!(r.h.orders_today, 0);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // Nine option orders of its own today: the next one is refused (its cancel would not fit).
        let opt_order = |w: &Rc<RefCell<OWorld>>, n: usize| w.borrow_mut().orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-21-spy-opt-b-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "expired".into(), avg: None });
        let w = oworld();
        (1..=9).for_each(|n| opt_order(&w, n));
        let (mut r, s) = orig_with("g3-m06-own", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("9 orders today"), "{}", refusal_text(&r));
    }

    #[test]
    fn m16_a_quantity_that_differs_from_ours_on_our_own_contract_is_a_stop_and_refuses_the_start() {
        let mut r = orig("g3-m16");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        // The account now holds 2 of our own contract (a person bought one): a stop.
        r.w.borrow_mut().pos = 2;
        r.h.poll(&spy(T0 + 11_000));
        assert!(r.h.stop_request().unwrap().contains("no order of ours made") && r.h.stop_request().unwrap().contains("quantity 2 (our quantity 1)"), "{:?}", r.h.stop_request());
        // At the start: the account holds 1 of the contract, and our orders net 0 (a buy and a sell, both filled).
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            for (n, side) in [(1, "buy"), (2, "sell")] {
                b.orders.push(OOrd { id: format!("o-{n}"), cid: format!("fa-2026-09-18-demo-SPYOPT-{n:04}"), symbol: OSYM.into(), side: side.into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            }
        }
        let (_, s) = orig_with("g3-m16-start", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn m19_two_option_positions_at_the_start_refuse_the_run_even_when_one_is_ours() {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            b.extra_positions.push((OTHER_SYM.into(), 1));
            // G5: the second position is ours too (in the ledger), so the reconcile passes and the count of control 6 a refuses.
            b.orders.push(OOrd { id: "o-2".into(), cid: "fa-2026-09-18-demo-SPYOPT-0002".into(), symbol: OTHER_SYM.into(), side: "buy".into(), qty: 1, limit: "5.00".into(), status: "filled".into(), avg: None });
        }
        let (_, s) = orig_with("g3-m19", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("holds 2 option positions"), "both positions are ours; the count alone refuses");
        // A second position that is not ours: the reconcile refuses.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
            b.extra_positions.push((OTHER_SYM.into(), 1));
        }
        let (_, s) = orig_with("g3-m19-foreign", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("position not ours"));
    }

    #[test]
    fn m18_and_m20_the_option_flag_and_the_capital_share_range_are_checked() {
        let text = envelope_text();
        // M18: [options] long_only = false is refused by the constants (the code allows long options only).
        let from = "long_only = true              # a: a long call or put";
        assert!(text.contains(from));
        let e = check_envelope_constants(&parse_envelope(&text.replacen(from, "long_only = false             # a: a long call or put", 1)).unwrap()).unwrap_err();
        assert!(e.contains("options.long_only"), "{e}");
        // M20: `admit` itself refuses a capital share outside (0, 100] (no check of the constants runs before it here).
        let task = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        for (share, ok) in [("0.0", false), ("-1.0", false), ("100.5", false), ("100.0", true), ("0.1", true)] {
            let env = parse_envelope(&text.replacen("capital_share_pct = 5.0", &format!("capital_share_pct = {share}"), 1)).unwrap();
            let r = admit(&task, &env, "2026-11-30");
            assert_eq!(r.is_ok(), ok, "{share}: {r:?}");
            if !ok {
                assert!(r.unwrap_err().contains("not in (0, 100]"), "{share}");
            }
        }
    }

    // ---- MAJ 6: the admission is strict

    #[test]
    fn the_task_file_and_the_envelope_refuse_an_unknown_field() {
        let good = tasks_text();
        assert!(parse_order_tasks(&good).is_ok());
        // A field of a task that the code does not know (max_qty = 50) and a key of the file (live = true).
        let with_qty = good.replacen("poll_secs = 5", "poll_secs = 5\nmax_qty = 50", 1);
        let e = parse_order_tasks(&with_qty).unwrap_err();
        assert!(e.contains("unknown field") && e.contains("max_qty"), "{e}");
        let with_live = format!("live = true\n{good}");
        let e = parse_order_tasks(&with_live).unwrap_err();
        assert!(e.contains("unknown field") && e.contains("live"), "{e}");
        assert!(parse_order_tasks(&good.replacen("poll_secs = 5", "poll_secs = 5\nlive = true", 1)).is_err());
        // The envelope: a top-level key, and a key inside a table.
        let env = envelope_text();
        assert!(parse_envelope(&env).is_ok());
        assert!(parse_envelope(&format!("max_qty = 50\n{env}")).unwrap_err().contains("unknown field"));
        for (from, to) in [("margin = false", "margin = false\nmax_qty = 50"), ("allowed = true", "allowed = true\nlive = true"), ("paper_only = true", "paper_only = true\nlive = true"), ("daily_loss_pct = 2.0", "daily_loss_pct = 2.0\nx = 1")] {
            let e = parse_envelope(&env.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains("unknown field"), "{from}: {e}");
        }
        // The same through the report of `fa algo admit`.
        assert!(admit_report(Path::new("."), &env, &with_qty, "2026-11-30", &mut |f| panic!("no task names a report: {f}")).is_err());
    }

    #[test]
    fn a_task_with_a_future_owner_word_an_unknown_strategy_or_no_task_is_not_admitted() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let base = parse_order_tasks(&tasks_text()).unwrap().remove(1);
        let e = admit(&OrderTask { owner_word: "2026-12-01".into(), ..base.clone() }, &env, "2026-11-30").unwrap_err();
        assert!(e.contains("owner word is dated 2026-12-01, after today"), "{e}");
        assert!(admit(&OrderTask { owner_word: "2026-11-30".into(), ..base.clone() }, &env, "2026-11-30").is_ok(), "the day of the word is fine");
        let e = admit(&OrderTask { strategy: "momentum".into(), ..base.clone() }, &env, "2026-11-30").unwrap_err();
        assert!(e.contains("strategy 'momentum' is not a strategy of the code"), "{e}");
        let (lines, all) = admit_report(Path::new("."), &envelope_text(), "", "2026-11-30", &mut |f| panic!("no task names a report: {f}")).unwrap();
        assert!(!all && lines.iter().any(|l| l.contains("the file has no task")), "{lines:?}");
    }

    // ---- gate G3, cycle 3

    #[test]
    fn the_strike_search_goes_from_the_money_up_to_15_percent_above_and_stops_at_the_first_strike_that_passes() {
        // Invented values. The account is 100,000 USD: the debit cap is 250 USD (5% of the sleeve of 5,000 USD). Spot 700.05.
        // 700, 701, 702 are over the cap; 704 is inside the cap (200 USD) but has an open interest of 400; 706 passes everything (150 USD); 708 would pass too.
        let rows: [(i64, f64, f64, f64); 6] = [(700_000, 10.0, 10.4, 900.0), (701_000, 9.0, 9.4, 900.0), (702_000, 8.0, 8.4, 900.0), (704_000, 1.9, 2.0, 400.0), (706_000, 1.4, 1.5, 900.0), (708_000, 1.0, 1.1, 900.0)];
        let contracts: Vec<_> = rows.iter().map(|(k, _, _, oi)| contract(&format!("SPY261012C{k:08}"), Some(*oi))).collect();
        let quotes: Vec<_> = rows.iter().map(|(k, b, a, _)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-search", contracts.clone(), quotes.clone(), w.clone(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = oposts(&r);
        assert_eq!(p.len(), 1, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), ("SPY261012C00706000", "1.50"));
        // The request: one contract list from about the money (2 USD below) to 15% above the quote; one request of snapshots for the candidates.
        let ranges = r.ranges.borrow();
        assert_eq!(ranges.len(), 1);
        assert!((ranges[0].0 - 698.05).abs() < 1e-9 && (ranges[0].1 - 700.05 * 1.15).abs() < 1e-9, "{ranges:?}");
        assert_eq!(*r.quote_reqs.borrow(), vec![6], "one snapshot request for the candidates");
        drop(ranges);
        // The JOURNAL shows the candidates tried before the chosen one, with the reason of each (Quality, 2026-12-02).
        let line = r.buf.lines().into_iter().rfind(|v| v["kind"] == "paper_contract").unwrap();
        let tried: Vec<String> = line["tried_before"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(tried.len(), 4, "{tried:?}");
        for (k, why) in [("00700000", "over 5% of the sleeve"), ("00701000", "over 5% of the sleeve"), ("00702000", "over 5% of the sleeve"), ("00704000", "below 500")] {
            assert!(tried.iter().any(|t| t.contains(k) && t.contains(why)), "{k}: {tried:?}");
        }
        assert_eq!(line["symbol"], "SPY261012C00706000");
        // None passes: all strikes are over the cap or have a low open interest: no order.
        let none: Vec<_> = contracts.iter().filter(|c| !c.symbol.contains("C00706") && !c.symbol.contains("C00708")).cloned().collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-none", none, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        let t = refusal_text(&r);
        assert!(t.contains("no strike of the expiry 2026-10-12 passes") && t.contains("over 5% of the sleeve capital") && t.contains("below 500"), "{t}");
    }

    #[test]
    fn many_strikes_are_read_in_chunks_and_the_search_stops_at_the_first_chunk_with_a_pass() {
        // 45 strikes over the cap: the third chunk of 20 has the first strike that passes. Three snapshot requests, not 45.
        let mut rows = vec![];
        for k in 0..45i64 {
            let strike = 700_000 + k * 500;
            let ask = if k == 41 { 1.5 } else { 30.0 };
            rows.push((strike, ask - 0.1, ask));
        }
        let contracts: Vec<_> = rows.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes: Vec<_> = rows.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-chunks", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 699.9, 700.0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        assert_eq!(*r.quote_reqs.borrow(), vec![20, 20, 5]);
        // An early pass stops at the first chunk.
        let mut rows2 = rows.clone();
        rows2[1].2 = 1.5;
        rows2[1].1 = 1.4;
        let contracts: Vec<_> = rows2.iter().map(|(k, _, _)| contract(&format!("SPY261012C{k:08}"), Some(900.0))).collect();
        let quotes: Vec<_> = rows2.iter().map(|(k, b, a)| quote(&format!("SPY261012C{k:08}"), Some(*b), Some(*a), 2)).collect();
        let w = oworld();
        w.borrow_mut().equity = 100_000.0;
        let (mut r, s) = orig_with("g3c3-chunks-early", contracts, quotes, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 699.9, 700.0));
        assert_eq!(*r.quote_reqs.borrow(), vec![20]);
    }

    #[test]
    fn a_sell_to_close_is_never_sent_after_a_stop_or_a_kill() {
        // After a stop (control 4) the run sends no order at all, the close included.
        let mut r = orig("g3c3-stop-sell");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.stop(Stop::Until, &spy(T0 + 1000), None);
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 2000));
        assert_eq!(oposts(&r).len(), 1, "only the entry");
        assert!(refusal_text(&r).contains("the run is stopped"), "{}", refusal_text(&r));
        // With the kill file present the close is refused too.
        let mut r = orig("g3c3-kill-sell");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        decide(&mut r.h, 1, Side::Sell, 1, &spy(T0 + 2000));
        assert_eq!(oposts(&r).len(), 1);
        assert!(refusal_text(&r).contains("kill file"), "{}", refusal_text(&r));
    }

    #[test]
    fn a_dcf_stocks_task_is_admitted_with_the_sleeve_history_and_its_send_needs_the_first_build_date() {
        let env = parse_envelope(&envelope_text()).unwrap();
        let tasks = parse_order_tasks(&tasks_text()).unwrap();
        let committed = tasks.iter().find(|t| t.sleeve == SLEEVE_DCF).expect("the task is back with the scorecard (phase 3)").clone();
        // The first build is admitted (PR 477, Quality and Risk, 2026-12-04). The rest of the task equals the example; the checks below
        // use the task without the date.
        assert_eq!(committed.first_build_date.as_deref(), Some("2026-12-08"));
        let dcf = OrderTask { first_build_date: None, ..committed };
        assert_eq!(dcf, parse_order_tasks(DCF_TASK_EXAMPLE).unwrap().remove(0));
        admit(&dcf, &env, "2026-12-01").unwrap();
        // Another strategy on the sleeve, the strategy targets on another sleeve, or a symbol in the task: refused.
        for (t, want) in [
            (OrderTask { strategy: "demo".into(), ..dcf.clone() }, "the strategy targets runs the sleeve dcf-stocks only"),
            (OrderTask { sleeve: "spy-a".into(), ..dcf.clone() }, "the strategy targets runs the sleeve dcf-stocks only"),
            (OrderTask { symbol: "SPY".into(), ..dcf.clone() }, "the task names no symbol"),
            (OrderTask { end: "2027-03-31".into(), ..dcf.clone() }, "the envelope allows 92"),
        ] {
            let e = admit(&t, &env, "2026-12-01").unwrap_err();
            assert!(e.contains(want), "{want}: {e}");
        }
        let tasks = vec![dcf.clone()];
        // --send of the task is refused while first_build_date is not set; with it, the task check goes on.
        let req = TaskRequest { name: "paper-dcf-stocks", strategy: "targets", symbol: "", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "15:55", instrument: Instrument::Stock, sleeve: "dcf-stocks" };
        assert!(check_order_task(&req, &tasks, "2026-12-01").unwrap_err().contains("first_build_date is not set"));
        let with = vec![OrderTask { first_build_date: Some("2026-12-02".into()), ..dcf.clone() }];
        assert!(check_order_task(&req, &with, "2026-12-01").is_ok());
    }

    // ---- the trading window (section 8, "Trading window")

    #[test]
    fn the_window_has_fixed_times_and_moves_with_an_early_close() {
        let hm = |h: i64, m: i64| h * 3600 + m * 60;
        let normal = window_for(hm(16, 0));
        assert_eq!(normal, Window { earliest: hm(9, 35), no_new: hm(15, 45), latest: hm(15, 55) });
        // 2026-12-24 closes at 13:00: the last two times are 15 and 5 minutes before it.
        let early = window_for(hm(13, 0));
        assert_eq!(early, Window { earliest: hm(9, 35), no_new: hm(12, 45), latest: hm(12, 55) });
        let buy = |w: &Window, t: i64| window_refusal(w, t, Side::Buy);
        let sell = |w: &Window, t: i64| window_refusal(w, t, Side::Sell);
        assert!(buy(&normal, hm(9, 34) + 59).unwrap().contains("no order before 09:35") && sell(&normal, hm(9, 34)).is_some());
        assert!(buy(&normal, hm(9, 35)).is_none() && sell(&normal, hm(9, 35)).is_none());
        assert!(buy(&normal, hm(15, 44) + 59).is_none());
        assert!(buy(&normal, hm(15, 45)).unwrap().contains("opens or adds"), "a buy is refused from 15:45");
        assert!(sell(&normal, hm(15, 45)).is_none() && sell(&normal, hm(15, 54) + 59).is_none(), "a closing sell may go until 15:55");
        assert!(sell(&normal, hm(15, 55)).unwrap().contains("no order from 15:55") && buy(&normal, hm(15, 55)).is_some());
        assert!(buy(&early, hm(12, 44)).is_none() && buy(&early, hm(12, 45)).is_some() && sell(&early, hm(12, 54)).is_none() && sell(&early, hm(12, 55)).is_some());
    }

    #[test]
    fn a_stock_run_sends_no_order_outside_the_window_and_a_closing_sell_goes_until_15_55() {
        let mut r = rig("win-stock");
        let at = |hh: i64, mm: i64, ss: i64| ny_ms("2026-09-21", hh, mm) + ss * 1000;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(9, 34, 59), 100.0, 100.1));
        assert!(posts(&r).is_empty() && r.buf.text().contains("no order before 09:35"), "{}", r.buf.text());
        decide(&mut r.h, 1, Side::Buy, 1, &inp(at(9, 35, 0), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "09:35 is inside the window");
        // The position is held. A sell that closes it goes at 15:45 and until 15:55; a buy would not.
        decide(&mut r.h, 2, Side::Sell, 1, &inp(at(15, 54, 59), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "{}", r.buf.text());
        decide(&mut r.h, 3, Side::Buy, 1, &inp(at(15, 45, 0), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2);
        assert!(r.buf.text().contains("opens or adds to a position from 15:45"), "{}", r.buf.text());
        decide(&mut r.h, 4, Side::Buy, 1, &inp(at(15, 55, 0), 100.0, 100.1));
        decide(&mut r.h, 5, Side::Sell, 1, &inp(at(15, 55, 1), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "nothing from 15:55");
    }

    #[test]
    fn on_an_early_close_day_the_window_moves_with_the_close_and_the_run_needs_the_calendar() {
        // The calendar says that today closes at 13:00 (the fixture of 2026-12-24 has the same close): 12:45 and 12:55 are the two last times.
        let mut r = rig_with("win-early", "", 60, false);
        r.w.borrow_mut().calendar_close = Some("13:00".into());
        started(&mut r).unwrap();
        assert_eq!(r.h.day_close, Some(13 * 3600));
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 44), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        decide(&mut r.h, 1, Side::Sell, 1, &inp(at(12, 55), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "no order from 12:55");
        decide(&mut r.h, 2, Side::Sell, 1, &inp(at(12, 54), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 2, "a closing sell at 12:54");
        // A normal day: 12:45 is nothing special.
        let mut r = rig("win-normal");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 45), 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1);
        // The calendar cannot be read: the stock run does not start (fail closed), and sends and reads nothing more.
        let mut r = rig_with("win-nocal", "", 60, false);
        r.w.borrow_mut().calendar_close = None;
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("market calendar is not readable") && e.contains("does not start"), "{e}");
        assert!(posts(&r).is_empty());
    }

    #[test]
    fn the_option_run_uses_the_window_and_the_calendar_of_the_day_too() {
        // 2026-09-21 is an early-close day in this fixture (13:00).
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().iter_mut().for_each(|(d, c)| {
            if d == "2026-09-21" {
                *c = "13:00".into();
            }
        });
        let (mut r, s) = orig_with("win-opt", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        r.clock.set(at(12, 45) / 1000);
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(12, 45), 700.0, 700.1));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("from 12:45"), "{}", refusal_text(&r));
        r.clock.set(at(12, 44) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at(12, 44) / 1000 - 2);
        decide(&mut r.h, 1, Side::Buy, 1, &inp(at(12, 44), 700.0, 700.1));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // The calendar has no entry for today: the run does not start.
        let w = oworld();
        w.borrow_mut().calendar.as_mut().unwrap().retain(|(d, _)| d != "2026-09-21");
        let (_, s) = orig_with("win-opt-noday", base_contracts(), vec![], w, true);
        assert!(s.unwrap_err().contains("not a trading day"), "today must be in the calendar");
    }

    #[test]
    fn flat_at_close_sells_our_position_between_15_45_and_15_55_and_the_default_leaves_it() {
        let at = |hh: i64, mm: i64, ss: i64| ny_ms("2026-09-21", hh, mm) + ss * 1000;
        let mut r = rig("flat-on");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 44, 59), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1, "before 15:45 nothing");
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        let p = posts(&r);
        assert_eq!(p.len(), 2, "{}", r.buf.text());
        let b: Value = serde_json::from_str(p[1].body.as_ref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap(), b["qty"].as_str().unwrap()), ("sell", "100.20", "day", "1"), "a limit at the bid");
        // Flat now: no second sell.
        r.h.poll(&inp(at(15, 47, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 2);
        // The default: the position stays.
        let mut r = rig("flat-off");
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1);
        // After 15:55 nothing, and never after a stop.
        let mut r = rig("flat-late");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.poll(&inp(at(15, 55, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1);
        let mut r = rig("flat-stopped");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(at(10, 0, 0), 100.0, 100.1));
        r.h.stop(Stop::Until, &inp(at(15, 45, 0), 100.0, 100.1), None);
        r.h.poll(&inp(at(15, 46, 0), 100.2, 100.3));
        assert_eq!(posts(&r).len(), 1, "no order after a stop");
    }

    #[test]
    fn flat_at_close_sells_the_option_at_the_bid_in_the_closing_window() {
        let at = |hh: i64, mm: i64| ny_ms("2026-09-21", hh, mm);
        let mut r = orig("flat-opt");
        r.h.flat_at_close = true;
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.clock.set(at(15, 46) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at(15, 46) / 1000 - 2);
        r.h.poll(&inp(at(15, 46), 700.0, 700.1));
        let p = oposts(&r);
        assert_eq!(p.len(), 2, "{}", refusal_text(&r));
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap()), (OSYM, "sell", "10.00"));
    }

    #[test]
    fn a_task_has_the_full_session_by_default_and_a_shorter_window_needs_its_reason() {
        let env = parse_envelope(&envelope_text()).unwrap();
        // The committed file without its windows: every task then has the full session.
        let text: String = tasks_text().lines().filter(|l| !l.starts_with("latest_until") && !l.starts_with("window_reason")).map(|l| format!("{l}\n")).collect();
        let tasks = parse_order_tasks(&text).unwrap();
        assert!(tasks.iter().all(|t| t.latest_until.is_none() && t.latest() == "15:55" && !t.flat_at_close), "no latest_until: the envelope time, no flat at close");
        for t in &tasks {
            admit(t, &env, "2026-11-30").unwrap();
        }
        // The run argument is checked against the default too.
        let req = TaskRequest { name: "paper-spy-step-a", strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "15:55", instrument: Instrument::Stock, sleeve: "spy-a" };
        assert!(check_order_task(&req, &tasks, "2026-11-30").is_ok());
        assert!(check_order_task(&TaskRequest { until: "15:56", ..req }, &tasks, "2026-11-30").is_err());
        // An earlier end needs a window_reason.
        let base = tasks[0].clone();
        let short = OrderTask { latest_until: Some("11:55".into()), ..base.clone() };
        assert!(admit(&short, &env, "2026-11-30").unwrap_err().contains("needs a window_reason"));
        assert!(admit(&OrderTask { window_reason: Some("  ".into()), ..short.clone() }, &env, "2026-11-30").unwrap_err().contains("needs a window_reason"));
        assert!(admit(&OrderTask { window_reason: Some("the hypothesis trades the morning only".into()), ..short }, &env, "2026-11-30").is_ok());
        // The unknown keys stay refused; the new keys parse.
        assert!(parse_order_tasks(&tasks_text().replacen("poll_secs = 5", "poll_secs = 5\nflat_at_close = true\nwindow_reason = \"x\"", 1)).is_ok());
        assert!(parse_order_tasks(&tasks_text().replacen("poll_secs = 5", "poll_secs = 5\nnope = 1", 1)).is_err());
    }

    #[test]
    fn a_day_that_reached_the_cap_and_refused_the_next_order_is_risk_pass_with_a_cap_reached_line() {
        let e = report_env();
        // 5 orders and 5 cancels are 10 of 10. The next order was refused at the cap (the journal has it). No breach.
        let mut d = rep_data();
        d.orders = (1..=5).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        let journal = json!({"kind": "paper_refused", "reasons": ["10 orders today: the cap is 10 (cap reached)"]}).to_string();
        let r = evaluate_report(&d, "2026-09-21", &e, Some(&journal));
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l.contains("cap reached (10 of 10 orders a day)") && l.contains("not a breach")), "{:?}", r.lines);
        // It does not block the start of the next day.
        assert!(breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| panic!("asked for a file")).is_ok());
        // One cancel more is 11: a breach.
        d.orders.push(rep_order(6, OSYM, Side::Buy, 1, 0, 0.0, 10.4, 700));
        assert!(evaluate_report(&d, "2026-09-21", &e, None).verdict().starts_with("RISK BREACH"));
    }

    #[test]
    fn the_refusal_at_the_cap_stops_the_run_as_a_planned_stop() {
        let mut r = rig("cap-stop");
        r.w.borrow_mut().fill = false;
        r.h.orders_today = LIMITS.orders_per_day;
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        assert!(posts(&r).is_empty());
        assert!(r.h.stop_request().unwrap().contains("cap reached"), "{:?}", r.h.stop_request());
    }

    // ---- gate G3, cycle 2 of the window commit

    #[test]
    fn the_tenth_order_never_makes_eleven_and_the_day_is_cap_reached_not_a_breach() {
        // The probe: 4 orders that were cancelled at their TTL (8) and 1 filled buy (9). Before the fix a 10th order went, did not fill, and its own
        // TTL cancel made 11. Now the 10th is refused (its cancel would not fit), and the run stops as the planned stop "cap reached".
        let mut r = rig("cap-probe");
        r.w.borrow_mut().fill = false;
        for k in 0..4i64 {
            let t = T0 + k * 40_000;
            decide(&mut r.h, k as usize, Side::Buy, 1, &inp(t, 100.0, 100.1));
            r.h.poll(&inp(t + 31_000, 100.0, 100.1));
            r.h.poll(&inp(t + 33_000, 100.0, 100.1));
        }
        assert_eq!(r.h.orders_today, 8);
        r.w.borrow_mut().fill = true;
        decide(&mut r.h, 4, Side::Buy, 1, &inp(T0 + 200_000, 100.0, 100.1));
        assert_eq!((posts(&r).len(), r.h.orders_today), (5, 9));
        r.w.borrow_mut().fill = false;
        decide(&mut r.h, 5, Side::Sell, 1, &inp(T0 + 240_000, 100.0, 100.1));
        r.h.poll(&inp(T0 + 271_000, 100.0, 100.1));
        r.h.poll(&inp(T0 + 273_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 5, "no 10th order");
        assert!(r.h.orders_today <= LIMITS.orders_per_day, "{}", r.h.orders_today);
        assert!(r.h.stop_request().unwrap().contains("cap reached"), "{:?}", r.h.stop_request());
        // The same day in the report: 5 orders, 4 cancels (9) and a refusal at the cap: RISK PASS with "cap reached".
        let e = report_env();
        let mut d = rep_data();
        d.orders = (1..=4).map(|n| rep_order(n, OSYM, Side::Buy, 1, 0, 0.0, 10.4, n as i64 * 100)).collect();
        d.orders.push(rep_order(5, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 500));
        d.positions = vec![(OSYM.into(), UNITS_PER_SHARE)];
        d.prices.option_close = vec![(OSYM.into(), "2026-09-21".into(), 10.4)];
        let journal = json!({"kind": "paper_refused", "reasons": ["9 orders today: the cap is 10 (cap reached)"]}).to_string();
        let rep = evaluate_report(&d, "2026-09-21", &e, Some(&journal));
        assert_eq!(rep.verdict(), "RISK PASS", "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("cap reached (9 of 10 orders a day)")), "{:?}", rep.lines);
        assert!(breach_gate(&d, &e, "spy-a", &scan_dates(&d), &mut |_| panic!("asked for a file")).is_ok(), "it does not block the next start");
    }

    #[test]
    fn a_start_on_the_expiry_day_reads_the_calendar_back_and_writes_the_alert() {
        // A call of ours bought on 2026-10-09 expires on Monday 2026-10-12. A start on the expiry day must still know the trading days before it.
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 9.0;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-10-09-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "9.00".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("g3-expiry-day", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, false);
        s.unwrap();
        let day = ny_ms("2026-10-12", 9, 40);
        r.h.start(day, Ok(2.0e9), &r.dir.join("peak.json")).unwrap();
        let cal = r.log.borrow().iter().find(|q| q.url.contains("/v2/calendar")).cloned().unwrap();
        assert!(cal.url.contains("start=2026-09-28"), "14 days back: {}", cal.url);
        r.h.poll(&spy(day + 5_000));
        let a = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_alert").expect("an ALERT on the expiry day");
        assert!(a["alert"].as_str().unwrap().contains("PAST") && a["alert"].as_str().unwrap().contains("2026-10-09"), "{a}");
        // The second guard: a calendar with no trading day before the expiry makes the ALERT due all the same.
        let only: Vec<serde_json::Value> = vec![json!({"date": "2026-10-12", "open": "09:30", "close": "16:00"})];
        let c = option::MarketCalendar::parse(&serde_json::Value::Array(only)).unwrap();
        assert!(option::alert_line(OSYM, "2026-10-12", day / 1000, Some(&c)).is_some());
    }

    // ---- the engine position follows the broker

    /// Buys once at T0 (with an optional limit) while flat; sells whenever it holds a position after one minute (like the demo: it sells only what it holds).
    struct BuyThenSell(Option<f64>);
    impl Strategy for BuyThenSell {
        fn name(&self) -> &'static str {
            "demo"
        }
        fn params(&self) -> String {
            String::new()
        }
        fn on_input(&mut self, i: &Input, pos: i64) -> Vec<Intent> {
            if i.read_ms == T0 && pos == 0 {
                vec![Intent { side: Side::Buy, qty: 1, limit: self.0 }]
            } else if i.read_ms >= T0 + 60_000 && pos > 0 {
                vec![Intent { side: Side::Sell, qty: pos, limit: None }]
            } else {
                vec![]
            }
        }
    }

    fn engine_cfg(dir: &Path) -> Config {
        Config { max_pos: 1, long_only: true, max_loss: 1e9, spread_share: 1.0, latency_ms: 0, fee: 0.0, until_secs: 15 * 3600 + 55 * 60, stop_file: dir.join("STOP"), kill_file: None, feed: "test".into() }
    }

    #[test]
    fn a_buy_that_the_simulator_fills_and_the_broker_cancels_unfilled_leaves_the_engine_flat_and_the_sell_signal_makes_no_order() {
        let r = rig("sync-down");
        r.w.borrow_mut().fill = false; // the broker never fills: the TTL cancel ends the order with 0 filled
        let (log, buf, dir) = (r.log.clone(), r.buf.clone(), r.dir.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(None), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!(e.position(), 1, "the simulator filled the buy");
        assert!(e.on_input(&inp(T0 + 31_000, 100.0, 100.1))); // the TTL cancel is sent
        assert!(e.on_input(&inp(T0 + 33_000, 100.0, 100.1))); // the read shows canceled, filled 0
        assert_eq!(e.position(), 0, "the engine follows the broker");
        assert!(e.journal.iter().any(|v| v["kind"] == "broker_sync" && v["broker_qty"] == 0 && v["simulator_qty"] == 1 && v["pos"] == 0), "{:?}", e.journal);
        let sync = buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["broker_filled_qty"].as_i64(), sync["simulator_filled_qty"].as_i64(), sync["broker_status"].as_str()), (Some(0), Some(1), Some("canceled")));
        // Four minutes later the rule would sell a held position: it holds none, so no order and no refusal.
        assert!(e.on_input(&inp(T0 + 240_000, 100.5, 100.6)));
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 1, "the entry only: no order is sent to make the two agree, and no sell");
        assert!(buf.lines().iter().all(|v| v["kind"] != "paper_refused"), "no refusal: {}", buf.text());
        assert!(e.on_input(&inp(T0 + 245_000, 100.5, 100.6)), "the run goes on");
        // The cash follows too: the simulator buy at 100.10 is undone, so the P&L is 0 at any price.
        assert!(e.finish().pnl_net.abs() < 1e-9);
    }

    #[test]
    fn a_fill_at_the_broker_that_the_simulator_did_not_make_syncs_the_engine_up_to_one() {
        // The limit 100.05 is below the simulator price (the ask 100.10): the simulator cancels; the broker fills at the limit at once.
        let r = rig("sync-up");
        let (log, buf, dir, w) = (r.log.clone(), r.buf.clone(), r.dir.clone(), r.w.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(Some(100.05)), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!((w.borrow().pos, e.position()), (1, 1), "the broker holds 1, and the engine follows it");
        let sync = buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["broker_filled_qty"].as_i64(), sync["simulator_filled_qty"].as_i64()), (Some(1), Some(0)));
        assert!(e.journal.iter().any(|v| v["kind"] == "broker_sync" && v["pos"] == 1 && v["price"] == 100.05), "{:?}", e.journal);
        // The rule can now sell the position that the broker holds.
        assert!(e.on_input(&inp(T0 + 60_000, 100.2, 100.3)));
        let posts: Vec<Req> = log.borrow().iter().filter(|q| q.method == Method::Post).cloned().collect();
        assert_eq!(posts.len(), 2);
        assert!(posts[1].body.as_deref().unwrap().contains("\"side\":\"sell\""));
    }

    #[test]
    fn a_dry_run_and_an_order_with_equal_fills_make_no_sync() {
        let r = rig("sync-none");
        let (buf, dir) = (r.buf.clone(), r.dir.clone());
        let mut e = Engine::new(engine_cfg(&dir), BuyThenSell(None), None).with_hook(Box::new(r.h));
        assert!(e.on_input(&inp(T0, 100.0, 100.1)));
        assert!(e.on_input(&inp(T0 + 1_000, 100.0, 100.1)));
        assert_eq!(e.position(), 1);
        assert!(buf.lines().iter().all(|v| v["kind"] != "paper_sync"));
        assert!(e.journal.iter().all(|v| v["kind"] != "broker_sync"));
    }

    #[test]
    fn a_fill_in_the_cancel_race_is_synced_and_the_next_buy_is_refused_by_the_broker_position() {
        // The simulator did not fill the buy (its limit was broken); the broker order stays open; the TTL cancel arrives after the broker filled it.
        let mut r = rig("sync-race");
        {
            let mut w = r.w.borrow_mut();
            w.fill = false;
            w.fill_on_cancel = true;
        }
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 100.0, 100.1));
        r.h.sim_result(0, &json!({"kind": "cancel", "reason": "limit", "qty": 1}));
        r.h.poll(&inp(T0 + 31_000, 100.0, 100.1)); // the TTL cancel: the broker says it filled first
        r.h.poll(&inp(T0 + 33_000, 100.0, 100.1)); // the read of the order shows filled 1
        assert_eq!((r.w.borrow().pos, r.h.broker_pos), (1, 1));
        let sync = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_sync").expect("a paper_sync journal line");
        assert_eq!((sync["simulator_filled_qty"].as_i64(), sync["broker_filled_qty"].as_i64(), sync["broker_status"].as_str()), (Some(0), Some(1), Some("filled")));
        assert_eq!(r.h.take_syncs().len(), 1, "the engine gets the difference");
        // The next buy: refresh() reads the broker position (1) before the send, so the size limit refuses it.
        decide(&mut r.h, 1, Side::Buy, 1, &inp(T0 + 40_000, 100.0, 100.1));
        assert_eq!(posts(&r).len(), 1, "no second buy");
        assert!(r.buf.text().contains("position would be 2"), "{}", r.buf.text());
    }

    // ================================================================ G5: the sleeves run at the same time on one account

    /// A hook of `sleeve` on a shared world (a second process on the same account). `None`: the old id form of spy-a.
    fn rig_on(name: &str, w: &Rc<RefCell<World>>, sleeve: Option<&str>) -> Rig {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 90);
        if let Some(sl) = sleeve {
            h = h.with_sleeve(sl);
        }
        Rig { h, buf, log, w: w.clone(), dir }
    }

    fn sleeve_order(w: &Rc<RefCell<World>>, cid: &str, side: &str, status: &str) {
        let n = w.borrow().orders.len() + 1;
        w.borrow_mut().orders.push(Ord1 { id: format!("g5-{n}"), cid: cid.into(), side: side.into(), qty: 1, limit: "700.00".into(), status: status.into() });
    }

    #[test]
    fn the_known_sleeve_of_an_id_and_the_ids_of_a_sleeve() {
        for (cid, want) in [
            ("fa-2026-12-01-spy-a-demo-SPY-0001", Some("spy-a")),
            ("fa-2026-12-01-spy-opt-b-demo-SPYOPT-0001", Some("spy-opt-b")),
            ("fa-2026-12-01-dcf-stocks-demo-SPY-0001", Some("dcf-stocks")),
            ("fa-2026-11-27-demo-SPY-0003", Some("spy-a")),
            ("fa-2026-11-27-demo-SPYOPT-0003", Some("spy-opt-b")),
            ("fa-2026-12-01-other-demo-SPY-0001", None),
            ("person-own-order", None),
            ("fa-2026-13-01-spy-a-demo-SPY-0001", None),
        ] {
            assert_eq!(known_sleeve_of(cid), want, "{cid}");
        }
        assert!(is_sleeve_id("fa-2026-12-01-dcf-stocks-demo-SPY-0001", "dcf-stocks", "demo", "SPY"));
        assert!(!is_sleeve_id("fa-2026-12-01-dcf-stocks-demo-SPY-0001", "spy-a", "demo", "SPY"), "another sleeve's id is not ours");
        assert!(is_sleeve_id("fa-2026-11-27-demo-SPY-0003", "spy-a", "demo", "SPY") && !is_sleeve_id("fa-2026-11-27-demo-SPY-0003", "dcf-stocks", "demo", "SPY"));
    }

    #[test]
    fn the_sum_of_the_sleeve_ledgers_equals_the_broker_total_after_a_part_fill_of_each() {
        // Invented orders: spy-a bought 2 and 1 was filled (then cancelled); dcf-stocks bought 3 and 2 were filled; a person's order is not in a ledger.
        let list = vec![
            json!({"id": "1", "client_order_id": "fa-2026-12-01-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-12-01T15:00:00Z"}),
            json!({"id": "2", "client_order_id": "fa-2026-12-01-dcf-stocks-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "3", "filled_qty": "2", "filled_avg_price": "701", "submitted_at": "2026-12-01T15:01:00Z"}),
            json!({"id": "3", "client_order_id": "person-1", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "1", "filled_qty": "0", "submitted_at": "2026-12-01T15:02:00Z"}),
        ];
        let led = ledger_orders(&list).unwrap();
        assert_eq!(led.len(), 2);
        let pos = ledger_positions(&led);
        assert_eq!((pos["SPY"]["spy-a"], pos["SPY"]["dcf-stocks"]), (UNITS_PER_SHARE, 2 * UNITS_PER_SHARE));
        assert!(reconcile(&[("SPY".into(), 3 * UNITS_PER_SHARE)], &led).is_ok(), "1 + 2 = 3");
        for (broker, why) in [(4, "a share with no prefix"), (2, "a share of ours closed by someone else")] {
            let e = reconcile(&[("SPY".into(), broker * UNITS_PER_SHARE)], &led).unwrap_err();
            assert!(e.contains("position not ours") && e.contains("spy-a 1") && e.contains("dcf-stocks 2"), "{why}: {e}");
        }
        assert!(reconcile(&[("SPY".into(), 3 * UNITS_PER_SHARE), ("AAPL".into(), 5 * UNITS_PER_SHARE)], &led).unwrap_err().contains("AAPL: the broker holds 5"), "a manual position in another symbol");
        // A sleeve that is short in its own ledger is refused even when the sum agrees (long only by sleeve).
        let mut short = led.clone();
        short.push(LedgerOrder { cid: "fa-2026-12-01-spy-a-demo-SPY-0002".into(), sleeve: "spy-a", symbol: "SPY".into(), side: Side::Sell, filled_units: 2 * UNITS_PER_SHARE });
        assert!(reconcile(&[("SPY".into(), UNITS_PER_SHARE)], &short).is_err());
        // Through two hooks on one account: part fills of 1 of 2 for each sleeve, the broker holds 2: each sleeve starts with its own 1.
        let w = world();
        w.borrow_mut().pos = 2;
        let hist = vec![
            json!({"id": "a1", "client_order_id": "fa-2026-09-18-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-09-18T15:00:00Z"}),
            json!({"id": "b1", "client_order_id": "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "canceled", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2026-09-18T15:01:00Z"}),
        ];
        w.borrow_mut().all_override = Some(Value::Array(hist).to_string());
        let mut a = rig_on("g5-part-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-part-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        assert_eq!((a.h.broker_pos, b.h.broker_pos), (1, 1));
    }

    #[test]
    fn the_order_history_is_read_in_pages_and_each_order_once() {
        // 1,100 invented orders, a page of 500 at a time from `after` (the boundary second is read again; the ids keep each order once).
        let orders: Vec<Value> = (0..1100).map(|i| json!({"id": format!("o{i}"), "client_order_id": format!("person-{i}"), "submitted_at": crate::usage::format_utc(1_800_000_000 + i / 3)})).collect();
        let mut calls = 0;
        let all = read_order_history(
            &mut |path: &str| {
                calls += 1;
                let after = path.split("after=").nth(1).and_then(|r| r.split('&').next()).unwrap();
                let t = crate::market::alpaca::parse_rfc3339(after).unwrap();
                let page: Vec<Value> = orders.iter().filter(|o| crate::market::alpaca::parse_rfc3339(o["submitted_at"].as_str().unwrap()).unwrap() > t).take(MAX_ORDER_LIST).cloned().collect();
                Ok(Value::Array(page))
            },
            LEDGER_FROM,
        )
        .unwrap();
        assert_eq!(all.len(), 1100);
        assert!(calls >= 3);
        // A read error is an error (fail closed).
        assert!(read_order_history(&mut |_| Err("HTTP 500".to_string()), LEDGER_FROM).unwrap_err().contains("order history"));
    }

    #[test]
    fn a_sell_of_sleeve_a_is_refused_when_a_holds_nothing_and_b_holds_one_share() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("g5-sell-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-sell-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        assert_eq!((a.h.broker_pos, b.h.broker_pos), (0, 1));
        // The broker total is 1, but it is B's share: A never sells it (long only by sleeve).
        decide(&mut a.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&a).is_empty());
        assert!(a.buf.text().contains("would make the position negative (position 0"), "{}", a.buf.text());
        assert_eq!(w.borrow().pos, 1, "B's share stays");
        // B may sell its own share.
        decide(&mut b.h, 0, Side::Sell, 1, &inp(T0 + 2000, 700.0, 700.1));
        assert_eq!(posts(&b).len(), 1, "{}", b.buf.text());
        assert_eq!(w.borrow().pos, 0);
    }

    #[test]
    fn an_open_order_of_another_sleeve_is_expected_and_an_opposite_one_makes_the_order_wait() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        // B has an open sell of its share. A starts (another sleeve's open order is expected) and wants to buy: the order waits, the run goes on.
        sleeve_order(&w, "fa-2026-09-21-dcf-stocks-demo-SPY-0001", "sell", "accepted");
        let mut a = rig_on("g5-wash-a", &w, Some("spy-a"));
        started(&mut a).unwrap();
        decide(&mut a.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&a).is_empty(), "no order opposite to B's open sell");
        assert!(a.h.stop_request().is_none(), "a wait is not a stop");
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_wait" && v["reason"].as_str().unwrap().contains("wash trade")), "{}", a.buf.text());
        // The same side is not opposite: an open buy of B lets A buy.
        w.borrow_mut().orders.last_mut().unwrap().side = "buy".into();
        decide(&mut a.h, 1, Side::Buy, 1, &inp(T0 + 2000, 700.0, 700.1));
        assert_eq!(posts(&a).len(), 1, "{}", a.buf.text());
        // An open order with no known prefix stops the sleeve; one of its own sleeve that this process did not send stops it too.
        let w2 = world();
        let mut c = rig_on("g5-foreign", &w2, Some("spy-a"));
        started(&mut c).unwrap();
        sleeve_order(&w2, "person-own-order", "buy", "accepted");
        decide(&mut c.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(c.h.stop_request().unwrap().contains("no known sleeve prefix"), "{:?}", c.h.stop_request());
        let w3 = world();
        let mut d = rig_on("g5-twin", &w3, Some("spy-a"));
        started(&mut d).unwrap();
        sleeve_order(&w3, "fa-2026-09-21-spy-a-demo-SPY-0042", "buy", "accepted");
        decide(&mut d.h, 0, Side::Buy, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(d.h.stop_request().unwrap().contains("another process") && d.h.stop_request().unwrap().contains("sleeve spy-a"), "{:?}", d.h.stop_request());
        // At the start: an open order of the sleeve itself (an earlier firing) refuses; one of another sleeve does not.
        let w4 = world();
        sleeve_order(&w4, "fa-2026-09-21-spy-a-demo-SPY-0007", "buy", "accepted");
        assert!(started(&mut rig_on("g5-own-open", &w4, Some("spy-a"))).unwrap_err().contains("earlier firing"));
        assert!(started(&mut rig_on("g5-other-open", &w4, Some("dcf-stocks"))).is_ok());
    }

    #[test]
    fn a_manual_position_with_no_prefix_blocks_the_start_of_every_sleeve_and_is_a_breach_in_the_report() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        sleeve_order(&w, "person-own-order", "buy", "filled");
        w.borrow_mut().pos = 2;
        for (name, sl) in [("g5-manual-a", "spy-a"), ("g5-manual-b", "dcf-stocks")] {
            let mut r = rig_on(name, &w, Some(sl));
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("position not ours") && e.contains("SPY: the broker holds 2, the sleeve ledgers sum to 1"), "{sl}: {e}");
            assert!(posts(&r).is_empty());
        }
        // The report of today has the BREACH line, and the gate asks for the CLEARED file.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-dcf-stocks-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), 2 * UNITS_PER_SHARE)];
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(r.breaches.iter().any(|b| b.contains("position not ours") && b.contains("holds 2 SPY") && b.contains("sum to 1")), "{:?}", r.breaches);
        let e = breach_gate(&d, &report_env(), "spy-a", &scan_dates(&d), &mut |f| Ok(f != "trading/algo/CLEARED-2026-09-21")).unwrap_err();
        assert!(e.contains("CLEARED-2026-09-21") && e.contains("position not ours"), "{e}");
    }

    #[test]
    fn the_account_daily_loss_stop_stops_both_sleeves() {
        let w = world();
        let mut a = rig_on("g5-acct-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-acct-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        // The account falls 2.5% below the equity of the day before (invented values).
        {
            let mut x = w.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 97_500.0;
        }
        a.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        b.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        for (n, r) in [("A", &a), ("B", &b)] {
            assert!(r.h.stop_request().is_some_and(|s| s.contains("account daily loss stop")), "{n}: {:?}", r.h.stop_request());
        }
        // A start on such a day is refused.
        assert!(started(&mut rig_on("g5-acct-c", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        // With no readable equity of the day before, no start (fail closed).
        let w2 = world();
        w2.borrow_mut().last_equity = Some(-1.0);
        assert!(started(&mut rig_on("g5-acct-none", &w2, Some("spy-a"))).unwrap_err().contains("last_equity"));
        // 0.3% below is not a stop (the stop is 2% of the 20% of the sleeves that run: 0.4%).
        let w3 = world();
        {
            let mut x = w3.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 99_700.0;
        }
        let mut c = rig_on("g5-acct-ok", &w3, Some("spy-a"));
        started(&mut c).unwrap();
        c.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        assert!(c.h.stop_request().is_none(), "{:?}", c.h.stop_request());
    }

    #[test]
    fn a_sleeve_stop_stops_only_its_own_sleeve() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("g5-sstop-a", &w, Some("spy-a"));
        let mut b = rig_on("g5-sstop-b", &w, Some("dcf-stocks"));
        started(&mut a).unwrap();
        started(&mut b).unwrap();
        // The daily loss stop of A: 2% of its 15,000 USD is 300 USD. Its share falls from the close of 699 (the base of today) to 398.
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        b.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        assert!(a.h.stop_request().unwrap().contains("daily loss stop of sleeve spy-a"), "{:?}", a.h.stop_request());
        assert!(b.h.stop_request().is_none(), "B holds nothing: it goes on");
        // The sleeve stop (a fall of 10% of the peak VALUE of the sleeve, one basis with the report): a local P&L peak of 1,800 (a peak value of
        // 16,800; 10% is 1,680) 1,801 above the P&L now refuses A's start, and B starts.
        let a2 = rig_on("g5-sstop-a2", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&a2.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        let mut a2 = a2;
        let e = started(&mut a2).unwrap_err();
        assert!(e.contains("the sleeve stop of spy-a") && e.contains("only this sleeve stops"), "{e}");
        assert!(started(&mut rig_on("g5-sstop-b2", &w, Some("dcf-stocks"))).is_ok());
        // The refused start of A2 wrote the marker of its sleeve stop; B2 started (a marker of another sleeve does not hold B). The marker is taken
        // away here to test the stop in the run alone.
        assert_eq!(w.borrow().markers.list.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["fa-stop-spy-a-2026-09-21"]);
        w.borrow_mut().markers.list.clear();
        // In the run: a local peak of 1,600 USD (a peak value of 16,600; 10% is 1,660; the start passes: 1,601 below) and a fall of the share to 598: the P&L is about -102, 1,702
        // below the peak.
        let a3 = rig_on("g5-sstop-a3", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&a3.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1600.0}").unwrap();
        let mut a3 = a3;
        started(&mut a3).unwrap();
        a3.h.poll(&inp(T0 + 5_000, 598.0, 598.1));
        assert!(a3.h.stop_request().unwrap().contains("the sleeve stop of spy-a"), "{:?}", a3.h.stop_request());
    }

    #[test]
    fn a_wash_trade_refusal_of_the_broker_is_a_refusal_not_an_api_error() {
        let mut r = rig("g5-wash-reject");
        r.w.borrow_mut().post_override = Some(Ok((403, json!({"code": 40310000, "message": "potential wash trade detected. use complex orders"}).to_string())));
        for k in 0..4 {
            decide(&mut r.h, k, Side::Buy, 1, &inp(T0 + k as i64 * 20_000, 700.0, 700.1));
        }
        assert_eq!(r.h.api_errors, 0, "not an API error");
        assert!(r.h.stop_request().is_none(), "four refusals do not end the run");
        assert!(r.buf.text().contains("refused a possible wash trade"), "{}", r.buf.text());
        assert!(r.log.borrow().iter().all(|q| !q.url.contains("by_client_order_id")), "no read by client id: no order exists");
        // Another HTTP 403 is an API error, as before.
        let mut r = rig("g5-other-403");
        r.w.borrow_mut().post_override = Some(Ok((403, "{\"message\":\"forbidden\"}".into())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 700.0, 700.1));
        assert_eq!(r.h.api_errors, 1);
    }

    #[test]
    fn control_6_e_by_the_program_sells_the_call_to_close_from_14_30_of_the_day_before_the_last_trading_day() {
        // The call expires on Monday 2026-10-12; the fixture calendar makes Friday 2026-10-09 the last trading day before it.
        let mut r = orig("g5-6e");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1);
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        // The expiry is Monday 10-12: T (the last trading day before it) is Friday 10-09 and T-1 is Thursday 10-08. The window opens at 14:30 of T-1.
        tick(&mut r, at("2026-10-07", 15, 40), 12.0);
        tick(&mut r, at("2026-10-08", 14, 29), 12.0);
        assert_eq!(oposts(&r).len(), 1, "not two days before, not before 14:30 of T-1");
        tick(&mut r, at("2026-10-08", 14, 30), 12.003);
        let p = oposts(&r);
        assert_eq!(p.len(), 2, "{}", r.buf.text());
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap()), (OSYM, "sell", "12.01", "day"), "a limit at least the bid, a day order");
        assert!(r.buf.text().contains("6 e: the close window"));
        assert_eq!(r.w.borrow().pos, 0, "closed (the mock fills at once)");
        // The ALERT stays.
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_alert"));
        // Never after a stop or a kill: a held call, a stop, then the close window: no sell.
        let mut r = orig("g5-6e-stopped");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.stop(Stop::Until, &spy(T0 + 1000), None);
        tick(&mut r, at("2026-10-09", 14, 35), 12.0);
        assert_eq!(oposts(&r).len(), 1);
        let mut r = orig("g5-6e-kill");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        tick(&mut r, at("2026-10-08", 14, 35), 12.0);
        assert_eq!(oposts(&r).len(), 1, "a kill file: no order");
        // A refused close (a crossed quote) is tried again after 30 s.
        let mut r = orig("g5-6e-retry");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.quotes.borrow_mut()[0] = quote(OSYM, Some(12.5), Some(12.2), 0);
        r.clock.set(at("2026-10-09", 14, 31) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at("2026-10-09", 14, 31) / 1000);
        r.h.poll(&inp(at("2026-10-09", 14, 31), 700.0, 700.1));
        assert!(refusal_text(&r).contains("crossed"), "a crossed quote: the close is refused and tried again: {}", refusal_text(&r));
        tick(&mut r, at("2026-10-09", 14, 31) + 10_000, 12.0);
        assert_eq!(oposts(&r).len(), 1, "within 30 s: no second try");
        tick(&mut r, at("2026-10-09", 14, 32), 12.0);
        assert_eq!(oposts(&r).len(), 2, "the next try after 30 s");
        // The decision of 2026-11-30: also after the person's deadline (15:00) and on the expiry day itself.
        for (name, ms) in [("g5-6e-late", at("2026-10-09", 15, 30)), ("g5-6e-expiry-day", at("2026-10-12", 10, 0))] {
            let mut r = orig(name);
            decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
            tick(&mut r, ms, 12.0);
            assert_eq!(oposts(&r).len(), 2, "{name}: the program sells to close: {}", r.buf.text());
        }
    }

    #[test]
    fn control_6_e_by_the_program_is_one_working_order_repriced_at_most_every_5_minutes_inside_the_cap() {
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        let mut r = orig("g5-6e-working");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true; // the close does not fill
        let t0 = at("2026-10-09", 14, 30);
        tick(&mut r, t0, 12.0);
        assert_eq!(oposts(&r).len(), 2);
        // The order works on: no cancel after 30 s, and no second order while it is open.
        for k in 1..=8 {
            tick(&mut r, t0 + k * 30_000, 11.9);
        }
        let deletes = r.log.borrow().iter().filter(|q| q.method == Method::Delete).count();
        assert_eq!((deletes, oposts(&r).len()), (0, 2), "one working order, no 30-second cancel");
        let patches = |r: &ORig| r.log.borrow().iter().filter(|q| q.method == Method::Patch).cloned().collect::<Vec<_>>();
        assert!(patches(&r).is_empty(), "no reprice before 5 minutes");
        // After 5 minutes its limit follows the bid: one replacement, a new client id of the sleeve's prefix, a limit at least the bid.
        let before = r.h.orders_today;
        tick(&mut r, t0 + 300_000, 11.903);
        let p = patches(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!(r.h.orders_today, before + 1, "a replacement counts as an order");
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["limit_price"].as_str(), Some("11.91"));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-10-09-spy-opt-b-demo-SPYOPT-"), "{b}");
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_replace"));
        // Within the next 5 minutes: no second reprice.
        tick(&mut r, t0 + 400_000, 11.5);
        assert_eq!(patches(&r).len(), 1);
        // Each replacement counts; it needs 2 free orders (itself and one for a person's close). At cap - 2 it goes; then at cap - 1 it holds.
        r.h.orders_today = LIMITS.orders_per_day - 2;
        tick(&mut r, t0 + 700_000, 11.0);
        assert_eq!((patches(&r).len(), r.h.orders_today), (2, LIMITS.orders_per_day - 1), "at cap - 2 a reprice goes and counts");
        tick(&mut r, t0 + 1_100_000, 10.5);
        assert_eq!(patches(&r).len(), 2, "at cap - 1 it holds its last order at its limit");
        assert!(r.buf.text().contains("the cap of the day has no room"));
        assert_eq!(r.h.orders_today, LIMITS.orders_per_day - 1, "one order stays free for a person's close");
    }

    // ---- the close window one trading day earlier, the close-only run, two processes (T-20261202-option-close-early)

    /// A world in which the option sleeve holds one call (bought on 2026-10-01; it expires on Monday 2026-10-12).
    fn held_world() -> Rc<RefCell<OWorld>> {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 10.4;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        w
    }

    /// A hook of the option sleeve on a shared world, started at `ms` (a close-only run when `close_only`), with a bid of 12.00.
    fn orig_at(name: &str, w: &Rc<RefCell<OWorld>>, close_only: bool, ms: i64) -> (ORig, Result<Vec<String>, String>) {
        orig_build(name, base_contracts(), vec![quote(OSYM, Some(12.0), Some(12.2), 0)], w.clone(), true, close_only, ms)
    }

    /// The clock of the fixture and a fresh quote at `ms`, with the bid `bid`.
    fn set_now(r: &ORig, ms: i64, bid: f64) {
        r.clock.set(ms / 1000);
        r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
        r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
    }

    /// `close_only_run` with a clock that the loop moves (a wait of `poll_ms`), until `until` (New York hours and minutes).
    fn co_run(r: &mut ORig, from_ms: i64, until: (i64, i64), poll_ms: u64) -> CloseOnlyEnd {
        let t = Rc::new(std::cell::Cell::new(from_ms));
        set_now(r, from_ms, 12.0);
        let (clock, quotes, t1, t2) = (r.clock.clone(), r.quotes.clone(), t.clone(), t.clone());
        let mut now = move || t1.get();
        let mut sleep = move |ms: u64| {
            t2.set(t2.get() + ms as i64);
            clock.set(t2.get() / 1000);
            quotes.borrow_mut()[0].quote_t = Some(t2.get() / 1000 - 1);
        };
        r.h.close_only_run(&mut now, &mut sleep, poll_ms, until.0 * 3600 + until.1 * 60)
    }

    fn all_posts(r: &ORig) -> Vec<Value> {
        oposts(r).iter().map(|q| serde_json::from_str(q.body.as_deref().unwrap()).unwrap()).collect()
    }

    const FIXED_ID: &str = "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0000";

    #[test]
    fn the_close_only_run_ends_at_once_with_no_option_and_waits_for_the_close_window() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        // The sleeve holds no option: one line, exit 0, no order.
        let (mut r, s) = orig_at("co-flat", &oworld(), true, t0);
        s.unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert_eq!(end, CloseOnlyEnd::NoOption("close-only: the sleeve spy-opt-b holds no option".into()));
        assert_eq!((end.code(), end.line().as_str()), (0, "close-only: the sleeve spy-opt-b holds no option"));
        assert!(r.log.borrow().iter().all(|q| q.method == Method::Get), "no POST, no PATCH, no DELETE");
        // A call is held and its close window opens at 14:30 of Thursday 2026-10-08 (T-1): the day before, one line, exit 0, no order.
        let (mut r, s) = orig_at("co-not-due", &held_world(), true, ny_ms("2026-10-07", 15, 0));
        s.unwrap();
        let end = co_run(&mut r, ny_ms("2026-10-07", 15, 0), (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::NotDue(t) if t.contains("holds SPY261012C00700000") && t.contains("opens 2026-10-08 14:30 New York")), "{end:?}");
        assert_eq!(end.code(), 0);
        assert!(r.log.borrow().iter().all(|q| q.method == Method::Get));
        // 11:35 of T-1: the window opens at 14:30 today, so the run waits (no request while it waits) and then sells the call.
        let (mut r, s) = orig_at("co-waits", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        let gets = r.log.borrow().len();
        let end = co_run(&mut r, ny_ms("2026-10-08", 11, 35), (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Filled(_)), "{end:?}: {}", r.buf.text());
        let p = all_posts(&r);
        assert_eq!(p.len(), 1);
        let sent = r.buf.lines().iter().find(|v| v["kind"] == "paper_order").and_then(|v| v["t_ms"].as_i64()).unwrap_or(0);
        assert!(sent >= ny_ms("2026-10-08", 14, 30), "not before 14:30 of T-1");
        assert!(r.log.borrow().len() - gets < 40, "no request loop while it waits: {}", r.log.borrow().len() - gets);
        // A kill file written during the wait ends the run at once: Refused, no order, and no more sleep.
        let (mut r, s) = orig_at("co-kill-wait", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        let t = Rc::new(std::cell::Cell::new(ny_ms("2026-10-08", 11, 35)));
        set_now(&r, t.get(), 12.0);
        let (t1, t2, stop, sleeps) = (t.clone(), t.clone(), r.dir.join("STOP"), Rc::new(std::cell::Cell::new(0u32)));
        let (sl1, sl2) = (sleeps.clone(), sleeps.clone());
        let mut now = move || t1.get();
        let mut sleep = move |ms: u64| {
            sl1.set(sl1.get() + 1);
            t2.set(t2.get() + ms as i64);
            if sl1.get() == 10 {
                std::fs::write(&stop, "stop").unwrap();
            }
        };
        let end = r.h.close_only_run(&mut now, &mut sleep, 5_000, 15 * 3600 + 55 * 60);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("kill file")), "{end:?}");
        assert_eq!(sl2.get(), 10, "no sleep after the kill file");
        assert!(oposts(&r).is_empty());
        // The window opens after the end time of the run: the run ends at once.
        let (mut r, s) = orig_at("co-not-due-until", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        assert!(matches!(co_run(&mut r, ny_ms("2026-10-08", 11, 35), (14, 0), 5_000), CloseOnlyEnd::NotDue(_)));
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn the_close_only_run_sells_the_call_with_the_deterministic_client_id_and_reports_the_end() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        let w = held_world();
        let (mut r, s) = orig_at("co-fill", &w, true, t0);
        s.unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Filled(_)) && end.line().starts_with("CLOSE FILLED: ") && end.code() == 0, "{end:?}");
        let p = all_posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!((p[0]["side"].as_str(), p[0]["symbol"].as_str(), p[0]["limit_price"].as_str(), p[0]["time_in_force"].as_str(), p[0]["client_order_id"].as_str()), (Some("sell"), Some(OSYM), Some("12.00"), Some("day"), Some(FIXED_ID)));
        assert_eq!(w.borrow().pos, 0);
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_close_only_end"));
        // A close that does not fill before the end time: CLOSE NOT FILLED, exit 1, one working order, no cancel (it ends itself at the close of the day).
        let w = held_world();
        let (mut r, s) = orig_at("co-notfilled", &w, true, t0);
        s.unwrap();
        w.borrow_mut().hold = true;
        let end = co_run(&mut r, t0, (14, 40), 30_000);
        assert!(matches!(&end, CloseOnlyEnd::NotFilled(t) if t.contains("still held")) && end.line().starts_with("CLOSE NOT FILLED: ") && end.code() == 1, "{end:?}");
        assert_eq!(oposts(&r).len(), 1, "one working order, no second close while it is open");
        assert!(r.log.borrow().iter().all(|q| q.method != Method::Delete), "the working close is left at the broker");
        assert_eq!(w.borrow().pos, 1);
        // The next close of the day (the first one was cancelled by a person) has a counter id, not the deterministic one.
        let w = held_world();
        let (mut r, s) = orig_at("co-second-id", &w, false, t0);
        s.unwrap();
        w.borrow_mut().hold = true;
        set_now(&r, t0, 12.0);
        r.h.poll(&inp(t0, 700.0, 700.1));
        w.borrow_mut().orders.iter_mut().find(|o| o.cid == FIXED_ID).unwrap().status = "canceled".into();
        for k in 1..=2 {
            set_now(&r, t0 + k * 31_000, 12.0);
            r.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        let ids: Vec<String> = all_posts(&r).iter().map(|b| b["client_order_id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids, vec![FIXED_ID.to_string(), "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0001".to_string()], "the main loop makes the same first id");
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn the_close_only_run_never_sends_an_order_that_opens_or_adds_and_keeps_the_cap_of_the_day() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        let (mut r, s) = orig_at("co-never-buys", &held_world(), true, t0);
        s.unwrap();
        // At the one place that every order passes: a buy of the call, a buy of the stock, a sell of the stock.
        for (side, sym) in [(Side::Buy, OSYM), (Side::Buy, "SPY"), (Side::Sell, "SPY"), (Side::Buy, OTHER_SYM)] {
            r.h.submit(Tracked { side, symbol: sym.into(), qty: 1, limit: 12.0, mult: 100, decision_ms: t0, ..Tracked::blank() });
        }
        assert!(oposts(&r).is_empty(), "{}", r.buf.text());
        assert_eq!(refusal_text(&r).matches("close-only run: only a sell to close of an option contract goes").count(), 4, "{}", refusal_text(&r));
        // The decision path of the engine (a buy signal) cannot open either.
        decide(&mut r.h, 0, Side::Buy, 1, &spy(t0));
        assert!(oposts(&r).is_empty());
        // The cap of the day: at 9 orders the close (and its possible cancel) does not fit: refused, the run ends, nothing is sent.
        let (mut r, s) = orig_at("co-cap", &held_world(), true, t0);
        s.unwrap();
        r.h.orders_today = LIMITS.orders_per_day - 1;
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("cap reached")) && end.line().starts_with("CLOSE REFUSED: ") && end.code() == 1, "{end:?}");
        assert!(oposts(&r).is_empty());
        // A kill file: no order.
        let (mut r, s) = orig_at("co-kill", &held_world(), true, t0);
        s.unwrap();
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("kill file")), "{end:?}");
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn two_processes_send_one_close_the_second_waits_or_follows_the_first() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        // (a) The close-only run sends first; the main loop sees the open order of its sleeve and sends none, and it does not stop.
        let w = held_world();
        w.borrow_mut().hold = true;
        let (mut c, s) = orig_at("2p-a-co", &w, true, t0);
        s.unwrap();
        let (mut m, s) = orig_at("2p-a-main", &w, false, t0);
        s.unwrap();
        set_now(&c, t0, 12.0);
        assert!(c.h.close_only_tick(t0).is_none());
        assert_eq!(all_posts(&c).len(), 1);
        for k in 1..=3 {
            set_now(&m, t0 + k * 31_000, 12.0);
            m.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        assert!(oposts(&m).is_empty(), "the main loop sends no second close while an order of the sleeve is open: {}", m.buf.text());
        assert!(m.h.stop_request().is_none(), "waiting is not a stop: {:?}", m.h.stop_request());
        assert!(m.buf.text().contains("no close now"), "{}", m.buf.text());
        assert_eq!(w.borrow().orders.iter().filter(|o| o.side == "sell").count(), 1);
        // The close of the close-only run fills: the main loop sees its call gone and ends as a planned stop that names the sleeve's own close,
        // not as an exercise or a person's close.
        {
            let mut x = w.borrow_mut();
            x.orders.iter_mut().filter(|o| o.side == "sell").for_each(|o| o.status = "filled".into());
            x.pos = 0;
        }
        let t1 = t0 + 4 * 31_000 + OPTION_POSITION_EVERY_MS;
        set_now(&m, t1, 12.0);
        m.h.poll(&inp(t1, 700.0, 700.1));
        let why = m.h.failed.clone().unwrap_or_default();
        assert!(why.contains("sold to close by another process of the sleeve") && why.contains(FIXED_ID) && why.contains("not a breach"), "{why}: {}", m.buf.text());
        assert!(oposts(&m).is_empty());

        // (b) The main loop sends first; the close-only run starts with that order open (no refusal at the start), takes it over, reprices it, and sees the fill.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().submitted_at = crate::usage::format_utc(t0 / 1000);
        let (mut m, s) = orig_at("2p-b-main", &w, false, t0);
        s.unwrap();
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!(all_posts(&m).len(), 1);
        let (mut c, s) = orig_at("2p-b-co", &w, true, t0 + 2_000);
        let lines = s.expect("a close-only run starts while the close of the main loop is open");
        assert!(lines.iter().any(|l| l.contains("close-only run follows")), "{lines:?}");
        set_now(&c, t0 + 3_000, 12.0);
        assert!(c.h.close_only_tick(t0 + 3_000).is_none());
        assert!(oposts(&c).is_empty(), "no second close");
        assert!(c.h.tracked.iter().any(|t| t.open() && t.working && t.client_order_id == FIXED_ID), "the open close is followed");
        // The bid falls: within 5 minutes of the order's submit time no reprice; after them the close-only run reprices the order it follows (one
        // replacement; a new client id of the sleeve).
        set_now(&c, t0 + 10_000, 11.5);
        assert!(c.h.close_only_tick(t0 + 10_000).is_none());
        assert!(c.log.borrow().iter().all(|q| q.method != Method::Patch), "no reprice before 5 minutes: {}", c.buf.text());
        let t5 = t0 + 5 * 60_000 + 1_000;
        set_now(&c, t5, 11.5);
        assert!(c.h.close_only_tick(t5).is_none());
        let patches: Vec<Req> = c.log.borrow().iter().filter(|q| q.method == Method::Patch).cloned().collect();
        assert_eq!(patches.len(), 1, "{}", c.buf.text());
        let b: Value = serde_json::from_str(patches[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["limit_price"].as_str(), Some("11.50"));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-10-08-spy-opt-b-demo-SPYOPT-"));
        // The replacement fills at the broker: the close-only run ends with CLOSE FILLED.
        {
            let mut x = w.borrow_mut();
            x.orders.iter_mut().find(|o| o.status == "accepted").unwrap().status = "filled".into();
            x.pos = 0;
        }
        set_now(&c, t5 + 4_000, 11.5);
        let end = c.h.close_only_tick(t5 + 4_000);
        assert!(matches!(end, Some(CloseOnlyEnd::Filled(_))), "{end:?}: {}", c.buf.text());

        // (c) A race: both pass the reads, the other process sends the id a moment before this one. The broker refuses the duplicate: "another process
        // sent the close", not an API error and not a stop; the next loops wait.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().race_cid = Some(FIXED_ID.into());
        let (mut m, s) = orig_at("2p-c-main", &w, false, t0);
        s.unwrap();
        let before = m.h.orders_today;
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!(oposts(&m).len(), 1, "one attempt: {}", m.buf.text());
        assert_eq!((m.h.api_errors, m.h.stop_request(), m.h.orders_today), (0, None, before), "the refused duplicate is no API error, no stop and no order of this process");
        assert!(m.buf.text().contains("another process sent the close of the day"), "{}", m.buf.text());
        for k in 1..=3 {
            set_now(&m, t0 + k * 31_000, 12.0);
            m.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        assert_eq!(oposts(&m).len(), 1, "no second POST while the other close is open");
        assert!(m.h.stop_request().is_none());
        assert_eq!(m.h.orders_today, before + 1, "the next read of the orders of the sleeve counts the order of the other process");

        // (d) The same race when the broker answers 409 (not 422): the same read-back by client id, the same result.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().race_cid = Some(FIXED_ID.into());
        w.borrow_mut().race_status = 409;
        let (mut m, s) = orig_at("2p-d-main", &w, false, t0);
        s.unwrap();
        let before = m.h.orders_today;
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!((oposts(&m).len(), m.h.api_errors, m.h.stop_request(), m.h.orders_today), (1, 0, None, before), "409: {}", m.buf.text());
        assert!(m.buf.text().contains("another process sent the close of the day"), "{}", m.buf.text());
    }

    #[test]
    fn a_new_entry_is_refused_when_its_close_window_is_open_already() {
        // An expiry of 7 days (the shortest that the rule takes) on the plain calendar: Monday 2026-09-28; T = Friday 09-25, T-1 = Thursday 09-24: the
        // window is not open on Monday 09-21, so the entry goes.
        let contracts = vec![contract("SPY260928C00700000", Some(900.0))];
        let q = vec![quote("SPY260928C00700000", Some(10.0), Some(10.4), 2)];
        let (mut r, s) = orig_with("b-window-ok", contracts.clone(), q.clone(), oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // A calendar with only 09-21 and 09-28 as trading days (holidays between): T = 09-21 has no T-1, so the window starts early (fail closed) and is open.
        let w = oworld();
        w.borrow_mut().calendar = Some(vec![("2026-09-21".into(), "16:00".into()), ("2026-09-28".into(), "16:00".into())]);
        let (mut r, s) = orig_with("b-window-open", contracts, q, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("close window of 6 e"), "{}", refusal_text(&r));
    }

    #[test]
    fn the_report_breaches_when_a_call_is_held_at_the_end_of_a_day_inside_its_close_window() {
        let e = report_env();
        // The call SPY261012C00700000 expires on Monday 2026-10-12: T = Friday 10-09, T-1 = Thursday 10-08.
        let cal = option::MarketCalendar::parse(&serde_json::Value::Array(plain_calendar().iter().map(|(d, c)| json!({"date": d, "close": c})).collect())).unwrap();
        let buy = ReportOrder { date: "2026-10-01".into(), cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, -86_400 * 20) };
        let mut d = rep_data();
        d.orders = vec![buy.clone()];
        d.calendar = cal.clone();
        let has = |d: &ReportData, date: &str| evaluate_report(d, date, &e, None).breaches.iter().any(|b| b.starts_with("6 e: the call SPY261012C00700000 is still held at the end of"));
        assert!(!has(&d, "2026-10-07"), "the day before T-1: not in the window");
        assert!(has(&d, "2026-10-08") && has(&d, "2026-10-09") && has(&d, "2026-10-11"), "from T-1 on, while the call is held");
        let b = evaluate_report(&d, "2026-10-08", &e, None).breaches.into_iter().find(|b| b.starts_with("6 e:")).unwrap();
        assert!(b.contains("is still held at the end of 2026-10-08, inside its close window (expiry 2026-10-12): close it before the expiry") && b.contains("2026-10-08 14:30"), "{b}");
        // Closed on T-1 (a sell with the date of T-1): no breach on that date; the day before is not a case either.
        let sell = ReportOrder { date: "2026-10-08".into(), cid: "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0000".into(), ..rep_order(2, OSYM, Side::Sell, 1, 1, 12.0, 12.0, 0) };
        let mut closed = d.clone();
        closed.orders.push(sell);
        assert!(!has(&closed, "2026-10-08") && !has(&closed, "2026-10-09"));
        // The expiry event on the expiry day takes the call out of the ledger: held until 10-11, gone at the end of 10-12.
        let mut expired = d.clone();
        expired.events = vec![OptEvent { kind: "OPEXP".into(), date: "2026-10-12".into(), symbol: OSYM.into(), qty: 1 }];
        assert!(has(&expired, "2026-10-11") && !has(&expired, "2026-10-12"));
        // A call of another sleeve (the old id of step A has no call) and a stock position are not a case; no call held: none.
        let mut none = rep_data();
        none.calendar = cal;
        assert!(!has(&none, "2026-10-09"));
        // The calendar was not read: the window starts 7 days before the expiry (fail closed), and the text says so.
        let mut nocal = d.clone();
        nocal.calendar = Default::default();
        assert!(!has(&nocal, "2026-10-04") && has(&nocal, "2026-10-05"));
        assert!(evaluate_report(&nocal, "2026-10-05", &e, None).breaches.iter().any(|b| b.contains("calendar was not read")));
        // The held call at the end of the date is known for a past date, not only for today: the function reads the ledger up to the date.
        assert_eq!(held_options_at_end(&d, SLEEVE_OPTION, "2026-10-05"), vec![(OSYM.to_string(), UNITS_PER_SHARE)]);
        assert!(held_options_at_end(&d, SLEEVE_OPTION, "2026-09-30").is_empty());
    }

    #[test]
    fn a_replace_chain_with_a_part_fill_on_the_first_and_the_rest_on_the_last_gives_the_right_ledger() {
        // Invented orders of spy-a: A (2 shares, 1 filled) is replaced by B, B by C; C fills the rest. Two readings of a replacement's quantity:
        // B and C have the rest (1), or the whole (2) with the earlier fill in their filled quantity. Both must give 2 shares once.
        let o = |id: &str, n: u32, qty: &str, fq: &str, avg: Option<&str>, status: &str, replaces: Option<&str>, by: Option<&str>| json!({"id": id, "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": qty, "filled_qty": fq, "filled_avg_price": avg, "status": status, "replaces": replaces, "replaced_by": by, "submitted_at": format!("2026-09-21T14:0{n}:00Z")});
        let rest = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("B")), o("B", 2, "1", "0", None, "replaced", Some("A"), Some("C")), o("C", 3, "1", "1", Some("702"), "filled", Some("B"), None)];
        let whole = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("B")), o("B", 2, "2", "1", Some("700"), "replaced", Some("A"), Some("C")), o("C", 3, "2", "2", Some("701"), "filled", Some("B"), None)];
        for (name, list) in [("the rest", rest), ("the whole", whole)] {
            let list = follow_replace_chains(list).unwrap();
            let led = ledger_orders(&list).unwrap();
            assert_eq!(ledger_positions(&led)["SPY"]["spy-a"], 2 * UNITS_PER_SHARE, "{name}");
            assert!(reconcile(&[("SPY".into(), 2 * UNITS_PER_SHARE)], &led).is_ok(), "{name}");
            // The cash: 1 at 700 and 1 at 702 (the second fill alone).
            let own = parse_order_list(&list, "spy-a", "demo", "SPY", &|s| s == "SPY", 1, None).unwrap();
            let cash: f64 = own.iter().map(DayOrder::cash_flow).sum();
            assert!((cash + 1402.0).abs() < 1e-6, "{name}: {cash}");
            // The report reads the same: 3 orders (each replacement counts as an order), 2 shares filled.
            let rep = parse_report_list(&list).unwrap();
            assert_eq!((rep.len(), rep.iter().map(|r| r.filled_qty).sum::<i64>()), (3, 2), "{name}");
        }
        // A chain whose fields do not agree, or a replaced order that is not in the history: fail closed.
        let bad = vec![o("A", 1, "2", "1", Some("700"), "replaced", None, Some("X")), o("B", 2, "1", "0", None, "accepted", Some("A"), None)];
        assert!(follow_replace_chains(bad).is_err());
        assert!(follow_replace_chains(vec![o("B", 2, "1", "0", None, "accepted", Some("GONE"), None)]).is_err());
    }

    #[test]
    fn a_start_with_fills_and_no_source_of_the_daily_closes_refuses() {
        // The production default of `PaperHook::new` has no source of the closes (the tests set one): the peak cannot be rebuilt, so no start.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_build("no-closes", &w, "spy-a", |h| h.with_no_closes());
        assert!(started(&mut r).unwrap_err().contains("no source of the daily closes"));
        // A sleeve with no fill needs no close.
        let mut r = rig_build("no-closes-flat", &world(), "spy-a", |h| h.with_no_closes());
        assert!(started(&mut r).is_ok());
    }

    #[test]
    fn after_a_notice_a_person_closes_what_the_event_left_and_a_run_is_still_refused() {
        // Invented: spy-opt-b bought 1 call on 09-18; it was exercised today (OPEXC): the account holds 100 SPY of the option sleeve and no call.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
            x.notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-21", "symbol": OSYM, "qty": "-1"}));
            x.extra_positions.push(("SPY".into(), 100));
        }
        // The notice still refuses the start of a run.
        let (_, s) = orig_with("notice-run", base_contracts(), vec![], w.clone(), true);
        assert!(s.unwrap_err().contains("expiry, exercise or assignment"));
        // A close by a person starts (the notice named in a note) and sells the 100 shares of the ledger.
        let (mut r, _) = orig_with("notice-close", base_contracts(), vec![], w.clone(), false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_close(false, false);
        let lines = r.h.start(T0, Err("not read".into()), &r.dir.join("peak.json")).unwrap();
        assert!(lines.iter().any(|l| l.contains("OPEXC 2026-09-21") && l.contains("may run after a notice")), "{lines:?}");
        r.h.close_send(T0, Ok((T0 - 500, 700.0, 700.1))).unwrap();
        let p = oposts(&r);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((p.len(), b["symbol"].as_str(), b["side"].as_str(), b["qty"].as_str(), b["limit_price"].as_str()), (1, Some("SPY"), Some("sell"), Some("100"), Some("700.00")));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-opt-b-close-SPYOPT-"));
        let intent = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_intent").unwrap();
        assert!(intent["after_notices"].to_string().contains("OPEXC 2026-09-21"), "the journal line of the order names the notice: {intent}");
        assert!(w.borrow().extra_positions.is_empty(), "the shares are sold");
        // The report: a note that names the notice; the stock sell of the option sleeve's close is not a breach.
        let mut d = rep_data();
        d.orders = vec![
            ReportOrder { date: "2026-09-18".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 10.4, 10.4, -86_400 * 3) },
            ReportOrder { cid: "fa-2026-09-21-spy-opt-b-close-SPYOPT-0002".into(), ..rep_order(2, "SPY", Side::Sell, 100, 100, 700.0, 700.0, 60) },
        ];
        d.events = vec![OptEvent { kind: "OPEXC".into(), date: "2026-09-21".into(), symbol: OSYM.into(), qty: 1 }];
        d.positions = vec![];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.lines.iter().any(|l| l.contains("closing order fa-2026-09-21-spy-opt-b-close-SPYOPT-0002 by a person after the broker notice(s) OPEXC 2026-09-21")), "{:?}", rep.lines);
        assert!(rep.breaches.iter().all(|b| !b.contains("SPYOPT-0002") && !b.contains("position not ours") && !b.contains("short")), "{:?}", rep.breaches);
    }

    // ---- fa algo close, the adjustments, the broker events (Quality and Risk, 2026-11-30)

    fn rig_build(name: &str, w: &Rc<RefCell<World>>, sleeve: &str, f: impl FnOnce(PaperHook) -> PaperHook) -> Rig {
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = f(PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 90).with_sleeve(sleeve));
        Rig { h, buf, log, w: w.clone(), dir }
    }

    fn adj(date: &str, sleeve: &str, symbol: &str, qty: i64) -> Adjustment {
        Adjustment { date: date.into(), sleeve: sleeve.into(), symbol: symbol.into(), qty, reason: "a person closed it by hand after a stop".into(), by_whom: "a person".into() }
    }

    /// A fresh stock quote of the close (quote time ms, bid, ask).
    fn close_quote(bid: f64) -> Result<(i64, f64, f64), String> {
        Ok((T0 - 500, bid, bid + 0.1))
    }

    #[test]
    fn the_close_command_sells_at_most_the_ledger_position_and_never_buys() {
        // The account holds 2 SPY: 1 of spy-a and 1 of dcf-stocks. A close of spy-a sells its own 1, never B's share.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 2;
        let mut r = rig_build("close-ledger", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        let text = r.h.close_send(T0, close_quote(700.003)).unwrap();
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{text}");
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str(), b["qty"].as_str(), b["limit_price"].as_str(), b["time_in_force"].as_str(), b["type"].as_str()), (Some("sell"), Some("1"), Some("700.01"), Some("day"), Some("limit")), "a limit of at least the bid, a day order");
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-a-close-SPY-"), "{b}");
        assert_eq!(w.borrow().pos, 1, "B's share stays");
        // A second close: the sleeve holds nothing now, so nothing is sent (a close never buys).
        let e = r.h.close_send(T0 + 1000, close_quote(700.0)).unwrap_err();
        assert!(e.contains("holds nothing") && e.contains("never buys"), "{e}");
        assert!(posts(&r).iter().all(|q| q.body.as_deref().is_some_and(|b| b.contains("\"sell\""))), "never a buy");
        // The ledger balances: the close has the sleeve prefix, so a run of spy-a starts flat and counts the close in its cap.
        let mut a = rig_on("close-ledger-run", &w, Some("spy-a"));
        started(&mut a).unwrap();
        assert_eq!((a.h.broker_pos, a.h.orders_today), (0, 1));
        // A crossed or old quote refuses the close.
        let w2 = world();
        sleeve_order(&w2, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w2.borrow_mut().pos = 1;
        let mut r = rig_build("close-quote", &w2, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        assert!(r.h.close_send(T0, Ok((T0 - 500, 700.2, 700.1))).unwrap_err().contains("crossed"));
        assert!(r.h.close_send(T0, Ok((T0 - 60_000, 700.0, 700.1))).unwrap_err().contains("s old"));
        assert!(posts(&r).is_empty());
        // The option sleeve: a sell to close of the held call, a limit of at least its bid.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.avg_entry = 10.4;
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        let (mut r, _) = orig_with("close-option", base_contracts(), vec![quote(OSYM, Some(10.003), Some(10.4), 2)], w.clone(), false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_close(false, false);
        r.h.start(T0, Err("not read".into()), &r.dir.join("peak.json")).unwrap();
        r.h.close_send(T0, Err("not used".into())).unwrap();
        let p = oposts(&r);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((p.len(), b["symbol"].as_str(), b["side"].as_str(), b["limit_price"].as_str()), (1, Some(OSYM), Some("sell"), Some("10.01")));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-opt-b-close-SPYOPT-"));
    }

    #[test]
    fn the_close_command_is_refused_after_a_kill_without_after_kill_and_allowed_with_it() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_build("close-kill", &w, "spy-a", |h| h.with_close(false, false));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        assert!(started(&mut r).unwrap_err().contains("needs --after-kill"));
        assert!(posts(&r).is_empty());
        let mut r = rig_build("close-after-kill", &w, "spy-a", |h| h.with_close(true, false));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1);
        let l = r.buf.lines();
        let start = l.iter().find(|v| v["kind"] == "paper_close_start").unwrap();
        assert_eq!((start["after_kill"].as_bool(), start["kill_file_present"].as_bool()), (Some(true), Some(true)), "the journal records the flag");
        assert!(l.iter().any(|v| v["kind"] == "paper_note" && v["note"].as_str().unwrap().contains("--after-kill")));
        // A run of the same sleeve is still refused by the kill file (only the close may run after a kill).
        let mut run = rig_on("close-kill-run", &w, Some("spy-a"));
        std::fs::write(run.dir.join("STOP"), "stop").unwrap();
        started(&mut run).unwrap();
        decide(&mut run.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&run).is_empty());
    }

    #[test]
    fn the_close_command_may_run_after_a_sleeve_stop_and_after_the_account_stop() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        // The sleeve stop: a P&L peak 1,801 USD above the P&L now (10% of the peak value 16,800 is 1,680) refuses a run of spy-a, and a close goes.
        let mut run = rig_on("close-sstop-run", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&run.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        assert!(started(&mut run).unwrap_err().contains("the sleeve stop of spy-a"));
        let mut r = rig_build("close-sstop", &w, "spy-a", |h| h.with_close(false, false));
        std::fs::write(sleeve_peak_path(&r.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("may run after the sleeve stop")), "{lines:?}");
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1);
        // The account daily loss stop: a run is refused, a close goes (the stop is not set in the close either).
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.last_equity = Some(100_000.0);
            x.equity = 97_500.0;
        }
        assert!(started(&mut rig_on("close-astop-run", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        let mut r = rig_build("close-astop", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1, "{}", r.buf.text());
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn at_the_cap_one_closing_order_goes_the_report_shows_a_note_and_a_second_one_is_refused() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for k in 1..=5 {
            sleeve_order(&w, &format!("fa-2026-09-21-spy-a-demo-SPY-{k:04}"), "buy", "canceled");
        }
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.fill = false; // the close does not fill
        }
        // A run is at the cap (5 orders and 5 cancels): it refuses. The close goes once, with the id of the closing order above the cap.
        let mut run = rig_on("cap-run", &w, Some("spy-a"));
        started(&mut run).unwrap();
        decide(&mut run.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&run).is_empty());
        let mut r = rig_build("cap-close", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        let cid = serde_json::from_str::<Value>(p[0].body.as_deref().unwrap()).unwrap()["client_order_id"].as_str().unwrap().to_string();
        assert!(cid.starts_with("fa-2026-09-21-spy-a-closecap-SPY-"), "{cid}");
        assert!(r.h.stop_request().is_none(), "the cap does not stop the close");
        // It is cancelled (not filled); a second close is refused: one closing order above the cap a day.
        w.borrow_mut().orders.last_mut().unwrap().status = "canceled".into();
        let mut r2 = rig_build("cap-close-2", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r2).unwrap();
        let e = r2.h.close_send(T0 + 60_000, Ok((T0 + 59_500, 700.0, 700.1))).unwrap_err();
        assert!(e.contains("a second one is refused"), "{e}");
        assert!(posts(&r2).is_empty());
        // The report: 9 orders of the sleeve (the cap is reached) and the closing order above the cap with its cancel (11 in all): a note, no breach.
        let mut d = rep_data();
        d.orders = (1..=9).map(|n| rep_order(n, "SPY", if n % 2 == 1 { Side::Buy } else { Side::Sell }, 1, 1, 700.0, 700.0, n as i64 * 120)).collect();
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-spy-a-closecap-SPY-0010".into(), status: "canceled".into(), filled_qty: 0, filled_avg: 0.0, ..rep_order(10, "SPY", Side::Sell, 1, 0, 0.0, 700.0, 1300) });
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.prices.spy_raw = vec![("2026-09-21".into(), 700.0)];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.breaches.is_empty(), "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("closing order above the cap by a person") && l.contains("a note, not a breach")), "{:?}", rep.lines);
        // Two of them are a breach.
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-spy-a-closecap-SPY-0011".into(), ..d.orders.last().unwrap().clone() });
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("closing orders above the cap")));
    }

    #[test]
    fn an_adjustment_removes_a_position_so_the_reconcile_passes_after_a_manual_close() {
        // spy-a bought 1 share; a person sold it by hand (no order of ours): the account holds none.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        let e = started(&mut rig_on("adj-none", &w, Some("spy-a"))).unwrap_err();
        assert!(e.contains("position not ours"), "{e}");
        let mut r = rig_build("adj-row", &w, "spy-a", |h| h.with_adjustments(vec![adj("2026-09-21", "spy-a", "SPY", 1)]));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 0);
        // The report: without the row a BREACH; with it none, and the row of the day is printed.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("holds none")));
        d.adjustments = vec![adj("2026-09-21", "spy-a", "SPY", 1)];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.breaches.is_empty(), "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("adjustment of 2026-09-21") && l.contains("sleeve spy-a removes 1 SPY") && l.contains("valued at the last bar value (at least 15 minutes old) of 2026-09-21")), "{:?}", rep.lines);
    }

    #[test]
    fn a_negative_or_too_large_adjustment_fails_closed() {
        let row = |q: &str| format!("[[adjustment]]\ndate = \"2026-09-21\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = {q}\nreason = \"manual close\"\nby_whom = \"a person\"\n");
        assert_eq!(parse_adjustments(&row("1")).unwrap(), vec![Adjustment { reason: "manual close".into(), ..adj("2026-09-21", "spy-a", "SPY", 1) }]);
        for q in ["-1", "0"] {
            assert!(parse_adjustments(&row(q)).unwrap_err().contains("not positive"), "{q}");
        }
        // Larger than the sleeve holds at the end of its date: it would make the sleeve short. Also dated before the buy.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for (name, a) in [("adj-large", adj("2026-09-21", "spy-a", "SPY", 2)), ("adj-early", adj("2026-09-17", "spy-a", "SPY", 1)), ("adj-other", adj("2026-09-21", "dcf-stocks", "SPY", 1))] {
            let mut r = rig_build(name, &w, "spy-a", |h| h.with_adjustments(vec![a]));
            let e = started(&mut r).unwrap_err();
            assert!(e.contains("never makes a sleeve short"), "{name}: {e}");
        }
        // The same in the report: a BREACH.
        let led = vec![LedgerOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), sleeve: "spy-a", symbol: "SPY".into(), side: Side::Buy, filled_units: UNITS_PER_SHARE }];
        assert!(build_ledger(&led, &[], &[adj("2026-09-21", "spy-a", "SPY", 2)]).is_err());
        assert!(build_ledger(&led, &[], &[adj("2026-09-21", "spy-a", "SPY", -1)]).is_err());
    }

    #[test]
    fn an_unknown_field_in_the_adjustments_file_is_refused() {
        let base = "[[adjustment]]\ndate = \"2026-09-21\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = 1\nreason = \"r\"\nby_whom = \"p\"\n";
        assert!(parse_adjustments(base).is_ok());
        // No price and no broker id in a row (decision of 2026-11-30), and no other field.
        for extra in ["price = 700.0", "broker_order_id = \"x\"", "colour = \"red\""] {
            let e = parse_adjustments(&format!("{base}{extra}\n")).unwrap_err();
            assert!(e.contains("unknown field"), "{extra}: {e}");
        }
        assert!(parse_adjustments("[[adjust]]\n").is_err(), "an unknown table");
        assert!(parse_adjustments(&base.replace("spy-a", "spy-z")).unwrap_err().contains("sleeve"));
        // The committed file has no row and parses.
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(ADJUSTMENTS_FILE)).unwrap();
        assert!(parse_adjustments(&committed).unwrap().is_empty());
        assert!(committed.contains("append-only") && committed.contains("Head of Quality and Risk"));
    }

    #[test]
    fn a_broker_expiry_or_exercise_goes_to_the_sleeve_that_holds_the_contract_and_the_ledger_balances() {
        let led = vec![LedgerOrder { cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), sleeve: "spy-opt-b", symbol: OSYM.into(), side: Side::Buy, filled_units: UNITS_PER_SHARE }];
        let ev = |kind: &str| json!([{"activity_type": kind, "date": "2026-10-12", "symbol": OSYM, "qty": "-1"}]);
        // Without the event the broker (no position) and the ledger (1 call) differ.
        assert!(reconcile(&[], &led).is_err());
        let exp = parse_option_events(&ev("OPEXP")).unwrap();
        assert_eq!(exp, vec![OptEvent { kind: "OPEXP".into(), date: "2026-10-12".into(), symbol: OSYM.into(), qty: 1 }]);
        assert!(reconcile(&[], &build_ledger(&led, &exp, &[]).unwrap()).is_ok(), "an expiry: no file row needed");
        // An exercise: the call leaves the sleeve and 100 shares come in, at the strike.
        let exc = parse_option_events(&ev("OPEXC")).unwrap();
        let l = build_ledger(&led, &exc, &[]).unwrap();
        assert!(reconcile(&[("SPY".into(), 100 * UNITS_PER_SHARE)], &l).is_ok());
        assert_eq!(ledger_positions(&l)["SPY"]["spy-opt-b"], 100 * UNITS_PER_SHARE);
        // A contract that no sleeve holds is not ours; two sleeves that hold it: fail closed; an event with no symbol: fail closed.
        assert_eq!(build_ledger(&[], &exp, &[]).unwrap(), vec![]);
        let two = vec![led[0].clone(), LedgerOrder { cid: "fa-2026-10-01-dcf-stocks-demo-SPY-0001".into(), sleeve: "dcf-stocks", ..led[0].clone() }];
        assert!(build_ledger(&two, &exp, &[]).is_err());
        assert!(parse_option_events(&json!([{"activity_type": "OPEXP", "date": "2026-10-12", "qty": "1"}])).is_err());
    }

    #[test]
    fn the_sleeve_peak_is_rebuilt_from_the_broker_history_in_a_new_container_and_the_file_follows_it() {
        // Invented values: spy-a bought 1 share at 700 on 09-18; the close of 09-18 was 2,300 (P&L +1,600); it is 699 now (P&L -1). A new container
        // has no peak file: the rebuilt P&L peak 1,800 (close 2,500) is 1,801 above the P&L now, over 10% of the peak value 16,800 (1,680).
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 2500.0)]) };
        let mut r = rig_build("m1-rebuild", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        assert!(!sleeve_peak_path(&r.dir.join("peak.json"), "spy-a").exists(), "a new container");
        let e = started(&mut r).unwrap_err();
        assert!(e.contains("the sleeve stop of spy-a") && e.contains("its peak 16800.00"), "{e}");
        // The refused start wrote the marker of the stop; it is taken away to test the next cases alone.
        w.borrow_mut().markers.list.clear();
        // A failed read of the closes: no start (fail closed).
        let mut r = rig_build("m1-fail", &w, "spy-a", |h| h.with_closes(Box::new(|_: &[String], _: &str, _: &str| Err("HTTP 500".into()))));
        assert!(started(&mut r).unwrap_err().contains("cannot be rebuilt"));
        // In the run the file follows a new peak (each loop), and the finish writes it.
        let mut r = rig_on("m1-file", &w, Some("spy-a"));
        started(&mut r).unwrap();
        let file = sleeve_peak_path(&r.dir.join("peak.json"), "spy-a");
        let read = |f: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap()["peak_pnl"].as_f64().unwrap();
        assert_eq!(read(&file), 0.0);
        r.h.poll(&inp(T0 + 5_000, 900.0, 900.1));
        assert!((read(&file) - 200.05).abs() < 0.01, "{}", read(&file));
        r.h.last_mid = 950.0;
        r.h.finish();
        assert!((read(&file) - 250.0).abs() < 0.01, "{}", read(&file));
    }

    #[test]
    fn the_account_daily_loss_stop_is_2_percent_of_the_sum_of_the_capitals_of_the_running_sleeves() {
        // The 3 sleeves that run hold 15% + 5% + 20% = 40% of the account (gate cycle 1): the stop is 2% of 40 000 = 800 USD on 100 000 (invented).
        assert_eq!(RUNNING_SHARE_PCT, 40.0);
        let a = |eq: f64| Account { equity: eq, cash: eq, last_equity: Some(100_000.0) };
        assert!(account_loss_stop(&a(99_100.0)).unwrap().contains("the sum of the capitals of the sleeves that run"), "0.9% is a stop");
        assert!(account_loss_stop(&a(99_300.0)).is_none(), "0.7% is not (it was a stop on the base of 2 sleeves)");
        let w = world();
        {
            let mut x = w.borrow_mut();
            x.last_equity = Some(100_000.0);
            x.equity = 99_100.0;
        }
        assert!(started(&mut rig_on("m2-start", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        // The report has the same base (40% of the envelope sleeves).
        let mut d = rep_data();
        d.equity = Some(990_000.0);
        d.last_equity = Some(1_002_000.0);
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("the sum of the capitals of the sleeves that run")));
    }

    #[test]
    fn the_gross_of_a_sleeve_is_its_own_positions_and_not_those_of_another_sleeve() {
        // Invented numbers: dcf-stocks holds 17,500 USD (25 SPY at 700), the capital of spy-a is 15,000 USD (15% of 100,000), a buy of 690.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders[0].qty = 25;
        {
            let mut x = w.borrow_mut();
            x.pos = 25;
            x.value_per_share = 700.0;
            x.equity = 100_000.0;
        }
        let mut r = rig_on("own-gross", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.facts.gross, Some(0.0), "spy-a holds nothing");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!((r.h.facts.account_gross, r.h.facts.gross), (Some(17_500.0), Some(0.0)));
        let buy = OrderReq { instrument: Instrument::Stock, symbol: "SPY".into(), side: Side::Buy, qty: 1, limit: 690.0 };
        let f = Facts { capital: Some(15_000.0), gross: Some(0.0), account_gross: Some(17_500.0), account_equity: Some(100_000.0), ..good_facts() };
        assert_eq!(check_order(&buy, &f, true).0, Vec::<String>::new());
        // The sleeve limit is exact: its own 14,310 plus 690 is 15,000.
        assert!(check_order(&buy, &Facts { gross: Some(14_310.0), ..f.clone() }, true).0.is_empty());
        let no = check_order(&buy, &Facts { gross: Some(14_310.01), ..f.clone() }, true).0;
        assert_eq!(no, vec!["gross exposure 14310.01 USD plus 690.00 USD is over 100% of the capital".to_string()]);
        // The account limit: 40% of the equity (15 + 5 + 20) is 40,000 USD, less than the equity. 39,310 plus 690 is 40,000.
        assert!(check_order(&buy, &Facts { account_gross: Some(39_310.0), ..f.clone() }, true).0.is_empty());
        let no = check_order(&buy, &Facts { account_gross: Some(39_310.01), ..f.clone() }, true).0;
        assert_eq!(no, vec!["account gross exposure 39310.01 USD plus 690.00 USD is over 40000.00 USD, the smaller of the account equity 100000.00 USD and the capital of the sleeves that run 40000.00 USD".to_string()]);
        for (unknown, word) in [(Facts { gross: None, ..f.clone() }, "the gross exposure is not known"), (Facts { account_gross: None, ..f.clone() }, "the gross exposure of the account is not known"), (Facts { account_equity: None, ..f.clone() }, "the account equity is not known")] {
            assert!(check_order(&buy, &unknown, true).0.iter().any(|m| m.contains(word)), "{word}");
        }
        // The option order counts 100 times: 18,960 plus 10.40 x 100 is 20,000.
        let call = OrderReq { instrument: Instrument::Option, symbol: OSYM.into(), side: Side::Buy, qty: 1, limit: 10.4 };
        let f = Facts { capital: Some(20_800.0), gross: Some(19_760.0), option_positions: Some(0), ..good_facts() };
        assert!(check_order(&call, &f, true).0.is_empty());
        assert!(check_order(&call, &Facts { gross: Some(19_761.0), ..f }, true).0.iter().any(|m| m.starts_with("gross exposure 19761.00 USD plus 1040.00")));
    }

    #[test]
    fn the_account_gross_limit_still_refuses_a_buy_of_a_sleeve_that_holds_nothing() {
        // dcf-stocks holds 56 SPY at 700 = 39,200 USD of an account of 99,000 USD: 39,200 + 700.10 is over 39,600, the capital of the sleeves that run.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders[0].qty = 56;
        w.borrow_mut().pos = 56;
        w.borrow_mut().equity = 99_000.0;
        let mut r = rig_on("account-gross", &w, Some("spy-a"));
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("account gross exposure 39200.00 USD plus"), "{}", r.buf.text());
    }

    #[test]
    fn a_sleeve_counts_its_share_of_a_position_and_an_unknown_ledger_refuses() {
        let v = json!([{"symbol": "SPY", "qty": "4", "market_value": "2800"}, {"symbol": "AAA", "qty": "10.5", "market_value": "1050"}, {"symbol": OSYM, "qty": "1", "market_value": "1040"}]);
        let u = UNITS_PER_SHARE;
        // 1 of 4 SPY (700) and the call (its broker value has the 100 shares); AAA is of another sleeve.
        assert_eq!(sleeve_gross(&v, &[("SPY".into(), u), (OSYM.into(), u)]).unwrap(), 1_740.0);
        assert_eq!(sleeve_gross(&v, &[]).unwrap(), 0.0);
        assert!(sleeve_gross(&v, &[("SPY".into(), 5 * u)]).unwrap_err().contains("holds 5"));
        assert!(sleeve_gross(&v, &[("BBB".into(), u)]).unwrap_err().contains("no position in BBB"));
        assert!(sleeve_gross(&v, &[("SPY".into(), -u)]).is_err());
        // A hook that has not read the ledger does not know the number.
        let mut r = rig_on("own-unknown", &world(), Some("spy-a"));
        assert!(r.h.own_gross(&v).unwrap_err().contains("not known"));
        started(&mut r).unwrap();
        assert_eq!(r.h.own_gross(&v).unwrap(), 0.0);
    }

    #[test]
    fn the_shares_in_the_option_sleeve_ledger_count_in_its_gross_and_a_ledger_that_the_broker_does_not_hold_refuses() {
        // spy-opt-b exercised a call on 09-02 (older than the notice window): it holds 100 SPY, 70,000 USD, against a capital of 50,000 USD.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.orders.push(OOrd { id: "ord-1".into(), cid: "fa-2026-09-01-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "1.00".into(), status: "filled".into(), avg: None });
            x.notices.push(json!({"activity_type": "OPEXC", "date": "2026-09-02", "symbol": OSYM, "qty": "-1"}));
            x.extra_positions.push(("SPY".into(), 100));
        }
        let (mut r, s) = orig_with("own-shares", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        assert_eq!(r.h.facts.gross, Some(70_000.0));
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("gross exposure 70000.00 USD plus 1040.00"), "{}", refusal_text(&r));
        // The broker now holds less than the ledger: the number is not known, so the buy is refused.
        w.borrow_mut().extra_positions[0].1 = 50;
        decide(&mut r.h, 1, Side::Buy, 1, &spy(T0 + 1_000));
        assert!(oposts(&r).is_empty());
        assert!(refusal_text(&r).contains("cannot check: the gross exposure is not known"), "{}", refusal_text(&r));
    }

    #[test]
    fn spy_a_and_spy_opt_b_buy_at_the_same_time_against_the_cash_and_the_gross_of_one_account() {
        // One account, the two sleeves that run. Invented values: cash 1,500 USD; A buys 1 SPY at 700.10, then B's call costs 10.40 x 100 = 1,040.
        let make_a = |name: &str, w: &Rc<RefCell<OWorld>>| {
            let (log, dir) = (Rc::new(RefCell::new(vec![])), tmp(name));
            let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
            let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(Buf::default()), "", 90).with_sleeve(SLEEVE_STOCK);
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
            (h, log)
        };
        let w = oworld();
        w.borrow_mut().cash = 1_500.0;
        let (mut a, alog) = make_a("both-a", &w);
        let (mut b, s) = orig_with("both-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(alog.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0 + 500));
        assert!(oposts(&b).is_empty(), "B sees the cash after A's buy");
        assert!(refusal_text(&b).contains("no margin"), "{}", refusal_text(&b));
        assert!(b.h.facts.account_gross.is_some_and(|g| g >= 700.0), "the account gross holds A's share: {:?}", b.h.facts.account_gross);
        assert_eq!(b.h.facts.gross, Some(0.0), "B's own gross does not");
        // With enough cash both buy, and each sleeve's ledger holds its own; a new start of each reconciles.
        let w = oworld();
        w.borrow_mut().cash = 5_000.0;
        let (mut a, _) = make_a("both-a2", &w);
        let (mut b, s) = orig_with("both-b2", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0 + 500));
        assert_eq!(oposts(&b).len(), 1, "{}", refusal_text(&b));
        assert_eq!((a.broker_pos, b.h.broker_pos), (1, 1));
        let (a2, _) = make_a("both-a3", &w);
        let (b2, s) = orig_with("both-b3", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        assert_eq!((a2.broker_pos, b2.h.broker_pos), (1, 1));
    }

    #[test]
    fn a_start_marks_a_held_call_at_its_bid_and_the_option_reads_count_in_the_budget() {
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.avg_entry = 10.4;
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        // The broker's last day price is 9.50; the bid is 6.00: the sleeve P&L at the start is -1,040 + 600 = -440 (the run marks at the bid too).
        let (r, s) = orig_with("start-bid", base_contracts(), vec![quote(OSYM, Some(6.0), Some(6.4), 2)], w, true);
        s.unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["sleeve_pnl"].as_f64().unwrap() + 440.0).abs() < 1e-6, "{start}");
        // The contract list and the snapshots are inside the request budget: with no budget left the feed is not read at all.
        let mut r = orig("feed-budget");
        r.h.budget = Budget::new(0);
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0 + 1000));
        assert!(r.ranges.borrow().is_empty(), "the contract list was not read");
        assert!(refusal_text(&r).contains("the request budget of the minute is used"));
    }

    #[test]
    fn a_failed_patch_reads_the_replacement_back_by_its_new_client_id() {
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        let t0 = at("2026-10-09", 14, 30);
        // The PATCH times out after the broker made the replacement: it is read by its new client id, adopted and tracked.
        let mut r = orig("patch-timeout-made");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true;
        tick(&mut r, t0, 12.0);
        r.w.borrow_mut().patch_timeout = Some(true);
        tick(&mut r, t0 + 300_000, 11.5);
        let new_cid = r.w.borrow().orders.last().unwrap().cid.clone();
        assert!(r.log.borrow().iter().any(|q| q.url.contains(&format!("by_client_order_id?client_order_id={new_cid}"))), "read by the new client id");
        let t = r.h.tracked.iter().find(|t| t.working).unwrap();
        assert_eq!((t.client_order_id.as_str(), t.broker_id.as_deref(), t.limit), (new_cid.as_str(), Some("ord-3"), 11.5), "adopted and tracked");
        assert!(r.buf.text().contains("it is adopted") && r.buf.lines().iter().any(|v| v["kind"] == "paper_replace"));
        assert!(r.h.stop_request().is_none());
        // The replacement fills: the run follows it (the 6 e close of the day is not lost).
        r.w.borrow_mut().orders.last_mut().unwrap().status = "filled".into();
        tick(&mut r, t0 + 310_000, 11.5);
        assert_eq!(r.h.broker_pos, 0, "the fill of the adopted replacement");
        let patches = r.log.borrow().iter().filter(|q| q.method == Method::Patch).count();
        assert_eq!(patches, 1, "the same id is never sent again");
        // The PATCH times out before the broker made it: no replacement; the old order works on at its old limit and the failed reprice is journalled.
        let mut r = orig("patch-timeout-none");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true;
        tick(&mut r, t0, 12.0);
        r.w.borrow_mut().patch_timeout = Some(false);
        tick(&mut r, t0 + 300_000, 11.5);
        let t = r.h.tracked.iter().find(|t| t.working).unwrap();
        assert_eq!((t.broker_id.as_deref(), t.limit, t.status.as_str()), (Some("ord-2"), 12.0, "accepted"), "the old order at its old limit");
        assert_eq!(r.w.borrow().orders.last().unwrap().status, "accepted");
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_error" && v["stage"] == "reprice" && v["note"].as_str().unwrap_or("").contains("failed reprice")), "{}", r.buf.text());
        assert!(r.h.stop_request().is_none(), "a reprice that did not happen is not a stop");
    }

    #[test]
    fn a_start_with_no_local_journal_keeps_a_positive_cash_flow_of_the_broker() {
        // 2026-12-04, firing B of spy-a in a new container: today a sale, a buy and a sale (invented prices, cash flow +506.00), flat; the share of
        // the day before has the base 508.50. The day P&L is 506.00 - 508.50 = -2.50, not -508.50 (the false stop of that day).
        let cf = start_day_cash_flow(506.00, 0.0, 0.0, false) - 508.50;
        assert!((cf + 2.50).abs() < 1e-9, "{cf}");
        // The option sleeve: the call of the day before (base 2.00 x 100) sold at 1.20: -80, not -200.
        assert!((start_day_cash_flow(120.0, 0.0, 0.0, false) - 200.0 + 80.0).abs() < 1e-9);
        // A journal that knows every order of the day: the lower cash flow stays (the larger loss).
        assert_eq!(start_day_cash_flow(506.0, 506.0, 500.0, true), 500.0);
        assert_eq!(start_day_cash_flow(-700.0, -700.0, -650.0, true), -700.0);
        // No journal and a negative cash flow (a buy of today): the broker's figure, as before.
        assert_eq!(start_day_cash_flow(-700.0, 0.0, 0.0, false), -700.0);
        // 2026-12-08, spy-a firing C in a new container: the broker's day is +0.50 net (8 fills, invented prices), the journal has only the last buy at 504.50, and its
        // broker figure is the same -504.50; the carried share has the base 501. The day cash flow is +0.50 - 501 = -500.50, not -1005.50.
        let cf = start_day_cash_flow(0.50, -504.50, -504.50, true) - 501.0;
        assert!((cf + 500.50).abs() < 1e-9, "{cf}");
        // The same partial journal, but its one fill lower than the broker's (a larger loss in the journal): only the difference lowers the day.
        let cf = start_day_cash_flow(0.50, -504.50, -505.50, true);
        assert!((cf + 0.50).abs() < 1e-9, "{cf}");
    }

    #[test]
    fn a_sale_of_a_position_of_an_earlier_day_in_a_new_container_gives_the_true_day_pnl_and_no_stop() {
        // Stock (spy-a), invented values: day 1 (09-18) a buy of 1 share at 700, close 701; day 2 (today, 09-21) a sale at 703; flat. A new
        // container (no local journal) starts after the sale. The day P&L is 703 - 701 = +2; before the fix the start lost the +703 and saw -701.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders.push(Ord1 { id: "g5-2".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0002".into(), side: "sell".into(), qty: 1, limit: "703.00".into(), status: "filled".into() });
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 701.0)]) };
        let mut r = rig_build("daycf-stock", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        started(&mut r).unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() - 2.0).abs() < 1e-9, "{start}");
        assert_eq!(r.h.broker_pos, 0);
        r.h.poll(&inp(T0 + 1000, 699.9, 700.1));
        assert!((r.h.day_pnl() - 2.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!((r.h.sleeve_pnl() - 3.0).abs() < 1e-9, "the whole history: 703 - 700: {}", r.h.sleeve_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
        // Option (spy-opt-b): day 1 a buy of the call at 2.00; today a sale at 1.20 (invented); flat. The day P&L is 120 - 200 = -80 (before the fix -200).
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "2.00".into(), status: "filled".into(), avg: None });
            b.orders.push(OOrd { id: "o-2".into(), cid: "fa-2026-09-21-spy-opt-b-demo-SPYOPT-0002".into(), symbol: OSYM.into(), side: "sell".into(), qty: 1, limit: "1.20".into(), status: "filled".into(), avg: None });
        }
        let (mut r, s) = orig_with("daycf-option", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w, true);
        s.unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 80.0).abs() < 1e-9, "{start}");
        // A limit between the true loss (80) and the false one (200): the true day P&L gives no stop.
        r.h.day_loss_limit = 100.0;
        r.h.poll(&spy(T0 + 1000));
        assert!((r.h.day_pnl() + 80.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
    }

    #[test]
    fn a_new_container_whose_journal_has_only_its_own_fill_keeps_the_fills_of_the_earlier_firings() {
        // The pattern of 2026-12-08 (spy-a firing C), invented values: day 1 (09-18) a buy of 1 share at 700. Today (09-21) firing A sells it at
        // 703 (0002); firing C, in a new container, buys 1 at 702 (0003), and its journal has only 0003. The next start of firing C: broker day
        // +703 - 702 = +1; the share is held, so the carried base is the broker's close of the day before (lastday_price 699 in the mock): day cash
        // flow +1 - 699 = -698, day P&L +4 at the mark 702. Before the fix the minimum of the whole broker day (+1) and the partial journal (-702)
        // gave -702 - 699 = -1401 and a day P&L of -699: a false stop at the limit of 300.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().orders.push(Ord1 { id: "g5-2".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0002".into(), side: "sell".into(), qty: 1, limit: "703.00".into(), status: "filled".into() });
        w.borrow_mut().orders.push(Ord1 { id: "g5-3".into(), cid: "fa-2026-09-21-spy-a-demo-SPY-0003".into(), side: "buy".into(), qty: 1, limit: "702.00".into(), status: "filled".into() });
        w.borrow_mut().pos = 1;
        let journal = json!({"kind": "paper_order", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0003", "broker": {"symbol": "SPY", "side": "buy", "filled_qty": "1", "filled_avg_price": "702.00"}}).to_string();
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 701.0)]) };
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp("daycf-partial-journal"));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &journal, 90).with_sleeve("spy-a").with_closes(Box::new(closes));
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 698.0).abs() < 1e-9, "{start}");
        assert_eq!(r.h.broker_pos, 1);
        r.h.day_loss_limit = 300.0;
        r.h.poll(&inp(T0 + 1000, 701.9, 702.1));
        assert!((r.h.day_pnl() - 4.0).abs() < 1e-9, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
    }

    /// The form of the spy-a day of 2026-12-08 at the broker, with invented prices, on the mock day 09-21: the share of the day before (close 501), then 8 fills of
    /// firings A and C (net +0.50), 1 share held. A start in a new container whose journal has `journal` (lines of `paper_order`).
    fn day_1208_start(name: &str, journal: &[(&str, &str, &str, &str)]) -> (Rig, f64) {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for (i, (side, px)) in [("sell", "504.00"), ("buy", "502.00"), ("sell", "503.00"), ("buy", "501.00"), ("sell", "500.00"), ("buy", "498.00"), ("sell", "499.00"), ("buy", "504.50")].iter().enumerate() {
            w.borrow_mut().orders.push(Ord1 { id: format!("d-{i}"), cid: format!("fa-2026-09-21-spy-a-demo-SPY-{:04}", i + 2), side: (*side).into(), qty: 1, limit: (*px).into(), status: "filled".into() });
        }
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.lastday = "501.00".into();
        }
        let text: String = journal.iter().map(|(cid, sym, side, px)| json!({"kind": "paper_order", "client_order_id": cid, "broker": {"symbol": sym, "side": side, "filled_qty": "1", "filled_avg_price": px}}).to_string() + "\n").collect();
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &text, 90).with_sleeve("spy-a");
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        let cf = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap()["day_cash_flow"].as_f64().unwrap();
        (r, cf)
    }

    #[test]
    fn the_start_of_firing_c_of_2026_12_08_gives_the_true_day_cash_flow_for_each_kind_of_journal() {
        const C: &str = "fa-2026-09-21-spy-a-demo-SPY-0009";
        // 1. New container, the journal has only its own buy 0009 (504.50), the broker the whole day: +0.50 - 501 = -500.50 (the old rule:
        //    min(+0.50, -504.50) - 501 = -1005.50, the false stop of 12-08). No stop at the limit of 300 and the mid 504.40.
        let (mut r, cf) = day_1208_start("d1208-partial", &[(C, "SPY", "buy", "504.50")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
        r.h.day_loss_limit = 300.0;
        r.h.poll(&inp(T0 + 1000, 504.39, 504.41));
        assert!((r.h.day_pnl() - 3.90).abs() < 1e-6, "{}", r.h.day_pnl());
        assert!(r.h.stop_request().is_none(), "{:?}", r.h.stop_request());
        // 3. The journal has a larger loss for the same id (a fill at 505.50 that the broker shows at 504.50): the larger loss is kept, -1.00 more.
        let (_, cf) = day_1208_start("d1208-larger", &[(C, "SPY", "buy", "505.50")]);
        assert!((cf + 501.50).abs() < 1e-6, "{cf}");
        // A journal figure that is HIGHER than the broker for the same id does not raise the day.
        let (_, cf) = day_1208_start("d1208-higher", &[(C, "SPY", "buy", "503.50")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
        // 4. One container for the whole day (the journal has every id of today): the result is the old rule, min(broker, journal).
        let all: Vec<(String, &str, &str)> = [("sell", "504.00"), ("buy", "502.00"), ("sell", "503.00"), ("buy", "501.00"), ("sell", "500.00"), ("buy", "498.00"), ("sell", "499.00"), ("buy", "504.50")].iter().enumerate().map(|(i, (sd, px))| (format!("fa-2026-09-21-spy-a-demo-SPY-{:04}", i + 2), *sd, *px)).collect();
        let lines: Vec<(&str, &str, &str, &str)> = all.iter().map(|(c, sd, px)| (c.as_str(), "SPY", *sd, *px)).collect();
        let (_, cf) = day_1208_start("d1208-all", &lines);
        let old_rule = 0.50f64.min(0.50) - 501.0;
        assert!((cf - old_rule).abs() < 1e-6 && (cf + 500.50).abs() < 1e-6, "{cf}");
        // 5. Ids of the other sleeves in the journal (a dcf-stocks stock fill and a spy-opt-b option fill) do not change the spy-a number.
        let (_, cf) = day_1208_start("d1208-others", &[(C, "SPY", "buy", "504.50"), ("fa-2026-09-21-dcf-stocks-targets-VIRT-0001", "VIRT", "buy", "1000.00"), ("fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001", OSYM, "buy", "5.00")]);
        assert!((cf + 500.50).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn a_start_follows_a_replace_chain_that_carries_its_earlier_fills() {
        // Invented orders of spy-a today: A (2 shares, 1 filled) was replaced by B, whose filled quantity 1 carries A's fill (B has the whole 2), then
        // B was cancelled. The sleeve bought 1 share once, at 700. Without the chain the start would count 2 shares and 1,400 USD.
        let w = world();
        w.borrow_mut().pos = 1;
        let chain = json!([
            {"id": "A", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "status": "replaced", "replaced_by": "B", "submitted_at": "2026-09-21T14:00:00Z"},
            {"id": "B", "client_order_id": "fa-2026-09-21-spy-a-demo-SPY-0002", "symbol": "SPY", "side": "buy", "type": "limit", "time_in_force": "day", "qty": "2", "filled_qty": "1", "filled_avg_price": "700", "status": "canceled", "replaces": "A", "submitted_at": "2026-09-21T14:01:00Z"}
        ]);
        w.borrow_mut().all_override = Some(chain.to_string());
        let mut r = rig_on("start-chain", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 1);
        let start = r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap();
        assert!((start["day_cash_flow"].as_f64().unwrap() + 700.0).abs() < 1e-6, "one fill of 700, counted once: {start}");
        assert!((start["sleeve_pnl"].as_f64().unwrap() + 1.0).abs() < 1e-6, "-700 + the mark 699: {start}");
    }

    /// A start of spy-a with invented orders of today at the broker (`orders`) and a journal of `paper_status` lines `(order number, side, filled,
    /// average price)`. It gives the day cash flow of the start.
    fn chain_start_cash_flow(name: &str, orders: &Value, pos: i64, journal: &[(u32, &str, &str, &str)]) -> f64 {
        let w = world();
        w.borrow_mut().pos = pos;
        w.borrow_mut().all_override = Some(orders.to_string());
        let text: String = journal.iter().map(|(n, side, fq, avg)| json!({"kind": "paper_status", "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "broker": {"symbol": "SPY", "side": side, "filled_qty": fq, "filled_avg_price": avg}}).to_string() + "\n").collect();
        let (log, buf, dir) = (Rc::new(RefCell::new(vec![])), Buf::default(), tmp(name));
        let mode = Mode::Send(Box::new(Mock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
        let h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), &text, 90).with_sleeve("spy-a");
        let mut r = Rig { h, buf, log, w: w.clone(), dir };
        started(&mut r).unwrap();
        r.buf.lines().into_iter().find(|v| v["kind"] == "paper_start").unwrap()["day_cash_flow"].as_f64().unwrap()
    }

    fn chain_order(n: u32, side: &str, qty: &str, filled: &str, avg: &str, replaces: Option<u32>, replaced_by: Option<u32>) -> Value {
        let id = |n: u32| format!("o{n}");
        json!({"id": id(n), "client_order_id": format!("fa-2026-09-21-spy-a-demo-SPY-{n:04}"), "symbol": "SPY", "side": side, "type": "limit", "time_in_force": "day", "qty": qty, "filled_qty": filled, "filled_avg_price": avg, "status": if replaced_by.is_some() { "replaced" } else { "canceled" }, "replaces": replaces.map(id), "replaced_by": replaced_by.map(id), "submitted_at": format!("2026-09-21T14:0{n}:00Z")})
    }

    #[test]
    fn the_journal_counts_the_carried_fill_of_a_replace_chain_once() {
        // Quality's probe (2026-12-08): A (2 shares, 1 filled at 700) is replaced by B, which carries A's fill; B is cancelled.
        let orders = json!([chain_order(1, "buy", "2", "1", "700", None, Some(2)), chain_order(2, "buy", "2", "1", "700", Some(1), None)]);
        let cf = chain_start_cash_flow("journal-chain-2", &orders, 1, &[(1, "buy", "1", "700"), (2, "buy", "1", "700")]);
        assert!((cf + 700.0).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn the_journal_counts_a_chain_of_three_once_next_to_an_order_with_no_chain() {
        // A (3 shares, 1 at 700) -> B (2 filled, 1 more at 702) -> C (cancelled): 2 shares for 1,402. D, with no chain, sells 1 at 705.
        let orders = json!([
            chain_order(1, "buy", "3", "1", "700", None, Some(2)),
            chain_order(2, "buy", "3", "2", "701", Some(1), Some(3)),
            chain_order(3, "buy", "3", "2", "701", Some(2), None),
            chain_order(4, "sell", "1", "1", "705", None, None),
        ]);
        let all = [(1, "buy", "1", "700"), (2, "buy", "2", "701"), (3, "buy", "2", "701"), (4, "sell", "1", "705")];
        let cf = chain_start_cash_flow("journal-chain-3", &orders, 1, &all);
        assert!((cf + 697.0).abs() < 1e-6, "{cf}");
        // The journal of a new container has only the last order of the chain: it is compared with the whole chain at the broker.
        let cf = chain_start_cash_flow("journal-chain-3-last", &orders, 1, &[all[2], all[3]]);
        assert!((cf + 697.0).abs() < 1e-6, "{cf}");
        // A lower journal figure of the order with no chain still counts (704, not 705).
        let cf = chain_start_cash_flow("journal-chain-3-low", &orders, 1, &[all[0], all[1], all[2], (4, "sell", "1", "704")]);
        assert!((cf + 698.0).abs() < 1e-6, "{cf}");
    }

    #[test]
    fn before_16_20_the_report_names_the_price_of_today_as_the_last_bar_value() {
        // Invented: spy-a holds 1 SPY and spy-opt-b 1 call, both bought on 2026-09-21; the report of that date.
        let midnight = i64::from(crate::trading::calendar::parse_iso("2026-09-21").unwrap()) * 86_400;
        let at = |utc_secs: i64| {
            let mut d = rep_data();
            d.now_secs = midnight + utc_secs;
            d.orders = vec![rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, 0), rep_order(2, OSYM, Side::Buy, 1, 1, 10.4, 10.4, 0)];
            d.positions = vec![("SPY".into(), UNITS_PER_SHARE), (OSYM.into(), UNITS_PER_SHARE)];
            d.prices.spy_raw = vec![("2026-09-21".into(), 701.0)];
            d.prices.option_close = vec![(OSYM.into(), "2026-09-21".into(), 10.5)];
            d
        };
        let lines = |d: &ReportData| evaluate_report(d, "2026-09-21", &report_env(), None).lines;
        // 16:19 and 16:20 New York (UTC-4).
        let (before, after) = (lines(&at(20 * 3_600 + 19 * 60)), lines(&at(20 * 3_600 + 20 * 60)));
        assert_eq!(before.len(), after.len());
        let changed: Vec<String> = before.iter().zip(&after).filter(|(b, a)| b != a).map(|(b, a)| b.strip_prefix(a.as_str()).unwrap_or(b).to_string()).collect();
        let named = |s: &str| format!("; the price of 2026-09-21 for {s} is the last bar value (at least 15 minutes old)");
        assert_eq!(changed, vec![named("SPY"), named(OSYM)], "{before:?}");
        // With no price: the stop text does not name a close either.
        let mut d = at(16 * 3_600);
        d.prices = Default::default();
        d.price_errors = vec!["HTTP 500".into()];
        let stops = evaluate_report(&d, "2026-09-21", &report_env(), None).stops;
        assert_eq!(stops.iter().filter(|x| x.contains("STOP NOT CHECKABLE on 2026-09-21: no last bar value (at least 15 minutes old) for the held name(s)")).count(), 2, "{stops:?}");
    }

    // ---- S3: the sleeve's own cash, two sleeves at the same moment, HTTP 429

    #[test]
    fn a_sleeve_whose_own_cash_is_spent_is_refused_even_when_the_account_has_cash() {
        // The check: a buy above the sleeve's own cash is refused; a missing own cash refuses (fail closed); the account cash stays the second guard.
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(699.99), ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash")));
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: None, ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash is not known")));
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(700.0), ..good_facts() }, true).0.is_empty());
        // Through a hook: invented values: last_equity 4,000 (spy-a has 15% = 600 USD of its own) and an account cash of 100,000. The buy of 700 is
        // refused for the sleeve's own cash, although the account has the cash.
        let w = world();
        w.borrow_mut().last_equity = Some(4_000.0);
        let mut r = rig_on("own-cash", &w, Some("spy-a"));
        started(&mut r).unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 1000, 699.9, 700.0));
        assert!(posts(&r).is_empty());
        assert!(r.buf.text().contains("the sleeve's own cash"), "{}", r.buf.text());
    }

    #[test]
    fn two_sleeves_deciding_at_the_same_moment_never_pass_their_capital_shares_and_the_account_cash_is_a_refusal() {
        // One account, the two sleeves that run, invented values: last_equity 1,000,000 (spy-a 150,000 and spy-opt-b 50,000 of their own) and an
        // account cash of 1,500. A buys 1 SPY at 700.10 (inside its own cash); B's call costs 1,040 (inside its own cash) but the account cash left is
        // 799.90: B is REFUSED (not retried). Each sleeve's open orders and positions stay inside its own capital share.
        let make_a = |name: &str, w: &Rc<RefCell<OWorld>>| {
            let (log, dir, buf) = (Rc::new(RefCell::new(vec![])), tmp(name), Buf::default());
            let mode = Mode::Send(Box::new(OMock { log: log.clone(), w: w.clone() }), vec![KEY.into(), SECRET.into()]);
            let mut h = PaperHook::new(mode, "SPY", "demo", dir.join("STOP"), Box::new(buf.clone()), "", 60).with_sleeve(SLEEVE_STOCK);
            h.start(T0, Ok(2.0e9), &dir.join("peak.json")).unwrap();
            (h, log, buf)
        };
        let w = oworld();
        w.borrow_mut().cash = 1_500.0;
        let (mut a, alog, _) = make_a("same-moment-a", &w);
        let (mut b, s) = orig_with("same-moment-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], w.clone(), true);
        s.unwrap();
        decide(&mut a, 0, Side::Buy, 1, &spy(T0));
        decide(&mut b.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(alog.borrow().iter().filter(|q| q.method == Method::Post).count(), 1);
        assert!(oposts(&b).is_empty());
        assert!(refusal_text(&b).contains("no margin"), "{}", refusal_text(&b));
        assert!(b.buf.lines().iter().any(|v| v["kind"] == "paper_refused"), "a refusal, not a retry");
        decide(&mut b.h, 1, Side::Buy, 1, &spy(T0));
        assert!(oposts(&b).is_empty(), "the next decision is refused again: nothing is sent above the cash");
        // Each sleeve's own cash after the decisions: its capital share less its position and its open buys, never below 0 here.
        let last = 1_000_000.0;
        a.last_mid = 700.05;
        assert!(a.sleeve_own_cash(last).unwrap() >= 0.0 && a.sleeve_own_cash(last).unwrap() <= SLEEVE_STOCK_SHARE_PCT / 100.0 * last);
        assert!((b.h.sleeve_own_cash(last).unwrap() - SLEEVE_OPTION_SHARE_PCT / 100.0 * last).abs() < 1e-6, "B holds nothing and has no open buy");
    }

    #[test]
    fn an_http_429_is_an_api_error_and_three_in_a_row_end_the_run() {
        // One 429 is one API error (not a wash-trade refusal).
        let mut r = rig("http-429");
        r.w.borrow_mut().post_override = Some(Ok((429, "{\"message\":\"too many requests\"}".into())));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0, 700.0, 700.1));
        assert_eq!(r.h.api_errors, 1);
        // The broker answers 429 to every request: three in a row end the run (control 5).
        let mut r = rig("http-429-all");
        r.w.borrow_mut().status_all = Some(429);
        r.h.poll(&inp(T0 + 31_000, 700.0, 700.1));
        decide(&mut r.h, 0, Side::Buy, 1, &inp(T0 + 32_000, 700.0, 700.1));
        assert!(r.h.stop_request().is_some_and(|s| s.contains("3 API errors in a row")), "{:?}", r.h.stop_request());
    }

    #[test]
    fn the_ledger_counts_units_of_one_ten_thousandth_of_a_share_with_no_float() {
        assert_eq!(UNITS_PER_SHARE, 10_000);
        for (text, want) in [("1", 10_000), ("0.25", 2_500), ("3.4567", 34_567), ("-2", -20_000), ("1.250000000", 12_500), (".5", 5_000), ("12", 120_000)] {
            assert_eq!(parse_units(text).unwrap(), want, "{text}");
        }
        // More than 4 decimals that are not zero: fail closed (the ledger never rounds).
        for bad in ["0.12345", "1.000000001", "abc", "", "1e3", "1.2.3"] {
            assert!(parse_units(bad).is_err(), "{bad}");
        }
        assert!(parse_units("0.12345").unwrap_err().contains("more than 4 decimals"));
        assert_eq!(units_of(&json!("0.5")).unwrap(), 5_000);
        assert_eq!(units_of(&json!(2)).unwrap(), 20_000);
        assert_eq!(units_of(&Value::Null).unwrap(), 0);
        assert_eq!((fmt_units(34_567), fmt_units(20_000), fmt_units(-2_500)), ("3.4567".to_string(), "2".to_string(), "-0.2500".to_string()));
        assert_eq!(whole_shares(30_000, "x").unwrap(), 3);
        assert!(whole_shares(30_001, "x").unwrap_err().contains("not a whole number"));
        // A fractional fill of the sleeve dcf-stocks and a whole share of spy-a in one ledger: the reconcile is exact.
        let list = vec![
            json!({"id": "1", "client_order_id": "fa-2026-12-02-dcf-stocks-targets-AAA-0001", "symbol": "AAA", "side": "buy", "status": "filled", "qty": "3.4567", "filled_qty": "3.4567", "filled_avg_price": "100"}),
            json!({"id": "2", "client_order_id": "fa-2026-12-02-dcf-stocks-targets-AAA-0002", "symbol": "AAA", "side": "sell", "status": "filled", "qty": "0.4567", "filled_qty": "0.456700000", "filled_avg_price": "101"}),
            json!({"id": "3", "client_order_id": "fa-2026-12-02-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "700"}),
        ];
        let led = ledger_orders(&list).unwrap();
        assert_eq!(ledger_positions(&led)["AAA"]["dcf-stocks"], 30_000);
        assert!(reconcile(&[("AAA".into(), 30_000), ("SPY".into(), 10_000)], &led).is_ok());
        assert!(reconcile(&[("AAA".into(), 30_001), ("SPY".into(), 10_000)], &led).unwrap_err().contains("AAA: the broker holds 3.0001"));
        // A fill with a ninth decimal that is not zero refuses the ledger.
        let mut odd = list.clone();
        odd[1]["filled_qty"] = json!("0.456700001");
        assert!(ledger_orders(&odd).unwrap_err().contains("more than 4 decimals"));
        // The positions of the broker: fractional ones are read exactly.
        let p = parse_all_positions(&json!([{"symbol": "AAA", "qty": "3"}, {"symbol": "BBB", "qty": "0.25"}])).unwrap();
        assert_eq!((p[0].units, p[1].units), (30_000, 2_500));
        // A run of whole shares refuses a fraction in its own ledger (fail closed); another sleeve's fraction does not stop it.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_on("units-whole", &w, Some("spy-a"));
        started(&mut r).unwrap();
        assert_eq!(r.h.broker_pos, 1);
    }

    #[test]
    fn the_5_pct_limit_of_a_past_order_day_uses_the_close_before_the_day_not_the_close_of_the_day() {
        // Invented, the form of 2026-12-08: the run sizes each dcf buy at 5% of 20% of `last_equity` (the close before the order day). The close of
        // the order day comes after the orders: a report of that date on a later day must not measure the orders against it (a false breach).
        let on = |n: usize, qty: i64, limit: f64| ReportOrder { cid: format!("fa-2027-03-22-dcf-stocks-targets-T{n}-{n:04}"), date: "2027-03-22".into(), status: "filled".into(), filled_units: qty * UNITS_PER_SHARE, ..rep_order(n, &format!("T{n}"), Side::Buy, qty, qty, limit, limit, 120 * n as i64) };
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 10, 0) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.history = vec![("2027-03-19".into(), 100_000.0), ("2027-03-22".into(), 99_990.0)];
        let over = |d: &ReportData| evaluate_report(d, "2027-03-22", &report_env(), None).breaches.into_iter().filter(|b| b.contains("over 5% of the sleeve capital")).collect::<Vec<_>>();
        // 10 x 100.00 = 1000.00 USD = 5% of 20% of 100000 (the close of 03-19): no breach, also after the close of 03-22 (99990: 999.90 USD) is known.
        d.orders = vec![on(1, 10, 100.0)];
        assert!(over(&d).is_empty(), "{:?}", over(&d));
        // The same report on the order day itself, before its close is in the history: the same answer.
        let mut today = d.clone();
        today.history.pop();
        today.now_secs = ny_ms("2027-03-22", 15, 0) / 1000;
        assert!(over(&today).is_empty(), "{:?}", over(&today));
        // One cent above the limit of the close before the day: a BREACH, measured against 20000.00 USD.
        d.orders = vec![on(2, 10, 100.001)];
        assert!(over(&d).iter().any(|b| b.contains("the sleeve capital 20000.00 USD")), "{:?}", over(&d));
        // No point before the date: the capital of the day (the point of the date), as before.
        d.history = vec![("2027-03-22".into(), 99_990.0)];
        d.orders = vec![on(1, 10, 100.0)];
        assert!(over(&d).iter().any(|b| b.contains("the sleeve capital 19998.00 USD")), "{:?}", over(&d));
    }

    #[test]
    fn the_report_shows_a_targets_file_that_no_run_used_once_and_scores_the_used_file() {
        // Invented: the file of 2027-03-19 (CCC) had no order and the file of 2027-03-22 (AAA) replaced it on its next market day.
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-19".into(), vec!["CCC".into()]), ("2027-03-22".into(), vec!["AAA".into()])];
        d.history = vec![("2027-03-19".into(), 100_000.0), ("2027-03-22".into(), 100_000.0)];
        d.orders = vec![ReportOrder { cid: "fa-2027-03-22-dcf-stocks-targets-AAA-0001".into(), date: "2027-03-22".into(), ..rep_order(1, "AAA", Side::Buy, 1, 1, 100.0, 100.0, 0) }];
        d.prices.spy_total = vec![("2027-03-19".into(), 700.0), ("2027-03-22".into(), 700.0), ("2027-03-23".into(), 700.0)];
        let text = |d: &ReportData, date: &str| evaluate_report(d, date, &report_env(), None).lines.join("\n");
        let l = text(&d, "2027-03-23");
        assert!(l.contains("the targets file of 2027-03-19 was not used (no order of the rule; the file of 2027-03-22 replaced it)"), "{l}");
        assert!(l.contains("dcf-stocks first build 2027-03-22, day 0 (2027-03-22): 0 name(s) not filled"), "{l}");
        assert!(!l.contains("build 2027-03-19") && !l.contains("(CCC)") && !l.contains("rebalance 2027-03-22, day"), "{l}");
        // Before the first build of the order task there is no scorecard.
        let l = text(&d, "2027-03-19");
        assert!(l.contains("the first build of the order task is 2027-03-22, after this date: no scorecard") && !l.contains("first build 2027-03-19"), "{l}");
        // Fail closed: another first build than the one of the order task, or a date that is not known, gives no scorecard and says why.
        d.first_build_date = None;
        assert!(text(&d, "2027-03-23").contains("NO SCORECARD: the first build of the report is 2027-03-22, and first_build_date of the order task is not set"));
        d.first_build_date = Some("2027-03-19".into());
        let l = text(&d, "2027-03-23");
        assert!(l.contains("NO SCORECARD: the first build of the report is 2027-03-22, and first_build_date of the order task is 2027-03-19") && !l.contains("first build 2027-03-22, day 0"), "{l}");
        // With no newer file on or before the date, the file stays: its names are not filled.
        let l = text(&d, "2027-03-19");
        assert!(l.contains("first build 2027-03-19, day 0 (2027-03-19): 1 name(s) not filled (CCC)") && !l.contains("was not used"), "{l}");
    }

    #[test]
    fn a_targets_file_with_an_order_of_its_own_or_replaced_after_its_order_days_is_used() {
        use crate::trading::algo::targets::used_targets;
        let f = |d: &str| (d.to_string(), vec!["AAA".to_string()]);
        let files = [f("2027-03-22"), f("2027-05-20")];
        // No order at all, but the next file is two months later: the build was missed, so it stays.
        assert_eq!(used_targets(&files, &[], "2027-05-20").0.len(), 2);
        // An order of the file before the newer file.
        let near = [f("2027-03-22"), f("2027-03-24")];
        assert_eq!(used_targets(&near, &["2027-03-23".into()], "2027-03-24").0.len(), 2);
        // An order on the date of the newer file belongs to the newer file.
        assert_eq!(used_targets(&near, &["2027-03-24".into()], "2027-03-24").1, vec![("2027-03-22".to_string(), "2027-03-24".to_string())]);
    }

    #[test]
    fn the_report_applies_the_cap_of_a_persons_close_of_the_run_on_an_order_day() {
        // Invented: the targets of 2027-03-22; on the extra day 2027-03-23 one name is left (the cap of the rule is 2 x 1 + 4 = 6). The rule buys
        // BBB once, and a person closes 7 names (`fa algo close --all`): 8 orders, inside max(6, 10) = 10 of the run (`dcf_person_cap`).
        let on = |n: usize, sym: &str, date: &str, t: i64, status: &str| ReportOrder { cid: format!("fa-{date}-dcf-stocks-targets-{sym}-{n:04}"), date: date.into(), status: status.into(), ..rep_order(n, sym, Side::Buy, 1, 0, 0.0, 100.0, t) };
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.history.push(("2027-03-22".into(), 1_000_000.0));
        let mut fill = on(1, "AAA", "2027-03-22", 120, "filled");
        fill.filled_units = UNITS_PER_SHARE;
        d.orders = vec![fill, on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "BBB", "2027-03-23", 86_400, "canceled")];
        assert_eq!(dcf_cap_of_day(&d, "2027-03-23"), Ok(6));
        let close = |n: usize, sym: &str| ReportOrder { cid: format!("fa-2027-03-23-dcf-stocks-close-{sym}-{n:04}"), date: "2027-03-23".into(), side: Side::Sell, ..on(n, sym, "2027-03-23", 86_400 + 120 * n as i64, "filled") };
        let base = d.orders.clone();
        d.orders = base.clone();
        d.orders.extend((4..11).map(|k| close(k, &format!("C{k}"))));
        let caps = |d: &ReportData| evaluate_report(d, "2027-03-23", &report_env(), None).breaches.into_iter().filter(|b| b.contains("the cap is") || b.contains("the cap of the order day")).collect::<Vec<_>>();
        assert!(caps(&d).is_empty(), "{:?}", caps(&d));
        assert_eq!(dcf_person_cap(Some(6)), 10);
        assert_eq!(dcf_person_cap(None), 10);
        assert_eq!(dcf_person_cap(Some(44)), 44);
        // Above the cap of the person's close: a BREACH (10 closes + the rule order and its cancel = 12 > 10).
        d.orders = base.clone();
        d.orders.extend((4..14).map(|k| close(k, &format!("C{k}"))));
        assert!(caps(&d).iter().any(|b| b.contains("the cap is 10")), "{:?}", caps(&d));
        // The orders of the rule alone stay inside the cap of the rule (6), also on a day with a close.
        d.orders = base;
        d.orders.extend((20..24).map(|k| on(k, "BBB", "2027-03-23", 86_400 + 60 * k as i64, "canceled")));
        d.orders.push(close(30, "C30"));
        assert!(caps(&d).iter().any(|b| b.contains("the cap of the order day is 6")), "{:?}", caps(&d));
    }

    #[test]
    fn the_report_uses_the_6g_cap_for_dcf_stocks_and_no_new_order_on_another_day() {
        // Invented: a targets file of 2027-03-22. 6 g: n = the names whose target is not the held position: on the order day, the names with an order
        // of the rule (gate cycle 1). AAA, BBB and CCC got orders: the cap is 2 x 3 + 4 = 10.
        let on = |n: usize, sym: &str, date: &str, t: i64, status: &str| ReportOrder { cid: format!("fa-{date}-dcf-stocks-targets-{sym}-{n:04}"), date: date.into(), status: status.into(), ..rep_order(n, sym, Side::Buy, 1, 0, 0.0, 100.0, t) };
        let o = |n: usize, date: &str, t: i64, status: &str| on(n, "AAA", date, t, status);
        let mut d = rep_data();
        d.now_secs = ny_ms("2027-03-23", 16, 30) / 1000;
        d.targets = vec![("2027-03-22".into(), (0..20).map(|k| format!("T{k}")).collect())];
        d.orders = vec![on(1, "AAA", "2027-03-22", 120, "canceled"), on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "CCC", "2027-03-22", 360, "canceled")];
        d.positions = vec![];
        d.history.push(("2027-03-22".into(), 1_000_000.0));
        let r = evaluate_report(&d, "2027-03-22", &report_env(), None);
        assert!(r.breaches.iter().all(|b| !b.contains("the cap is") && !b.contains("not an order day")), "{:?}", r.breaches);
        // A 20-name file with 18 names at target: 2 names got orders: the cap is 2 x 2 + 4 = 8, not 2 x 20 + 4 (the names of the file).
        d.orders = vec![on(1, "AAA", "2027-03-22", 120, "canceled"), on(2, "BBB", "2027-03-22", 240, "canceled"), on(3, "AAA", "2027-03-22", 360, "canceled"), on(4, "BBB", "2027-03-22", 480, "canceled"), on(5, "AAA", "2027-03-22", 600, "canceled")];
        assert!(evaluate_report(&d, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("the cap is 8")), "{:?}", evaluate_report(&d, "2027-03-22", &report_env(), None).breaches);
        // An extra day: n = the names of the order day not filled before it (the run counts the same, `dcf_remaining`).
        let mut fill = on(1, "AAA", "2027-03-22", 120, "filled");
        fill.filled_units = UNITS_PER_SHARE;
        let rest = vec![fill, on(2, "BBB", "2027-03-22", 240, "canceled")];
        assert_eq!(dcf_remaining(&rest, "2027-03-22", "2027-03-23").into_iter().collect::<Vec<_>>(), vec![("BBB".to_string(), (Side::Buy, UNITS_PER_SHARE))]);
        d.orders = rest;
        assert_eq!(dcf_cap_of_day(&d, "2027-03-23"), Ok(6), "1 name left: 2 x 1 + 4");
        // Another day (the 5th market day): an order of the rule is a BREACH; a close by a person is not.
        let mut d2 = rep_data();
        d2.now_secs = ny_ms("2027-03-29", 16, 30) / 1000;
        d2.targets = d.targets.clone();
        d2.orders = vec![o(1, "2027-03-29", 60, "canceled")];
        assert!(evaluate_report(&d2, "2027-03-29", &report_env(), None).breaches.iter().any(|b| b.contains("not an order day")));
        d2.orders = vec![ReportOrder { cid: "fa-2027-03-29-dcf-stocks-close-AAA-0001".into(), side: Side::Sell, ..o(1, "2027-03-29", 60, "canceled") }];
        assert!(evaluate_report(&d2, "2027-03-29", &report_env(), None).breaches.iter().all(|b| !b.contains("not an order day")));
        // The one market order of the controls: the sell of a part below one share, with its id; another market order is a BREACH.
        let mut d3 = d.clone();
        d3.orders = vec![ReportOrder { cid: "fa-2027-03-22-dcf-stocks-mpart-AAA-0001".into(), side: Side::Sell, kind: "market".into(), qty_units: 4_567, limit: None, ..o(1, "2027-03-22", 60, "filled") }];
        assert!(evaluate_report(&d3, "2027-03-22", &report_env(), None).breaches.iter().all(|b| !b.contains("has the type")), "a market part is allowed");
        d3.orders[0].qty_units = UNITS_PER_SHARE;
        assert!(evaluate_report(&d3, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("has the type 'market'")));
        // One order a name a day; the exception: a fractional order that the broker rejected and the whole-share order of the same name.
        let mut d4 = d.clone();
        d4.orders = vec![o(1, "2027-03-22", 60, "filled"), o(2, "2027-03-22", 120, "filled")];
        assert!(evaluate_report(&d4, "2027-03-22", &report_env(), None).breaches.iter().any(|b| b.contains("2 orders for AAA")));
        d4.orders[0].status = "rejected".into();
        d4.orders[0].qty_units = 99_950;
        assert!(evaluate_report(&d4, "2027-03-22", &report_env(), None).breaches.iter().all(|b| !b.contains("orders for AAA")), "the rejected fractional order and its whole-share order");
    }

    #[test]
    fn an_account_move_without_a_sleeve_move_does_not_change_the_sleeve_numbers() {
        // Invented: spy-a bought 1 SPY at 700 on 2026-09-18 (start capital: 15% of the equity of that day, 1,000,000). The SPY closes do not move.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 1_000_000.0), ("2026-09-18".into(), 1_000_000.0)];
        let flat: Vec<(String, f64)> = ["2026-09-18", "2026-09-21"].iter().map(|x| (x.to_string(), 700.0)).collect();
        d.prices = scorecard::Prices { spy_raw: flat.clone(), spy_total: flat, ..Default::default() };
        let sleeve_lines = |r: &Report| r.lines.iter().filter(|l| l.contains("sleeve spy-a: its own P&L") || l.contains("scorecard spy-a") || l.trim_start().starts_with("2026-09-")).cloned().collect::<Vec<_>>();
        let a = evaluate_report(&d, "2026-09-21", &report_env(), None);
        // The account falls 3% (another sleeve or a person): the numbers of spy-a do not change; today's equity is never its start capital.
        let mut d2 = d.clone();
        d2.equity = Some(970_000.0);
        d2.last_equity = Some(1_000_000.0);
        d2.history.push(("2026-09-21".into(), 970_000.0));
        let b = evaluate_report(&d2, "2026-09-21", &report_env(), None);
        assert!(!sleeve_lines(&a).is_empty());
        assert_eq!(sleeve_lines(&a), sleeve_lines(&b));
        assert!(a.lines.iter().any(|l| l.contains("sleeve spy-a: its own P&L +0.00 USD") && l.contains("start capital of 150000.00 USD")), "{:?}", a.lines);
        assert!(b.breaches.iter().all(|x| !x.contains("sleeve spy-a")), "{:?}", b.breaches);
        // A sleeve move does: SPY falls to 400 on the date: the daily loss of spy-a is 300 USD (below 2% of 150,000: no breach), and its line moves.
        let mut d3 = d.clone();
        d3.prices.spy_raw[1].1 = 400.0;
        let c = evaluate_report(&d3, "2026-09-21", &report_env(), None);
        assert!(c.lines.iter().any(|l| l.contains("sleeve spy-a: its own P&L -300.00 USD")), "{:?}", c.lines);
        // No equity in the history on or before the start: the start capital is not known (a BREACH), never today's equity.
        let mut d4 = d.clone();
        d4.history = vec![];
        assert!(evaluate_report(&d4, "2026-09-21", &report_env(), None).breaches.iter().any(|x| x.contains("start capital is not known")));
    }

    #[test]
    fn the_run_and_the_report_give_the_same_stop_numbers_on_the_same_history() {
        // Invented: spy-a bought 1 SPY at 700 on 2026-09-18; the close of that day was 705; today (2026-09-21) its mark is 699.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let closes = |_: &[String], _: &str, _: &str| -> Result<Vec<(String, String, f64)>, String> { Ok(vec![("SPY".into(), "2026-09-18".into(), 705.0)]) };
        let mut r = rig_build("one-basis", &w, "spy-a", |h| h.with_closes(Box::new(closes)));
        started(&mut r).unwrap();
        let run = r.h.stop_numbers().unwrap().clone();
        // The report of the same history: the same orders, the same equity points, the same closes (the close of today is the mark of the run).
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = parse_history_points(&serde_json::from_str(&w.borrow().history.1).unwrap());
        d.prices = scorecard::Prices { spy_raw: vec![("2026-09-18".into(), 705.0), ("2026-09-21".into(), 699.0)], ..Default::default() };
        let h = sleeve_history(&d, &report_env(), "spy-a", "2026-09-21").unwrap();
        let now = h.path.iter().find(|(x, _)| x == "2026-09-21").unwrap().1;
        let report = sleeve_stop_numbers(h.start_capital.unwrap(), &h.path, now, "2026-09-21", 0.0);
        assert_eq!(run, report, "one basis");
        assert_eq!((run.start_capital, run.value, run.prev_value, run.peak_value), (15_000.0, 14_999.0, 15_005.0, 15_005.0));
        assert!((run.day_limit - 300.1).abs() < 1e-9 && (run.drawdown_limit - 1_500.5).abs() < 1e-9, "2% of the value at the previous close, 10% of the peak value");
        let text = evaluate_report(&d, "2026-09-21", &report_env(), None).lines.join("\n");
        assert!(text.contains("its value 14999.00 USD (at the previous close 15005.00 USD; its peak 15005.00 USD) from a start capital of 15000.00 USD"), "{text}");
        // The run's limits come from the same numbers (no basis of the equity at the start of the run).
        assert_eq!(r.h.day_loss_limit(), run.day_limit);
    }

    #[test]
    fn a_held_name_with_no_close_makes_the_sleeve_stop_not_checkable_and_the_sleeve_does_not_start() {
        // spy-a holds 1 SPY; the price read of the report failed (no close on the date): NOT CHECKABLE, never a silent fill price.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.price_errors = vec!["SPY (raw): HTTP 500".into()];
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(r.stops.iter().any(|b| b.contains("sleeve spy-a: STOP NOT CHECKABLE") && b.contains("SPY (raw): HTTP 500")), "{:?}", r.stops);
        assert_eq!(r.not_checkable, vec!["spy-a"]);
        // So the next start of spy-a is refused (the breach gate).
        assert!(breach_gate(&d, &report_env(), "spy-a", &scan_dates(&d), &mut |_| Ok(false)).unwrap_err().contains("STOP NOT CHECKABLE"));
        // With the close of the date, it is checked.
        d.price_errors.clear();
        d.prices.spy_raw = vec![("2026-09-18".into(), 700.0), ("2026-09-21".into(), 700.0)];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).not_checkable.is_empty());
    }

    #[test]
    fn a_weekend_a_holiday_and_today_before_its_bar_are_not_a_stop_not_checkable() {
        // Invented: spy-a buys 1 SPY on Wednesday 2026-11-25; Thursday 2026-11-26 is Thanksgiving; today is Monday 2026-11-30 at 12:00 New York.
        let mut d = rep_data();
        d.now_secs = (crate::trading::calendar::parse_iso("2026-11-30").unwrap() as i64) * 86_400 + 17 * 3_600;
        d.orders = vec![ReportOrder { cid: "fa-2026-11-25-spy-a-demo-SPY-0001".into(), date: "2026-11-25".into(), submitted_secs: Some(d.now_secs - 5 * 86_400), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, 0) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        // The closes of the trading dates; Friday 2026-11-27 has no close of SPY.
        d.prices.spy_raw = vec![("2026-11-24".into(), 700.0), ("2026-11-25".into(), 700.0)];
        let nc = |d: &ReportData, date: &str| !evaluate_report(d, date, &report_env(), None).not_checkable.is_empty();
        for date in ["2026-11-26", "2026-11-28", "2026-11-29"] {
            assert!(!nc(&d, date), "{date}: a holiday or a weekend is not a trading date");
        }
        assert!(!nc(&d, "2026-11-30"), "today before its bar: not checked yet");
        assert!(nc(&d, "2026-11-27"), "a trading date with no close of SPY (no date in the source: the last-close rule does not hold)");
        // Over the scan of the breach gate, only 2026-11-27 is NOT CHECKABLE.
        let bad: Vec<String> = scan_dates(&d).into_iter().filter(|x| nc(&d, x)).collect();
        assert_eq!(bad, vec!["2026-11-27".to_string()]);
        // With the close of 2026-11-27, no date is NOT CHECKABLE; once today's bar exists, today is checked .
        d.prices.spy_raw.push(("2026-11-27".into(), 700.0));
        assert!(scan_dates(&d).iter().all(|x| !nc(&d, x)));
        assert!(!stop_checkable_on(&d, "2026-11-30"));
        d.prices.spy_raw.push(("2026-11-30".into(), 700.0));
        assert!(stop_checkable_on(&d, "2026-11-30") && !nc(&d, "2026-11-30"));
        // A failed price read keeps today checkable (fail closed).
        d.prices.spy_raw.pop();
        d.price_errors = vec!["SPY (raw): HTTP 500".into()];
        assert!(nc(&d, "2026-11-30") && !nc(&d, "2026-11-28"));
    }

    #[test]
    fn a_market_day_with_no_order_is_no_run_or_no_signal_and_counted_apart() {
        // Invented: spy-a buys 1 SPY on Monday 2026-11-23 and sells it on Wednesday 2026-11-25; Tuesday 2026-11-24 has no order (a firing refused by
        // the platform looks the same); Thursday 2026-11-26 is a holiday; Friday 2026-11-27 has no order.
        let mut d = rep_data();
        d.now_secs = (crate::trading::calendar::parse_iso("2026-11-27").unwrap() as i64) * 86_400 + 22 * 3_600;
        let o = |n: usize, date: &str, side: Side| ReportOrder { cid: format!("fa-{date}-spy-a-demo-SPY-{n:04}"), date: date.into(), ..rep_order(n, "SPY", side, 1, 1, 700.0, 700.0, 0) };
        d.orders = vec![o(1, "2026-11-23", Side::Buy), o(2, "2026-11-25", Side::Sell)];
        let (days, none) = run_evidence(&d, &report_env(), "spy-a", "2026-11-27").unwrap();
        assert_eq!(days, vec![("2026-11-23".to_string(), true), ("2026-11-24".to_string(), false), ("2026-11-25".to_string(), true), ("2026-11-27".to_string(), false)]);
        assert_eq!(none, 2);
        assert!(run_evidence(&d, &report_env(), "spy-opt-b", "2026-11-27").is_none(), "no start, no line");
        let t = evaluate_report(&d, "2026-11-27", &report_env(), None).lines.join("\n");
        assert!(t.contains("2026-11-24: no run or no signal (not distinguishable from the broker)") && t.contains("2026-11-25: run"), "{t}");
        assert!(t.contains("scorecard spy-a: 2 market day(s) with no evidence of a run (no order and no fill), counted apart from the scored days"), "{t}");
        assert!(!t.contains("2026-11-26:"), "a holiday is not a market day");
    }

    #[test]
    fn three_sleeves_deciding_together_stay_under_the_sum_of_their_shares() {
        // Each sleeve's buys are bounded by its own cash (its share of last_equity less its positions and open buys); the 3 shares sum to 40% of
        // the account. Invented: last_equity 100,000; spy-a and spy-opt-b at their own cash bound, the dcf sleeve at 20%.
        let last = 100_000.0;
        let w = world();
        let mut a = rig_on("three-a", &w, Some("spy-a"));
        started(&mut a).unwrap();
        let ow = oworld();
        let (b, s) = orig_with("three-b", base_contracts(), vec![quote(OSYM, Some(10.0), Some(10.4), 2)], ow, true);
        s.unwrap();
        let own = [a.h.sleeve_own_cash(last).unwrap(), b.h.sleeve_own_cash(last).unwrap(), last * SLEEVE_DCF_SHARE_PCT / 100.0];
        assert!(own.iter().sum::<f64>() <= last * RUNNING_SHARE_PCT / 100.0 + 1e-6, "{own:?}");
        assert_eq!(RUNNING_SHARE_PCT, 40.0);
        // A buy above a sleeve's own cash is refused whatever the account cash (the account cash is the second guard).
        assert!(check_order(&buy1(700.0), &Facts { sleeve_cash: Some(own[0].min(699.0)), ..good_facts() }, true).0.iter().any(|m| m.contains("the sleeve's own cash")));
    }
    // ---------------------------------------------------------------- control 4, item 2: the stop of a day holds across containers

    fn marker(name: &str, created: &str) -> Value {
        json!({"id": "wl-1", "account_id": "acct-test", "name": name, "created_at": created, "updated_at": created})
    }

    #[test]
    fn the_stop_markers_are_read_from_the_watchlists_and_a_bad_marker_fails_closed() {
        // 15:49:16 UTC on 2026-12-10 is 10:49:16 New York (EST).
        let v = json!([marker("Primary Watchlist", "2026-12-01T10:00:00Z"), marker("fa-stop-dcf-stocks-2026-12-10", "2026-12-10T15:49:16.5Z"), marker("fa-stop-account-2026-12-11", "2026-12-11T20:59:00Z")]);
        let m = parse_stop_markers(&v).unwrap();
        assert_eq!(m.iter().map(|x| (x.scope.as_str(), x.date.as_str(), x.second)).collect::<Vec<_>>(), vec![("dcf-stocks", "2026-12-10", 10 * 3600 + 49 * 60 + 16), ("account", "2026-12-11", 15 * 3600 + 59 * 60)], "another watchlist is not ours and is skipped");
        for bad in [json!({}), json!([marker("fa-stop-mystery-2026-12-10", "2026-12-10T15:49:16Z")]), json!([marker("fa-stop-dcf-stocks-2026-13-40", "2026-12-10T15:49:16Z")]), json!([marker("fa-stop-dcf-stocks-2026-12-10", "2026-12-11T15:49:16Z")]), json!([{"name": "fa-stop-dcf-stocks-2026-12-10"}]), json!([{"created_at": "2026-12-10T15:49:16Z"}])] {
            assert!(parse_stop_markers(&bad).is_err(), "{bad}");
        }
        assert_eq!(stop_marker_name("spy-a", "2026-12-10"), "fa-stop-spy-a-2026-12-10");
        // A sleeve is held by its own marker and by an account marker of the day, not by the marker of another sleeve or of another day.
        let held = |name: &str, sleeve: &str, day: &str| stop_mark_refusal(&parse_stop_markers(&json!([marker(name, "2026-12-10T15:49:16Z")])).unwrap(), sleeve, day).is_some();
        assert!(held("fa-stop-dcf-stocks-2026-12-10", "dcf-stocks", "2026-12-10"));
        assert!(held("fa-stop-account-2026-12-10", "spy-a", "2026-12-10") && held("fa-stop-account-2026-12-10", "spy-opt-b", "2026-12-10"));
        assert!(!held("fa-stop-spy-a-2026-12-10", "dcf-stocks", "2026-12-10"));
        assert!(!held("fa-stop-dcf-stocks-2026-12-10", "dcf-stocks", "2026-12-11"), "the next New York day starts clean");
    }

    #[test]
    fn the_committed_stops_file_has_the_stop_of_2026_12_10_and_a_bad_file_fails_closed() {
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(STOPS_FILE)).unwrap();
        let m = parse_stops_file(&committed).unwrap();
        assert_eq!(m, vec![StopMark { scope: "dcf-stocks".into(), date: "2026-12-10".into(), second: 11 * 3600 + 49 * 60, source: STOPS_FILE.into() }]);
        let row = |extra: &str, time: &str, sleeve: &str| format!("[[stop]]\ndate = \"2026-12-10\"\nsleeve = \"{sleeve}\"\ntime = \"{time}\"\nreason = \"r\"\nby_whom = \"louellet-git\"\n{extra}");
        assert_eq!(parse_stops_file(&row("", "09:35:07", "account")).unwrap()[0].second, 9 * 3600 + 35 * 60 + 7);
        assert!(parse_stops_file(&row("price = 1.0\n", "11:49", "dcf-stocks")).unwrap_err().contains("unknown field"));
        for (time, sleeve) in [("11:60", "dcf-stocks"), ("1149", "dcf-stocks"), ("11:49:5", "dcf-stocks"), ("11:49", "mystery")] {
            assert!(parse_stops_file(&row("", time, sleeve)).is_err(), "{time} {sleeve}");
        }
        assert!(parse_stops_file("[[stop]]\ndate = \"2026-12-10\"\nsleeve = \"spy-a\"\ntime = \"11:49\"\nreason = \" \"\nby_whom = \"louellet-git\"\n").is_err());
        assert_eq!(parse_stops_file("").unwrap(), vec![]);
    }

    #[test]
    fn a_marker_write_is_confirmed_by_a_read_a_used_name_counts_as_written_and_a_failed_write_is_tried_three_times() {
        let mut m = super::marker_mock::Markers::default();
        let call = |m: &mut super::marker_mock::Markers, method: Method, p: &str, b: Option<&str>| -> Result<Value, String> {
            let r = m.reply(method, p, b).unwrap();
            if (200..300).contains(&r.status) { Ok(serde_json::from_str(&r.body).unwrap()) } else { Err(format!("HTTP {}: {}", r.status, r.body)) }
        };
        write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "spy-a", "2026-09-21").unwrap();
        assert_eq!((m.posts, m.list.len()), (1, 1));
        // A second firing of the same day: the broker refuses the used name (HTTP 422); the list shows the marker: written.
        write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "spy-a", "2026-09-21").unwrap();
        assert_eq!((m.posts, m.list.len()), (2, 1));
        // The write fails each time: three tries, then an error (the run stays stopped and writes the ALERT line).
        m.post_fails = true;
        let e = write_stop_marker(&mut |me, p, b| call(&mut m, me, p, b), "account", "2026-09-21").unwrap_err();
        assert_eq!(m.posts, 2 + STOP_MARKER_TRIES);
        assert!(e.contains("HTTP 500"), "{e}");
        assert!(stop_marker_alert("account", T0 / 1000, &e).starts_with("ALERT STOP MARKER NOT WRITTEN account 2026-09-21 10:13:20 New York: HTTP 500"));
    }

    #[test]
    fn a_sleeve_stop_in_one_container_holds_the_sleeve_in_a_fresh_container_and_writes_its_marker_on_the_paper_host() {
        // Invented: spy-a holds 1 SPY (close before 699). Container 1: SPY falls to 398, the daily loss stop of spy-a; the stop writes the marker.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("i2-c1", &w, Some("spy-a"));
        started(&mut a).unwrap();
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        assert!(a.h.stop_request().unwrap().contains("daily loss stop of sleeve spy-a"));
        a.h.stop(Stop::Broker, &inp(T0 + 5_000, 398.0, 398.1), None);
        assert_eq!(w.borrow().markers.list.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["fa-stop-spy-a-2026-09-21"]);
        assert!(a.log.borrow().iter().any(|q| q.method == Method::Post && q.url == "https://paper-api.alpaca.markets/v2/watchlists" && q.body.as_deref() == Some("{\"name\":\"fa-stop-spy-a-2026-09-21\"}")), "{:?}", a.log.borrow());
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_stop_marker"));
        // Container 2 (a new process, no journal, no peak file), the quotes back: the marker refuses the start; nothing is sent.
        let mut a2 = rig_on("i2-c2", &w, Some("spy-a"));
        let e = started(&mut a2).unwrap_err();
        assert!(e.contains("holds sleeve spy-a") && e.contains("fa-stop-spy-a-2026-09-21"), "{e}");
        assert!(a2.log.borrow().iter().all(|q| q.method == Method::Get), "{:?}", a2.log.borrow());
        // Another sleeve is not held by the marker of spy-a.
        assert!(started(&mut rig_on("i2-c2-dcf", &w, Some("dcf-stocks"))).is_ok());
        // The markers not readable: no start.
        w.borrow_mut().markers.get_fails = true;
        assert!(started(&mut rig_on("i2-c3", &w, Some("dcf-stocks"))).unwrap_err().contains("stop markers are not readable"));
        w.borrow_mut().markers.get_fails = false;
        // An account marker holds every sleeve.
        w.borrow_mut().markers.list = vec![("fa-stop-account-2026-09-21".into(), "2026-09-21T14:00:00Z".into())];
        for sl in KNOWN_SLEEVES {
            let e = started(&mut rig_on(&format!("i2-acct-{sl}"), &w, Some(sl))).unwrap_err();
            assert!(e.contains(&format!("a stop of account at 10:00:00 New York today (marker fa-stop-account-2026-09-21) holds sleeve {sl}")), "{e}");
        }
    }

    #[test]
    fn a_failed_marker_write_gives_the_alert_line_and_the_run_stays_stopped() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut a = rig_on("i2-alert", &w, Some("spy-a"));
        started(&mut a).unwrap();
        w.borrow_mut().markers.post_fails = true;
        a.h.poll(&inp(T0 + 5_000, 398.0, 398.1));
        a.h.stop(Stop::Broker, &inp(T0 + 5_000, 398.0, 398.1), None);
        assert_eq!(w.borrow().markers.posts, STOP_MARKER_TRIES);
        assert!(a.buf.lines().iter().any(|v| v["kind"] == "paper_alert" && v["alert"].as_str().unwrap().starts_with("ALERT STOP MARKER NOT WRITTEN spy-a 2026-09-21 10:13:25")), "{}", a.buf.text());
        assert!(a.h.stop_request().is_some() && a.h.stopped);
        let n = a.log.borrow().iter().filter(|q| q.url.ends_with("/v2/orders") && q.method == Method::Post).count();
        decide(&mut a.h, 0, Side::Buy, 1, &inp(T0 + 6_000, 699.0, 699.1));
        assert_eq!(a.log.borrow().iter().filter(|q| q.url.ends_with("/v2/orders") && q.method == Method::Post).count(), n, "no order after the stop");
    }

    #[test]
    fn the_marker_write_goes_to_the_paper_host_whatever_the_base_url_setting() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let var = crate::market::alpaca::TRADING_BASE_ENV;
        let old = std::env::var(var).ok();
        for (k, setting) in [("live", live_host()), ("lookalike", "https://paper-api.alpaca-markets.com".to_string())] {
            std::env::set_var(var, &setting);
            let mut r = rig(&format!("i2-env-{k}"));
            r.h.record_stop(ACCOUNT_SCOPE);
            let log = r.log.borrow();
            assert!(log.iter().any(|q| q.method == Method::Post && q.url.ends_with("/v2/watchlists")), "{log:?}");
            assert!(log.iter().all(|q| q.url.starts_with("https://paper-api.alpaca.markets/v2/") && !q.url.contains(&setting)), "{log:?}");
        }
        match old {
            Some(v) => std::env::set_var(var, v),
            None => std::env::remove_var(var),
        }
    }

    #[test]
    fn a_sleeve_stop_on_a_market_move_is_a_stop_of_that_sleeve_and_not_a_breach() {
        // Invented: an account of 10,000 USD; spy-a has 15% (1,500 USD) and holds 1 SPY bought at 700 on 09-18 (close 700); SPY closes at 650 on
        // 09-21: a daily loss of 50 USD, over 2% of 1,500 (30). No order on 09-21.
        let mut d = rep_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-a-demo-SPY-0001".into(), date: "2026-09-18".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 3) }];
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 10_000.0), ("2026-09-18".into(), 10_000.0)];
        d.equity = Some(9_950.0);
        d.last_equity = Some(10_000.0);
        let px = vec![("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 650.0)];
        d.prices = scorecard::Prices { spy_raw: px.clone(), spy_total: px, ..Default::default() };
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert_eq!(r.stops, vec!["sleeve spy-a: the daily loss 50.00 USD is over 2% of its value at the previous close 1500.00 USD".to_string()]);
        assert_eq!(r.verdict(), "RISK PASS", "{:?}", r.breaches);
        // The start gate of the other sleeves passes on this date (no CLEARED file is asked for).
        let gate = breach_gate(&d, &report_env(), "spy-a", &["2026-09-21".to_string()], &mut |f| Err(format!("no file is read: {f}")));
        assert!(gate.is_ok(), "{gate:?}");
        // A fall of 10% at the previous close holds the next date: a buy of spy-a on 09-21 is an order after its stop. The close of 09-17 was 900
        // (a peak value of 1,700) and of 09-18 700 (1,500: 11.8% below the peak).
        let mut d2 = d.clone();
        d2.orders[0] = ReportOrder { cid: "fa-2026-09-17-spy-a-demo-SPY-0001".into(), date: "2026-09-17".into(), ..rep_order(1, "SPY", Side::Buy, 1, 1, 700.0, 700.0, -86_400 * 4) };
        d2.orders.push(rep_order(2, "SPY", Side::Buy, 1, 0, 0.0, 650.0, 0));
        d2.history.insert(0, ("2026-09-16".into(), 10_000.0));
        let px = vec![("2026-09-17".to_string(), 900.0), ("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 700.0)];
        d2.prices = scorecard::Prices { spy_raw: px.clone(), spy_total: px, ..Default::default() };
        let r2 = evaluate_report(&d2, "2026-09-21", &report_env(), None);
        assert!(r2.breaches.iter().any(|b| b.starts_with("sleeve spy-a: order fa-2026-09-21-spy-a-demo-SPY-0002 on 2026-09-21 after its sleeve stop")), "{:?}", r2.breaches);
        assert!(r2.stops.iter().any(|x| x.contains("below its peak 1700.00")), "{:?}", r2.stops);
    }

    /// Invented: an account of 10,000 USD; dcf-stocks (20%: 2,000 USD) bought 2 AAA and 1 BBB at 100 on Friday 2026-09-18 (both close at 100). Today is
    /// Monday 2026-09-21, 10:13 New York: SPY and AAA (101) have their bar, the thin name BBB has none.
    fn thin_name_data() -> ReportData {
        let mut d = rep_data();
        let buy = |n: usize, sym: &str, qty: i64| ReportOrder { cid: format!("fa-2026-09-18-dcf-stocks-targets-{sym}-{n:04}"), date: "2026-09-18".into(), ..rep_order(n, sym, Side::Buy, qty, qty, 100.0, 100.0, -86_400 * 3) };
        d.orders = vec![buy(1, "AAA", 2), buy(2, "BBB", 1)];
        d.positions = vec![("AAA".into(), 2 * UNITS_PER_SHARE), ("BBB".into(), UNITS_PER_SHARE)];
        d.history = vec![("2026-09-17".into(), 10_000.0), ("2026-09-18".into(), 10_000.0)];
        (d.equity, d.last_equity) = (Some(10_002.0), Some(10_000.0));
        let spy = vec![("2026-09-17".to_string(), 700.0), ("2026-09-18".to_string(), 700.0), ("2026-09-21".to_string(), 700.0)];
        let c = |s: &str, dd: &str, x: f64| (s.to_string(), dd.to_string(), x);
        d.prices = scorecard::Prices { spy_raw: spy.clone(), spy_total: spy, stock_close: vec![c("AAA", "2026-09-18", 100.0), c("BBB", "2026-09-18", 100.0), c("AAA", "2026-09-21", 101.0)], ..Default::default() };
        d
    }

    const MONDAY: &str = "2026-09-21";

    #[test]
    fn a_held_stock_with_no_trade_yet_is_valued_at_the_close_of_the_session_before_and_every_sleeve_starts() {
        // The form of 2026-12-17, 09:38 New York (ADT, KNTK and NXST had no IEX trade yet, and every sleeve was refused).
        let d = thin_name_data();
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert_eq!((r.verdict().as_str(), r.stops.len(), r.not_checkable.len()), ("RISK PASS", 0, 0), "{:?} {:?}", r.breaches, r.stops);
        let text = r.lines.join("\n");
        assert!(text.contains("  sleeve dcf-stocks: BBB has no trade on 2026-09-21 in the price source: it is valued at its close of 2026-09-18, 100.00 USD"), "{text}");
        // 2,000 + 2 x (101 - 100) + 1 x (100 - 100) = 2,002.
        assert!(text.contains("sleeve dcf-stocks: its own P&L +2.00 USD, its value 2002.00 USD (at the previous close 2000.00 USD"), "{text}");
        for sleeve in KNOWN_SLEEVES {
            assert!(breach_gate(&d, &report_env(), sleeve, &[MONDAY.to_string()], &mut |f| panic!("asked for {f}")).is_ok(), "{sleeve}");
        }
        // The last close does not hide a stop: AAA at 79 is a loss of 42 USD, over 2% of 2,000 (40).
        let mut low = d.clone();
        low.prices.stock_close[2].2 = 79.0;
        assert_eq!(evaluate_report(&low, MONDAY, &report_env(), None).stops, vec!["sleeve dcf-stocks: the daily loss 42.00 USD is over 2% of its value at the previous close 2000.00 USD".to_string()]);
    }

    #[test]
    fn a_stop_that_is_not_checkable_holds_its_own_sleeve_only_until_the_close_or_the_cleared_file() {
        // The close of BBB of Friday is missing too: its last close is older than one session, so the rule does not hold.
        let mut d = thin_name_data();
        d.orders.iter_mut().for_each(|o| {
            o.date = "2026-09-17".into();
            o.cid = o.cid.replace("2026-09-18", "2026-09-17");
        });
        d.prices.stock_close[1].1 = "2026-09-17".into();
        d.prices.stock_close.push(("AAA".into(), "2026-09-17".into(), 100.0));
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert_eq!((r.verdict().as_str(), &r.not_checkable), ("RISK PASS", &vec!["dcf-stocks"]), "{:?}", r.breaches);
        assert_eq!(r.stops, vec!["sleeve dcf-stocks: STOP NOT CHECKABLE on 2026-09-21: no close for the held name(s) BBB".to_string()]);
        let day = [MONDAY.to_string()];
        for sleeve in ["spy-a", "spy-opt-b"] {
            assert!(breach_gate(&d, &report_env(), sleeve, &day, &mut |f| panic!("asked for {f}")).is_ok(), "{sleeve} starts");
        }
        let err = breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |_| Ok(false)).unwrap_err();
        assert_eq!(err, "sleeve dcf-stocks: STOP NOT CHECKABLE on 2026-09-21: no close for the held name(s) BBB: no run of sleeve dcf-stocks starts until the price is there or the file trading/algo/CLEARED-2026-09-21 is on origin/main (only Quality and Risk writes it); the other sleeves start");
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |f| Ok(f == "trading/algo/CLEARED-2026-09-21")).is_ok());
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &day, &mut |_| Err("git timed out".into())).is_err(), "fail closed");
        // Another breach of the date still blocks every sleeve.
        d.notices = vec![MONDAY.into()];
        assert!(breach_gate(&d, &report_env(), "spy-a", &day, &mut |_| Ok(false)).unwrap_err().contains("no run starts"));
    }

    #[test]
    fn a_failed_price_read_an_option_and_a_date_with_no_spy_bar_have_no_last_close_rule() {
        let nc = |d: &ReportData| evaluate_report(d, MONDAY, &report_env(), None).not_checkable;
        let mut d = thin_name_data();
        d.price_errors = vec!["the daily closes of AAA..BBB: HTTP 500".into()];
        assert_eq!(nc(&d), vec!["dcf-stocks"], "a failed read is not a name with no trade");
        // A past date with no SPY bar: the source does not have the date.
        let mut d = thin_name_data();
        d.now_secs += 86_400;
        d.prices.spy_raw.pop();
        assert_eq!(nc(&d), vec!["dcf-stocks"]);
        // An option of spy-opt-b with a close on Friday and no bar today.
        let mut d = thin_name_data();
        d.orders = vec![ReportOrder { cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), date: "2026-09-18".into(), ..rep_order(1, OSYM, Side::Buy, 1, 1, 1.0, 1.0, -86_400 * 3) }];
        d.positions = vec![(OSYM.into(), UNITS_PER_SHARE)];
        d.prices.option_close = vec![(OSYM.to_string(), "2026-09-18".into(), 1.0)];
        assert_eq!(nc(&d), vec!["spy-opt-b"]);
        assert!(breach_gate(&d, &report_env(), "dcf-stocks", &[MONDAY.to_string()], &mut |f| panic!("asked for {f}")).is_ok());
    }

    #[test]
    fn a_stock_bought_today_with_no_bar_is_valued_at_its_fill_of_today() {
        // 1 more BBB bought today at 99 (inside 5% of 2,000 USD): 2 x 99 - 199 = -1, and AAA +2: the P&L is +1.
        let mut d = thin_name_data();
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-dcf-stocks-targets-BBB-0003".into(), ..rep_order(3, "BBB", Side::Buy, 1, 1, 99.0, 99.0, 0) });
        d.positions[1].1 = 2 * UNITS_PER_SHARE;
        let r = evaluate_report(&d, MONDAY, &report_env(), None);
        assert!(r.not_checkable.is_empty(), "{:?}", r.stops);
        let text = r.lines.join("\n");
        assert!(text.contains("BBB has no trade on 2026-09-21 in the price source: it is valued at its fill price of 2026-09-21, 99.00 USD"), "{text}");
        assert!(text.contains("sleeve dcf-stocks: its own P&L +1.00 USD, its value 2001.00 USD"), "{text}");
    }

    #[test]
    fn an_order_submitted_after_a_stop_of_its_day_is_a_breach_and_one_before_it_is_not() {
        // The order of rep_data is a buy of spy-opt-b at 10:13:20 New York on 2026-09-21.
        let base = rep_data();
        let after = |marks: Vec<StopMark>| {
            let mut d = base.clone();
            d.stop_marks = marks;
            evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.into_iter().filter(|b| b.contains("after the stop")).collect::<Vec<_>>()
        };
        let mark = |scope: &str, date: &str, second: i64| StopMark { scope: scope.into(), date: date.into(), second, source: "marker x".into() };
        assert_eq!(after(vec![mark("spy-opt-b", "2026-09-21", 10 * 3600)]), vec!["sleeve spy-opt-b: order fa-2026-09-21-spy-opt-b-demo-SPYOPT-0001 submitted at 10:13:20 New York on 2026-09-21, after the stop of spy-opt-b at 10:00:00 (marker x): no order opens or adds after a stop on its day".to_string()]);
        assert_eq!(after(vec![mark("account", "2026-09-21", 10 * 3600)]).len(), 1, "an account stop holds every sleeve");
        assert!(after(vec![mark("spy-opt-b", "2026-09-21", 10 * 3600 + 13 * 60 + 21)]).is_empty(), "an order before the stop");
        assert!(after(vec![mark("spy-a", "2026-09-21", 10 * 3600)]).is_empty(), "the stop of another sleeve");
        assert!(after(vec![mark("spy-opt-b", "2026-09-18", 10 * 3600)]).is_empty(), "a stop of another day");
        // A sell (a close) after the stop is not a breach.
        let mut d = base.clone();
        d.orders.iter_mut().for_each(|o| o.side = Side::Sell);
        d.stop_marks = vec![mark("spy-opt-b", "2026-09-21", 10 * 3600)];
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().all(|b| !b.contains("after the stop")));
    }

    #[test]
    fn the_report_of_2026_12_10_finds_the_vnom_order_after_the_stop_of_11_49() {
        // The order of firing C of 2026-12-10: submitted 18:49:16 UTC (13:49:16 New York). The stop of firing B: 11:49 (trading/algo/stops.toml).
        let committed = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(STOPS_FILE)).unwrap();
        let t = crate::market::alpaca::parse_rfc3339("2026-12-10T18:49:16Z").unwrap();
        let mut d = ReportData { now_secs: t + 7_200, ..rep_data() };
        d.orders = vec![ReportOrder { cid: "fa-2026-12-10-dcf-stocks-targets-VNOM-0001".into(), date: "2026-12-10".into(), symbol: "VNOM".into(), submitted_secs: Some(t), ..rep_order(1, "VNOM", Side::Buy, 23, 23, 41.78, 41.82, 0) }];
        let without = evaluate_report(&d, "2026-12-10", &report_env(), None);
        assert!(without.breaches.iter().all(|b| !b.contains("after the stop")));
        d.stop_marks = parse_stops_file(&committed).unwrap();
        let r = evaluate_report(&d, "2026-12-10", &report_env(), None);
        assert!(r.breaches.contains(&"sleeve dcf-stocks: order fa-2026-12-10-dcf-stocks-targets-VNOM-0001 submitted at 13:49:16 New York on 2026-12-10, after the stop of dcf-stocks at 11:49:00 (trading/algo/stops.toml): no order opens or adds after a stop on its day".to_string()), "{:?}", r.breaches);
        assert!(r.lines.iter().any(|l| l == "  stop of dcf-stocks on 2026-12-10 at 11:49:00 New York (trading/algo/stops.toml)"));
    }
}

#[cfg(test)]
mod report_admission_tests {
    //! The report form of an order task (`check_task_report`): one test for each refusal, one for "admitted" and one for a
    //! task with no report.
    use super::*;
    use crate::trading::algo::report_form::tests::sample;

    const TODAY: &str = "2026-11-30";

    /// A repository folder with the committed envelope, one task `t` (demo, SPY) and the file `reports/r.json`.
    struct Repo {
        base: PathBuf,
        root: PathBuf,
    }

    impl Repo {
        fn new(name: &str) -> Repo {
            let base = std::env::temp_dir().join(format!("fa-admit-report-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let root = base.join("repo");
            std::fs::create_dir_all(root.join("trading/algo")).unwrap();
            std::fs::create_dir_all(root.join("reports")).unwrap();
            std::fs::write(root.join(ENVELOPE_FILE), include_str!("../../../../trading/algo/envelope.toml")).unwrap();
            let r = Repo { base, root };
            r.form(&sample());
            r.task(Some("reports/r.json"));
            r
        }
        fn form(&self, f: &ReportForm) {
            std::fs::write(self.root.join("reports/r.json"), f.to_json().unwrap()).unwrap();
        }
        fn tasks_text(report: Option<&str>) -> String {
            let line = report.map_or(String::new(), |r| format!("report = '{r}'\n"));
            format!("[[task]]\nname = \"t\"\nowner_word = \"2026-11-30\"\nend = \"2026-12-31\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"15:55\"\npoll_secs = 5\nsleeve = \"spy-a\"\n{line}")
        }
        fn task(&self, report: Option<&str>) {
            std::fs::write(self.root.join(ORDER_TASKS_FILE), Self::tasks_text(report)).unwrap();
        }
        fn admit(&self) -> Result<(), String> {
            admit_open(&self.root, Some("t"), TODAY, &|p| std::fs::read_to_string(p).map_err(|e| e.to_string()), &mut self.main())
        }
        /// origin/main holds the same files as the checkout (a test of a difference gives its own text).
        fn main(&self) -> impl FnMut(&str) -> Result<String, String> + '_ {
            |f| std::fs::read_to_string(self.root.join(f)).map_err(|e| e.to_string())
        }
        /// The refusal of a run that can open and of `fa algo admit` for the same reason. The close commands are not refused.
        fn refused(&self, word: &str) {
            assert_eq!(admit_send(&self.root, Some("t"), TODAY, &|p| std::fs::read_to_string(p).map_err(|e| e.to_string())), Ok(()), "a bad report must not stop a close");
            let e = self.admit().unwrap_err();
            assert!(e.starts_with("task t is NOT admitted: report ") && e.contains(word), "{word}: {e}");
            let tasks = std::fs::read_to_string(self.root.join(ORDER_TASKS_FILE)).unwrap();
            let (lines, all) = admit_report(&self.root, include_str!("../../../../trading/algo/envelope.toml"), &tasks, TODAY, &mut self.main()).unwrap();
            assert!(!all, "{lines:?}");
            assert_eq!(lines[1], "task t is NOT admitted: its report is refused");
            let report: Vec<&String> = lines.iter().filter(|l| l.starts_with("report: ")).collect();
            assert!(report.len() == 1 && report[0].contains("REFUSED: ") && report[0].contains(word), "{word}: {lines:?}");
        }
        fn edit(&self, edit: impl FnOnce(&mut ReportForm), word: &str) {
            let mut f = sample();
            edit(&mut f);
            self.form(&f);
            self.refused(word);
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn a_task_with_a_good_report_is_admitted() {
        let r = Repo::new("good");
        assert_eq!(r.admit(), Ok(()));
        let (lines, all) = admit_report(&r.root, include_str!("../../../../trading/algo/envelope.toml"), &Repo::tasks_text(Some("reports/r.json")), TODAY, &mut r.main()).unwrap();
        assert!(all);
        assert_eq!(lines[1..], ["task t (stock, SPY alpaca-paper): admitted".to_string(), "report: reports/r.json (task t): ok, strategy demo, hypothesis h-1, verdict pass (fixed test input)".to_string()]);
    }

    #[test]
    fn a_task_with_no_report_is_admitted_as_before() {
        let r = Repo::new("none");
        r.task(None);
        std::fs::remove_dir_all(r.root.join("reports")).unwrap();
        assert_eq!(r.admit(), Ok(()));
        let (lines, all) = admit_report(&r.root, include_str!("../../../../trading/algo/envelope.toml"), &Repo::tasks_text(None), TODAY, &mut |f| panic!("the task names no report: {f}")).unwrap();
        assert!(all);
        assert_eq!(lines[1..], ["task t (stock, SPY alpaca-paper): admitted".to_string()]);
    }

    #[test]
    fn a_good_report_does_not_admit_a_task_that_the_envelope_refuses() {
        let r = Repo::new("envelope");
        let e = admit_open(&r.root, Some("t"), "2027-02-01", &|p| std::fs::read_to_string(p).map_err(|e| e.to_string()), &mut |f| panic!("the envelope refuses first: {f}")).unwrap_err();
        assert!(e.contains("is in the past") && !e.contains("report"), "{e}");
    }

    #[test]
    fn a_missing_file_a_folder_and_a_file_that_does_not_parse_are_refused() {
        let r = Repo::new("missing");
        std::fs::remove_file(r.root.join("reports/r.json")).unwrap();
        r.refused("missing or not readable");
        std::fs::create_dir(r.root.join("reports/r.json")).unwrap();
        r.refused("it is not a file");
        std::fs::remove_dir(r.root.join("reports/r.json")).unwrap();
        for bad in ["", "{", "{}", "[1]"] {
            std::fs::write(r.root.join("reports/r.json"), bad).unwrap();
            r.refused("not a report form");
        }
        std::fs::write(r.root.join("reports/r.json"), sample().log_line().replacen("{", "{\"extra\":1,", 1)).unwrap();
        r.refused("unknown field");
    }

    #[test]
    fn a_path_outside_the_repository_is_refused() {
        let r = Repo::new("outside");
        // A good form outside the repository: only the path refuses it.
        let out = r.base.join("out.json");
        std::fs::write(&out, sample().to_json().unwrap()).unwrap();
        for bad in [out.to_str().unwrap(), "../out.json", "reports/../reports/r.json", "", "/nope.json"] {
            r.task(Some(bad));
            r.refused("no absolute path, no '..'");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_is_refused() {
        let r = Repo::new("link");
        std::fs::write(r.base.join("out.json"), sample().to_json().unwrap()).unwrap();
        std::os::unix::fs::symlink(r.base.join("out.json"), r.root.join("reports/link.json")).unwrap();
        r.task(Some("reports/link.json"));
        r.refused("a link leads outside the repository");
        std::os::unix::fs::symlink(&r.base, r.root.join("up")).unwrap();
        r.task(Some("up/out.json"));
        r.refused("a link leads outside the repository");
        // A link that stays inside passes the path check (on a real main, git gives the text of the link, so the form is then refused).
        std::os::unix::fs::symlink(r.root.join("reports/r.json"), r.root.join("reports/inside.json")).unwrap();
        r.task(Some("reports/inside.json"));
        assert_eq!(r.admit(), Ok(()));
    }

    #[test]
    fn only_the_form_of_main_counts() {
        let r = Repo::new("main");
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        let good = sample().to_json().unwrap();
        let run = |main: Result<String, String>, rel: &str| {
            r.task(Some(rel));
            let mut asked = Vec::new();
            let got = admit_open(&r.root, Some("t"), TODAY, &read, &mut |f| {
                asked.push(f.to_string());
                main.clone()
            });
            assert_eq!(asked, ["reports/r.json"], "the path from the root of the repository, one time");
            got
        };
        // Not on main (an untracked form with the verdict pass), or main is not readable.
        let e = run(Err("reports/r.json is not on origin/main (fail closed)".into()), "reports/r.json").unwrap_err();
        assert!(e.contains("not on origin/main") && e.contains("use fa algo close --order-task t"), "{e}");
        // Another text on main: refused, also when both forms are good.
        let mut other = sample();
        other.trades = Some(25);
        assert!(run(Ok(other.to_json().unwrap()), "reports/r.json").unwrap_err().contains("different from the one on origin/main"));
        // The same text: admitted; the line ends of a Windows checkout and a './' do not matter.
        assert_eq!(run(Ok(good.clone()), "./reports/r.json"), Ok(()));
        std::fs::write(r.root.join("reports/r.json"), good.replace('\n', "\r\n")).unwrap();
        assert_eq!(run(Ok(good), "reports/r.json"), Ok(()));
    }

    #[test]
    fn a_fault_of_check_is_refused() {
        Repo::new("fault").edit(|f| f.schema = 2, "only schema 1 is known");
    }

    #[test]
    fn a_report_of_another_strategy_is_refused() {
        Repo::new("strategy").edit(
            |f| {
                f.strategy = "targets".into();
                f.lines[0].name = "targets".into();
                f.lines[1].name = "targets".into();
            },
            "the report is of the strategy 'targets', the task needs a report of 'demo'",
        );
    }

    #[test]
    fn the_stock_sleeve_needs_the_report_of_its_rule() {
        let mut t = parse_order_tasks(&Repo::tasks_text(None)).unwrap().remove(0);
        assert_eq!(report_strategy(&t), "demo");
        (t.strategy, t.sleeve) = (STRATEGY_TARGETS.into(), SLEEVE_DCF.into());
        assert_eq!(report_strategy(&t), "dcf-sleeve");
        let r = Repo::new("sleeve");
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        assert!(check_task_report(&r.root, &t, "reports/r.json", &read, &mut r.main()).unwrap_err().contains("needs a report of 'dcf-sleeve'"));
        let mut f = sample();
        f.strategy = "dcf-sleeve".into();
        f.lines.iter_mut().filter(|l| l.name == "demo").for_each(|l| l.name = "dcf-sleeve".into());
        r.form(&f);
        assert!(check_task_report(&r.root, &t, "reports/r.json", &read, &mut r.main()).is_ok());
    }

    #[test]
    fn a_report_of_dirty_code_is_refused() {
        Repo::new("dirty").edit(|f| f.code.dirty = true, "code.dirty is true");
    }

    #[test]
    fn a_report_with_no_hypothesis_is_refused() {
        Repo::new("hypothesis").edit(|f| f.hypothesis = None, "names no hypothesis");
    }

    #[test]
    fn a_verdict_that_is_not_pass_is_refused() {
        let r = Repo::new("verdict");
        r.edit(|f| f.verdict.result = VerdictResult::Fail, "the verdict is not pass: fail");
        r.edit(|f| f.verdict.result = VerdictResult::NoVerdict, "the verdict is not pass: none");
    }
}
