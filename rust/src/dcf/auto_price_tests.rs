//! Tests of `fa dcf price` on small data made by hand. No network and no cache.

use super::super::auto::tests::{market, plain_rules, synthetic, table};
use super::super::auto_implied::list_premium;
use super::*;

fn cfg_of(t: &super::super::calibrate::ProcessTable) -> ImpliedConfig<'_> {
    ImpliedConfig { table: t, fade: &[], rules: plain_rules(), cache: None }
}

#[test]
fn the_price_of_the_stock_does_not_move_its_market_premium() {
    let list = synthetic(45);
    let t = table();
    let cfg = cfg_of(&t);
    let price_of = |t: &str| 8.0 + 4.0 * t[1..].parse::<f64>().unwrap();
    let base = move |t: &str| Market { price: Some(price_of(t)), price_source: "test".into(), ..market() };
    let a = two_values("T04", &list, &base, &HashMap::new(), &cfg, 200, 7).unwrap();
    // the premium is the premium of the list WITHOUT the stock
    let others: Vec<AutoInputs> = list.iter().filter(|i| i.ticker != "T04").cloned().collect();
    let without = list_premium(&others, &base, &cfg).unwrap().unwrap();
    assert_eq!(a.premium_list, without.found);
    assert_eq!(a.n_list, without.n);
    // the price of the stock times 3 (and divided by 3): the premium does not move, the price on the page does
    for f in [3.0, 1.0 / 3.0] {
        let moved = move |t: &str| Market { price: Some(price_of(t) * if t == "T04" { f } else { 1.0 }), price_source: "test".into(), ..market() };
        let b = two_values("T04", &list, &moved, &HashMap::new(), &cfg, 200, 7).unwrap();
        assert_eq!(b.premium_list, a.premium_list);
        assert!((b.price - a.price * f).abs() < 1e-9);
    }
    // the internal value is the value at our premium, and the band of our model is in order
    assert_eq!(a.premium_model, plain_rules().erp.0);
    let q = a.band.unwrap();
    assert!(q[0] <= q[2] && q[2] <= q[4]);
    // a ticker with no facts is an error, not a value
    assert!(two_values("NONE", &list, &base, &HashMap::new(), &cfg, 200, 7).is_err());
    // a list with fewer than MIN_LIST other stocks with a value and a price gives no market premium
    let small = synthetic(9);
    let err = two_values("T04", &small, &base, &HashMap::new(), &cfg, 200, 7).unwrap_err();
    assert!(err.0.contains("at least 30"), "{}", err.0);
}

#[test]
fn the_close_of_the_stock_moves_its_two_values_only_through_the_equity_weight() {
    let list = synthetic(45);
    let t = table();
    let price_of = |t: &str| 8.0 + 4.0 * t[1..].parse::<f64>().unwrap();
    let run = |w1: bool, f: f64| {
        let rules = Rules { equity_weight_one: w1, ..plain_rules() };
        let cfg = ImpliedConfig { table: &t, fade: &[], rules, cache: None };
        let m = move |t: &str| Market { price: Some(price_of(t) * if t == "T04" { f } else { 1.0 }), price_source: "test".into(), ..market() };
        two_values("T04", &list, &m, &HashMap::new(), &cfg, 200, 7).unwrap()
    };
    // with an equity weight of 1 the close does not enter: both values stay
    let a = run(true, 1.0);
    for f in [3.0, 1.0 / 3.0] {
        let b = run(true, f);
        assert_eq!((b.internal, b.mtm, b.premium_list), (a.internal, a.mtm, a.premium_list));
    }
    // with the weight from the price (the rule of the engine): both values move; the size is printed
    let base = run(false, 1.0);
    for f in [3.0, 1.0 / 3.0] {
        let b = run(false, f);
        assert_eq!(b.premium_list, base.premium_list);
        assert!(b.internal != base.internal, "the close enters the internal value through the equity weight");
        eprintln!("close x {f:.3}: internal {:.4} -> {:.4} ({:+.2}%), mark-to-market {:?} -> {:?}", base.internal, b.internal, (b.internal / base.internal - 1.0) * 100.0, base.mtm, b.mtm);
    }
}

#[test]
fn the_sector_median_uses_the_other_stocks_of_the_sector() {
    let list = synthetic(45);
    let t = table();
    let cfg = cfg_of(&t);
    let price_of = |t: &str| 8.0 + 4.0 * t[1..].parse::<f64>().unwrap();
    let base = move |t: &str| Market { price: Some(price_of(t)), price_source: "test".into(), ..market() };
    // two sectors by the parity of the number; T04 is in "Even"
    let groups: HashMap<String, (String, String)> = list.iter().map(|i| {
        let k: usize = i.ticker[1..].parse().unwrap();
        (i.ticker.clone(), (if k % 2 == 0 { "Even" } else { "Odd" }.to_string(), String::new()))
    }).collect();
    let v = two_values("T04", &list, &base, &groups, &cfg, 200, 7).unwrap();
    assert_eq!(v.sector, "Even");
    // the other even stocks with a value and a price: the standard template only (k % 5 == 3 is a bank)
    let expected = (0..45).filter(|k| k % 2 == 0 && k % 5 != 3 && *k != 4).count();
    assert!(v.n_sector > 0 && v.n_sector <= expected, "{} of {expected}", v.n_sector);
    assert!(v.sector_median.is_some_and(|m| m.is_finite() && m > 0.0));
}

fn two(internal: f64, mtm: Option<f64>, price: f64) -> TwoValues {
    TwoValues {
        ticker: "ACME".into(),
        sector: "BusEq".into(),
        price,
        internal,
        premium_model: 0.0441,
        mtm,
        premium_list: Found { x: 0.0283, bound: Bound::Exact, monotone: true },
        n_list: 430,
        sector_median: Some(0.91),
        n_sector: 40,
        band: Some([60.0, 90.0, 120.0, 150.0, 200.0]),
        paths: 2000,
        large_acquirer: false,
        captive_finance: None,
    }
}

#[test]
fn the_position_uses_the_lower_and_the_higher_value() {
    // the internal value is the lower one (a market premium below ours)
    assert_eq!(two(100.0, Some(150.0), 125.0).position(), Position::At { x: 0.5, lower: "internal", higher: "mark-to-market" });
    // the mark-to-market value is the lower one (a market premium above ours): the position does not change sign
    assert_eq!(two(150.0, Some(100.0), 125.0).position(), Position::At { x: 0.5, lower: "mark-to-market", higher: "internal" });
    assert!(matches!(two(100.0, Some(150.0), 90.0).position(), Position::At { x, .. } if (x + 0.2).abs() < 1e-12));
    assert!(matches!(two(150.0, Some(100.0), 175.0).position(), Position::At { x, .. } if (x - 1.5).abs() < 1e-12));
    // two values closer than 2% of the price: no position
    assert_eq!(two(100.0, Some(101.9), 100.0).position(), Position::Narrow);
    assert_eq!(two(100.0, None, 100.0).position(), Position::None);
}

#[test]
fn the_page_has_the_title_the_answer_the_two_tables_and_the_status() {
    let m = PageMeta { price_date: "2026-11-27".into(), close: "close of 2026-11-27 (last on or before 2026-11-27)".into(), list: "S&P 500".into(), weight_fixed_point: false, curve: "par 2026-11-27 (10-year zero 4.90%)".into(), curve_after_close: None, fiscal_end: "2025-12-31".into(), filed: "2026-02-24".into(), balance: "2026-09-30 (10-Q)".into(), base: "the four quarters to 2026-09-30 (rule base_roll on)".into(), engine: "abc1234".into(), store: "2d4619d".into(), newest_close_old: false };
    let p = page_text(&two(100.0, Some(150.0), 125.0), &m);
    assert!(p.starts_with("# Price Check: ACME\n\n*"));
    assert!(p.contains("**between the two values**: 50% of the way from the internal value to the mark-to-market value."));
    assert!(p.contains("At this close the price is 17% below the value at the market's own premium and 25% above our internal value. A measurement, not a recommendation."));
    assert!(p.contains("| Internal value | 4.41% (ours) | US$100.00 |"));
    assert!(p.contains("| Mark-to-market value | 2.83% (the list, 430 stocks) | US$150.00 |"));
    assert!(p.contains("| Mark-to-market value / price | 1.20 |"));
    assert!(p.contains("| Our model, P10 / P50 / P90 (our premium) | US$60.00 / US$120.00 / US$200.00 |"));
    assert!(p.contains("**Table 1: ") && p.contains("**Table 2: The stock against the median of the list") && p.contains("never becomes an input"));
    assert!(p.contains("| Price, close of 2026-11-27 | | US$125.00 |"), "the close label has no repeat");
    assert!(p.contains("against its close of 2026-11-27, from"));
    assert!(!p.contains("last close in the data store") && !p.contains("different dates"));
    assert!(p.contains("business equipment (BusEq), 40 stocks; the sector by the SIC code of today"));
    // 150 / 125 = 1.20 against the median 0.91 of the sector: more value for each dollar, so priced LOWER than the median
    assert!(p.contains("ACME (1.20) is above the median of its sector (0.91): against the model, ACME is priced lower than the median stock of its sector."));
    assert!(p.contains("The internal value (US$100.00) is the value of one path with each input at its mean. The P50 (US$120.00) is the middle of 2000 simulated paths"));
    assert!(p.contains("Here the internal value is below the P50."));
    assert!(p.contains("**Why the range is wide.** The P10 to P90 (US$60.00 to US$200.00)") && !p.contains("large acquirer"));
    assert!(p.contains("moves from day to day with the prices, on the same engine"));
    assert!(p.contains("not point in time") && p.contains("not a value") && p.contains("The close of the stock enters both values"));
    assert!(page_text(&two(100.0, Some(150.0), 125.0), &PageMeta { weight_fixed_point: true, ..m.clone() }).contains("does not enter the two values"));
    assert!(p.trim_end().lines().last().unwrap().starts_with("Status: facts of the fiscal year to 2025-12-31 (filed 2026-02-24), balance sheet 2026-09-30 (10-Q); base: the four quarters to 2026-09-30 (rule base_roll on); curve par 2026-11-27 (10-year zero 4.90%); engine abc1234, data store 2d4619d"));
    assert!(page_text(&two(100.0, Some(101.0), 100.0), &m).contains("**band too narrow**"));
    // a negative amount has its sign before the currency
    let mut neg = two(100.0, Some(150.0), 125.0);
    neg.band = Some([-0.34, 0.0, 90.0, 120.0, 400.0]);
    assert!(page_text(&neg, &m).contains("| Our model, P10 / P50 / P90 (our premium) | -US$0.34 / US$90.00 / US$400.00 |"));
    assert!(page_text(&two(100.0, None, 100.0), &m).contains("no value at the market premium"));
    // above both values: the gap in words and the plain answer (the IBM case of 2026-11-25: 243.47 against 227.38 and 187.24)
    let ibm = TwoValues { large_acquirer: true, ..two(187.24, Some(227.38), 243.47) };
    let q = page_text(&ibm, &PageMeta { newest_close_old: true, curve_after_close: Some("2026-12-01".into()), ..m.clone() });
    assert!(q.contains("**above both values**: 40% of the gap between the two values above the higher value."), "{q}");
    assert!(q.contains("At this close the engine gives no reason to buy: the price is 7% above the value at the market's own premium and 30% above our internal value. A measurement, not a recommendation."));
    assert!(q.contains("The model also warns \"large acquirer\""));
    assert!(q.contains("The page is on the close of 2026-11-27, the last close in the data store.\n\nThe yield curve is of 2026-12-01, later than the close of 2026-11-27: the values and the price have different dates.\n"));
    // below both values
    assert!(page_text(&two(150.0, Some(140.0), 130.0), &m).contains("**below both values**: 100% of the gap between the two values below the lower value."));
}

#[test]
fn the_close_label_and_the_sector_words() {
    assert_eq!(close_label("close of 2026-11-25 (last on or before 2026-11-25)"), "close of 2026-11-25");
    assert_eq!(close_label("close of 2026-11-25 (last on or before 2026-11-27)"), "close of 2026-11-25 (last on or before 2026-11-27)");
    assert_eq!(sector_words("Money"), "finance (Money)");
    assert_eq!(sector_words("XYZ"), "XYZ");
}

#[test]
fn the_page_names_the_base_and_the_state_of_the_rule() {
    let on = Rules::default();
    let off = Rules { base_roll: false, ..Rules::default() };
    assert_eq!(base_text(None, &on), "the last fiscal year (rule base_roll on; it applies to the standard model only)");
    assert_eq!(base_text(None, &off), "the last fiscal year (rule base_roll off)");
}

#[test]
fn the_page_has_the_captive_finance_sentence_only_with_the_label() {
    let v = two(187.24, Some(227.38), 243.47);
    let m = PageMeta::default();
    assert!(!page_text(&v, &m).contains("captive"));
    let label = super::super::auto::CaptiveFinance { balance: Some(0.4), flow: Some(0.2) };
    let page = page_text(&TwoValues { captive_finance: Some(label), ..v }, &m);
    assert!(page.contains(&format!("**Warning:** {}.\n", label.text())), "{page}");
    assert!(page.contains("captive finance arm: one cash-flow model of the total does not fit this company (finance receivables 40.0%"));
}
