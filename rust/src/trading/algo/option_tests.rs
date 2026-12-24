//! The tests of `option.rs`.

use super::*;

fn info(sym: &str, oi: Option<f64>) -> ContractInfo {
    let o = parse_occ(sym).unwrap();
    ContractInfo { symbol: sym.into(), expiry: o.expiry, call: o.call, strike: o.strike, open_interest: oi }
}

fn item(bid: Option<f64>, ask: Option<f64>, t: Option<i64>) -> ChainItem {
    ChainItem { symbol: "SPY261218C00680000".into(), bid, ask, quote_t: t, ..Default::default() }
}

#[test]
fn occ_symbols_are_parsed_strictly() {
    let o = parse_occ("SPY261218C00680500").unwrap();
    assert_eq!((o.underlying.as_str(), o.expiry.as_str(), o.call, o.strike), ("SPY", "2026-12-18", true, 680.5));
    assert!(!parse_occ("SPY261218P00680000").unwrap().call);
    for bad in ["SPY", "SPY1261218C00680000", "spy261218C00680000", "SPY261318C00680000", "SPY261218X00680000", "SPY261218C0068000", "SPY261218C0068000A", "SPY261232C00680000"] {
        assert!(parse_occ(bad).is_none(), "{bad}");
    }
    assert!(is_call_of("SPY261218C00680000", "SPY") && !is_call_of("SPY261218P00680000", "SPY") && !is_call_of("QQQ261218C00680000", "SPY") && !is_call_of("SPY", "SPY"));
    assert!(is_option_of("SPY261218P00680000", "SPY") && !is_option_of("SPYG261218C00680000", "SPY"));
}

/// The fixture: today is Monday 2026-11-30. Days after: 12-04 is 4, 12-07 is 7, 12-11 is 11, 12-18 is 18, 12-21 is 21, 12-23 is 23,
/// 12-28 is 28, 2027-01-15 is 46.
fn chain() -> Vec<ContractInfo> {
    let mut v = vec![];
    for exp in ["261204", "261207", "261211", "261218", "261221", "261223", "261228", "270115"] {
        for k in [678_000, 679_000, 680_000, 681_000, 682_000] {
            v.push(info(&format!("SPY{exp}C{k:08}"), Some(900.0)));
        }
        v.push(info(&format!("SPY{exp}P00680000"), Some(900.0)));
    }
    v
}

#[test]
fn the_expiry_is_the_nearest_to_21_days_inside_7_to_45_and_the_strike_is_the_nearest_to_the_quote() {
    // 12-21 is exactly 21 days after 11-30; the strike nearest to 680.4 is 680.
    let c = choose_contract("2026-11-30", 680.4, "SPY", &chain()).unwrap();
    assert_eq!(c.symbol, "SPY261221C00680000");
    // The strike: 680.6 is nearer to 681; a tie (680.5) takes the lower strike.
    assert_eq!(choose_contract("2026-11-30", 680.6, "SPY", &chain()).unwrap().symbol, "SPY261221C00681000");
    assert_eq!(choose_contract("2026-11-30", 680.5, "SPY", &chain()).unwrap().symbol, "SPY261221C00680000");
    // The window: with no expiry at 21 days, the nearest inside 7..=45 wins; 4 days and 46 days are outside.
    let only: Vec<ContractInfo> = chain().into_iter().filter(|c| !c.symbol.starts_with("SPY261221")).collect();
    assert_eq!(choose_contract("2026-11-30", 680.0, "SPY", &only).unwrap().expiry, "2026-12-23"); // 23 days; 18 days is farther by 1: |23-21|=2, |18-21|=3
    let edge: Vec<ContractInfo> = chain().into_iter().filter(|c| c.symbol.starts_with("SPY261204") || c.symbol.starts_with("SPY270115") || c.symbol.starts_with("SPY261207")).collect();
    assert_eq!(choose_contract("2026-11-30", 680.0, "SPY", &edge).unwrap().expiry, "2026-12-07", "7 days is inside, 4 and 46 are not");
    // A tie of distance takes the earlier expiry: 18 and 24 days are both 3 from 21.
    let tie: Vec<ContractInfo> = vec![info("SPY261218C00680000", Some(900.0)), info("SPY261224C00680000", Some(900.0))];
    assert_eq!(choose_contract("2026-11-30", 680.0, "SPY", &tie).unwrap().expiry, "2026-12-18");
    // The day 45 is inside, the day 46 is not.
    assert!(choose_contract("2026-12-01", 680.0, "SPY", &[info("SPY270115C00680000", None)]).is_ok());
    assert!(choose_contract("2026-11-30", 680.0, "SPY", &[info("SPY270115C00680000", None)]).is_err());
    assert!(choose_contract("2026-11-30", 680.0, "SPY", &[]).unwrap_err().contains("7 to 45"));
}

#[test]
fn only_a_call_of_the_underlying_with_a_symbol_that_agrees_is_chosen() {
    let put = info("SPY261221P00680000", Some(900.0));
    assert!(choose_contract("2026-11-30", 680.0, "SPY", &[put]).is_err(), "no put");
    let mut wrong = info("SPY261221C00680000", Some(900.0));
    wrong.expiry = "2026-12-22".into();
    assert!(choose_contract("2026-11-30", 680.0, "SPY", &[wrong]).is_err(), "the expiry of the list and the symbol disagree");
    let adjusted = ContractInfo { symbol: "SPY1261221C00680000".into(), expiry: "2026-12-21".into(), call: true, strike: 680.0, open_interest: None };
    assert!(choose_contract("2026-11-30", 680.0, "SPY", &[adjusted]).is_err(), "an adjusted contract is not chosen");
    assert!(choose_contract("2026-11-30", 680.0, "SPX", &chain()).is_err(), "another underlying");
    assert!(choose_contract("2026-11-30", f64::NAN, "SPY", &chain()).is_err());
    assert_eq!(expiry_window("2026-11-30").unwrap(), ("2026-12-07".to_string(), "2027-01-14".to_string()));
}

const NOW: i64 = 1_790_000_000;

#[test]
fn control_6_c_each_quote_test_refuses() {
    let good = item(Some(10.0), Some(10.5), Some(NOW - 3));
    let q = check_entry_quote(Some(&good), Some(500.0), NOW).unwrap();
    assert_eq!((q.bid, q.ask), (10.0, 10.5));
    let refused = |q: Option<ChainItem>, oi: Option<f64>, word: &str| {
        let e = check_entry_quote(q.as_ref(), oi, NOW).unwrap_err().join("; ");
        assert!(e.contains(word), "{word}: {e}");
    };
    refused(None, Some(900.0), "missing");
    refused(Some(item(None, Some(10.5), Some(NOW))), Some(900.0), "no bid");
    refused(Some(item(Some(10.0), None, Some(NOW))), Some(900.0), "no ask");
    refused(Some(item(None, None, Some(NOW))), Some(900.0), "no bid and no ask");
    refused(Some(item(Some(10.6), Some(10.5), Some(NOW))), Some(900.0), "crossed");
    refused(Some(item(Some(10.0), Some(10.5), Some(NOW - 16))), Some(900.0), "16 s old");
    refused(Some(item(Some(10.0), Some(10.5), None)), Some(900.0), "no time");
    refused(Some(item(Some(10.0), Some(10.5), Some(NOW + 60))), Some(900.0), "after the read time");
    // The spread: 10% of the mid is the limit. Mid 10.0: a spread of 1.0 is exactly 10%, 1.01 is over.
    assert!(check_entry_quote(Some(&item(Some(9.5), Some(10.5), Some(NOW))), Some(900.0), NOW).is_ok());
    refused(Some(item(Some(9.49), Some(10.5), Some(NOW))), Some(900.0), "spread");
    // The age: 15 s is allowed, 16 s is not.
    assert!(check_entry_quote(Some(&item(Some(10.0), Some(10.5), Some(NOW - 15))), Some(900.0), NOW).is_ok());
    // The open interest: 500 is allowed, 499 is not, and none is refused with a clear text.
    assert!(check_entry_quote(Some(&good), Some(500.0), NOW).is_ok());
    refused(Some(good.clone()), Some(499.0), "below 500");
    refused(Some(good), None, "not known");
}

#[test]
fn a_close_needs_a_bid_and_a_fresh_uncrossed_quote_only() {
    let wide = item(Some(8.0), Some(12.0), Some(NOW));
    assert_eq!(check_exit_quote(Some(&wide), NOW).unwrap().bid, 8.0, "the spread is not tested for a close");
    assert!(check_exit_quote(Some(&item(None, Some(1.0), Some(NOW))), NOW).is_err());
    assert!(check_exit_quote(Some(&item(Some(1.0), Some(1.2), Some(NOW - 20))), NOW).is_err());
    assert!(check_exit_quote(Some(&item(Some(2.0), Some(1.2), Some(NOW))), NOW).is_err());
    assert!(check_exit_quote(None, NOW).is_err());
    // A bid with no ask is enough for a limit at the bid.
    assert_eq!(check_exit_quote(Some(&item(Some(1.0), None, Some(NOW))), NOW).unwrap().bid, 1.0);
}

#[test]
fn the_limit_is_never_above_the_price_and_the_mark_is_the_bid() {
    assert_eq!(cents_down(57.03), 57.03);
    assert_eq!(cents_down(12.349), 12.34);
    assert_eq!(cents_down(0.07), 0.07);
    // A sell to close is never below the bid.
    assert_eq!(cents_up(11.003), 11.01);
    assert_eq!(cents_up(11.0), 11.0);
    assert_eq!(cents_up(0.07), 0.07);
    assert!(cents_up(10.000_000_1) >= 10.000_000_1 - 1e-6);
    assert!(cents_down(10.999_999_9) <= 10.999_999_9);
    assert_eq!(mark_bid(Some(&item(Some(3.5), Some(3.6), None))), 3.5);
    assert_eq!(mark_bid(Some(&item(None, Some(3.6), None))), 0.0, "no bid is zero");
    assert_eq!(mark_bid(None), 0.0);
}

/// A fixture calendar (invented): the weekdays of December 2026 with the holiday 2026-12-25 left out and the early close of 2026-12-24 at 13:00.
fn december() -> MarketCalendar {
    let days: Vec<serde_json::Value> = (1..=31)
        .map(|d| format!("2026-12-{d:02}"))
        .filter(|date| parse_iso(date).is_some_and(|n| crate::trading::calendar::weekday(n) < 5) && date != "2026-12-25")
        .map(|date| serde_json::json!({"date": date, "open": "09:30", "close": if date == "2026-12-24" { "13:00" } else { "16:00" }}))
        .collect();
    MarketCalendar::parse(&serde_json::Value::Array(days)).unwrap()
}

fn at(date: &str, hh: i64, mm: i64) -> i64 {
    // New York is on standard time (UTC-5) in December and in the winter part of the fixtures.
    parse_iso(date).unwrap() as i64 * 86_400 + (hh + 5) * 3600 + mm * 60
}

#[test]
fn the_alert_starts_at_the_first_loop_of_the_last_two_trading_days_whatever_the_time() {
    let cal = december();
    // Expiry Friday 2026-12-18: the last trading day before it is Thursday 12-17, the one before is Wednesday 12-16.
    let sym = "SPY261218C00680000";
    assert!(alert_line(sym, "2026-12-18", at("2026-12-15", 15, 59), Some(&cal)).is_none());
    let l = alert_line(sym, "2026-12-18", at("2026-12-16", 9, 31), Some(&cal)).expect("the first loop of the second-to-last day");
    assert!(l.starts_with("ALERT:") && l.contains("before 15:00 New York on 2026-12-17") && l.contains("never exercises") && !l.contains("PAST"), "{l}");
    assert!(alert_line(sym, "2026-12-18", at("2026-12-17", 9, 31), Some(&cal)).is_some(), "the task ends at 11:55: the alert is there before noon");
    assert!(alert_line(sym, "2026-12-18", at("2026-12-17", 14, 59), Some(&cal)).unwrap().contains("before 15:00"));
    assert!(alert_line(sym, "2026-12-18", at("2026-12-17", 15, 0), Some(&cal)).unwrap().contains("PAST"));
    assert!(alert_line(sym, "2026-12-18", at("2026-12-18", 9, 31), Some(&cal)).unwrap().contains("PAST"), "the day of the expiry");
    assert!(alert_line(sym, "not a date", at("2026-12-17", 12, 0), Some(&cal)).is_none());
}

#[test]
fn a_holiday_and_an_early_close_move_the_last_trading_day_and_the_deadline() {
    let cal = december();
    let sym = "SPY261228C00680000";
    // Expiry Monday 2026-12-28: 12-25 is a holiday, 12-26 and 12-27 are a weekend. The last trading day before it is Thursday 12-24, which closes at 13:00.
    assert_eq!(cal.last_before("2026-12-28").unwrap(), &TradingDay { date: "2026-12-24".into(), close_secs: 13 * 3600 });
    assert_eq!(last_weekday_before("2026-12-28").unwrap(), "2026-12-25", "the weekday rule does not know the holiday: it is the wrong day");
    assert!(cal.is_trading_day("2026-12-28") && !cal.is_trading_day("2026-12-25") && !cal.is_trading_day("2026-12-26"));
    assert!(alert_line(sym, "2026-12-28", at("2026-12-22", 10, 0), Some(&cal)).is_none());
    // Section 8, 6 e: one hour before an early close, so 12:00 on 2026-12-24.
    let l = alert_line(sym, "2026-12-28", at("2026-12-23", 9, 31), Some(&cal)).unwrap();
    assert!(l.contains("before 12:00 New York on 2026-12-24") && !l.contains("PAST"), "{l}");
    assert!(alert_line(sym, "2026-12-28", at("2026-12-24", 11, 59), Some(&cal)).unwrap().contains("before 12:00"));
    assert!(alert_line(sym, "2026-12-28", at("2026-12-24", 12, 0), Some(&cal)).unwrap().contains("PAST"));
    // Without the calendar the line starts 6 calendar days before the expiry and says so.
    let l = alert_line(sym, "2026-12-28", at("2026-12-22", 10, 0), None).unwrap();
    assert!(l.contains("calendar was not read"), "{l}");
    assert!(alert_line(sym, "2026-12-28", at("2026-12-21", 10, 0), None).is_none());
}

#[test]
fn the_calendar_reply_is_read_strictly() {
    let good = serde_json::json!([{"date": "2026-12-24", "open": "09:30", "close": "13:00"}, {"date": "2026-12-23", "open": "09:30", "close": "16:00"}]);
    let c = MarketCalendar::parse(&good).unwrap();
    assert_eq!(c.span(), Some(("2026-12-23", "2026-12-24")), "sorted by date");
    for bad in [serde_json::json!([]), serde_json::json!({"date": "2026-12-24"}), serde_json::json!([{"date": "2026-12-24"}]), serde_json::json!([{"date": "24-12-2026", "close": "16:00"}]), serde_json::json!([{"date": "2026-12-24", "close": "late"}]), serde_json::json!([{"date": "2026-12-24", "close": "99:00"}])] {
        assert!(MarketCalendar::parse(&bad).is_err(), "{bad}");
    }
}

#[test]
fn the_strikes_are_ranked_by_the_distance_to_the_quote_at_the_chosen_expiry() {
    let r = rank_contracts("2026-11-30", 680.6, "SPY", &chain()).unwrap();
    let strikes: Vec<f64> = r.iter().map(|c| c.strike).collect();
    assert_eq!(strikes, [681.0, 680.0, 682.0, 679.0, 678.0]);
    assert!(r.iter().all(|c| c.expiry == "2026-12-21" && c.call));
    // A tie takes the lower strike.
    assert_eq!(rank_contracts("2026-11-30", 680.5, "SPY", &chain()).unwrap()[0].strike, 680.0);
    assert!(rank_contracts("2026-11-30", 680.0, "SPY", &[]).is_err());
}

#[test]
fn the_instrument_option_is_parsed() {
    assert_eq!(Instrument::parse("stock").unwrap(), Instrument::Stock);
    assert_eq!(Instrument::parse("option").unwrap(), Instrument::Option);
    assert!(Instrument::parse("future").is_err());
}

#[test]
fn the_program_close_of_6e_is_due_from_14_30_on_the_last_trading_day_and_on_the_expiry_day_and_moves_with_an_early_close() {
    let cal = december();
    // Expiry Friday 2026-12-18: the last trading day is 12-17 (normal close): from 14:30, also after the person's deadline of 15:00.
    // Since 2026-12-02 the window starts one trading day earlier: 14:30 of T-1 (here 12-16), then all of T (12-17) and the expiry day.
    let due = |d: &str, h: i64, m: i64| program_close_due("2026-12-18", at(d, h, m), &cal);
    assert!(!due("2026-12-16", 14, 29) && due("2026-12-16", 14, 30) && due("2026-12-16", 15, 30), "T-1: from 14:30");
    assert!(due("2026-12-17", 9, 40) && due("2026-12-17", 14, 29) && due("2026-12-17", 15, 30), "T: all day");
    assert!(!due("2026-12-15", 14, 40) && !due("2026-12-16", 9, 40), "not two days before, not before 14:30 of T-1");
    assert!(due("2026-12-18", 9, 40) && due("2026-12-18", 14, 40), "the expiry day itself: at any time of the session");
    // Expiry Monday 2026-12-28: T is 12-24 (13:00 close), T-1 is 12-23 (the holiday 12-25 and the weekend are not trading days).
    let due = |d: &str, h: i64, m: i64| program_close_due("2026-12-28", at(d, h, m), &cal);
    assert!(!due("2026-12-23", 14, 29) && due("2026-12-23", 14, 30));
    assert!(due("2026-12-24", 9, 40) && due("2026-12-24", 12, 30) && due("2026-12-28", 9, 40));
    assert!(!due("2026-12-22", 15, 0));
    // An early-close T-1: expiry Tuesday 2026-12-29 has T = 12-28 and T-1 = 12-24 (the holiday 12-25 and the weekend are between them). 12-24
    // closes at 13:00, so its deadline is 12:00 and the window starts at 11:30.
    let due = |d: &str, h: i64, m: i64| program_close_due("2026-12-29", at(d, h, m), &cal);
    assert!(!due("2026-12-24", 11, 29) && due("2026-12-24", 11, 30) && due("2026-12-24", 12, 30), "early-close T-1");
    // A holiday between T-1 and the expiry: a calendar with no 12-17 has T = 12-16 and T-1 = 12-15 for the expiry 12-18.
    let gap = MarketCalendar::parse(&serde_json::Value::Array(["2026-12-14", "2026-12-15", "2026-12-16"].iter().map(|d| serde_json::json!({"date": d, "close": "16:00"})).collect())).unwrap();
    assert_eq!(close_window_from("2026-12-18", &gap), ("2026-12-15".to_string(), 14 * 3600 + 30 * 60), "a holiday between: T-1 is the trading day before T");
    // Fail closed: no T-1 in the calendar: the window starts 5 days before T; no T: 7 days before the expiry.
    let one = MarketCalendar::parse(&serde_json::json!([{"date": "2026-12-17", "close": "16:00"}])).unwrap();
    assert_eq!(close_window_from("2026-12-18", &one), ("2026-12-12".to_string(), 0));
    assert_eq!(close_window_from("2026-12-17", &one), ("2026-12-10".to_string(), 0));
    assert_eq!((close_deadline(16 * 3600), close_deadline(13 * 3600)), (15 * 3600, 12 * 3600));
    // The report: at the end of T-1 the window was open; the day before it was not.
    assert!(close_window_open_at_end_of("2026-12-18", "2026-12-16", &cal) && close_window_open_at_end_of("2026-12-18", "2026-12-17", &cal) && close_window_open_at_end_of("2026-12-18", "2026-12-18", &cal));
    assert!(!close_window_open_at_end_of("2026-12-18", "2026-12-15", &cal));
}
