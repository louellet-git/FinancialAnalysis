//! Tests of the reader of the outside units on made-up instance documents, with numbers that a person can add by hand.

use super::*;
use std::fs;

const END: &str = "2025-12-31";

fn context(id: &str, start: Option<&str>, end: &str, members: &[(&str, &str)]) -> String {
    let segment: String = members.iter().map(|(a, m)| format!(r#"<xbrldi:explicitMember dimension="us-gaap:{a}">x:{m}</xbrldi:explicitMember>"#)).collect();
    let segment = if segment.is_empty() { segment } else { format!("<segment>{segment}</segment>") };
    let period = match start {
        Some(s) => format!("<startDate>{s}</startDate><endDate>{end}</endDate>"),
        None => format!("<instant>{end}</instant>"),
    };
    format!(r#"<context id="{id}"><entity><identifier scheme="s">1</identifier>{segment}</entity><period>{period}</period></context>"#)
}

pub(crate) struct Made {
    /// B at the end and at the start of the year.
    pub units: (f64, f64),
    pub class_b_eps: f64,
    pub nci: f64,
    pub sentence: &'static str,
}

impl Default for Made {
    fn default() -> Self {
        Made { units: (50.0, 70.0), class_b_eps: 0.0, nci: 10.0, sentence: "The holders of the LLC Units, together with an equal number of shares of Class B common stock, can exchange them for shares of Class A common stock on a one-for-one basis." }
    }
}

/// A company with 100 listed class A shares, `units` class B shares, and weighted counts of 90 (basic) and 95 (diluted).
pub(crate) fn instance(m: &Made) -> String {
    let axis = "StatementClassOfStockAxis";
    let year = Some("2025-01-01");
    let contexts = [
        context("d", year, END, &[]),
        context("i", None, END, &[]),
        context("ia", None, END, &[(axis, "CommonClassAMember")]),
        context("ib", None, END, &[(axis, "CommonClassBMember")]),
        context("pb", None, "2024-12-31", &[(axis, "CommonClassBMember")]),
        context("da", year, END, &[(axis, "CommonClassAMember")]),
        context("db", year, END, &[(axis, "CommonClassBMember")]),
    ]
    .concat();
    let fact = |name: &str, context: &str, value: f64| format!(r#"<us-gaap:{name} contextRef="{context}" unitRef="u">{value}</us-gaap:{name}>"#);
    let facts = [
        format!(r#"<dei:DocumentPeriodEndDate contextRef="d">{END}</dei:DocumentPeriodEndDate>"#),
        r#"<dei:TradingSymbol contextRef="da">MADE</dei:TradingSymbol>"#.to_string(),
        format!(r#"<us-gaap:StockholdersEquityNoteDisclosureTextBlock contextRef="d">&lt;p&gt;{}&lt;/p&gt;</us-gaap:StockholdersEquityNoteDisclosureTextBlock>"#, m.sentence),
        fact("CommonStockSharesOutstanding", "ia", 100.0),
        fact("CommonStockSharesOutstanding", "ib", m.units.0),
        fact("CommonStockSharesOutstanding", "pb", m.units.1),
        fact("EarningsPerShareBasic", "da", 2.0),
        fact("EarningsPerShareBasic", "db", m.class_b_eps),
        fact("MinorityInterest", "i", m.nci),
        fact("WeightedAverageNumberOfSharesOutstandingBasic", "da", 90.0),
        fact("WeightedAverageNumberOfDilutedSharesOutstanding", "da", 95.0),
    ]
    .concat();
    format!(r#"<xbrl xmlns="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:us-gaap="g" xmlns:dei="d" xmlns:x="x">{contexts}{facts}</xbrl>"#)
}

#[test]
fn the_vote_only_class_is_the_units_and_the_listed_class_is_not() {
    let r = read(&instance(&Made::default())).unwrap();
    // B at the start 70, at the end 50: mean 60. d = 95 - 90.
    assert_eq!(r.counts, Some(Counts { listed: 100.0, units: 50.0, units_mean: 60.0, dilution: 5.0 }), "{}", r.reason);
    assert_eq!(r.listed_classes, vec![("CommonClassA".to_string(), 100.0)]);
    assert_eq!(r.unit_classes, vec![("CommonClassB".to_string(), 50.0)]);
}

#[test]
fn a_failed_condition_gives_no_number_and_a_reason() {
    let of = |m: Made| read(&instance(&m)).unwrap();
    // class B with its own earnings per share has an economic right
    let two = of(Made { class_b_eps: 2.0, ..Default::default() });
    assert_eq!((two.counts, two.unit_classes.len(), two.listed_classes.len()), (None, 0, 2));
    assert!(two.reason.contains("without an economic right"));
    let no_nci = of(Made { nci: 0.0, ..Default::default() });
    assert_eq!((no_nci.counts.clone(), no_nci.reason.contains("noncontrolling")), (None, true));
    let no_change = of(Made { sentence: "The holders of the LLC Units cannot sell them.", ..Default::default() });
    assert_eq!((no_change.counts.clone(), no_change.reason.contains("one for one")), (None, true));
}

#[test]
fn a_vote_only_class_that_does_not_go_with_units_is_not_counted() {
    // votes in proportion to the units, one share for a holder: the count of the shares is not the count of the units
    let r = read(&instance(&Made { sentence: "The holders of the Units can exchange them for shares on a one-for-one basis. Each holder of Units has a share of Class B common stock.", ..Default::default() })).unwrap();
    assert_eq!((r.counts.clone(), r.reason.contains("pairs")), (None, true), "{}", r.reason);
    let v = class_pattern("CommonClassV1Member").unwrap();
    assert!(pairs_with_units("Class V-1 shares are exchangeable, along with units, into an equal number of shares", &v));
    assert!(!pairs_with_units("Class V-3 shares go with an equal number of units", &v));
    assert_eq!((class_key("CommonClassAMember"), class_key("ClassACommonStockAndNonVotingCommonStockMember")), ("classa".to_string(), "classaandnonvoting".to_string()));
}

#[test]
fn the_sentence_needs_the_units_the_change_and_the_ratio() {
    assert!(one_for_one(&sentences("LLC Common Units are exchangeable into shares of Class A common stock on a one -t o-one basis")[0]));
    assert!(one_for_one("Each share of Class C Common Stock (together with a corresponding Unit) is exchangeable for one share of Class A Common Stock"));
    assert!(one_for_one("holders may redeem their LLC Interests on a one-for-one basis"));
    assert!(!one_for_one("Each RSU Unit settles on a one-for-one basis"));
    assert!(!one_for_one("Class B shares are convertible into Class A shares on a one-for-one basis"));
    assert!(!one_for_one("The holders exchange their Units for cash"));
    assert!(one_for_one("Members may redeem OpCo Units for Class A shares at a redemption ratio of one Class A share for each OpCo Unit redeemed"));
    assert!(one_for_one(&sentences("Class B Units together with the Class B Shares are convertible to Class A Shares on a one -for-one basis")[0]));
    assert!(one_for_one("Class V shares are exchangeable, along with common units, into an equal number of the Company's Class A Common Stock"));
    assert!(!one_for_one("Restricted stock units convert into shares on a one-for-one basis at redemption"));
    assert_eq!(sentences("Units may be exchanged for Made Inc. Class A common stock. Next").len(), 2);
}

#[test]
fn a_later_10k_and_cut_facts_do_not_change_the_variables_at_a_date() {
    let registry = Registry::embedded().unwrap();
    let dir = std::env::temp_dir().join(format!("mapcheck-units-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let write = |accession: &str, m: &Made| {
        let folder = dir.join("MADE").join("filings").join(accession);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("made-20251231_htm.xml"), instance(m)).unwrap();
    };
    let fact = |accession: &str, filed: &str| serde_json::json!({"end": END, "val": 1.0, "form": "10-K", "accn": accession, "filed": filed});
    let facts = |list: Vec<serde_json::Value>| {
        let v = serde_json::json!({"cik": 1, "facts": {"us-gaap": {"Assets": {"units": {"USD": list}}}}});
        fs::write(dir.join("MADE").join("company_facts.json"), v.to_string()).unwrap();
    };
    let value = |date: &str| period(&registry, &dir, "MADE", date).map(|p| (p.get(&registry, OUTSIDE_UNITS), p.get(&registry, LISTED_SHARES), p.get(&registry, UNIT_DILUTION), p.filed.clone()));

    write("0000000001-26-000001", &Made::default());
    facts(vec![fact("0000000001-26-000001", "2026-02-20")]);
    let clean = value("2026-03-01");
    assert_eq!(clean, Some((Some(50.0), Some(100.0), Some(5.0), Some("2026-02-20".to_string()))));
    assert_eq!(value("2026-02-19"), None, "not filed yet");

    // poison: a later 10-K with an absurd B
    write("0000000001-27-000001", &Made { units: (9e9, 9e9), ..Default::default() });
    facts(vec![fact("0000000001-26-000001", "2026-02-20"), fact("0000000001-27-000001", "2027-02-20")]);
    assert_eq!(value("2026-03-01"), clean);
    assert_eq!(value("2027-03-01").unwrap().0, Some(9e9));
    // truncation: the facts cut at the date give the same
    facts(vec![fact("0000000001-26-000001", "2026-02-20")]);
    assert_eq!(value("2026-03-01"), clean);
    fs::remove_dir_all(&dir).ok();
}
