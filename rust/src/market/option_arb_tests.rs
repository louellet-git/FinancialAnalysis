//! The tests of `option_arb.rs`.

use super::*;
use crate::market::options::OptionQuote;

fn q(sym: &str, call: bool, expiry: &str, strike: f64, bid: f64, ask: f64) -> OptionQuote {
    OptionQuote { contract_symbol: sym.into(), option_type: if call { "call" } else { "put" }.into(), expiry: expiry.into(), strike, last_price: None, bid: Some(bid), ask: Some(ask), volume: None, open_interest: None, implied_volatility: None, in_the_money: None }
}
fn sym(root: &str, ymd: &str, call: bool, strike: f64) -> String {
    format!("{root}{ymd}{}{:08}", if call { 'C' } else { 'P' }, (strike * 1000.0).round() as i64)
}
fn snap(quotes: Vec<OptionQuote>) -> OptionChainSnapshot {
    OptionChainSnapshot { ticker: "XYZ".into(), snapshot_date: "2026-01-02".into(), spot_price: Some(100.0), quotes, source: None, feed: None, quote_kind: None, note: None, snapshot_time: None }
}
#[allow(clippy::too_many_arguments)]
fn add(v: &mut Vec<OptionQuote>, root: &str, ymd: &str, expiry: &str, call: bool, strike: f64, bid: f64, ask: f64) {
    v.push(q(&sym(root, ymd, call, strike), call, expiry, strike, bid, ask));
}
fn zero(_: &str, _: f64) -> Result<f64, String> {
    Ok(0.0)
}

/// A clean chain at rate 0, spot 100, two expiries, strikes 90/100/110. Calls are convex and falling, puts are convex and rising.
fn clean() -> Vec<OptionQuote> {
    let mut v = Vec::new();
    for (ymd, e, table) in [
        ("260116", "2026-01-16", [(90.0, 11.0, 1.0), (100.0, 4.0, 4.0), (110.0, 1.0, 11.0)]),
        ("260220", "2026-02-20", [(90.0, 12.0, 2.0), (100.0, 5.0, 5.0), (110.0, 1.5, 12.0)]),
    ] {
        for (k, c, p) in table {
            add(&mut v, "XYZ", ymd, e, true, k, c - 0.1, c + 0.1);
            add(&mut v, "XYZ", ymd, e, false, k, p - 0.1, p + 0.1);
        }
    }
    v
}
fn run(v: Vec<OptionQuote>) -> Report {
    check_chain(&snap(v), true, &mut zero, &CheckOpts::default()).unwrap()
}
fn count(r: &Report, c: usize) -> usize {
    r.breaks.iter().filter(|b| b.check == c).count()
}

#[test]
fn a_clean_chain_has_no_break() {
    let r = run(clean());
    assert_eq!(r.breaks.len(), 0, "{:?}", r.breaks);
    assert_eq!(r.rows.len(), 2);
    assert!(r.rows[0].tests.iter().take(3).all(|t| *t > 0));
    assert_eq!(r.rows[1].tests[3], 6, "calendar pairs are counted on the later expiry");
    assert_eq!(r.rows[0].tests[4], 3);
}

#[test]
fn planted_monotony_break_has_the_exact_size() {
    let mut v = clean();
    // Call 110 bid 4.5 is above ask 4.1 of call 100: size 0.4.
    let i = v.iter().position(|x| x.strike == 110.0 && x.option_type == "call" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(4.5);
    v[i].ask = Some(4.6);
    let r = run(v);
    let m: Vec<_> = r.breaks.iter().filter(|b| b.check == 0).collect();
    assert_eq!(m.len(), 1);
    assert!((m[0].size - 0.4).abs() < 1e-9, "{}", m[0].size); // 4.5 - 4.1
    assert!((m[0].ticks - 8.0).abs() < 1e-6, "{}", m[0].ticks); // top price 4.5 is above 3: tick 0.05 -> 8 ticks
}

#[test]
fn planted_slope_break_has_the_exact_size() {
    let mut v = clean();
    // Put 110 of the first expiry: bid 15.0 less ask 4.1 of put 100 is 10.9; the width is 10; size 0.9.
    let i = v.iter().position(|x| x.strike == 110.0 && x.option_type == "put" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(15.0);
    v[i].ask = Some(15.2);
    let r = run(v);
    let s: Vec<_> = r.breaks.iter().filter(|b| b.check == 1).collect();
    // Pair (90,110): 15 - 1.1 - 20 is below 0, no break. Pair (100,110): 15 - 4.1 - 10 = 0.9.
    assert_eq!(s.len(), 1, "{:?}", s);
    assert!((s[0].size - 0.9).abs() < 1e-9, "{}", s[0].size);
}

#[test]
fn planted_butterfly_break_has_the_exact_size() {
    let mut v = clean();
    // Bound for the call 100: 0.5 x ask 11.1 (call 90) + 0.5 x ask 1.1 (call 110) = 6.1. A bid 7.0 breaks it by 0.9.
    // Monotony stays clean: bid 7.0 is below ask 11.1.
    let i = v.iter().position(|x| x.strike == 100.0 && x.option_type == "call" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(7.0);
    v[i].ask = Some(7.2);
    let r = run(v);
    let b: Vec<_> = r.breaks.iter().filter(|b| b.check == 2).collect();
    assert_eq!(b.len(), 1, "{:?}", r.breaks);
    assert!((b[0].size - 0.9).abs() < 1e-9, "{}", b[0].size);
}

#[test]
fn planted_calendar_break_has_the_exact_size() {
    let mut v = clean();
    // First expiry put 100 bid 5.5; second expiry put 100 ask 5.1: break 0.4. The other checks stay clean.
    let i = v.iter().position(|x| x.strike == 100.0 && x.option_type == "put" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(5.5);
    v[i].ask = Some(5.6);
    let r = run(v);
    let c: Vec<_> = r.breaks.iter().filter(|b| b.check == 3).collect();
    assert_eq!(c.len(), 1, "{:?}", r.breaks);
    assert!((c[0].size - 0.4).abs() < 1e-9, "{}", c[0].size);
    assert_eq!(c[0].expiry, "2026-02-20");
    // An index (European) has no calendar test.
    let mut v2 = clean();
    v2[i].bid = Some(5.5);
    v2[i].ask = Some(5.6);
    let r2 = check_chain(&snap(v2), false, &mut zero, &CheckOpts::default()).unwrap();
    assert_eq!(count(&r2, 3), 0);
    assert!(r2.rows.iter().all(|x| x.tests[3] == 0 && x.tests[4] == 0));
}

#[test]
fn planted_parity_break_has_the_exact_size() {
    let mut v = clean();
    // Rate 0, S = 100, K = 100: C - P <= 0. Call 100 bid 4.5, put 100 ask 4.1: 0.4 above 0.
    let i = v.iter().position(|x| x.strike == 100.0 && x.option_type == "call" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(4.5);
    v[i].ask = Some(4.6);
    let r = run(v);
    let p: Vec<_> = r.breaks.iter().filter(|b| b.check == 4).collect();
    assert_eq!(p.len(), 1, "{:?}", r.breaks);
    assert!((p[0].size - 0.4).abs() < 1e-9, "{}", p[0].size);
    // The other tests: the same quote is not a break of monotony (bid 4.5 < ask 11.1 of the 90 call).
    assert_eq!(count(&r, 0) + count(&r, 1) + count(&r, 2), 0);
}

#[test]
fn a_quote_below_intrinsic_is_one_break_and_leaves_the_other_checks() {
    let mut v = clean();
    // Call 90 of the first expiry: ask 3.0 against the intrinsic value 10 (S 100). Kept in the checks it would break monotony (bid 3.9 of the call 100 above its ask 3.0).
    let i = v.iter().position(|x| x.strike == 90.0 && x.option_type == "call" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(2.9);
    v[i].ask = Some(3.0);
    let r = run(v.clone());
    let b: Vec<_> = r.breaks.iter().filter(|b| b.check == 5).collect();
    assert_eq!(b.len(), 1, "{:?}", r.breaks);
    assert!((b[0].size - 7.0).abs() < 1e-9, "{}", b[0].size);
    assert_eq!(r.breaks.len(), 1, "no other break: {:?}", r.breaks);
    assert_eq!((r.below_intrinsic, r.rows[0].distinct, r.rows[0].quotes_used, r.rows[0].tests[5]), (1, 1, 5, 6));
    // An index (European) has no intrinsic test: the quote stays and breaks monotony.
    let r2 = check_chain(&snap(v), false, &mut zero, &CheckOpts::default()).unwrap();
    assert_eq!(count(&r2, 5), 0);
    assert!(count(&r2, 0) >= 1);
}

#[test]
fn a_series_with_an_expiry_on_or_before_the_snapshot_date_is_dropped_and_counted() {
    let mut v = clean();
    add(&mut v, "XYZ", "260102", "2026-01-02", true, 100.0, 1.0, 1.2);
    add(&mut v, "XYZ", "251219", "2025-12-19", false, 100.0, 1.0, 1.2);
    let mut odd = q(&sym("XYZ", "260116", true, 120.0), true, "2026-01-16", 120.0, 1.0, 1.2);
    odd.option_type = "weird".into();
    v.push(odd);
    let r = run(v);
    assert_eq!((r.dropped.past_expiry, r.dropped.bad_type), (2, 1));
    assert_eq!(r.rows.len(), 2, "no series for the past expiries");
    assert_eq!(r.breaks.len(), 0);
}

#[test]
fn a_quote_with_bid_zero_is_not_used_and_is_counted() {
    let mut v = clean();
    let i = v.iter().position(|x| x.strike == 110.0 && x.option_type == "call" && x.expiry == "2026-01-16").unwrap();
    v[i].bid = Some(0.0);
    v[i].ask = Some(0.0);
    let j = v.iter().position(|x| x.strike == 90.0 && x.option_type == "put" && x.expiry == "2026-01-16").unwrap();
    v[j].bid = None;
    v[j].ask = Some(0.0);
    let k = v.iter().position(|x| x.strike == 90.0 && x.option_type == "put" && x.expiry == "2026-02-20").unwrap();
    v[k].bid = Some(3.0);
    v[k].ask = Some(2.0);
    let total = v.len();
    let r = run(v);
    assert_eq!((r.dropped.no_bid, r.dropped.ask_below_bid, r.quotes_used), (2, 1, total - 3));
    assert_eq!(r.breaks.len(), 0);
}

#[test]
fn two_roots_of_one_expiry_are_two_series() {
    let mut v = Vec::new();
    for root in ["SPX", "SPXW"] {
        for (k, c) in [(90.0, 11.0), (100.0, 4.0), (110.0, 1.0)] {
            add(&mut v, root, "260116", "2026-01-16", true, k, c - 0.1, c + 0.1);
        }
    }
    // A call of SPXW at 110 with a bid above the SPX call at 100 must not be compared with it: it is another series.
    add(&mut v, "SPX", "260116", "2026-01-16", true, 120.0, 4.5, 4.6);
    let r = check_chain(&snap(v), false, &mut zero, &CheckOpts::default()).unwrap();
    assert_eq!(r.rows.len(), 2);
    assert_eq!((r.rows[0].root.as_str(), r.rows[1].root.as_str()), ("SPX", "SPXW"));
    // SPX has the break (120 call bid 4.5 > ask 4.1 of the 100 call, and > ask 1.1 of the 110 call); SPXW has none.
    assert!(r.rows[0].breaks[0] >= 1);
    assert_eq!(r.rows[1].breaks.iter().sum::<usize>(), 0);
    assert_eq!(r.rows[0].quotes_used, 4);
    assert_eq!(r.rows[1].quotes_used, 3);
}

#[test]
fn implied_dividend_from_the_parity_forward() {
    // Rate 5 percent, 1 year (365 days), forward 98: q = r - ln(F/S) / t.
    let mut v = Vec::new();
    let df = (-0.05f64).exp();
    for k in [95.0, 100.0, 105.0] {
        let c: f64 = 8.0;
        let p = c - df * (98.0 - k);
        add(&mut v, "XYZ", "270102", "2027-01-02", true, k, c, c);
        add(&mut v, "XYZ", "270102", "2027-01-02", false, k, p, p);
    }
    let mut rate = |_: &str, _: f64| -> Result<f64, String> { Ok(0.05) };
    let r = check_chain(&snap(v), true, &mut rate, &CheckOpts::default()).unwrap();
    let q = r.rows[0].implied_div.unwrap();
    assert!((q - (0.05 - (0.98f64).ln())).abs() < 1e-9, "{q}");
    assert!((r.rows[0].forward.unwrap() - 98.0).abs() < 1e-9);
}

fn pos(v: &[OptionQuote], strike: f64, call: bool, expiry: &str) -> usize {
    v.iter().position(|x| x.strike == strike && (x.option_type == "call") == call && x.expiry == expiry).unwrap()
}

#[test]
fn a_missing_ask_is_dropped_and_counted() {
    let mut v = clean();
    let i = pos(&v, 100.0, true, "2026-01-16");
    v[i].ask = None;
    let r = run(v);
    assert_eq!((r.dropped.no_ask, r.dropped.no_bid), (1, 0));
    assert_eq!(r.breaks.len(), 0);
}

#[test]
fn a_series_with_one_strike_has_no_strike_test() {
    let mut v = clean();
    add(&mut v, "XYZ", "260320", "2026-03-20", true, 100.0, 5.9, 6.0);
    let r = run(v);
    let row = r.rows.iter().find(|x| x.expiry == "2026-03-20").unwrap();
    assert_eq!((row.tests[0], row.tests[1], row.tests[2], row.tests[4]), (0, 0, 0, 0));
    assert_eq!(row.tests[3], 2, "the call 100 of the two earlier expiries");
    assert_eq!(r.breaks.len(), 0);
}

#[test]
fn a_chain_with_only_0_day_quotes_has_no_series() {
    let mut v = Vec::new();
    add(&mut v, "XYZ", "260102", "2026-01-02", true, 100.0, 1.0, 1.2);
    add(&mut v, "XYZ", "260102", "2026-01-02", false, 100.0, 1.0, 1.2);
    let r = run(v);
    assert_eq!((r.rows.len(), r.dropped.past_expiry, r.quotes_used), (0, 2, 0));
}

#[test]
fn a_calendar_pair_across_two_roots_is_not_a_pair() {
    let mut v = Vec::new();
    add(&mut v, "AAA", "260116", "2026-01-16", false, 100.0, 5.5, 5.6);
    add(&mut v, "BBB", "260220", "2026-02-20", false, 100.0, 5.0, 5.1);
    let r = run(v);
    assert_eq!(r.rows.len(), 2);
    assert!(r.rows.iter().all(|x| x.tests[3] == 0));
    assert_eq!(r.breaks.len(), 0);
    // The same two quotes in one root are a calendar break of 5.5 - 5.1 = 0.4.
    let mut w = Vec::new();
    add(&mut w, "AAA", "260116", "2026-01-16", false, 100.0, 5.5, 5.6);
    add(&mut w, "AAA", "260220", "2026-02-20", false, 100.0, 5.0, 5.1);
    let r2 = run(w);
    assert_eq!(count(&r2, 3), 1);
    assert!((r2.breaks[0].size - 0.4).abs() < 1e-9);
}

#[test]
fn a_duplicate_strike_is_not_a_pair() {
    let mut v = Vec::new();
    add(&mut v, "XYZ", "260116", "2026-01-16", true, 100.0, 3.9, 4.1);
    v.push(q("XYZ260116C00100000", true, "2026-01-16", 100.0, 4.5, 4.6)); // the same strike again
    let r = run(v);
    assert_eq!(r.rows[0].tests[0] + r.rows[0].tests[1] + r.rows[0].tests[2], 0);
    assert_eq!(r.breaks.len(), 0);
}

#[test]
fn size_bands_and_the_size_floor() {
    let mut v = clean();
    let i = pos(&v, 100.0, true, "2026-01-16");
    v[i].bid = Some(7.0);
    v[i].ask = Some(7.2);
    let r = run(v.clone());
    let fly: Vec<_> = r.breaks.iter().filter(|b| b.check == 2).collect();
    assert!((fly[0].size - 0.9).abs() < 1e-9);
    let b = r.bands(false);
    assert!(b[1] >= 1, "0.9 is in the band 0.10 to 1: {b:?}");
    assert_eq!(band_of(0.0999), 0);
    assert_eq!((band_of(0.10), band_of(0.99), band_of(1.0), band_of(9.99), band_of(10.0)), (1, 1, 2, 2, 3));
    // A floor of 1 USD removes the breaks of 0.9; the parity break of 1.4 and the calendar break of 1.9 stay.
    let r2 = check_chain(&snap(v), true, &mut zero, &CheckOpts { min_size: 1.0, iv_mark: 0.10, otm: false }).unwrap();
    assert_eq!(count(&r2, 2), 0);
    assert!(r2.breaks.iter().all(|b| b.size >= 1.0));
    assert_eq!(r2.breaks.len(), r.breaks.iter().filter(|b| b.size >= 1.0).count());
}

#[test]
fn a_bid_above_the_bound_is_one_break_and_leaves_the_other_checks() {
    let mut v = clean();
    let i = pos(&v, 90.0, true, "2026-01-16");
    v[i].bid = Some(105.0);
    v[i].ask = Some(106.0);
    let j = pos(&v, 90.0, false, "2026-02-20");
    v[j].bid = Some(95.0);
    v[j].ask = Some(96.0);
    let r = run(v);
    let b: Vec<_> = r.breaks.iter().filter(|b| b.check == 6).collect();
    assert_eq!(b.len(), 2, "{:?}", r.breaks);
    let mut sizes: Vec<f64> = b.iter().map(|x| x.size).collect();
    sizes.sort_by(f64::total_cmp);
    assert!((sizes[0] - 5.0).abs() < 1e-9 && (sizes[1] - 5.0).abs() < 1e-9, "{sizes:?}"); // 105 - S 100, 95 - K 90
    assert_eq!((r.above_bound, r.breaks.len()), (2, 2));
}

#[test]
fn a_quote_with_bid_zero_gives_a_buy_leg_only() {
    let mut v = Vec::new();
    // Call 100 has no bid and ask 4.1. Call 110 has bid 4.5: bid 4.5 is above the ask 4.1 of the call 100 (0.4).
    add(&mut v, "XYZ", "260116", "2026-01-16", true, 100.0, 0.0, 4.1);
    add(&mut v, "XYZ", "260116", "2026-01-16", true, 110.0, 4.5, 4.6);
    let r = run(v);
    assert_eq!((r.buy_only, r.quotes_used, r.dropped.no_bid), (1, 2, 0));
    assert_eq!(r.breaks.len(), 1, "{:?}", r.breaks);
    assert!((r.breaks[0].size - 0.4).abs() < 1e-9);
    assert!(r.breaks[0].symbols.iter().any(|s| s.contains("C00100000")), "the ask of the quote with no bid is the buy leg");
    // The same quote as a sell leg: call 90 with no bid and ask 20 against the call 100 ask 4.1 gives no break.
    let mut w = Vec::new();
    add(&mut w, "XYZ", "260116", "2026-01-16", true, 90.0, 0.0, 20.0);
    add(&mut w, "XYZ", "260116", "2026-01-16", true, 100.0, 3.9, 4.1);
    let r2 = run(w);
    assert_eq!(r2.breaks.len(), 0);
}

#[test]
fn a_quote_far_from_its_neighbours_in_volatility_is_marked() {
    use crate::market::option_iv::black76;
    let t = 90.0 / 365.0;
    let mut v = Vec::new();
    for k in [85.0, 90.0, 95.0, 100.0, 105.0, 110.0, 115.0] {
        let p = black76(true, 100.0, k, t, 1.0, 0.2) + if k == 100.0 { 3.0 } else { 0.0 };
        add(&mut v, "XYZ", "260402", "2026-04-02", true, k, p - 0.02, p + 0.02);
    }
    let r = run(v.clone());
    assert_eq!(r.marked.iter().cloned().collect::<Vec<_>>(), vec!["XYZ260402C00100000".to_string()]);
    assert_eq!(r.rows[0].marked, 1);
    let fly: Vec<_> = r.breaks.iter().filter(|b| b.check == 2).collect();
    assert!(!fly.is_empty() && fly.iter().all(|b| b.marked), "{:?}", r.breaks);
    assert_eq!(r.rows[0].clean, r.breaks.iter().filter(|b| !b.marked).count());
    // Marking off: no quote is marked and no break is flagged.
    let r0 = check_chain(&snap(v), true, &mut zero, &CheckOpts { min_size: 0.0, iv_mark: 0.0, otm: false }).unwrap();
    assert!(r0.marked.is_empty() && r0.breaks.iter().all(|b| !b.marked));
    assert_eq!(r0.breaks.len(), r.breaks.len(), "the marker flags; it does not remove");
}

#[test]
fn the_european_indexes_are_a_list() {
    for t in ["SPX", "spx", "XSP", "NDX", "RUT", "VIX"] {
        assert!(is_european(t), "{t}");
    }
    assert!(!is_european("IBM") && !is_european("SPY") && !is_european("QQQ"));
}

#[test]
fn compare_gives_the_breaks_that_stay() {
    let mut d1 = clean();
    let i = pos(&d1, 100.0, true, "2026-01-16");
    d1[i].bid = Some(7.0);
    d1[i].ask = Some(7.2);
    let mut d2 = d1.clone();
    let j = pos(&d1, 100.0, false, "2026-01-16");
    d1[j].bid = Some(5.5); // a calendar break of day 1 that is not on day 2
    d1[j].ask = Some(5.6);
    let (a, b) = (run(d1), run(d2.split_off(0)));
    let c = compare(&a, &b, "2026-01-02", "2026-01-03");
    assert!(c.total >= 3);
    assert_eq!(c.stay.len(), c.total - 1, "one break of day 1 is not on day 2");
    assert_eq!(c.expired, 0);
    assert!(c.stay.iter().any(|(x, s2)| x.check == 2 && (x.size - 0.9).abs() < 1e-9 && (s2 - 0.9).abs() < 1e-9));
    // After the first expiry the breaks of its series cannot stay.
    let c2 = compare(&a, &b, "2026-01-02", "2026-01-16");
    assert!(c2.expired > 0);
    assert!(render_compare("XYZ", &c, 5).contains("stay"));
}

#[test]
fn the_strike_filter_keeps_the_out_of_the_money_quotes_and_those_near_the_forward() {
    // A European index chain: no spot, forward 100 from put-call parity (rate 0), strikes 90 to 110.
    let mut v = Vec::new();
    for k in [90.0f64, 95.0, 100.0, 105.0, 110.0] {
        let (c, p) = ((100.0 - k).max(0.0) + 2.0, (k - 100.0).max(0.0) + 2.0);
        add(&mut v, "SPX", "260116", "2026-01-16", true, k, c - 0.1, c + 0.1);
        add(&mut v, "SPX", "260116", "2026-01-16", false, k, p - 0.1, p + 0.1);
    }
    // The deep in-the-money call 90 has a low ask: bid 6.9 of the call 95 is above it (3.9).
    let i = pos(&v, 90.0, true, "2026-01-16");
    v[i].bid = Some(2.9);
    v[i].ask = Some(3.0);
    let mut s = snap(v);
    s.spot_price = None;
    let all = check_chain(&s, false, &mut zero, &CheckOpts { otm: false, ..CheckOpts::default() }).unwrap();
    assert_eq!(count(&all, 0), 1, "{:?}", all.breaks);
    assert!((all.breaks.iter().find(|b| b.check == 0).unwrap().size - 3.9).abs() < 1e-9, "{:?}", all.breaks);
    assert_eq!(all.breaks.len(), 2, "monotony 3.9 and butterfly 4.35");
    let f = check_chain(&s, false, &mut zero, &CheckOpts { otm: true, ..CheckOpts::default() }).unwrap();
    // Removed: the calls 90 and 95 (K < 99) and the puts 105 and 110 (K > 101).
    assert_eq!((f.otm_removed, f.otm_no_forward, f.quotes_used), (4, 0, 10));
    assert_eq!(f.rows[0].quotes_used, 6);
    assert_eq!(f.breaks.len(), 0);
    assert_eq!(breaks_with_removed_leg(&all, &f), 2, "both breaks of the run without the filter have the removed call 90");
}

#[test]
fn the_header_names_the_source_of_the_file() {
    let r = run(clean());
    let mut s = snap(clean());
    assert!(render("XYZ", &s, &r, true, 3).contains("a file with no source field is a Cboe delayed snapshot"));
    s.source = Some("alpaca".into());
    s.feed = Some("indicative".into());
    let text = render("XYZ", &s, &r, true, 3);
    assert!(text.contains("Alpaca indicative feed: modified quotes, not executable prices (#280)"));
    assert!(!text.contains("Cboe delayed snapshot"));
}

#[test]
fn index_info_names_are_in_the_european_list() {
    for name in ["SPX", "VIX"] {
        assert!(crate::market::option_history::index_info(name).is_some() && is_european(name), "{name}");
    }
    for name in ["NDXP", "XND", "RUTW", "VIXW", "DJX", "XEO", "SPXW"] {
        assert!(is_european(name), "{name}");
    }
    assert!(!is_european("OEX"), "OEX is American");
}

#[test]
fn a_calendar_break_expires_with_its_earlier_leg() {
    let mut d1 = clean();
    let i = pos(&d1, 100.0, false, "2026-01-16");
    d1[i].bid = Some(5.5);
    d1[i].ask = Some(5.6);
    let a = run(d1.clone());
    let b = run(d1);
    let cal: Vec<_> = a.breaks.iter().filter(|x| x.check == 3).collect();
    assert_eq!(cal.len(), 1);
    assert_eq!((cal[0].expiry.as_str(), cal[0].min_expiry.as_str()), ("2026-02-20", "2026-01-16"));
    // Day 2 is 2026-01-20: the first leg has expired, so the break cannot stay, although its series (2026-02-20) is alive.
    let c = compare(&a, &b, "2026-01-02", "2026-01-20");
    assert_eq!(c.expired, 1, "{:?}", c.expired);
}

#[test]
fn a_quote_with_no_bid_is_never_a_sell_leg_of_the_parity_bound() {
    // A negative rate (df above 1) makes S - K df negative for K above S. The call 110 has no bid (bid 0, ask 1.0).
    // Sold at bid 0, it would give 0 - ask 12.0 put - (100 - 110 x 1.13) = 12.4 above 0: a false break. The guard stops it.
    let mut v = Vec::new();
    add(&mut v, "XYZ", "260402", "2026-04-02", true, 110.0, 0.0, 1.0);
    add(&mut v, "XYZ", "260402", "2026-04-02", false, 110.0, 11.5, 12.0);
    let mut negative = |_: &str, _: f64| -> Result<f64, String> { Ok(-0.5) };
    let r = check_chain(&snap(v.clone()), true, &mut negative, &CheckOpts::default()).unwrap();
    assert_eq!((r.buy_only, r.rows[0].tests[4]), (1, 1));
    assert_eq!(count(&r, 4), 0, "{:?}", r.breaks);
    // With a bid of 0.5 the same quote is a sell leg and the break is there (0.5 - 12.0 + 24.4).
    v[0].bid = Some(0.5);
    let r2 = check_chain(&snap(v), true, &mut negative, &CheckOpts::default()).unwrap();
    assert_eq!(count(&r2, 4), 1, "{:?}", r2.breaks);
}

/// Calls 90/100/110: bid 7.0 of the middle is above 0.5 x 11.0 + 0.5 x 1.1 = 6.05, so one break of 0.95 with three legs.
#[test]
fn detail_shows_the_quotes_of_the_legs_of_the_largest_break() {
    let mut v = Vec::new();
    for (k, bid, ask) in [(90.0, 10.9, 11.0), (100.0, 7.0, 7.1), (110.0, 1.0, 1.1)] {
        add(&mut v, "XYZ", "260402", "2026-04-02", true, k, bid, ask);
    }
    let chain = snap(v);
    let rep = check_chain(&chain, true, &mut |_, _| Ok(0.0), &CheckOpts { iv_mark: 0.0, ..CheckOpts::default() }).unwrap();
    let text = render_detail(&chain, &rep, 1);
    assert!(text.contains("1. butterfly XYZ 2026-04-02 size 0.95\n"), "{text}");
    assert_eq!(text.lines().filter(|l| l.contains("bid ")).count(), 3, "{text}");
    assert!(text.contains("bid         7 ask       7.1"), "{text}");
    assert!(!render_detail(&chain, &rep, 0).contains("butterfly"));
}
