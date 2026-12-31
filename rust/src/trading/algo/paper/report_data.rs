use super::*;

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
#[derive(Debug, Clone)]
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
    /// The order tasks (`ORDER_TASKS_FILE`): the sleeves that run on a date (`running_sleeves`). `Err`: not readable (a BREACH, so no start).
    pub order_tasks: Result<Vec<OrderTask>, String>,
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

pub(super) fn order_mult(symbol: &str) -> i64 {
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
    Ok(ReportData { now_secs, equity: Some(account.equity), last_equity: num(&acct["last_equity"]).filter(|x| *x > 0.0), history, orders, positions, notices, prices: Default::default(), events, adjustments: vec![], targets: vec![], first_build_date: None, order_tasks: Err(format!("{ORDER_TASKS_FILE} was not read")), benchmarks: vec![], price_errors: vec![], calendar, stop_marks })
}
