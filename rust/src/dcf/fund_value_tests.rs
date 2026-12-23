//! Fixed answers of `fund_value.rs`. Synthetic data; no network.

use super::*;

fn holding(name: &str, cat: &str, val: f64, balance: f64) -> Holding {
    Holding {
        name: name.into(),
        cusip: String::new(),
        isin: String::new(),
        val_usd: val,
        pct_val: 0.0,
        balance,
        units: "NS".into(),
        currency: "USD".into(),
        exchange_rt: None,
        ticker: String::new(),
        asset_cat: cat.into(),
        country: "US".into(),
        payoff: "Long".into(),
    }
}

fn line(name: &str, kind: Kind, weight: f64, model: Option<(f64, f64, f64, f64, f64)>) -> Line {
    let model = model.map(|(p10, p50, p90, mean, price)| Model { p10, p50, p90, mean, price });
    Line { name: name.into(), kind, weight, ticker: None, company: name.into(), rel: None, model, reason: String::new(), template: String::new() }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} is not {b}");
}

fn three() -> Vec<Line> {
    vec![
        line("A", Kind::Equity, 0.5, Some((60.0, 120.0, 180.0, 130.0, 100.0))),
        line("B", Kind::Equity, 0.3, Some((40.0, 50.0, 70.0, 55.0, 100.0))),
        line("C", Kind::Equity, 0.2, Some((15.0, 20.0, 25.0, 20.0, 20.0))),
    ]
}

#[test]
fn three_holdings_give_the_weighted_sum_and_the_two_limits() {
    let v = value(&three());
    // 0.5 x 1.2 + 0.3 x 0.5 + 0.2 x 1.0 = 0.95
    close(v.covered, 1.0);
    close(v.ratio, 0.95);
    close(v.covered_ratio.unwrap(), 0.95);
    // full dependence: 0.5 x 0.6 + 0.3 x 0.4 + 0.2 x 0.75 and 0.5 x 1.8 + 0.3 x 0.7 + 0.2 x 1.25
    close(v.full.0, 0.57);
    close(v.full.1, 1.36);
    // independence: the sum of the means -/+ the root of the sum of the squares of w (p90 - p10) / 2 = 0.3, 0.045, 0.05
    close(v.mean_ratio, 0.5 * 1.3 + 0.3 * 0.55 + 0.2);
    let half = (0.09f64 + 0.002025 + 0.0025).sqrt();
    close(v.independent.0, v.mean_ratio - half);
    close(v.independent.1, v.mean_ratio + half);
    assert!(v.is_fund_value() && !v.moved);
}

#[test]
fn one_holding_with_a_symmetric_value_gives_its_own_band_in_both_limits() {
    let v = value(&[line("A", Kind::Equity, 1.0, Some((60.0, 120.0, 180.0, 120.0, 100.0)))]);
    close(v.full.0, 0.6);
    close(v.independent.0, 0.6);
    close(v.full.1, 1.8);
    close(v.independent.1, 1.8);
}

#[test]
fn two_lines_of_one_company_are_one_unit_of_the_independence_limit() {
    let mut l = three();
    l[1].company = "A".into();
    let v = value(&l);
    close(v.independent.0, v.mean_ratio - ((0.3f64 + 0.045).powi(2) + 0.0025).sqrt());
}

#[test]
fn a_holding_with_no_model_counts_at_the_market_value() {
    let mut l = three();
    l[2].model = None;
    let v = value(&l);
    // 1 + 0.5 x 0.2 + 0.3 x (-0.5) = 0.95; the covered part alone (0.5 x 1.2 + 0.3 x 0.5) / 0.8
    close(v.covered, 0.8);
    close(v.ratio, 0.95);
    close(v.covered_ratio.unwrap(), 0.75 / 0.8);
    assert!(v.is_fund_value());
}

#[test]
fn a_low_covered_share_is_not_a_fund_value() {
    let mut l = three();
    l[1].model = None;
    let v = value(&l);
    close(v.covered, 0.7);
    assert!(!v.is_fund_value());
    l.iter_mut().for_each(|x| x.model = None);
    let v = value(&l);
    assert_eq!((v.covered_ratio, v.ratio), (None, 1.0));
}

#[test]
fn cash_and_liabilities_count_at_the_market_value() {
    let mut l = three();
    // 80% equity (A 0.4, B 0.24, C 0.16), 25% cash and 5% liabilities
    l.iter_mut().for_each(|x| x.weight *= 0.8);
    l.push(line("money market", Kind::Cash, 0.25, None));
    let v = value(&l);
    close(v.covered, 0.8);
    close(v.ratio, 1.0 + 0.8 * -0.05);
    assert_eq!(refusal(&l, 0.0), None);
}

#[test]
fn a_negative_model_value_is_zero() {
    let l = vec![line("A", Kind::Equity, 1.0, Some((-10.0, -1.0, 50.0, 5.0, 10.0)))];
    let v = value(&l);
    close(v.ratio, 0.0);
    assert_eq!(v.floored, 1);
}

#[test]
fn the_weights_move_only_when_each_equity_line_has_both_closes() {
    let mut l = three();
    l[0].rel = Some(2.0);
    l[1].rel = Some(1.0);
    assert!(!value(&l).moved);
    l[2].rel = Some(0.5);
    let v = value(&l);
    // values 1.0, 0.3, 0.1: net assets x 1.4
    close(v.nav_factor, 1.4);
    close(v.weights[0], 1.0 / 1.4);
    close(v.ratio, (1.0 * 1.2 + 0.3 * 0.5 + 0.1) / 1.4);
}

#[test]
fn refusals() {
    let with = |k: Kind, w: f64| {
        let mut l = three();
        l.push(line("X", k, w, None));
        l
    };
    assert!(refusal(&with(Kind::Short, -0.06), 0.0).unwrap().contains("short"));
    assert!(refusal(&three(), 0.06).unwrap().contains("derivatives"));
    assert_eq!(refusal(&three(), 0.05), None);
    assert!(refusal(&with(Kind::Other, 0.11), 0.0).unwrap().contains("bond, loan"));
    assert!(refusal(&with(Kind::Other, 0.06), 0.0).unwrap().contains("leveraged"));
    let half: Vec<Line> = three().into_iter().map(|x| Line { weight: x.weight * 0.4, ..x }).collect();
    assert!(refusal(&half, 0.0).unwrap().contains("not an equity fund"));
}

#[test]
fn kinds_and_the_notional_of_a_future() {
    assert_eq!(kind(&holding("a", "EC", 1.0, 1.0)), Kind::Equity);
    assert_eq!(kind(&holding("a", "STIV", 1.0, 1.0)), Kind::Cash);
    assert_eq!(kind(&holding("a", "DBT", 1.0, 1.0)), Kind::Other);
    assert_eq!(kind(&holding("a", "DE", -1.0, 1.0)), Kind::Derivative);
    let mut s = holding("a", "EC", 1.0, 1.0);
    s.payoff = "Short".into();
    assert_eq!(kind(&s), Kind::Short);
    let xml = "<genInfo><seriesId>S</seriesId></genInfo><repPdDate>2026-06-30</repPdDate>\
<invstOrSec><name>stock</name><valUSD>900</valUSD><assetCat>EC</assetCat></invstOrSec>\
<invstOrSec><name>future</name><valUSD>2</valUSD><pctVal>0</pctVal><assetCat>DE</assetCat><derivativeInfo><futrDeriv><notionalAmt>-70.0</notionalAmt></futrDeriv></derivativeInfo></invstOrSec>\
<invstOrSec><name>warrant</name><valUSD>3</valUSD><assetCat>DE</assetCat></invstOrSec>";
    close(derivative_exposure(xml), 73.0);
}

fn loaded(accession: &str, filed: &str, report_date: &str) -> Loaded {
    let xml = format!("<submissionType>NPORT-P</submissionType><genInfo><seriesId>S</seriesId></genInfo><repPdDate>{report_date}</repPdDate>");
    Loaded { accession: accession.into(), filed: filed.into(), report: crate::market::fund_holdings::parse_report(&xml).unwrap() }
}

#[test]
fn a_report_that_is_not_public_on_the_date_is_not_read() {
    let public = vec![loaded("0000000001-26-000001", "2026-05-28", "2026-03-31"), loaded("0000000001-26-000002", "2026-08-27", "2026-06-30")];
    let pick = |all: &[Loaded], d: &str| newest_public(all.to_vec(), d).map(|l| l.report.report_date);
    assert_eq!(pick(&public, "2026-08-26").as_deref(), Some("2026-03-31"));
    assert_eq!(pick(&public, "2026-08-27").as_deref(), Some("2026-06-30"));
    // poison: a later filing and a report with no filing date do not change the answer
    let mut poisoned = public.clone();
    poisoned.push(loaded("0000000001-26-000009", "2026-11-25", "2026-09-30"));
    poisoned.push(loaded("0000000001-26-000010", "", "2026-07-31"));
    assert_eq!(newest_public(poisoned, "2026-10-01"), newest_public(public, "2026-10-01"));
}

#[test]
fn names_of_a_report_match_the_names_of_the_sec_ticker_file() {
    for (a, b) in [("The Walt Disney Co", "Walt Disney Co"), ("Amazon.com Inc", "AMAZON COM INC"), ("JPMorgan Chase & Co", "JPMORGAN CHASE & CO"), ("Alphabet Inc Class A", "Alphabet Inc."), ("U.S. Bancorp", "US BANCORP \\DE\\"), ("Merck & Co Inc", "Merck & Co., Inc."), ("Public Storage", "Public Storage /DE/"), ("CRH plc", "CRH PUBLIC LTD CO")] {
        assert_eq!(name_key(a), name_key(b), "{a} / {b}");
    }
    assert_ne!(name_key("American Express Co"), name_key("American Electric Power Co Inc"));
    for (a, b) in [("DR Horton, Inc.", "HORTON D R INC /DE/"), ("JB Hunt Transport Services, Inc.", "HUNT J B TRANSPORT SERVICES INC"), ("Charles Schwab Corp. (The)", "SCHWAB CHARLES CORP"), ("A O Smith Corp.", "SMITH A O CORP")] {
        assert_eq!(sorted_key(a), sorted_key(b), "{a} / {b}");
    }
}

#[test]
fn a_ticker_needs_the_price_of_the_line() {
    let names = name_index(r#"{"0":{"cik_str":1,"ticker":"AAA","title":"Alpha Corp"},"1":{"cik_str":1,"ticker":"AAB","title":"Alpha Corp"}}"#).unwrap();
    let isin = HashMap::new();
    let series = |t: &str| {
        let c = if t == "AAB" { 10.0 } else { 100.0 };
        Some(vec![("2026-06-30".to_string(), c), ("2026-12-01".to_string(), c * 1.5)])
    };
    // the second class has the price of the line (10 = 1,000 / 100 shares)
    let split = [Split { ticker: "AAB".into(), ex_date: "2026-09-01".into(), old_rate: 1.0, new_rate: 2.0, factor: 2.0, kind: "forward".into(), sec_check: String::new() }];
    let m = Mapping { isin: &isin, names: &names, splits: &[], series: &series };
    let (l, now) = map_line(&holding("Alpha Corp", "EC", 1000.0, 100.0), 10_000.0, "2026-06-30", "2026-12-01", &m);
    assert_eq!((l.ticker.as_deref(), l.company.as_str(), now), (Some("AAB"), "1", Some(15.0)));
    close(l.weight, 0.1);
    close(l.rel.unwrap(), 1.5);
    // a split after the report date: the adjusted close 10 is a close of 20 on the report date
    let m = Mapping { isin: &isin, names: &names, splits: &split, series: &series };
    let (l, _) = map_line(&holding("Alpha Corp", "EC", 2000.0, 100.0), 10_000.0, "2026-06-30", "2026-12-01", &m);
    assert_eq!(l.ticker.as_deref(), Some("AAB"));
    let (l, _) = map_line(&holding("Alpha Corp", "EC", 5000.0, 100.0), 10_000.0, "2026-06-30", "2026-12-01", &m);
    assert_eq!((l.ticker, l.reason.as_str()), (None, "the price of the ticker is not the price of the line"));
    let (l, _) = map_line(&holding("Beta Ltd", "EC", 5000.0, 100.0), 10_000.0, "2026-06-30", "2026-12-01", &m);
    assert_eq!(l.reason, "no ticker for the name");
}

#[test]
fn the_premium_needs_a_dated_net_asset_value_and_the_close_of_that_date() {
    let s = vec![("2026-11-30".to_string(), 99.0), ("2026-12-01".to_string(), 101.0)];
    let (c, p) = premium(Some(100.0), Some("2026-12-01"), "2026-12-23", Some(&s)).unwrap();
    close(c, 101.0);
    close(p, 0.01);
    assert!(premium(None, None, "2026-12-23", Some(&s)).unwrap_err().contains("share count"));
    assert!(premium(Some(100.0), Some("2026-12-02"), "2026-12-23", Some(&s)).unwrap_err().contains("no close"));
    assert!(premium(Some(100.0), Some("2026-12-01"), "2026-11-30", Some(&s)).unwrap_err().contains("after"));
}
