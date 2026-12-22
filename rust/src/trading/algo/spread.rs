//! The decision logic of control 6f (`docs/QUALITY-STANDARDS.md` section 8): one SPY put credit spread.
//!
//! All functions are pure. This file sends no order and reads no data. The caller gives the time, the market calendar,
//! the quotes and the broker state, and gets a plan, a list of refusals, or an order body.

use super::option::{alert_line, check_entry_quote, check_exit_quote, cents_down, cents_up, is_option_of, last_weekday_before, parse_occ, MarketCalendar, MAX_DAYS, MAX_QUOTE_AGE_SECS, MIN_DAYS, MULTIPLIER, OPTION_FEED};
use super::Input;
use crate::market::alpaca::{ny_day, ChainItem, ContractInfo};
use crate::trading::calendar::{iso, parse_iso, weekday};
use crate::trading::insurer::{distance_met, entry_day_permitted, expiry_for, model_credit_error, put_extrinsic, short_strike_for, MarketDay, Spread};
use serde_json::{json, Value};

pub const UNDERLYING: &str = "SPY";
/// The trading window of section 8: no order before 09:35; no opening order in the last 15 minutes; no closing order in the last 5.
const OPEN_FROM_SECS: i64 = 9 * 3600 + 35 * 60;
const ENTRY_BEFORE_CLOSE_SECS: i64 = 15 * 60;
const CLOSE_BEFORE_CLOSE_SECS: i64 = 5 * 60;
const NORMAL_CLOSE_SECS: i64 = 16 * 3600;
/// 6f: a closing order that has not filled at this time (or 5 minutes before an early close) is cancelled.
const DEADLINE_SECS: i64 = 15 * 3600;
/// The loops in a row with a stale quote that meet the extrinsic trigger: one failed request does not close a spread (Quality and Risk, 2026-12-22).
pub const STALE_LOOPS: u32 = 2;
/// The closing order gets a new price at most every 5 minutes (as control 6e).
pub const REPRICE_SECS: i64 = 5 * 60;

/// The price of the entry limit. 6f permits each price from the natural price to the mid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LimitAt {
    #[default]
    Natural,
    Mid,
}

/// The values of 6f. Prices are in USD for one share of the underlying.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    pub short_below: f64,
    pub width: f64,
    pub min_days: i32,
    pub max_days: i32,
    pub target_days: i32,
    pub contracts: u32,
    pub extrinsic_floor: f64,
    /// The distance trigger (a share of the SPY price). `None`: no distance trigger.
    pub close_distance: Option<f64>,
    /// The time close on the last trading day before the expiry, seconds after New York midnight (a normal day).
    pub time_close_secs: i64,
    /// The sleeve capital is at least this number x width x 100.
    pub capital_widths: f64,
    pub max_loss_share: f64,
    pub credit_error_multiple: f64,
    /// The error of the implied volatility of the model (decimal).
    pub model_error_vol: f64,
    pub min_option_level: i64,
    pub limit_at: LimitAt,
}

impl Rules {
    pub fn today() -> Rules {
        Rules {
            short_below: 0.03,
            width: 5.0,
            min_days: MIN_DAYS,
            max_days: MAX_DAYS,
            target_days: 35,
            contracts: 1,
            extrinsic_floor: 0.10,
            close_distance: Some(0.01),
            time_close_secs: 12 * 3600,
            capital_widths: 50.0,
            max_loss_share: 0.05,
            credit_error_multiple: 3.0,
            model_error_vol: 0.0235,
            min_option_level: 3,
            limit_at: LimitAt::Natural,
        }
    }

    /// USD for one USD of price: contracts x 100 shares.
    fn usd(&self) -> f64 {
        f64::from(self.contracts) * MULTIPLIER as f64
    }
}

/// The two legs of a put credit spread.
#[derive(Debug, Clone, PartialEq)]
pub struct PutSpread {
    pub short_symbol: String,
    pub long_symbol: String,
    pub short_strike: f64,
    pub long_strike: f64,
    pub expiry: String,
}

impl PutSpread {
    /// Two SPY puts with one expiry, the long strike below the short strike.
    pub fn from_symbols(short: &str, long: &str) -> Result<PutSpread, String> {
        let put = |s: &str| parse_occ(s).filter(|o| !o.call && o.underlying == UNDERLYING).ok_or_else(|| format!("'{s}' is not a {UNDERLYING} put"));
        let (s, l) = (put(short)?, put(long)?);
        if s.expiry != l.expiry {
            return Err(format!("the legs have different expiries ({} and {})", s.expiry, l.expiry));
        }
        if l.strike >= s.strike {
            return Err(format!("the long strike {} is not below the short strike {}", l.strike, s.strike));
        }
        Ok(PutSpread { short_symbol: short.into(), long_symbol: long.into(), short_strike: s.strike, long_strike: l.strike, expiry: s.expiry })
    }

    pub fn width(&self) -> f64 {
        self.short_strike - self.long_strike
    }
}

/// The calendar days from the New York date of `now` to the expiry. `None`: the expiry is not a date.
pub fn days_to_expiry(expiry: &str, now: i64) -> Option<i32> {
    Some(parse_iso(expiry)? - parse_iso(&ny_day(now).0)?)
}

/// The contract choice, one function for a dry run and for a real run: the expiry of the policy (the Friday nearest to the
/// target days) and the strikes of the policy, both listed as puts. There is no search for a different strike.
pub fn choose_spread(rules: &Rules, today: &str, spot: f64, list: &[ContractInfo]) -> Result<PutSpread, String> {
    let t = parse_iso(today).ok_or_else(|| format!("the order date '{today}' is not a date"))?;
    if !(spot.is_finite() && spot > 0.0) {
        return Err("the SPY price is not valid: no strike can be chosen".into());
    }
    let expiry = iso(expiry_for(t, rules.target_days));
    let short = short_strike_for(spot, rules.short_below);
    let find = |strike: f64| {
        list.iter()
            .find(|c| !c.call && c.expiry == expiry && (c.strike - strike).abs() < 1e-6 && parse_occ(&c.symbol).is_some_and(|o| !o.call && o.underlying == UNDERLYING && o.expiry == expiry && (o.strike - strike).abs() < 1e-6))
            .ok_or_else(|| format!("no listed {UNDERLYING} put with expiry {expiry} and strike {strike}"))
    };
    PutSpread::from_symbols(&find(short)?.symbol, &find(short - rules.width)?.symbol)
}

/// The SPY price that the decisions use: the bid of a quote that is at most 15 s old. The bid is the careful side for each test of 6f.
pub fn spy_price(q: Option<&Input>, now: i64) -> Option<f64> {
    let q = q.filter(|q| q.symbol == UNDERLYING && q.valid())?;
    let age = now - q.quote_ms.div_euclid(1000);
    (-5..=MAX_QUOTE_AGE_SECS).contains(&age).then_some(q.bid)
}

fn find_quote<'a>(quotes: &'a [ChainItem], symbol: &str) -> Option<&'a ChainItem> {
    quotes.iter().find(|q| q.symbol == symbol)
}

/// The inputs of the entry decision. A value that the caller could not read is `None` (or NaN): the entry is refused.
pub struct EntryInput<'a> {
    pub now: i64,
    pub calendar: &'a MarketCalendar,
    pub spy: Option<&'a Input>,
    pub contracts: &'a [ContractInfo],
    pub quotes: &'a [ChainItem],
    /// The volatility index and the bill rate (decimals), for the model error of the credit.
    pub vol: f64,
    pub rate: f64,
    /// The cash of the account (not the buying power).
    pub cash: Option<f64>,
    pub option_level: Option<i64>,
    pub capital: Option<f64>,
    pub state: &'a BrokerState,
    pub last_entry: Option<&'a str>,
    pub task_end: &'a str,
    pub stop: Option<&'a str>,
    pub kill: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedOrder {
    pub spread: PutSpread,
    /// The limit credit for one share.
    pub credit: f64,
    pub largest_loss: f64,
    pub assignment_cash: f64,
}

/// The entry decision of 6f: one planned order, or each refusal.
pub fn decide_entry(rules: &Rules, i: &EntryInput) -> Result<PlannedOrder, Vec<String>> {
    let mut no: Vec<String> = vec![];
    let (today, tod) = ny_day(i.now);
    let day = parse_iso(&today).expect("ny_day gives a date");

    if i.kill {
        no.push("the kill file exists".into());
    }
    if let Some(s) = i.stop {
        no.push(format!("a stop of control 4: {s}"));
    }
    match i.state {
        BrokerState::None => {}
        BrokerState::Open(_) => no.push("a spread is open (at most one)".into()),
        BrokerState::Working { .. } => no.push("an order of the sleeve is still open".into()),
        BrokerState::OneLeg(t) | BrokerState::Foreign(t) => no.push(t.clone()),
    }
    match i.calendar.close_of(&today) {
        None => no.push(format!("{today} is not a trading day of the market calendar")),
        Some(close) if !(OPEN_FROM_SECS..close - ENTRY_BEFORE_CLOSE_SECS).contains(&tod) => no.push("the time is outside the entry window (09:35 to 15 minutes before the close)".into()),
        Some(_) => {}
    }
    if weekday(day) == 4 {
        no.push("no new spread on a Friday".into());
    }
    // The broker calendar must show the next weekday as a trading day. The computed NYSE calendar of the backtest must agree.
    let mut next = day + 1;
    while weekday(next) >= 5 {
        next += 1;
    }
    if (weekday(day) != 4 && !entry_day_permitted(day)) || !i.calendar.is_trading_day(&iso(next)) {
        no.push(format!("no new spread on the trading day before a market holiday ({} must be a trading day)", iso(next)));
    }
    if let Some(last) = i.last_entry {
        let week = |d: i32| d - weekday(d) as i32;
        match parse_iso(last) {
            None => no.push(format!("the date of the last entry '{last}' is not a date")),
            Some(l) if week(l) >= week(day) => no.push(format!("one new spread in a calendar week: the last entry is {last}")),
            Some(_) => {}
        }
    }
    match i.option_level {
        None => no.push("the option level of the account is not known".into()),
        Some(l) if l < rules.min_option_level => no.push(format!("the option level {l} is below {}, which a spread needs", rules.min_option_level)),
        Some(_) => {}
    }
    let cash = i.cash.filter(|x| x.is_finite());
    if cash.is_none() {
        no.push("the cash of the account is not known".into());
    }
    let capital = i.capital.filter(|x| x.is_finite() && *x > 0.0);
    if capital.is_none() {
        no.push("the sleeve capital is not known".into());
    }

    let price = spy_price(i.spy, i.now);
    if price.is_none() {
        no.push(format!("the SPY quote is missing, not valid or older than {MAX_QUOTE_AGE_SECS} s"));
    }
    let spread = price.and_then(|p| choose_spread(rules, &today, p, i.contracts).map_err(|e| no.push(e)).ok());
    let (Some(spot), Some(spread)) = (price, spread) else { return Err(no) };

    let expiry = parse_iso(&spread.expiry).expect("from_symbols gives a date");
    let days = expiry - day;
    if !(rules.min_days..=rules.max_days).contains(&days) {
        no.push(format!("the expiry is {days} days out, not {} to {}", rules.min_days, rules.max_days));
    }
    match parse_iso(i.task_end) {
        None => no.push(format!("the end date of the task '{}' is not a date", i.task_end)),
        Some(end) if expiry > end => no.push(format!("the expiry {} is after the end date {} of the task", spread.expiry, i.task_end)),
        Some(_) => {}
    }
    if !i.calendar.is_trading_day(&spread.expiry) {
        no.push(format!("the expiry {} is not a trading day of the market calendar", spread.expiry));
    }
    if spread.short_strike > spot * (1.0 - rules.short_below) + 1e-9 {
        no.push(format!("the short strike {} is less than {}% below the SPY price {spot:.2}", spread.short_strike, rules.short_below * 100.0));
    }
    let width = spread.width();
    if width > rules.width + 1e-9 {
        no.push(format!("the width {width} is above {}", rules.width));
    }

    let leg = |name: &str, symbol: &str, no: &mut Vec<String>| {
        let q = find_quote(i.quotes, symbol);
        let listed = i.contracts.iter().find(|c| c.symbol == symbol).and_then(|c| c.open_interest);
        let oi = q.and_then(|q| q.open_interest).or(listed).filter(|x| x.is_finite());
        // A NaN price passes each comparison: it counts as missing.
        let q = q.filter(|q| q.bid.is_none_or(f64::is_finite) && q.ask.is_none_or(f64::is_finite));
        check_entry_quote(q, oi, i.now).map_err(|e| no.extend(e.into_iter().map(|e| format!("{name} leg: {e}")))).ok()
    };
    let (short, long) = (leg("short", &spread.short_symbol, &mut no), leg("long", &spread.long_symbol, &mut no));
    let (Some(short), Some(long)) = (short, long) else { return Err(no) };

    // + 0.0 turns -0.0 into 0.0 for the text.
    let natural = cents_up(short.bid - long.ask) + 0.0;
    let mid = cents_down((short.bid + short.ask - long.bid - long.ask) / 2.0);
    let credit = match rules.limit_at {
        LimitAt::Natural => natural,
        LimitAt::Mid => mid,
    };
    if credit <= 0.0 {
        no.push(format!("the credit {credit:.2} is not positive"));
    }
    if natural > mid {
        no.push(format!("no limit in whole cents from the natural price {natural:.2} to the mid {mid:.2}"));
    }
    if credit >= width {
        no.push(format!("the credit {credit:.2} is not below the width {width}: bad quotes"));
    }
    if i.vol.is_finite() && i.vol > 0.0 && i.rate.is_finite() {
        let m = MarketDay { date: day, spot, vol: i.vol, rate: i.rate };
        let s = Spread { expiry, short: spread.short_strike, long: spread.long_strike };
        let error = model_credit_error(&m, spot, &s, rules.model_error_vol);
        let least = rules.credit_error_multiple * error;
        // The natural price, as in the backtest: the careful side also for a limit at the mid.
        if !(least.is_finite() && natural >= least) {
            no.push(format!("the natural credit {natural:.2} is below {} x the model error {error:.3}", rules.credit_error_multiple));
        }
    } else {
        no.push("the volatility or the rate is not known, so the model error is not known".into());
    }
    let largest_loss = (width - credit) * rules.usd();
    let assignment_cash = spread.short_strike * rules.usd();
    if cash.is_some_and(|c| c < assignment_cash) {
        no.push(format!("the cash is below {assignment_cash:.2} USD (the short strike x 100, for an assignment)"));
    }
    if let Some(c) = capital {
        let least = rules.capital_widths * width * rules.usd();
        if c < least {
            no.push(format!("the sleeve capital {c:.2} USD is below the minimum {least:.2} USD ({} x width x 100)", rules.capital_widths));
        }
        if largest_loss > rules.max_loss_share * c + 1e-9 {
            no.push(format!("the largest loss {largest_loss:.2} USD is above {}% of the sleeve capital", rules.max_loss_share * 100.0));
        }
    }
    if no.is_empty() {
        Ok(PlannedOrder { spread, credit, largest_loss, assignment_cash })
    } else {
        Err(no)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkSource {
    /// The short ask less the long bid.
    Quotes,
    /// A quote is missing, crossed or older than 15 s.
    Width,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The cost to close, USD.
    pub usd: f64,
    pub source: MarkSource,
}

/// The natural price to close (short ask less long bid). `None`: a quote is missing, crossed or older than 15 s.
fn close_natural(now: i64, short: Option<&ChainItem>, long: Option<&ChainItem>) -> Option<f64> {
    check_exit_quote(short, now).ok()?;
    let ask = short?.ask?;
    let bid = check_exit_quote(long, now).ok()?.bid;
    Some(ask - bid).filter(|x| x.is_finite())
}

/// The limit of the closing order: the lower of the natural price and the width, in whole cents. A leg with a fresh quote and no bid has the
/// bid 0: the long put is then worth nothing to us, and the short put needs only its ask. The mark does not use this rule.
fn close_limit(now: i64, s: &PutSpread, short: Option<&ChainItem>, long: Option<&ChainItem>) -> Option<f64> {
    let bid_or_zero = |q: Option<&ChainItem>| q.map(|q| ChainItem { bid: q.bid.or(Some(0.0)), ..q.clone() });
    close_natural(now, bid_or_zero(short).as_ref(), bid_or_zero(long).as_ref()).map(|x| cents_down(x.min(s.width()))).filter(|x| *x > 0.0)
}

/// The mark of 6f for the stops of control 4.
pub fn mark(rules: &Rules, now: i64, s: &PutSpread, short: Option<&ChainItem>, long: Option<&ChainItem>) -> Mark {
    match close_natural(now, short, long) {
        Some(x) => Mark { usd: x.max(0.0) * rules.usd(), source: MarkSource::Quotes },
        None => Mark { usd: s.width() * rules.usd(), source: MarkSource::Width },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Time,
    Distance,
    Extrinsic,
    /// The cash of the account is below the short strike x 100.
    Cash,
    /// A daily loss stop or a sleeve stop of control 4.
    LossStop,
}

pub struct ExitInput<'a> {
    pub now: i64,
    pub calendar: &'a MarketCalendar,
    pub spy: Option<&'a Input>,
    pub quotes: &'a [ChainItem],
    /// A daily loss stop or a sleeve stop only. Each other stop comes through `state`, and sends no order.
    pub loss_stop: Option<&'a str>,
    /// The cash of the account (not the buying power).
    pub cash: Option<f64>,
    /// The loops in a row before this one with `ExitDecision::stale`.
    pub stale_before: u32,
    /// The time (Unix seconds) and the limit of the open closing order.
    pub sent: Option<(i64, f64)>,
    pub kill: bool,
    pub state: &'a BrokerState,
}

/// What one loop does with the position.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExitDecision {
    pub reason: Option<ExitReason>,
    /// The one closing order to send: the legs and the limit debit.
    pub order: Option<(PutSpread, f64)>,
    /// Cancel the open orders of the sleeve: the reason, for the journal.
    pub cancel: Option<String>,
    /// A quote that the extrinsic trigger needs is stale or missing. The caller counts these loops.
    pub stale: bool,
    pub alerts: Vec<String>,
}

/// The exit decision of 6f. The tests run in this order: time, distance, extrinsic value, cash, loss stop.
///
/// The text of 6f for a stale quote (pull request 577): "A stale or missing SPY price meets this trigger. A stale or missing quote of the put
/// meets it while a fresh SPY price is below the short strike." It counts only after `STALE_LOOPS` loops in a row.
pub fn decide_exit(rules: &Rules, i: &ExitInput) -> ExitDecision {
    let mut out = ExitDecision::default();
    let (spread, working) = match i.state {
        BrokerState::None => (None, None),
        BrokerState::Open(s) => (Some(s), None),
        BrokerState::Working { opening, spread } => (spread.as_ref(), Some(*opening)),
        BrokerState::OneLeg(t) | BrokerState::Foreign(t) => {
            out.cancel = Some(t.clone());
            out.alerts.push(format!("ALERT: STOP, no order until a person has read the account: {t}"));
            return out;
        }
    };
    if i.kill {
        out.cancel = working.map(|_| "the kill file exists".into());
        out.alerts.push("ALERT: STOP, the kill file exists: no order, also no closing order".into());
    }
    let Some(s) = spread else {
        // An opening order with no fill: a stop cancels it.
        if let (Some(_), Some(t), None) = (working, i.loss_stop, &out.cancel) {
            out.cancel = Some(format!("a stop of control 4: {t}"));
        }
        return out;
    };
    let (today, tod) = ny_day(i.now);
    out.alerts.extend(alert_line(&s.short_symbol, &s.expiry, i.now, Some(i.calendar)));

    // T: the last trading day before the expiry. A calendar that does not reach the expiry cannot give it: the time
    // trigger then counts as met (early is safe), and the deadline uses the weekday rule.
    let covered = i.calendar.span().is_some_and(|(from, to)| from < s.expiry.as_str() && to >= s.expiry.as_str());
    let last = match i.calendar.last_before(&s.expiry) {
        Some(d) if covered => (d.date.clone(), d.close_secs),
        _ => (last_weekday_before(&s.expiry).unwrap_or_default(), NORMAL_CLOSE_SECS),
    };
    let deadline = DEADLINE_SECS.min(last.1 - CLOSE_BEFORE_CLOSE_SECS);
    let past = today > last.0 || (today == last.0 && tod >= deadline);
    let time = !covered || today > last.0 || (today == last.0 && tod >= rules.time_close_secs);

    let price = spy_price(i.spy, i.now);
    let short = find_quote(i.quotes, &s.short_symbol);
    let long = find_quote(i.quotes, &s.long_symbol);
    let distance = price.zip(rules.close_distance).is_some_and(|(p, d)| distance_met(p, s.short_strike, d));
    let short_mid = check_exit_quote(short, i.now).ok().zip(short.and_then(|q| q.ask)).map(|(q, ask)| (q.bid + ask) / 2.0).filter(|m| m.is_finite());
    out.stale = price.is_none_or(|p| p < s.short_strike && short_mid.is_none());
    let below_floor = price.zip(short_mid).is_some_and(|(p, m)| p < s.short_strike && put_extrinsic(m, s.short_strike, p) < rules.extrinsic_floor);
    let extrinsic = below_floor || (out.stale && i.stale_before + 1 >= STALE_LOOPS);
    let cash = i.cash.is_some_and(|c| c < s.short_strike * rules.usd());
    if cash {
        out.alerts.push("ALERT: the cash of the account is below the short strike x 100: the spread is closed and no new spread opens".into());
    } else if i.cash.is_none_or(|c| !c.is_finite()) {
        out.alerts.push("ALERT: the cash of the account is not known: the test for an assignment did not run".into());
    }
    out.reason = [(time, ExitReason::Time), (distance, ExitReason::Distance), (extrinsic, ExitReason::Extrinsic), (cash, ExitReason::Cash), (i.loss_stop.is_some(), ExitReason::LossStop)].into_iter().find(|(met, _)| *met).map(|(_, r)| r);

    if past {
        if working.is_some() && out.cancel.is_none() {
            out.cancel = Some("the time to close is past".into());
        }
        out.alerts.push(format!("ALERT: the time to close {} / {} is past: no closing order; a person closes the spread", s.short_symbol, s.long_symbol));
        return out;
    }
    let Some(reason) = out.reason else { return out };
    if i.kill {
        return out;
    }
    if working == Some(true) {
        out.cancel = Some(format!("the trigger {reason:?} is met while the opening order is open"));
        return out;
    }
    if !i.calendar.close_of(&today).is_some_and(|c| (OPEN_FROM_SECS..c - CLOSE_BEFORE_CLOSE_SECS).contains(&tod)) {
        out.alerts.push(format!("the trigger {reason:?} is met outside the window of a closing order"));
        return out;
    }
    let limit = close_limit(i.now, s, short, long);
    if working.is_some() {
        // One closing order at work. A new price: cancel it, and the next loop sends the new one.
        if let (Some((at, old)), Some(new)) = (i.sent, limit) {
            if i.now - at >= REPRICE_SECS && (new - old).abs() > 1e-9 {
                out.cancel = Some(format!("a new limit: {old:.2} to {new:.2}"));
            }
        }
        return out;
    }
    match limit {
        Some(limit) => out.order = Some((s.clone(), limit)),
        None => out.alerts.push(format!("ALERT: the trigger {reason:?} is met and there is no closing price (a quote is missing, crossed or stale): no order")),
    }
    out
}

/// One order of the broker for the spread, read from a reply.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderReply {
    pub id: String,
    pub client_order_id: String,
    pub status: String,
    /// The order is still at work.
    pub working: bool,
    pub opening: bool,
    pub short_symbol: String,
    pub long_symbol: String,
    pub short_filled: f64,
    pub long_filled: f64,
}

const WORKING: [&str; 9] = ["new", "accepted", "pending_new", "accepted_for_bidding", "partially_filled", "held", "pending_cancel", "pending_replace", "done_for_day"];
const ENDED: [&str; 5] = ["filled", "canceled", "expired", "rejected", "replaced"];

fn number(v: &Value) -> Option<f64> {
    v.as_str().and_then(|s| s.trim().parse::<f64>().ok()).or_else(|| v.as_f64()).filter(|x| x.is_finite())
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().filter(|s| !s.is_empty()).ok_or_else(|| format!("the order reply has no {key}"))
}

/// Read a multi-leg order. A missing or unclear field is an error. It reads no price: the sign of a filled credit is not documented.
pub fn parse_order_reply(v: &Value) -> Result<OrderReply, String> {
    let (id, cid, status) = (text(v, "id")?, text(v, "client_order_id")?, text(v, "status")?);
    let working = WORKING.contains(&status);
    if !working && !ENDED.contains(&status) {
        return Err(format!("the order status '{status}' is not known"));
    }
    if text(v, "order_class")? != "mleg" {
        return Err("the order is not a multi-leg order".into());
    }
    let qty = number(&v["qty"]).filter(|q| *q >= 1.0).ok_or("the order reply has no readable qty")?;
    let legs = v["legs"].as_array().filter(|l| l.len() == 2).ok_or("the order reply does not have two legs")?;
    let (mut short, mut long) = (None, None);
    for l in legs {
        let symbol = text(l, "symbol")?;
        let filled = number(&l["filled_qty"]).filter(|q| *q >= 0.0).ok_or("a leg has no readable filled_qty")?;
        let (is_short, opening) = match (text(l, "side")?, text(l, "position_intent")?) {
            ("sell", "sell_to_open") => (true, true),
            ("buy", "buy_to_open") => (false, true),
            ("buy", "buy_to_close") => (true, false),
            ("sell", "sell_to_close") => (false, false),
            _ => return Err("the side and the position_intent of a leg do not agree".into()),
        };
        *(if is_short { &mut short } else { &mut long }) = Some((symbol.to_string(), filled, opening));
    }
    let (Some(s), Some(l)) = (short, long) else { return Err("the order does not have one short leg and one long leg".into()) };
    if s.2 != l.2 {
        return Err("one leg opens and one leg closes".into());
    }
    if status == "filled" && s.1 == l.1 && s.1 != qty {
        return Err("the order is filled but the legs do not have the order quantity".into());
    }
    Ok(OrderReply { id: id.into(), client_order_id: cid.into(), status: status.into(), working, opening: s.2, short_symbol: s.0, long_symbol: l.0, short_filled: s.1, long_filled: l.1 })
}

/// Read `GET /v2/positions`: each symbol with its signed quantity.
pub fn parse_positions_list(v: &Value) -> Result<Vec<(String, f64)>, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    list.iter().map(|p| Ok((text(p, "symbol")?.to_string(), number(&p["qty"]).ok_or("a position has no readable quantity")?))).collect()
}

/// What the program made: the legs of its filled or open opening order, and the client ids of its orders.
#[derive(Debug, Clone, Default)]
pub struct Made {
    pub spread: Option<PutSpread>,
    pub client_ids: Vec<String>,
}

/// The state of the spread at the broker.
#[derive(Debug, Clone, PartialEq)]
pub enum BrokerState {
    None,
    Open(PutSpread),
    /// One leg only, or an assignment: no order.
    OneLeg(String),
    /// Something that the program did not make: no order.
    Foreign(String),
    /// An order of the program is open. `spread` is the held spread, when both legs are held.
    Working { opening: bool, spread: Option<PutSpread> },
}

/// Classify the broker state. The account holds other sleeves: the caller removes the SPY positions and orders that the records
/// of other sleeves explain. `notices` is the count of exercise and assignment notices.
pub fn classify(rules: &Rules, positions: &[(String, f64)], orders: &[OrderReply], made: &Made, notices: usize) -> BrokerState {
    use BrokerState::{Foreign, OneLeg};
    if notices > 0 {
        return OneLeg(format!("{notices} exercise or assignment notice(s)"));
    }
    let held: Vec<&(String, f64)> = positions.iter().filter(|(s, q)| (s == UNDERLYING || is_option_of(s, UNDERLYING)) && *q != 0.0).collect();
    let qty = |symbol: &str| held.iter().filter(|(s, _)| s == symbol).map(|(_, q)| q).sum::<f64>();
    let n = f64::from(rules.contracts);
    if let Some((_, q)) = held.iter().find(|(s, _)| s == UNDERLYING) {
        return match &made.spread {
            Some(m) if qty(&m.short_symbol) == 0.0 => OneLeg(format!("assignment: {q} {UNDERLYING} shares are held and the short put {} is gone; the long put stays", m.short_symbol)),
            _ => Foreign(format!("{q} {UNDERLYING} shares that no order of the program made")),
        };
    }
    if orders.iter().any(|o| o.short_filled != o.long_filled) {
        return OneLeg("an order reply shows different fills on the two legs".into());
    }
    let open: Vec<&OrderReply> = orders.iter().filter(|o| o.working).collect();
    if let Some(o) = open.iter().find(|o| !made.client_ids.contains(&o.client_order_id)) {
        return Foreign(format!("the open order {} is not an order of the program", o.client_order_id));
    }
    if open.len() > 1 {
        return Foreign("more than one order is open".into());
    }
    let spread = if held.is_empty() {
        None
    } else {
        let Some(m) = &made.spread else { return Foreign(format!("the option {} that no order of the program made", held[0].0)) };
        if let Some((s, _)) = held.iter().find(|(s, _)| *s != m.short_symbol && *s != m.long_symbol) {
            return Foreign(format!("the position {s} is not a leg of the spread of the program"));
        }
        if PutSpread::from_symbols(&m.short_symbol, &m.long_symbol).map_or(true, |p| p != *m || p.width() > rules.width + 1e-9) {
            return Foreign("the legs of the record are not a put spread of the rules".into());
        }
        match (qty(&m.short_symbol), qty(&m.long_symbol)) {
            (s, l) if s == -n && l == n => Some(m.clone()),
            (s, l) if (s == -n && l == 0.0) || (s == 0.0 && l == n) => return OneLeg(format!("one leg only: short {s}, long {l}")),
            (s, l) => return Foreign(format!("wrong quantity: short {s}, long {l}, expected {} and {n}", -n)),
        }
    };
    match (open.first(), spread) {
        (Some(o), spread) => {
            if made.spread.as_ref().is_some_and(|m| m.short_symbol != o.short_symbol || m.long_symbol != o.long_symbol) {
                return Foreign("the legs of the open order are not the legs of the record".into());
            }
            if o.opening && spread.is_some() {
                return Foreign("an opening order is open while the spread is held".into());
            }
            BrokerState::Working { opening: o.opening, spread }
        }
        (None, Some(s)) => BrokerState::Open(s),
        (None, None) => BrokerState::None,
    }
}

fn body(rules: &Rules, s: &PutSpread, price: f64, client_order_id: &str, opening: bool) -> Value {
    let (short, long) = if opening { (("sell", "sell_to_open"), ("buy", "buy_to_open")) } else { (("buy", "buy_to_close"), ("sell", "sell_to_close")) };
    let leg = |symbol: &str, (side, intent): (&str, &str)| json!({"symbol": symbol, "ratio_qty": "1", "side": side, "position_intent": intent});
    json!({"order_class": "mleg", "qty": rules.contracts.to_string(), "type": "limit", "limit_price": format!("{price:.2}"), "time_in_force": "day",
        "client_order_id": client_order_id, "legs": [leg(&s.short_symbol, short), leg(&s.long_symbol, long)]})
}

/// The opening order. A negative limit price is a credit.
pub fn open_body(rules: &Rules, plan: &PlannedOrder, client_order_id: &str) -> Value {
    body(rules, &plan.spread, -plan.credit, client_order_id, true)
}

/// The closing order. A positive limit price is a debit.
pub fn close_body(rules: &Rules, s: &PutSpread, debit: f64, client_order_id: &str) -> Value {
    body(rules, s, debit, client_order_id, false)
}

/// Read a body again before it goes. It refuses each form that is not the opening or the closing order of one put spread.
pub fn verify_body(rules: &Rules, v: &Value) -> Result<(), String> {
    let keys = |v: &Value, want: &[&str]| v.as_object().is_some_and(|o| o.len() == want.len() && want.iter().all(|k| o.contains_key(*k)));
    if !keys(v, &["order_class", "qty", "type", "limit_price", "time_in_force", "client_order_id", "legs"]) {
        return Err("the body does not have exactly the fields of a multi-leg limit order".into());
    }
    if v["order_class"] != "mleg" || v["type"] != "limit" || v["time_in_force"] != "day" {
        return Err("the order is not a multi-leg day limit order".into());
    }
    if v["qty"] != rules.contracts.to_string().as_str() {
        return Err(format!("the qty is not {}", rules.contracts));
    }
    text(v, "client_order_id")?;
    let legs = v["legs"].as_array().filter(|l| l.len() == 2).ok_or("the body does not have two legs")?;
    let (mut short, mut long) = (None, None);
    for l in legs {
        if !keys(l, &["symbol", "ratio_qty", "side", "position_intent"]) || l["ratio_qty"] != "1" {
            return Err("a leg does not have exactly its four fields with ratio 1".into());
        }
        let (is_short, opening) = match (text(l, "side")?, text(l, "position_intent")?) {
            ("sell", "sell_to_open") => (true, true),
            ("buy", "buy_to_open") => (false, true),
            ("buy", "buy_to_close") => (true, false),
            ("sell", "sell_to_close") => (false, false),
            _ => return Err("the side and the position_intent of a leg do not agree".into()),
        };
        *(if is_short { &mut short } else { &mut long }) = Some((text(l, "symbol")?, opening));
    }
    let (Some(s), Some(l)) = (short, long) else { return Err("the order does not have one short leg and one long leg".into()) };
    if s.1 != l.1 {
        return Err("one leg opens and one leg closes".into());
    }
    let spread = PutSpread::from_symbols(s.0, l.0)?;
    if spread.width() > rules.width + 1e-9 {
        return Err(format!("the width {} is above {}", spread.width(), rules.width));
    }
    let price = v["limit_price"].as_str().and_then(|p| p.parse::<f64>().ok()).ok_or("the limit_price is not readable text")?;
    let signed = if s.1 { -price } else { price };
    if !(signed > 0.0 && signed <= spread.width()) {
        return Err(format!("the limit_price {price} has the wrong sign or size (an opening credit is negative, a closing debit is positive)"));
    }
    // An opening credit of the full width has no possible loss: bad data.
    if s.1 && signed >= spread.width() {
        return Err("the credit is not below the width".into());
    }
    Ok(())
}

/// The text of the plan: the feed, the calendar days to the expiry, the credit, the largest loss and the broker quantity.
pub fn plan_line(p: &PlannedOrder, now: i64) -> String {
    let days = days_to_expiry(&p.spread.expiry, now).map_or("unknown".into(), |d| d.to_string());
    format!("plan: sell {} buy {}, quote feed {OPTION_FEED}, {days} calendar days to the expiry {}, limit credit {:.2} USD a share, largest loss {:.2} USD, broker quantity 0 (not sent)",
        p.spread.short_symbol, p.spread.long_symbol, p.spread.expiry, p.credit, p.largest_loss)
}

/// The text of the position. The quantities are those of the broker. `credit` is `None` when it is not known.
pub fn position_line(rules: &Rules, s: &PutSpread, short_qty: f64, long_qty: f64, credit: Option<f64>, now: i64) -> String {
    let days = days_to_expiry(&s.expiry, now).map_or("unknown".into(), |d| d.to_string());
    let (c, loss) = credit.map_or(("unknown".into(), "unknown".into()), |c| (format!("{c:.2} USD a share"), format!("{:.2} USD", (s.width() - c) * rules.usd())));
    format!("position: {} / {}, quote feed {OPTION_FEED}, {days} calendar days to the expiry {}, credit {c}, largest loss {loss}, broker quantity short {short_qty}, long {long_qty}",
        s.short_symbol, s.long_symbol, s.expiry)
}
