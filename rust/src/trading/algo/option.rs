//! Step B of the paper orders: one long SPY call. This file has the choice of the contract, the quote checks (control 6 c),
//! the expiry rules (control 6 d, 6 e) and the read of the option data. It has NO order code: the orders are in `paper/`.
//!
//! Rules of `docs/QUALITY-STANDARDS.md` section 8, control 6 (a to e), and the choices of the record A-158:
//! - The expiry is 7 to 45 calendar days after the order date; the run takes the expiry nearest to 21 days (a tie takes the earlier one).
//! - The strike is the listed strike nearest to the SPY quote (at the money; a tie takes the lower strike) whose debit times 100 is at most 5% of the
//!   sleeve capital and which passes the quote checks below. If none passes, there is no order.
//! - The quote must exist, not be crossed, not be older than 15 seconds; the spread is at most 10% of the mid; the open interest
//!   is at least 500. These are constants, not fitted.
//! - The data is the Alpaca indicative feed (`docs/DATA-SOURCES.md`). The snapshot has no open interest (read 2026-11-30); the contract
//!   list of the trading API has it (`open_interest`, the count of the day before). If neither has it, the order is refused.

use crate::market::alpaca::{ny_day, ChainItem, Client, ContractInfo};
use crate::trading::calendar::{busday_offset, iso, parse_iso};

/// The expiry window after the order date, in calendar days (control 6 d; a convention, not fitted).
pub const MIN_DAYS: i32 = 7;
pub const MAX_DAYS: i32 = 45;
/// The expiry that the run prefers (A-158).
pub const TARGET_DAYS: i32 = 21;
/// Control 6 c.
pub const MAX_QUOTE_AGE_SECS: i64 = 15;
pub const MAX_SPREAD_SHARE: f64 = 0.10;
pub const MIN_OPEN_INTEREST: f64 = 500.0;
/// Shares in one SPY contract.
pub const MULTIPLIER: i64 = 100;
/// Control 6 e: the ALERT line starts at the first loop of the last `ALERT_LAST_TRADING_DAYS` trading days before the expiry (the envelope has this
/// number and the code compares it). A person closes before 15:00 (one hour before an early close).
pub const ALERT_LAST_TRADING_DAYS: i64 = 2;
pub const CLOSE_BEFORE_SECS: i64 = 15 * 3600;
/// The strike range of the contract list of an entry: from `STRIKE_BELOW` USD below the SPY quote to `STRIKE_ABOVE_SHARE` above it (A-158). The list is
/// one request; the candidates are read in chunks of `QUOTE_CHUNK` snapshots, nearest first, and the search stops at the first chunk with a pass.
pub const STRIKE_BELOW: f64 = 2.0;
pub const STRIKE_ABOVE_SHARE: f64 = 0.15;
pub const QUOTE_CHUNK: usize = 20;
/// The feed of the option quotes (the free plan).
pub const OPTION_FEED: &str = "indicative";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    Stock,
    Option,
}

impl Instrument {
    pub fn parse(text: &str) -> Result<Instrument, String> {
        match text {
            "stock" => Ok(Instrument::Stock),
            "option" => Ok(Instrument::Option),
            other => Err(format!("--instrument {other}: use stock or option")),
        }
    }
}

/// A contract symbol in the OCC form: root, `YYMMDD`, `C` or `P`, and the strike times 1000 in 8 digits.
#[derive(Debug, Clone, PartialEq)]
pub struct Occ {
    pub underlying: String,
    pub expiry: String,
    pub call: bool,
    pub strike: f64,
}

pub fn parse_occ(s: &str) -> Option<Occ> {
    let b = s.as_bytes();
    if !(16..=21).contains(&b.len()) || !s.is_ascii() {
        return None;
    }
    let root = b.len() - 15;
    if !b[..root].iter().all(u8::is_ascii_uppercase) || !b[root..root + 6].iter().all(u8::is_ascii_digit) || !b[root + 7..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let call = match b[root + 6] {
        b'C' => true,
        b'P' => false,
        _ => return None,
    };
    let d = &s[root..root + 6];
    let expiry = format!("20{}-{}-{}", &d[0..2], &d[2..4], &d[4..6]);
    if parse_iso(&expiry).map(iso).as_deref() != Some(expiry.as_str()) {
        return None;
    }
    let strike = s[root + 7..].parse::<f64>().ok()? / 1000.0;
    Some(Occ { underlying: s[..root].to_string(), expiry, call, strike })
}

/// Is this a call of the underlying, in the OCC form?
pub fn is_call_of(symbol: &str, underlying: &str) -> bool {
    parse_occ(symbol).is_some_and(|o| o.call && o.underlying == underlying)
}

/// Is the symbol an option contract of the underlying (call or put)?
pub fn is_option_of(symbol: &str, underlying: &str) -> bool {
    parse_occ(symbol).is_some_and(|o| o.underlying == underlying)
}

/// The contracts of control 6 d and A-158, best first: the listed calls with the expiry nearest to `TARGET_DAYS` inside `MIN_DAYS..=MAX_DAYS`
/// after `today` (New York date), and, at that expiry, the strikes ordered by their distance to `spot` (a tie takes the lower strike). A contract
/// whose symbol, expiry or strike disagree is skipped. The caller takes the first strike that passes the checks of control 6 b and 6 c.
pub fn rank_contracts(today: &str, spot: f64, underlying: &str, list: &[ContractInfo]) -> Result<Vec<ContractInfo>, String> {
    let t = parse_iso(today).ok_or_else(|| format!("the order date '{today}' is not a date"))?;
    if !(spot.is_finite() && spot > 0.0) {
        return Err("the underlying quote is not valid: no strike can be chosen".into());
    }
    let days = |c: &ContractInfo| parse_iso(&c.expiry).map(|e| e - t);
    let ok: Vec<(&ContractInfo, i32)> = list
        .iter()
        .filter(|c| c.call && parse_occ(&c.symbol).is_some_and(|o| o.call && o.underlying == underlying && o.expiry == c.expiry && (o.strike - c.strike).abs() < 1e-6))
        .filter_map(|c| days(c).map(|d| (c, d)))
        .filter(|(_, d)| (MIN_DAYS..=MAX_DAYS).contains(d))
        .collect();
    let best = ok.iter().map(|(_, d)| *d).min_by_key(|d| ((d - TARGET_DAYS).abs(), *d)).ok_or_else(|| format!("no listed {underlying} call expires {MIN_DAYS} to {MAX_DAYS} calendar days after {today}"))?;
    let mut at: Vec<ContractInfo> = ok.iter().filter(|(_, d)| *d == best).map(|(c, _)| (*c).clone()).collect();
    at.sort_by(|a, b| (a.strike - spot).abs().total_cmp(&(b.strike - spot).abs()).then(a.strike.total_cmp(&b.strike)));
    Ok(at)
}

/// The first contract of `rank_contracts`: the strike nearest to the quote, with no test of the price.
pub fn choose_contract(today: &str, spot: f64, underlying: &str, list: &[ContractInfo]) -> Result<ContractInfo, String> {
    rank_contracts(today, spot, underlying, list)?.into_iter().next().ok_or_else(|| "no strike is listed at the chosen expiry".to_string())
}

/// The first and the last expiry date of the contract list, for the order date `today`.
pub fn expiry_window(today: &str) -> Result<(String, String), String> {
    let t = parse_iso(today).ok_or_else(|| format!("the order date '{today}' is not a date"))?;
    Ok((iso(t + MIN_DAYS), iso(t + MAX_DAYS)))
}

/// What the entry needs from the quote of the contract: the bid and the ask.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryQuote {
    pub bid: f64,
    pub ask: f64,
}

fn quote_problems(q: Option<&ChainItem>, now_secs: i64, need_ask: bool) -> (Vec<String>, Option<(f64, f64)>) {
    let mut no = vec![];
    let Some(q) = q else {
        return (vec!["the option quote is missing (no snapshot for the contract)".into()], None);
    };
    let (bid, ask) = (q.bid, q.ask);
    if bid.is_none() || (need_ask && ask.is_none()) {
        no.push(format!("the option quote is missing ({})", if bid.is_none() && ask.is_none() { "no bid and no ask" } else if bid.is_none() { "no bid" } else { "no ask" }));
    }
    if let (Some(b), Some(a)) = (bid, ask) {
        if b > a {
            no.push(format!("the option quote is crossed (bid {b:.2} is above ask {a:.2})"));
        }
    }
    match q.quote_t {
        None => no.push("the option quote has no time, so its age is not known".into()),
        Some(t) if now_secs - t > MAX_QUOTE_AGE_SECS => no.push(format!("the option quote is {} s old (the limit is {MAX_QUOTE_AGE_SECS} s)", now_secs - t)),
        Some(t) if t - now_secs > 5 => no.push("the option quote time is after the read time".into()),
        Some(_) => {}
    }
    let pair = bid.zip(ask);
    (no, pair)
}

/// Control 6 c for an order to open: the quote exists, is not crossed, is at most 15 s old; the spread is at most 10% of the mid; the open
/// interest is known and at least 500. Returns each refusal. `oi` is the open interest that the caller found (the snapshot or the contract list).
pub fn check_entry_quote(q: Option<&ChainItem>, oi: Option<f64>, now_secs: i64) -> Result<EntryQuote, Vec<String>> {
    let (mut no, pair) = quote_problems(q, now_secs, true);
    if let Some((b, a)) = pair {
        let mid = (a + b) / 2.0;
        if b <= a && !(mid > 0.0 && (a - b) <= MAX_SPREAD_SHARE * mid) {
            no.push(format!("the spread {:.2} is more than {:.0}% of the mid {mid:.2}", a - b, MAX_SPREAD_SHARE * 100.0));
        }
    }
    match oi {
        None => no.push("the open interest is not known (the snapshot has no such field and the contract list gave none): not invented, so the order is refused".into()),
        Some(x) if x < MIN_OPEN_INTEREST => no.push(format!("the open interest {x:.0} is below {MIN_OPEN_INTEREST:.0}")),
        Some(_) => {}
    }
    match (no.is_empty(), pair) {
        (true, Some((bid, ask))) => Ok(EntryQuote { bid, ask }),
        _ => Err(no),
    }
}

/// The quote for an order to close: a bid must exist, the quote must not be crossed or older than 15 s. The spread and the open interest are
/// not tested: they are tests of an entry (a close lowers the risk; the gate decides if they apply, see the open question in the report).
pub fn check_exit_quote(q: Option<&ChainItem>, now_secs: i64) -> Result<EntryQuote, Vec<String>> {
    let (no, _) = quote_problems(q, now_secs, false);
    match (no.is_empty(), q.and_then(|q| q.bid.zip(q.ask.or(q.bid)))) {
        (true, Some((bid, ask))) => Ok(EntryQuote { bid, ask }),
        _ => Err(no),
    }
}

/// A price in whole cents that is not above `x` (the limit price of a buy is at most the ask; a sell at the bid is not above the bid).
pub fn cents_down(x: f64) -> f64 {
    ((x * 100.0) + 1e-6).floor() / 100.0
}

/// A price in whole cents that is not below `x` (the limit price of a sell to close is at least the bid).
pub fn cents_up(x: f64) -> f64 {
    ((x * 100.0) - 1e-6).ceil() / 100.0
}

/// The mark of a long option for the daily stop (control 6 e): its bid, zero with no bid.
pub fn mark_bid(q: Option<&ChainItem>) -> f64 {
    q.and_then(|q| q.bid).filter(|b| b.is_finite() && *b > 0.0).unwrap_or(0.0)
}

/// One trading day of the market calendar: the date and the close in seconds after New York midnight (13:00 on an early close).
#[derive(Debug, Clone, PartialEq)]
pub struct TradingDay {
    pub date: String,
    pub close_secs: i64,
}

/// The days that the market is open, from `GET /v2/calendar` of the paper host (`date` and `close` of each entry; a holiday has no entry and an
/// early close has an earlier `close`). A reply that is empty, not a list, or has an entry that cannot be read is an error: the caller fails closed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketCalendar {
    days: Vec<TradingDay>,
}

impl MarketCalendar {
    pub fn parse(v: &serde_json::Value) -> Result<MarketCalendar, String> {
        let list = v.as_array().ok_or("the calendar reply is not a list")?;
        let mut days = vec![];
        for d in list {
            let date = d["date"].as_str().filter(|x| parse_iso(x).is_some_and(|n| iso(n) == *x)).ok_or("a calendar entry has no readable date")?;
            let close = d["close"].as_str().and_then(|c| c.split_once(':')).and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 3600 + m.get(..2)?.parse::<i64>().ok()? * 60)).filter(|c| (0..=86_400).contains(c)).ok_or("a calendar entry has no readable close")?;
            days.push(TradingDay { date: date.to_string(), close_secs: close });
        }
        if days.is_empty() {
            return Err("the calendar reply has no trading day".into());
        }
        days.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(MarketCalendar { days })
    }

    pub fn is_trading_day(&self, date: &str) -> bool {
        self.days.iter().any(|d| d.date == date)
    }

    /// The close of a trading day in seconds after New York midnight (13:00 on an early close), or `None` when the day is not in the calendar.
    pub fn close_of(&self, date: &str) -> Option<i64> {
        self.days.iter().find(|d| d.date == date).map(|d| d.close_secs)
    }

    /// The last trading day strictly before `date`.
    pub fn last_before(&self, date: &str) -> Option<&TradingDay> {
        self.days.iter().rev().find(|d| d.date.as_str() < date)
    }

    /// The first and the last date of the reply.
    pub fn span(&self) -> Option<(&str, &str)> {
        Some((self.days.first()?.date.as_str(), self.days.last()?.date.as_str()))
    }
}

/// The last trading day before the expiry by the weekday rule (Monday to Friday, no holiday). Only the fallback of the ALERT when the market
/// calendar could not be read; an entry never uses it.
pub fn last_weekday_before(expiry: &str) -> Option<String> {
    parse_iso(expiry).map(|e| iso(busday_offset(e, -1, false)))
}

/// Control 6 e: the time by which the call is closed on the last trading day before the expiry: 15:00 New York, or one hour before an early close.
pub fn close_deadline(close_secs: i64) -> i64 {
    CLOSE_BEFORE_SECS.min(close_secs - 3600)
}

/// The program close of 6 e (G5; decision of Quality and Risk, 2026-11-30; window made one trading day longer on 2026-12-02): from 30 minutes
/// before the deadline (14:30 on a normal day) on the trading day BEFORE the last trading day before the expiry (T-1), through the last trading
/// day (T) and the days after it, and at any time of the expiry day, the program sells the call to close with ONE working day order (a limit of at
/// least the bid, repriced at most every 5 minutes). Also after the deadline: the person's deadline (15:00) stays as the backstop. The window of
/// the session (no order from 15:55) and a stop or a kill still refuse it.
pub const PROGRAM_CLOSE_FROM_BEFORE_SECS: i64 = 30 * 60;

/// The calendar days that the close window starts before T when the calendar gives no trading day before T (fail closed: earlier is safe, a
/// close is never an opening order). Five days is before T-1 of any real calendar (a weekend and a holiday or two).
pub const CLOSE_WINDOW_FALLBACK_DAYS: i32 = 5;

/// The start of the close window of a call: `(New York date, seconds after New York midnight)`. It is the time 30 minutes before the deadline
/// of T-1, with T = the last trading day before the expiry and T-1 = the last trading day before T; each day has its own deadline (an early
/// close moves it). Fail closed: with no T in the calendar the window starts 7 days before the expiry (all day); with no T-1 it starts
/// `CLOSE_WINDOW_FALLBACK_DAYS` days before T (all day). The close window runs from this time to the expiry and after it.
pub fn close_window_from(expiry: &str, cal: &MarketCalendar) -> (String, i64) {
    let back = |date: &str, days: i32| parse_iso(date).map_or_else(|| date.to_string(), |d| iso(d - days));
    let Some(t) = cal.last_before(expiry) else { return (back(expiry, MIN_DAYS), 0) };
    match cal.last_before(&t.date) {
        Some(t1) => (t1.date.clone(), close_deadline(t1.close_secs) - PROGRAM_CLOSE_FROM_BEFORE_SECS),
        None => (back(&t.date, CLOSE_WINDOW_FALLBACK_DAYS), 0),
    }
}

/// Is it time for the program close of 6 e? `now_secs` is UTC; true from the start of the close window (`close_window_from`) on, and on the
/// expiry day (or after it).
pub fn program_close_due(expiry: &str, now_secs: i64, cal: &MarketCalendar) -> bool {
    let (day, tod) = ny_day(now_secs);
    if day.as_str() >= expiry {
        return true;
    }
    let (from_day, from_tod) = close_window_from(expiry, cal);
    day > from_day || (day == from_day && tod >= from_tod)
}

/// Was the close window of a call open at the end of the New York date `date`? True when `date` is the day of T-1 or later (the window opens at
/// 14:30 of T-1, so at the end of that day it was open). The report uses it.
pub fn close_window_open_at_end_of(expiry: &str, date: &str, cal: &MarketCalendar) -> bool {
    date >= expiry || date >= close_window_from(expiry, cal).0.as_str()
}

/// Control 6 e: the ALERT line while a position is open. The person closes before `CLOSE_BEFORE_SECS` (or before the close of an early-close day)
/// on the last trading day before the expiry. The line starts at the first loop of the last `ALERT_LAST_TRADING_DAYS` trading days before the
/// expiry, whatever the time (and goes on after them). `cal` is the market calendar; with
/// `None` (not read) the line starts 6 calendar days before the expiry, which covers a holiday and a weekend (fail closed).
pub fn alert_line(symbol: &str, expiry: &str, now_secs: i64, cal: Option<&MarketCalendar>) -> Option<String> {
    let (day, tod) = ny_day(now_secs);
    let (last, deadline, due) = match cal {
        // A calendar with no trading day before the expiry (it starts too late): the ALERT is due (fail closed), with the weekday rule for the text.
        Some(c) if c.last_before(expiry).is_none() => (last_weekday_before(expiry)?, CLOSE_BEFORE_SECS, true),
        Some(c) => {
            let d1 = c.last_before(expiry)?;
            // The first of the last N trading days (none before it in the calendar means that the day is inside them).
            let mut first = d1;
            for _ in 1..ALERT_LAST_TRADING_DAYS {
                match c.last_before(&first.date) {
                    Some(p) => first = p,
                    None => break,
                }
            }
            let due = day.as_str() >= first.date.as_str();
            (d1.date.clone(), close_deadline(d1.close_secs), due)
        }
        None => {
            let last = last_weekday_before(expiry)?;
            let from = iso(parse_iso(expiry)? - 6);
            (last, CLOSE_BEFORE_SECS, day.as_str() >= from.as_str())
        }
    };
    if !due {
        return None;
    }
    let past = day.as_str() > last.as_str() || (day == last && tod >= deadline);
    let at = format!("{:02}:{:02}", deadline / 3600, deadline % 3600 / 60);
    let when = if past { format!("THE TIME IS PAST: the person closes before {at} New York on {last}") } else { format!("a person closes it before {at} New York on {last}") };
    let note = if cal.is_none() { " (the market calendar was not read: weekday rule, early)" } else { "" };
    Some(format!("ALERT: the option position {symbol} expires on {expiry}; {last} is its last trading day before the expiry; {when}; the program never exercises{note}"))
}

/// The reads of the option data. The real one is `AlpacaOptionFeed`; a test gives a fixture.
pub trait OptionFeed {
    /// The listed contracts of the underlying (calls and puts) with an expiry in `from..=to` and a strike in a range.
    fn contracts(&mut self, underlying: &str, from: &str, to: &str, strike_min: f64, strike_max: f64) -> Result<Vec<ContractInfo>, String>;
    /// The snapshots of named contracts.
    fn quotes(&mut self, symbols: &[String]) -> Result<Vec<ChainItem>, String>;
}

/// The Alpaca data client (the data keys). It reads only.
pub struct AlpacaOptionFeed {
    client: Client,
}

impl AlpacaOptionFeed {
    pub fn new(client: Client) -> AlpacaOptionFeed {
        AlpacaOptionFeed { client }
    }
}

impl OptionFeed for AlpacaOptionFeed {
    fn contracts(&mut self, underlying: &str, from: &str, to: &str, strike_min: f64, strike_max: f64) -> Result<Vec<ContractInfo>, String> {
        self.client.contracts(underlying, "active", from, to, strike_min, strike_max).map_err(|e| format!("the contract list: {e}"))
    }
    fn quotes(&mut self, symbols: &[String]) -> Result<Vec<ChainItem>, String> {
        self.client.option_snapshots(symbols, OPTION_FEED).map_err(|e| format!("the option snapshots: {e}"))
    }
}

#[cfg(test)]
#[path = "option_tests.rs"]
mod tests;
