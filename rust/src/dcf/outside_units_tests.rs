//! Fixed answers by hand, the point-in-time tests and the test that the rule off changes nothing.

use super::*;
use crate::dcf::auto::{build, BuildOptions};
use crate::dcf::auto::tests::{inputs, market, plain_rules, table};
use crate::dcf::outside_owners::check_lines;
use std::fs;

/// ACME of `auto_tests`: 6 fiscal years to 2025-12-31, 100M shares.
fn counts(units_mean: f64, dilution: f64) -> UnitCounts {
    held_counts(units_mean, dilution, 0.0)
}

fn held_counts(units_mean: f64, dilution: f64, in_dilution: f64) -> UnitCounts {
    UnitCounts { end: "2025-12-31".into(), filed: "2026-02-20".into(), listed: 100e6, units: 50e6, units_mean, dilution, in_dilution, source: "made".into() }
}

fn on() -> Rules {
    Rules { outside_units: true, ..plain_rules() }
}

#[test]
fn the_count_is_a_plus_b_plus_d_less_the_units_that_a_line_shows() {
    // no line: U = 0, also with a large d: 100 + 50 + 62 = 212M
    assert_eq!((counts(60e6, 62e6).held(), counts(60e6, 62e6).count()), (0.0, 212e6));
    // a line of 60M of the units in d 62M: 100 + 50 + 62 - 60 = 152M
    assert_eq!((held_counts(60e6, 62e6, 60e6).held(), held_counts(60e6, 62e6, 60e6).count()), (60e6, 152e6));
    // never more than d
    assert_eq!(held_counts(60e6, 5e6, 60e6).count(), 150e6);
    // "can hold units" from 0.9 x 60M = 54M, and not when a line shows them
    assert!(counts(60e6, 54e6).can_hold_units() && !counts(60e6, 53.9e6).can_hold_units() && !held_counts(60e6, 62e6, 60e6).can_hold_units());
    assert!((counts(60e6, 0.0).part() - 1.0 / 3.0).abs() < 1e-12);
}

#[test]
fn a_diluted_count_that_can_hold_units_keeps_the_warning() {
    let mut i = AutoInputs { outside_units: Some(counts(50e6, 50e6)), ..inputs() };
    let last = i.years.len() - 1;
    i.years[last].outside_profit = Some(40.0);
    i.years[last].net_income = Some(60.0);
    let text = check_lines([&i], &on());
    assert!(text[0].contains("can hold units"), "{text:?}");
    i.outside_units = Some(held_counts(50e6, 50e6, 50e6));
    assert!(check_lines([&i], &on()).is_empty());
}

#[test]
fn the_rule_off_changes_nothing_and_on_it_uses_the_count() {
    let plain = inputs();
    let with = AutoInputs { outside_units: Some(counts(50e6, 0.0)), ..plain.clone() };
    let run = |i: &AutoInputs, rules: &Rules| build(i, &table(), &[], &market(), rules, BuildOptions::default()).unwrap_or_else(|r| panic!("{r}"));
    let off = run(&plain, &plain_rules());
    let off_with = run(&with, &plain_rules());
    assert_eq!(off.toml, off_with.toml);
    assert_eq!(format!("{:?}", off.rows), format!("{:?}", off_with.rows));
    assert_eq!(check_lines([&with], &plain_rules()), check_lines([&plain], &plain_rules()));
    // the rule on and no counts: the same too
    assert_eq!(run(&plain, &on()).toml, off.toml);
    // the rule on: 100M + 50M = 150M shares
    let used = run(&with, &on());
    assert_eq!(off.summary.shares, 100e6);
    assert_eq!(used.summary.shares, 150e6);
    assert!(used.rows.iter().any(|e| format!("{e:?}").contains("outside units B 50.0M")));
}

#[test]
fn a_10k_of_a_different_year_is_not_used() {
    let old = AutoInputs { outside_units: Some(UnitCounts { end: "2024-12-31".into(), ..counts(50e6, 0.0) }), ..inputs() };
    assert_eq!(applied(&old, &on()), None);
    let near = AutoInputs { outside_units: Some(UnitCounts { end: "2025-12-27".into(), ..counts(50e6, 0.0) }), ..inputs() };
    assert!(applied(&near, &on()).is_some());
    let bank = AutoInputs { template: "bank".into(), ..near };
    assert_eq!(applied(&bank, &on()), None);
}

#[test]
fn other_owners_beside_the_units_keep_a_warning() {
    let mut i = AutoInputs { outside_units: Some(counts(50e6, 0.0)), ..inputs() };
    let last = i.years.len() - 1;
    // units are 1/3; outside profit 40 of 100: the rest 0.067 is below the limit 0.10
    i.years[last].outside_profit = Some(40.0);
    i.years[last].net_income = Some(60.0);
    assert!(check_lines([&i], &on()).is_empty());
    // 50 of 100: the rest is 0.167
    i.years[last].outside_profit = Some(50.0);
    i.years[last].net_income = Some(50.0);
    assert!(check_lines([&i], &on())[0].contains("other outside owners"));
}

/// An instance document with 100 class A shares, `units` class B shares and weighted counts of 90 and 95.
fn instance(units: f64) -> String {
    let context = |id: &str, start: bool, member: &str| {
        let segment = if member.is_empty() { String::new() } else { format!(r#"<segment><xbrldi:explicitMember dimension="us-gaap:StatementClassOfStockAxis">us-gaap:{member}</xbrldi:explicitMember></segment>"#) };
        let period = if start { "<startDate>2025-01-01</startDate><endDate>2025-12-31</endDate>" } else { "<instant>2025-12-31</instant>" };
        format!(r#"<context id="{id}"><entity><identifier scheme="s">1</identifier>{segment}</entity><period>{period}</period></context>"#)
    };
    let fact = |name: &str, c: &str, v: f64| format!(r#"<us-gaap:{name} contextRef="{c}" unitRef="u">{v}</us-gaap:{name}>"#);
    format!(
        r#"<xbrl xmlns="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:us-gaap="g" xmlns:dei="d"><unit id="u"><measure>xbrli:shares</measure></unit>{}{}{}{}<dei:DocumentPeriodEndDate contextRef="d">2025-12-31</dei:DocumentPeriodEndDate><dei:TradingSymbol contextRef="da">MADE</dei:TradingSymbol><us-gaap:EquityTextBlock contextRef="d">Holders of Units, together with an equal number of shares of Class B common stock, can exchange them for Class A common stock on a one-for-one basis.</us-gaap:EquityTextBlock>{}{}{}{}{}</xbrl>"#,
        context("d", true, ""),
        context("ia", false, "CommonClassAMember"),
        context("ib", false, "CommonClassBMember"),
        context("da", true, "CommonClassAMember"),
        fact("CommonStockSharesOutstanding", "ia", 100.0),
        fact("CommonStockSharesOutstanding", "ib", units),
        fact("MinorityInterest", "ia", 1.0),
        fact("WeightedAverageNumberOfSharesOutstandingBasic", "da", 90.0),
        fact("WeightedAverageNumberOfDilutedSharesOutstanding", "da", 95.0),
    )
}

/// The poison test and the truncation test of the attach step.
#[test]
fn a_later_10k_and_cut_facts_do_not_change_the_attached_counts() {
    let dir = std::env::temp_dir().join(format!("fa-outside-units-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let write = |accession: &str, units: f64| {
        let folder = dir.join("MADE").join("filings").join(accession);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("made-20251231_htm.xml"), instance(units)).unwrap();
    };
    let facts = |list: &[(&str, &str)]| {
        let list: Vec<_> = list.iter().map(|(a, filed)| serde_json::json!({"end": "2025-12-31", "val": 1.0, "form": "10-K", "accn": a, "filed": filed})).collect();
        fs::write(dir.join("MADE").join("company_facts.json"), serde_json::json!({"cik": 1, "facts": {"us-gaap": {"Assets": {"units": {"USD": list}}}}}).to_string()).unwrap();
    };
    let at = |date: &str| {
        let mut i = vec![AutoInputs { ticker: "MADE".into(), ..inputs() }];
        attach(&mut i, &dir, date, &[]).unwrap();
        i[0].outside_units.clone().map(|u| (u.listed, u.units, u.dilution, u.filed))
    };
    let (first, later) = (("0000000001-26-000001", "2026-02-20"), ("0000000001-27-000001", "2027-02-20"));
    write(first.0, 50.0);
    facts(&[first]);
    let clean = at("2026-03-01");
    assert_eq!(clean, Some((100.0, 50.0, 5.0, "2026-02-20".to_string())));
    assert_eq!(at("2026-02-19"), None);
    write(later.0, 9e9);
    facts(&[first, later]);
    assert_eq!(at("2026-03-01"), clean);
    assert_eq!(at("2027-03-01").map(|x| x.1), Some(9e9));
    facts(&[first]);
    assert_eq!(at("2026-03-01"), clean);
    fs::remove_dir_all(&dir).ok();
}
