use super::*;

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
pub(super) fn id_tail(cid: &str) -> Option<&str> {
    let rest = cid.strip_prefix("fa-")?;
    rest.get(10..).filter(|_| rest.get(..10).is_some_and(|d| crate::trading::calendar::parse_iso(d).is_some()))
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
