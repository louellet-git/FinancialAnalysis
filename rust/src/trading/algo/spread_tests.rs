//! Tests of the decision logic of control 6f. All prices, strikes and quantities are invented round numbers, not market data.

use super::option::{parse_occ, MarketCalendar};
use super::spread::*;
use super::Input;
use crate::market::alpaca::{parse_rfc3339, ChainItem, ContractInfo};
use crate::trading::insurer::{model_credit_error, MarketDay, Spread};
use crate::trading::calendar::parse_iso;
use serde_json::{json, Value};

const SHORT: &str = "SPY261218P00485000";
const LONG: &str = "SPY261218P00480000";

/// A New York time in winter (UTC-5).
fn ny(date: &str, hm: &str) -> i64 {
    parse_rfc3339(&format!("{date}T{hm}:00-05:00")).unwrap()
}

/// November and December 2026 by the NYSE rule: Thanksgiving 11-26, early close 11-27 and 12-24, holiday 12-25.
fn cal_without(skip: &[&str]) -> MarketCalendar {
    let mut days = vec![];
    for (m, n) in [(11, 30), (12, 31)] {
        for d in 1..=n {
            let date = format!("2026-{m}-{d:02}");
            let wd = crate::trading::calendar::weekday(parse_iso(&date).unwrap());
            if wd >= 5 || date == "2026-11-26" || date == "2026-12-25" || skip.contains(&date.as_str()) {
                continue;
            }
            let close = if date == "2026-11-27" || date == "2026-12-24" { "13:00" } else { "16:00" };
            days.push(json!({"date": date, "close": close}));
        }
    }
    MarketCalendar::parse(&Value::Array(days)).unwrap()
}

fn cal() -> MarketCalendar {
    cal_without(&[])
}

fn spy(price: f64, now: i64) -> Input {
    Input { quote_ms: now * 1000, read_ms: now * 1000, symbol: "SPY".into(), bid: price, ask: price + 0.02, kind: "quote".into() }
}

fn put(symbol: &str, oi: Option<f64>) -> ContractInfo {
    let o = parse_occ(symbol).unwrap();
    ContractInfo { symbol: symbol.into(), expiry: o.expiry, call: o.call, strike: o.strike, open_interest: oi }
}

fn q(symbol: &str, bid: f64, ask: f64, t: i64) -> ChainItem {
    ChainItem { symbol: symbol.into(), bid: Some(bid), ask: Some(ask), quote_t: Some(t), ..Default::default() }
}

/// Monday 2026-11-16 10:00. SPY bid 500: short strike 485 = floor(500 x 0.97), long 480. 35 days later is Monday 12-21: the
/// Friday nearest to it is 12-18, 32 days out. Short 2.00 / 2.10, long 1.00 / 1.05: natural 0.95, mid 2.05 - 1.025 = 1.025.
struct Entry {
    now: i64,
    cal: MarketCalendar,
    spy: Option<Input>,
    contracts: Vec<ContractInfo>,
    quotes: Vec<ChainItem>,
    vol: f64,
    rate: f64,
    cash: Option<f64>,
    level: Option<i64>,
    capital: Option<f64>,
    state: BrokerState,
    last: Option<String>,
    end: String,
    stop: Option<String>,
    kill: bool,
}

fn entry_at(date: &str, hm: &str) -> Entry {
    let now = ny(date, hm);
    Entry {
        now,
        cal: cal(),
        spy: Some(spy(500.0, now)),
        contracts: vec![put(SHORT, Some(1000.0)), put(LONG, Some(1000.0))],
        quotes: vec![q(SHORT, 2.00, 2.10, now), q(LONG, 1.00, 1.05, now)],
        vol: 0.20,
        rate: 0.04,
        cash: Some(100_000.0),
        level: Some(3),
        capital: Some(100_000.0),
        state: BrokerState::None,
        last: None,
        end: "2027-01-29".into(),
        stop: None,
        kill: false,
    }
}

fn base() -> Entry {
    entry_at("2026-11-16", "10:00")
}

/// The rules of today with no model-error test, so that the fixed quotes do not depend on the pricer.
fn rules() -> Rules {
    Rules { model_error_vol: 0.0, ..Rules::today() }
}

impl Entry {
    fn run(&self, r: &Rules) -> Result<PlannedOrder, Vec<String>> {
        decide_entry(r, &EntryInput { now: self.now, calendar: &self.cal, spy: self.spy.as_ref(), contracts: &self.contracts, quotes: &self.quotes, vol: self.vol, rate: self.rate, cash: self.cash, option_level: self.level, capital: self.capital, state: &self.state, last_entry: self.last.as_deref(), task_end: &self.end, stop: self.stop.as_deref(), kill: self.kill })
    }
}

fn refused(e: &Entry, r: &Rules, word: &str) {
    let no = e.run(r).expect_err(word).join("; ");
    assert!(no.contains(word), "{word}: {no}");
}

fn ok(e: &Entry) -> PlannedOrder {
    e.run(&rules()).unwrap()
}

#[test]
fn the_values_of_today() {
    let r = Rules::today();
    assert_eq!((r.short_below, r.width, r.min_days, r.max_days, r.target_days, r.contracts), (0.03, 5.0, 7, 45, 35, 1));
    assert_eq!((r.extrinsic_floor, r.close_distance, r.time_close_secs, r.capital_widths, r.max_loss_share), (0.10, Some(0.01), 43_200, 50.0, 0.05));
    assert_eq!((r.credit_error_multiple, r.model_error_vol, r.min_option_level, r.limit_at), (3.0, 0.0235, 3, LimitAt::Natural));
}

#[test]
fn the_planned_order_by_hand() {
    let p = ok(&base());
    assert_eq!((p.spread.short_symbol.as_str(), p.spread.long_symbol.as_str(), p.spread.expiry.as_str()), (SHORT, LONG, "2026-12-18"));
    assert_eq!((p.spread.short_strike, p.spread.long_strike, p.credit), (485.0, 480.0, 0.95));
    assert!((p.largest_loss - 405.0).abs() < 1e-9, "(5 - 0.95) x 100");
    assert_eq!(p.assignment_cash, 48_500.0);
    let mid = base().run(&Rules { limit_at: LimitAt::Mid, ..rules() }).unwrap();
    assert_eq!(mid.credit, 1.02, "the mid 1.025 goes down to whole cents");
}

#[test]
fn each_refusal_on_both_sides_of_its_limit() {
    let r = rules();
    let with = |f: &dyn Fn(&mut Entry)| {
        let mut e = base();
        f(&mut e);
        e
    };
    refused(&with(&|e| e.kill = true), &r, "kill");
    refused(&with(&|e| e.stop = Some("daily loss".into())), &r, "control 4");
    refused(&with(&|e| e.state = BrokerState::Open(spread())), &r, "a spread is open");
    refused(&with(&|e| e.state = BrokerState::Working { opening: true, spread: None }), &r, "still open");
    refused(&with(&|e| e.state = BrokerState::OneLeg("one leg".into())), &r, "one leg");
    refused(&with(&|e| e.state = BrokerState::Foreign("not ours".into())), &r, "not ours");

    ok(&with(&|e| e.level = Some(3)));
    refused(&with(&|e| e.level = Some(2)), &r, "level 2");
    refused(&with(&|e| e.level = None), &r, "option level");

    ok(&with(&|e| e.cash = Some(48_500.0)));
    refused(&with(&|e| e.cash = Some(48_499.99)), &r, "assignment");
    refused(&with(&|e| e.cash = None), &r, "cash of the account is not known");
    refused(&with(&|e| e.cash = Some(f64::NAN)), &r, "cash of the account is not known");

    ok(&with(&|e| e.capital = Some(25_000.0)));
    refused(&with(&|e| e.capital = Some(24_999.99)), &r, "below the minimum 25000.00");
    refused(&with(&|e| e.capital = None), &r, "capital is not known");
    refused(&with(&|e| e.capital = Some(f64::NAN)), &r, "capital is not known");
    // The loss 405 is 5% of 8100.
    let text = |c: f64| with(&|e| e.capital = Some(c)).run(&r).unwrap_err().join("; ");
    assert!(!text(8100.0).contains("largest loss") && text(8099.0).contains("largest loss 405.00"));

    // The end date: the expiry is 12-18.
    ok(&with(&|e| e.end = "2026-12-18".into()));
    refused(&with(&|e| e.end = "2026-12-17".into()), &r, "after the end date");
    refused(&with(&|e| e.end = "soon".into()), &r, "not a date");

    // One new spread in a calendar week: Sunday 11-15 is in the week before.
    ok(&with(&|e| e.last = Some("2026-11-15".into())));
    refused(&with(&|e| e.last = Some("2026-11-16".into())), &r, "calendar week");
    refused(&with(&|e| e.last = Some("x".into())), &r, "last entry");

    // The SPY quote: 15 s is fresh, 16 s is not.
    ok(&with(&|e| e.spy = Some(spy(500.0, e.now - 15))));
    refused(&with(&|e| e.spy = Some(spy(500.0, e.now - 16))), &r, "SPY quote");
    refused(&with(&|e| e.spy = Some(spy(f64::NAN, e.now))), &r, "SPY quote");
    refused(&with(&|e| e.spy = None), &r, "SPY quote");

    // No strike search: a missing listed strike is a refusal.
    refused(&with(&|e| e.contracts.truncate(1)), &r, "strike 480");
    refused(&with(&|e| e.contracts[0].call = true), &r, "strike 485");

    // The legs (6c).
    refused(&with(&|e| e.quotes[0] = q(SHORT, 2.00, 2.10, e.now - 16)), &r, "short leg: the option quote is 16 s old");
    ok(&with(&|e| e.quotes[0] = q(SHORT, 2.00, 2.10, e.now - 15)));
    refused(&with(&|e| e.quotes[1] = q(LONG, 1.05, 1.00, e.now)), &r, "long leg: the option quote is crossed");
    refused(&with(&|e| e.quotes.truncate(1)), &r, "long leg: the option quote is missing");
    refused(&with(&|e| e.quotes[1].bid = Some(f64::NAN)), &r, "long leg: the option quote is missing");
    refused(&with(&|e| e.quotes[0].ask = Some(f64::NAN)), &r, "short leg: the option quote is missing");
    refused(&with(&|e| e.quotes[1] = q(LONG, 0.80, 1.00, e.now)), &r, "long leg: the spread");
    ok(&with(&|e| e.contracts[1].open_interest = Some(500.0)));
    refused(&with(&|e| e.contracts[1].open_interest = Some(499.0)), &r, "long leg: the open interest 499");
    refused(&with(&|e| e.contracts[1].open_interest = None), &r, "open interest is not known");

    // The credit: short bid less long ask.
    assert_eq!(ok(&with(&|e| e.quotes[0] = q(SHORT, 1.06, 1.10, e.now))).credit, 0.01);
    refused(&with(&|e| e.quotes[0] = q(SHORT, 1.05, 1.10, e.now)), &r, "credit 0.00 is not positive");
    refused(&with(&|e| e.quotes[0] = q(SHORT, 6.10, 6.20, e.now)), &r, "not below the width");
    // No whole cent from the natural price 1.005 to the mid 1.005.
    refused(&with(&|e| (e.quotes[0], e.quotes[1]) = (q(SHORT, 2.005, 2.005, e.now), q(LONG, 1.00, 1.00, e.now))), &r, "no limit in whole cents");
    // At the mid a negative natural price is no credit of the rules either: it is below 3 x the error (here 0).
    let mid = Rules { limit_at: LimitAt::Mid, ..rules() };
    refused(&with(&|e| e.quotes[0] = q(SHORT, 1.04, 1.10, e.now)), &mid, "natural credit -0.01");
}

#[test]
fn the_full_list_of_refusals_is_given() {
    let mut e = base();
    (e.level, e.cash, e.kill) = (Some(1), Some(1.0), true);
    e.quotes[0] = q(SHORT, 2.00, 2.10, e.now - 60);
    e.contracts[1].open_interest = Some(1.0);
    let no = e.run(&rules()).unwrap_err();
    assert_eq!(no.len(), 4, "kill, level, two legs (the credit needs the legs): {no:?}");
    e.quotes[0] = q(SHORT, 2.00, 2.10, e.now);
    e.contracts[1].open_interest = Some(1000.0);
    assert_eq!(e.run(&rules()).unwrap_err().len(), 3, "kill, level, cash");
}

#[test]
fn the_credit_is_at_least_three_times_the_model_error() {
    let day = MarketDay { date: parse_iso("2026-11-16").unwrap(), spot: 500.0, vol: 0.20, rate: 0.04 };
    let s = Spread { expiry: parse_iso("2026-12-18").unwrap(), short: 485.0, long: 480.0 };
    let error = model_credit_error(&day, 500.0, &s, 0.0235);
    assert!(error > 0.0);
    let at = |share: f64| Rules { credit_error_multiple: 0.95 / error * share, ..Rules::today() };
    assert!(base().run(&at(0.999)).is_ok());
    refused(&base(), &at(1.001), "model error");
    for (vol, rate) in [(f64::NAN, 0.04), (0.0, 0.04), (0.20, f64::NAN)] {
        let mut e = base();
        (e.vol, e.rate) = (vol, rate);
        refused(&e, &Rules::today(), "model error is not known");
    }
}

#[test]
fn friday_holiday_and_the_window() {
    let r = rules();
    // Thursday 11-19 is permitted, Friday 11-20 is not. (The fixture lists the 12-18 expiry, which only some dates choose.)
    let day_text = |date: &str| entry_at(date, "10:00").run(&r).err().unwrap_or_default().join("; ");
    let day_ok = |date: &str| !day_text(date).contains("Friday") && !day_text(date).contains("market holiday");
    assert!(entry_at("2026-11-12", "10:00").run(&r).is_ok() && day_ok("2026-11-19"));
    refused(&entry_at("2026-11-20", "10:00"), &r, "Friday");
    // Wednesday 11-25 is before Thanksgiving; Tuesday 11-24 is not.
    assert!(day_ok("2026-11-24"));
    refused(&entry_at("2026-11-25", "10:00"), &r, "market holiday");
    // A closure that only the broker calendar knows.
    let mut e = base();
    e.cal = cal_without(&["2026-11-17"]);
    refused(&e, &r, "market holiday");
    e.cal = cal_without(&["2026-11-16"]);
    refused(&e, &r, "not a trading day");
    e.cal = cal_without(&["2026-12-18"]);
    refused(&e, &r, "the expiry 2026-12-18 is not a trading day");
    for (date, hm, good) in [("2026-11-16", "09:34", false), ("2026-11-16", "09:35", true), ("2026-11-16", "15:44", true), ("2026-11-16", "15:45", false)] {
        assert_eq!(entry_at(date, hm).run(&r).is_ok(), good, "{hm}");
    }
    // The expiry of the fixture is 32 days out: both limits, on both sides.
    for (min, max, good) in [(32, 45, true), (33, 45, false), (7, 32, true), (7, 31, false)] {
        let text = base().run(&Rules { min_days: min, max_days: max, ..rules() }).err().unwrap_or_default().join("; ");
        assert_eq!(!text.contains("days out"), good, "{min} {max}: {text}");
    }
}

#[test]
fn a_grid_has_no_bad_planned_order() {
    let r = Rules::today();
    let (mut planned, mut refusals) = (0, 0);
    for short_bid in [0.02, 0.50, 1.00, 1.60, 2.00, 4.90, 5.00, 7.00] {
        for long_ask in [0.01, 0.40, 1.00, 1.05, 2.00] {
            for gap in [0.0, 0.02, 0.08, 0.30] {
                for capital in [1_000.0, 8_000.0, 25_000.0, 1_000_000.0] {
                    for limit_at in [LimitAt::Natural, LimitAt::Mid] {
                        let mut e = base();
                        e.capital = Some(capital);
                        e.quotes = vec![q(SHORT, short_bid, short_bid * (1.0 + gap), e.now), q(LONG, long_ask / (1.0 + gap), long_ask, e.now)];
                        let rules = Rules { limit_at, ..r.clone() };
                        let Ok(p) = e.run(&rules) else {
                            refusals += 1;
                            continue;
                        };
                        planned += 1;
                        let (s, l) = (&e.quotes[0], &e.quotes[1]);
                        let natural = s.bid.unwrap() - l.ask.unwrap();
                        let mid = (s.bid.unwrap() + s.ask.unwrap() - l.bid.unwrap() - l.ask.unwrap()) / 2.0;
                        assert!(p.largest_loss <= 0.05 * capital && p.largest_loss > 0.0 && p.credit > 0.0, "{p:?}");
                        assert!(p.credit >= natural - 1e-6 && p.credit <= mid + 1e-6, "{p:?} {natural} {mid}");
                        verify_body(&rules, &open_body(&rules, &p, "id")).unwrap();
                    }
                }
            }
        }
    }
    assert!(planned > 50 && refusals > 50, "{planned} {refusals}");
}

fn spread() -> PutSpread {
    PutSpread::from_symbols(SHORT, LONG).unwrap()
}

#[test]
fn the_mark() {
    let now = ny("2026-11-16", "10:00");
    let (r, s) = (rules(), spread());
    let m = |a: Option<ChainItem>, b: Option<ChainItem>| mark(&r, now, &s, a.as_ref(), b.as_ref());
    let (short, long) = (q(SHORT, 2.00, 2.10, now), q(LONG, 1.00, 1.05, now));
    let good = m(Some(short.clone()), Some(long.clone()));
    assert!((good.usd - 110.0).abs() < 1e-9 && good.source == MarkSource::Quotes, "(2.10 - 1.00) x 100");
    let width = Mark { usd: 500.0, source: MarkSource::Width };
    for (a, b) in [
        (None, Some(long.clone())),
        (Some(short.clone()), None),
        (Some(q(SHORT, 2.20, 2.10, now)), Some(long.clone())),
        (Some(short.clone()), Some(q(LONG, 1.00, 1.05, now - 16))),
        (Some(ChainItem { ask: None, ..short.clone() }), Some(long.clone())),
        (Some(short.clone()), Some(ChainItem { bid: None, ..long.clone() })),
    ] {
        assert_eq!(m(a, b), width);
    }
    assert_eq!(m(Some(q(SHORT, 0.01, 0.02, now)), Some(q(LONG, 0.05, 0.06, now))).usd, 0.0, "not below zero");
}

/// Friday 2026-12-18 expiry: T is Thursday 12-17. SPY 500, short 485: distance limit 490 (at 490 or below... 485 + 1% of SPY).
struct Exit {
    now: i64,
    cal: MarketCalendar,
    spy: Option<Input>,
    quotes: Vec<ChainItem>,
    stop: Option<&'static str>,
    kill: bool,
    state: BrokerState,
    cash: Option<f64>,
    stale_before: u32,
    sent: Option<(i64, f64)>,
}

fn exit_at(date: &str, hm: &str, price: f64) -> Exit {
    let now = ny(date, hm);
    Exit { now, cal: cal(), spy: Some(spy(price, now)), quotes: vec![q(SHORT, 2.00, 2.10, now), q(LONG, 1.00, 1.05, now)], stop: None, kill: false, state: BrokerState::Open(spread()), cash: Some(50_000.0), stale_before: 0, sent: None }
}

fn calm() -> Exit {
    exit_at("2026-11-16", "10:00", 500.0)
}

impl Exit {
    fn run(&self) -> ExitDecision {
        self.with(&Rules::today())
    }
    fn with(&self, r: &Rules) -> ExitDecision {
        decide_exit(r, &ExitInput { now: self.now, calendar: &self.cal, spy: self.spy.as_ref(), quotes: &self.quotes, loss_stop: self.stop, kill: self.kill, state: &self.state, cash: self.cash, stale_before: self.stale_before, sent: self.sent })
    }
}

#[test]
fn no_trigger_no_order() {
    assert_eq!(calm().run(), ExitDecision::default());
    let mut e = calm();
    e.state = BrokerState::None;
    e.stop = Some("loss");
    assert_eq!(e.run(), ExitDecision::default());
}

#[test]
fn the_time_close_and_the_deadline() {
    let at = |date: &str, hm: &str| exit_at(date, hm, 500.0).run();
    assert_eq!(at("2026-12-16", "15:00").reason, None, "the day before T");
    assert_eq!(at("2026-12-17", "11:59").reason, None);
    let d = at("2026-12-17", "12:00");
    assert_eq!((d.reason, d.order.clone()), (Some(ExitReason::Time), Some((spread(), 1.10))));
    assert!(d.alerts.iter().any(|a| a.starts_with("ALERT")) && d.cancel.is_none());
    assert!(at("2026-12-17", "14:59").order.is_some());
    let mut late = exit_at("2026-12-17", "15:00", 500.0);
    let d = late.run();
    assert!(d.order.is_none() && d.cancel.is_none() && d.alerts.iter().any(|a| a.contains("is past")), "{d:?}");
    late.state = BrokerState::Working { opening: false, spread: Some(spread()) };
    assert!(late.run().cancel.is_some(), "the open closing order is cancelled");
    for (date, hm) in [("2026-12-17", "15:30"), ("2026-12-18", "10:00"), ("2026-12-21", "10:00")] {
        let d = at(date, hm);
        assert!(d.order.is_none() && d.alerts.iter().any(|a| a.contains("is past")), "{date} {hm}");
    }
}

#[test]
fn an_early_close_day_keeps_the_start_and_moves_the_deadline() {
    // T is Friday 11-27 (close 13:00) for an expiry on Monday 11-30: start 12:00, deadline 12:55.
    let s = PutSpread::from_symbols("SPY261130P00485000", "SPY261130P00480000").unwrap();
    let at = |date: &str, hm: &str| {
        let mut e = exit_at(date, hm, 500.0);
        e.quotes = vec![q(&s.short_symbol, 2.00, 2.10, e.now), q(&s.long_symbol, 1.00, 1.05, e.now)];
        e.state = BrokerState::Open(s.clone());
        e.run()
    };
    assert_eq!(at("2026-11-25", "12:00").reason, None);
    assert_eq!(at("2026-11-27", "11:59").reason, None);
    assert!(at("2026-11-27", "12:00").order.is_some() && at("2026-11-27", "12:54").order.is_some());
    let d = at("2026-11-27", "12:55");
    assert!(d.order.is_none() && d.alerts.iter().any(|a| a.contains("is past")), "{d:?}");
}

#[test]
fn a_calendar_that_does_not_reach_the_expiry_closes_early() {
    let mut e = calm();
    e.cal = MarketCalendar::parse(&json!([{"date": "2026-11-13", "close": "16:00"}, {"date": "2026-11-16", "close": "16:00"}])).unwrap();
    let d = e.run();
    assert_eq!((d.reason, d.order.is_some()), (Some(ExitReason::Time), true), "the weekday rule gives T = 17 December: the deadline is not past");
}

#[test]
fn distance_extrinsic_and_loss_stop() {
    // 485 + 1% of 490.0 = 489.9; 485 + 1% of 489.89 = 489.8989.
    assert_eq!(exit_at("2026-11-16", "10:00", 490.0).run().reason, None);
    let d = exit_at("2026-11-16", "10:00", 489.89).run();
    assert_eq!((d.reason, d.order), (Some(ExitReason::Distance), Some((spread(), 1.10))));
    let off = Rules { close_distance: None, ..Rules::today() };
    assert_eq!(exit_at("2026-11-16", "10:00", 489.89).with(&off).reason, None);

    // In the money at 483: intrinsic 2.00. Mid 2.11 gives 0.11; mid 2.09 gives 0.09.
    let itm = |bid: f64, ask: f64| {
        let mut e = exit_at("2026-11-16", "10:00", 483.0);
        e.quotes[0] = q(SHORT, bid, ask, e.now);
        e.with(&off).reason
    };
    assert_eq!(itm(2.10, 2.12), None);
    assert_eq!(itm(2.08, 2.10), Some(ExitReason::Extrinsic));
    // Not in the money: a mid below the floor does not meet the trigger.
    let mut e = exit_at("2026-11-16", "10:00", 485.0);
    e.quotes[0] = q(SHORT, 0.01, 0.03, e.now);
    assert_eq!(e.with(&off).reason, None);

    // A stale or missing SPY price meets the trigger, in the second loop in a row.
    let mut e = calm();
    for bad in [None, Some(spy(500.0, e.now - 16))] {
        (e.spy, e.stale_before) = (bad, 0);
        let d = e.run();
        assert_eq!((d.reason, d.stale), (None, true));
        e.stale_before = STALE_LOOPS - 1;
        let d = e.run();
        assert_eq!((d.reason, d.order.is_some(), d.stale), (Some(ExitReason::Extrinsic), true, true));
    }
    // A stale put quote: only while SPY is below the short strike.
    let stale = |price: f64, before: u32| {
        let mut e = exit_at("2026-11-16", "10:00", price);
        e.quotes[0] = q(SHORT, 2.00, 2.10, e.now - 16);
        e.stale_before = before;
        e.with(&off)
    };
    assert_eq!((stale(485.0, 5).reason, stale(485.0, 5).stale), (None, false));
    assert_eq!((stale(484.9, 0).reason, stale(484.9, 0).stale), (None, true));
    let d = stale(484.9, 1);
    assert_eq!((d.reason, d.order.is_none()), (Some(ExitReason::Extrinsic), true));
    assert!(d.alerts.iter().any(|a| a.contains("no closing price")));
    assert!(!calm().run().stale);
    // A stale long quote alone is no trigger.
    let mut e = calm();
    e.quotes.truncate(1);
    assert_eq!(e.run().reason, None);

    let mut e = calm();
    e.stop = Some("daily loss");
    let d = e.run();
    assert_eq!((d.reason, d.order), (Some(ExitReason::LossStop), Some((spread(), 1.10))));
}

#[test]
fn the_order_of_the_tests() {
    let mut e = exit_at("2026-12-17", "12:00", 483.0);
    e.spy = Some(spy(483.0, e.now));
    e.quotes[0] = q(SHORT, 1.99, 2.01, e.now);
    e.stop = Some("loss");
    assert_eq!(e.run().reason, Some(ExitReason::Time));
    e.now = ny("2026-12-16", "12:00");
    e.spy = Some(spy(483.0, e.now));
    e.quotes[0] = q(SHORT, 1.99, 2.01, e.now);
    assert_eq!(e.run().reason, Some(ExitReason::Distance));
    assert_eq!(e.with(&Rules { close_distance: None, ..Rules::today() }).reason, Some(ExitReason::Extrinsic));
    e.quotes[0] = q(SHORT, 3.00, 3.02, e.now);
    assert_eq!(e.with(&Rules { close_distance: None, ..Rules::today() }).reason, Some(ExitReason::LossStop));
}

#[test]
fn the_closing_order_limit_window_kill_and_states() {
    let stop = |hm: &str| {
        let mut e = exit_at("2026-11-16", hm, 500.0);
        e.stop = Some("loss");
        e
    };
    for (hm, good) in [("09:34", false), ("09:35", true), ("15:54", true), ("15:55", false)] {
        assert_eq!(stop(hm).run().order.is_some(), good, "{hm}");
    }
    // Never above the width; no order with a price of zero or less.
    let mut e = stop("10:00");
    e.quotes[0] = q(SHORT, 6.80, 7.00, e.now);
    assert_eq!(e.run().order.unwrap().1, 5.0);
    e.quotes[0] = q(SHORT, 0.90, 1.00, e.now);
    assert!(e.run().order.is_none());

    let mut e = stop("10:00");
    e.kill = true;
    let d = e.run();
    assert!(d.order.is_none() && d.cancel.is_none() && d.alerts.iter().any(|a| a.contains("kill")));
    e.state = BrokerState::Working { opening: false, spread: Some(spread()) };
    assert!(e.run().cancel.is_some() && e.run().order.is_none());

    let mut e = stop("10:00");
    e.state = BrokerState::Working { opening: false, spread: Some(spread()) };
    let d = e.run();
    assert!(d.order.is_none() && d.cancel.is_none(), "one closing order only");
    e.state = BrokerState::Working { opening: true, spread: Some(spread()) };
    assert!(e.run().cancel.is_some() && e.run().order.is_none());
    e.state = BrokerState::Working { opening: true, spread: None };
    assert!(e.run().cancel.is_some() && e.run().order.is_none());
    e.stop = None;
    assert!(e.run().cancel.is_none());

    for state in [BrokerState::OneLeg("x".into()), BrokerState::Foreign("x".into())] {
        let mut e = exit_at("2026-12-17", "12:00", 400.0);
        (e.state, e.stop) = (state, Some("loss"));
        let d = e.run();
        assert!(d.order.is_none() && d.cancel.is_some() && d.alerts[0].contains("STOP"), "{d:?}");
    }
}

fn reply(status: &str, opening: bool, filled: (&str, &str)) -> Value {
    let (a, b) = if opening { (("sell", "sell_to_open"), ("buy", "buy_to_open")) } else { (("buy", "buy_to_close"), ("sell", "sell_to_close")) };
    json!({"id": "o1", "client_order_id": "ours", "status": status, "order_class": "mleg", "qty": "1", "legs": [
        {"symbol": SHORT, "side": a.0, "position_intent": a.1, "filled_qty": filled.0},
        {"symbol": LONG, "side": b.0, "position_intent": b.1, "filled_qty": filled.1}]})
}

#[test]
fn the_reply_parser_fails_on_a_missing_or_unclear_field() {
    let good = parse_order_reply(&reply("new", true, ("0", "0"))).unwrap();
    assert!(good.working && good.opening && good.short_symbol == SHORT && good.long_symbol == LONG);
    let close = parse_order_reply(&reply("filled", false, ("1", "1"))).unwrap();
    assert!(!close.working && !close.opening && close.short_symbol == SHORT);
    for key in ["id", "client_order_id", "status", "order_class", "qty", "legs"] {
        let mut v = reply("new", true, ("0", "0"));
        v.as_object_mut().unwrap().remove(key);
        assert!(parse_order_reply(&v).is_err(), "{key}");
    }
    for key in ["symbol", "side", "position_intent", "filled_qty"] {
        for leg in 0..2 {
            let mut v = reply("new", true, ("0", "0"));
            v["legs"][leg].as_object_mut().unwrap().remove(key);
            assert!(parse_order_reply(&v).is_err(), "{key}");
        }
    }
    let bad = |f: &dyn Fn(&mut Value)| {
        let mut v = reply("new", true, ("0", "0"));
        f(&mut v);
        assert!(parse_order_reply(&v).is_err(), "{v}");
    };
    bad(&|v| v["status"] = json!("odd"));
    bad(&|v| v["order_class"] = json!("simple"));
    bad(&|v| v["legs"][0]["side"] = json!("buy"));
    bad(&|v| v["legs"][1] = v["legs"][0].clone());
    bad(&|v| v["legs"][1]["position_intent"] = json!("sell_to_close"));
    assert!(parse_order_reply(&reply("filled", true, ("0", "0"))).is_err());
    assert_eq!(parse_positions_list(&json!([{"symbol": SHORT, "qty": "-1"}])).unwrap(), vec![(SHORT.to_string(), -1.0)]);
    assert!(parse_positions_list(&json!([{"symbol": SHORT}])).is_err() && parse_positions_list(&json!({})).is_err());
}

#[test]
fn the_broker_state() {
    let r = Rules::today();
    let made = Made { spread: Some(spread()), client_ids: vec!["ours".into()] };
    let pos = |v: &[(&str, f64)]| v.iter().map(|(s, q)| (s.to_string(), *q)).collect::<Vec<_>>();
    let state = |p: &[(&str, f64)], o: &[OrderReply]| classify(&r, &pos(p), o, &made, 0);
    let order = |status: &str, opening: bool, filled: (&str, &str)| parse_order_reply(&reply(status, opening, filled)).unwrap();
    let both = [(SHORT, -1.0), (LONG, 1.0)];
    let one_leg = |s: BrokerState| assert!(matches!(s, BrokerState::OneLeg(_)), "{s:?}");
    let foreign = |s: BrokerState| assert!(matches!(s, BrokerState::Foreign(_)), "{s:?}");

    assert_eq!(state(&[], &[]), BrokerState::None);
    assert_eq!(state(&[("QQQ", 5.0)], &[]), BrokerState::None, "another underlying");
    assert_eq!(state(&both, &[]), BrokerState::Open(spread()));
    assert_eq!(state(&both, &[order("filled", true, ("1", "1"))]), BrokerState::Open(spread()));
    assert_eq!(state(&[], &[order("new", true, ("0", "0"))]), BrokerState::Working { opening: true, spread: None });
    assert_eq!(state(&both, &[order("new", false, ("0", "0"))]), BrokerState::Working { opening: false, spread: Some(spread()) });
    one_leg(state(&[(SHORT, -1.0)], &[]));
    one_leg(state(&[(LONG, 1.0)], &[]));
    one_leg(state(&both, &[order("partially_filled", true, ("1", "0"))]));
    one_leg(state(&[], &[order("canceled", true, ("0", "1"))]));
    one_leg(classify(&r, &pos(&both), &[], &made, 1));
    let assigned = state(&[("SPY", 100.0), (LONG, 1.0)], &[]);
    assert!(matches!(&assigned, BrokerState::OneLeg(t) if t.contains("assignment") && t.contains("long put stays")), "{assigned:?}");
    foreign(state(&[("SPY", 100.0), (SHORT, -1.0), (LONG, 1.0)], &[]));
    foreign(state(&[(SHORT, -2.0), (LONG, 2.0)], &[]));
    foreign(state(&[(SHORT, 1.0), (LONG, -1.0)], &[]));
    foreign(state(&[(SHORT, -1.0), (LONG, 1.0), ("SPY261218C00500000", 1.0)], &[]));
    foreign(classify(&r, &pos(&both), &[], &Made::default(), 0));
    foreign(classify(&r, &pos(&[("SPY", 100.0)]), &[], &Made::default(), 0));
    foreign(classify(&r, &[], &[order("new", true, ("0", "0"))], &Made { client_ids: vec![], ..made.clone() }, 0));
    foreign(state(&[], &[order("new", true, ("0", "0")), order("new", true, ("0", "0"))]));
    foreign(state(&both, &[order("new", true, ("0", "0"))]));
    let mut other = order("new", false, ("0", "0"));
    other.short_symbol = "SPY261218P00470000".into();
    foreign(state(&both, &[other]));
    // Strikes that do not match the rules: a width of 10.
    let wide = PutSpread::from_symbols(SHORT, "SPY261218P00475000").unwrap();
    let made_wide = Made { spread: Some(wide), client_ids: vec![] };
    foreign(classify(&r, &pos(&[(SHORT, -1.0), ("SPY261218P00475000", 1.0)]), &[], &made_wide, 0));
}

#[test]
fn the_bodies_and_the_check() {
    let r = Rules::today();
    let plan = ok(&base());
    let open = open_body(&r, &plan, "id-1");
    let leg = |s: &str, side: &str, intent: &str| json!({"symbol": s, "ratio_qty": "1", "side": side, "position_intent": intent});
    assert_eq!(open, json!({"order_class": "mleg", "qty": "1", "type": "limit", "limit_price": "-0.95", "time_in_force": "day", "client_order_id": "id-1",
        "legs": [leg(SHORT, "sell", "sell_to_open"), leg(LONG, "buy", "buy_to_open")]}));
    let close = close_body(&r, &spread(), 1.1, "id-2");
    assert_eq!(close, json!({"order_class": "mleg", "qty": "1", "type": "limit", "limit_price": "1.10", "time_in_force": "day", "client_order_id": "id-2",
        "legs": [leg(SHORT, "buy", "buy_to_close"), leg(LONG, "sell", "sell_to_close")]}));
    verify_body(&r, &open).unwrap();
    verify_body(&r, &close).unwrap();
    let bad = |from: &Value, f: &dyn Fn(&mut Value)| {
        let mut v = from.clone();
        f(&mut v);
        assert!(verify_body(&r, &v).is_err(), "{v}");
    };
    bad(&open, &|v| {
        v["legs"].as_array_mut().unwrap().pop();
    });
    bad(&open, &|v| v["legs"].as_array_mut().unwrap().push(leg(LONG, "buy", "buy_to_open")));
    bad(&open, &|v| v["limit_price"] = json!("0.95"));
    bad(&open, &|v| v["limit_price"] = json!("0.00"));
    bad(&open, &|v| v["limit_price"] = json!("-5.00"));
    bad(&open, &|v| v["limit_price"] = json!("NaN"));
    bad(&open, &|v| v["limit_price"] = json!(-0.95));
    bad(&close, &|v| v["limit_price"] = json!("-1.10"));
    bad(&close, &|v| v["limit_price"] = json!("5.01"));
    bad(&open, &|v| v["legs"][0]["ratio_qty"] = json!("2"));
    bad(&open, &|v| v["qty"] = json!("2"));
    bad(&open, &|v| v["type"] = json!("market"));
    bad(&open, &|v| v["time_in_force"] = json!("gtc"));
    bad(&open, &|v| v["order_class"] = json!("simple"));
    bad(&open, &|v| v["client_order_id"] = json!(""));
    bad(&open, &|v| v["extended_hours"] = json!(true));
    bad(&open, &|v| v["legs"][0]["qty"] = json!("1"));
    bad(&open, &|v| v["legs"][0]["symbol"] = json!("SPY261218C00485000"));
    bad(&open, &|v| v["legs"][1]["symbol"] = json!("QQQ261218P00480000"));
    bad(&open, &|v| v["legs"][1]["symbol"] = json!("SPY261224P00480000"));
    bad(&open, &|v| v["legs"][1]["symbol"] = json!("SPY261218P00479000"));
    bad(&open, &|v| v["legs"][1]["symbol"] = json!("SPY261218P00490000"));
    bad(&open, &|v| v["legs"][1] = leg(LONG, "sell", "sell_to_close"));
    bad(&open, &|v| v["legs"][1] = leg(LONG, "sell", "sell_to_open"));
    bad(&open, &|v| v["legs"][0]["side"] = json!("buy"));
}

#[test]
fn the_text_lines_show_the_feed_the_days_and_the_broker_quantity() {
    let now = ny("2026-11-16", "10:00");
    assert_eq!(days_to_expiry("2026-12-18", now), Some(32));
    assert_eq!(days_to_expiry("2026-12-18", ny("2026-12-17", "23:00")), Some(1), "the New York date, not the UTC date");
    assert_eq!(plan_line(&ok(&base()), now), format!("plan: sell {SHORT} buy {LONG}, quote feed indicative, 32 calendar days to the expiry 2026-12-18, limit credit 0.95 USD a share, largest loss 405.00 USD, broker quantity 0 (not sent)"));
    let r = Rules::today();
    assert_eq!(position_line(&r, &spread(), -1.0, 1.0, Some(0.95), now), format!("position: {SHORT} / {LONG}, quote feed indicative, 32 calendar days to the expiry 2026-12-18, credit 0.95 USD a share, largest loss 405.00 USD, broker quantity short -1, long 1"));
    assert!(position_line(&r, &spread(), -1.0, 0.0, None, now).contains("credit unknown, largest loss unknown, broker quantity short -1, long 0"));
}

#[test]
fn the_cash_for_an_assignment_holds_each_day() {
    let mut e = calm();
    e.cash = Some(48_500.0); // 485 x 100
    assert_eq!(e.run(), ExitDecision::default());
    e.cash = Some(48_499.99);
    let d = e.run();
    assert_eq!((d.reason, d.order), (Some(ExitReason::Cash), Some((spread(), 1.10))));
    assert!(d.alerts.iter().any(|a| a.contains("below the short strike x 100")));
    // Not known: an ALERT and no close.
    for c in [None, Some(f64::NAN)] {
        e.cash = c;
        let d = e.run();
        assert!(d.reason.is_none() && d.alerts.iter().any(|a| a.contains("not known")), "{d:?}");
    }
}

#[test]
fn a_leg_with_no_bid_does_not_stop_the_close() {
    let close = |short: ChainItem, long: Option<ChainItem>| {
        let mut e = exit_at("2026-12-17", "12:00", 500.0);
        e.quotes = std::iter::once(short).chain(long).collect();
        e.run()
    };
    let now = ny("2026-12-17", "12:00");
    let (short, long) = (q(SHORT, 0.04, 0.06, now), q(LONG, 0.01, 0.02, now));
    let no_bid = |x: &ChainItem| ChainItem { bid: None, ..x.clone() };
    assert_eq!(close(short.clone(), Some(long.clone())).order.unwrap().1, 0.05);
    assert_eq!(close(short.clone(), Some(no_bid(&long))).order.unwrap().1, 0.06);
    assert_eq!(close(no_bid(&short), Some(no_bid(&long))).order.unwrap().1, 0.06);
    // The mark stays at the width. A stale or missing long quote, or a short put with no ask, gives no order.
    assert_eq!(mark(&Rules::today(), now, &spread(), Some(&short), Some(&no_bid(&long))).source, MarkSource::Width);
    let old = ChainItem { bid: None, ..q(LONG, 0.01, 0.02, now - 16) };
    for d in [close(short.clone(), Some(old)), close(short.clone(), None), close(ChainItem { ask: None, ..short.clone() }, Some(long))] {
        assert!(d.order.is_none() && d.alerts.iter().any(|a| a.contains("no closing price")), "{d:?}");
    }
}

#[test]
fn a_new_price_after_five_minutes() {
    let mut e = calm();
    e.stop = Some("loss");
    e.state = BrokerState::Working { opening: false, spread: Some(spread()) };
    let mut at = |age: i64, old: f64| {
        e.sent = Some((e.now - age, old));
        let d = e.run();
        assert!(d.order.is_none(), "the new order goes in the next loop");
        d.cancel
    };
    assert_eq!(at(299, 1.05), None);
    assert_eq!(at(300, 1.05).as_deref(), Some("a new limit: 1.05 to 1.10"));
    assert_eq!(at(900, 1.10), None, "the same price");
}
