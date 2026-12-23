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
    /// Further facts: (concept, members as (axis, member), value, a fact of the year and not of the date).
    pub extra: Vec<(&'static str, Vec<(&'static str, &'static str)>, f64, bool)>,
}

impl Default for Made {
    fn default() -> Self {
        Made { units: (50.0, 70.0), class_b_eps: 0.0, nci: 10.0, sentence: "The holders of the LLC Units, together with an equal number of shares of Class B common stock, can exchange them for shares of Class A common stock on a one-for-one basis.", extra: Vec::new() }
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
    let extra_contexts: String = m.extra.iter().enumerate().map(|(k, (_, members, _, flow))| context(&format!("x{k}"), year.filter(|_| *flow), END, members)).collect();
    let extra: String = m.extra.iter().enumerate().map(|(k, (name, _, value, _))| format!(r#"<us-gaap:{name} contextRef="x{k}" unitRef="u">{value}</us-gaap:{name}>"#)).collect();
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
    format!(r#"<xbrl xmlns="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:us-gaap="g" xmlns:dei="d" xmlns:x="x"><unit id="u"><measure>xbrli:shares</measure></unit>{contexts}{extra_contexts}{facts}{extra}</xbrl>"#)
}

#[test]
fn the_vote_only_class_is_the_units_and_the_listed_class_is_not() {
    let r = read(&instance(&Made::default())).unwrap();
    // B at the start 70, at the end 50: mean 60. d = 95 - 90.
    assert_eq!(r.counts, Some(Counts { listed: 100.0, units: 50.0, units_mean: 60.0, dilution: 5.0, in_dilution: 0.0 }), "{}", r.reason);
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

const HOLDER: &str = "OwnershipAxis";
const COUNT: &str = "CommonUnitOutstanding";

fn unit(member: &'static str, value: f64) -> (&'static str, Vec<(&'static str, &'static str)>, f64, bool) {
    (COUNT, vec![(HOLDER, member)], value, false)
}

/// No vote-only class: only the unit counts can give B.
fn units_only(extra: Vec<(&'static str, Vec<(&'static str, &'static str)>, f64, bool)>) -> Reading {
    read(&instance(&Made { units: (0.0, 0.0), extra, ..Default::default() })).unwrap()
}

#[test]
fn the_unit_count_of_the_outside_owners_is_the_one_that_is_not_the_parent_and_not_a_total() {
    // parent 100 = A, total 140 = A + 40: B = 40, with the mean of B at 40 (no prior count)
    let r = units_only(vec![unit("ParentUnitsMember", 100.0), unit("OtherHoldersMember", 40.0), unit("AllUnitsMember", 140.0)]);
    assert_eq!(r.counts.map(|c| (c.listed, c.units, c.units_mean)), Some((100.0, 40.0, 40.0)), "{}", r.reason);
    assert_eq!(r.unit_fact.as_deref(), Some("CommonUnitOutstanding[Ownership=OtherHolders] 40"));
    // one count with no parent count and no total can be the total
    let alone = units_only(vec![unit("OperatingCompanyMember", 140.0)]);
    assert!(alone.counts.is_none() && alone.reason.contains("can be the total"), "{}", alone.reason);
    // the member says that the owner is not the parent
    let named = units_only(vec![unit("NoncontrollingHoldersMember", 40.0)]);
    assert_eq!(named.counts.map(|c| c.units), Some(40.0));
    // two different counts beside the parent
    let two = units_only(vec![unit("ParentUnitsMember", 100.0), unit("OtherHoldersMember", 40.0), unit("MoreHoldersMember", 20.0)]);
    assert!(two.counts.is_none() && two.reason.contains("more than one"), "{}", two.reason);
    // share awards are not units of an owner, and a fact with no member is not one of an owner
    let award = units_only(vec![unit("ParentUnitsMember", 100.0), unit("RestrictedStockUnitsMember", 40.0), (COUNT, vec![], 140.0, false)]);
    assert!(award.counts.is_none(), "{:?}", award.counts);
}

#[test]
fn the_units_come_first_and_a_difference_from_the_vote_only_shares_gives_no_number() {
    // A = 100, vote-only shares 50 (part 0.333)
    let with = |b: f64| read(&instance(&Made { extra: vec![unit("ParentUnitsMember", 100.0), unit("OtherHoldersMember", b)], ..Default::default() })).unwrap();
    // 50.5 gives 0.336: within 1 point, the unit count is used
    assert_eq!(with(50.5).counts.map(|c| c.units), Some(50.5));
    // 40 gives 0.286: no number
    let far = with(40.0);
    assert!(far.counts.is_none() && far.reason.contains("the two differ"), "{}", far.reason);
}

#[test]
fn units_leave_the_diluted_count_only_when_a_line_shows_them() {
    // d = 5, Bm = 60
    let with = |concept: &'static str, members: Vec<(&'static str, &'static str)>, value: f64| {
        read(&instance(&Made { extra: vec![(concept, members, value, true)], ..Default::default() })).unwrap()
    };
    let class = |m: &'static str| vec![("StatementClassOfStockAxis", m)];
    let exchange = "IncrementalCommonSharesAttributableToDilutiveEffectOfExchangeableShares";
    let held = |r: &Reading| r.counts.as_ref().map(|c| c.in_dilution);
    // the line shows 3 units; a line above d takes d only
    assert_eq!(held(&with(exchange, vec![], 3.0)), Some(3.0));
    assert_eq!(held(&with(exchange, vec![], 50.0)), Some(5.0));
    assert!(with(exchange, vec![], 3.0).dilution_line.unwrap().contains("ExchangeableShares"));
    // share awards, an antidilutive count and a line with no unit word are not such a line
    assert_eq!(held(&with("IncrementalCommonSharesAttributableToShareBasedPaymentArrangements", class("RestrictedStockUnitsMember"), 3.0)), Some(0.0));
    assert_eq!(held(&with("AntidilutiveSecuritiesExcludedFromComputationOfEarningsPerShareAmount", class("LlcUnitsMember"), 3.0)), Some(0.0));
    assert_eq!(held(&with("IncrementalCommonSharesAttributableToConversionOfDebtSecurities", vec![], 3.0)), Some(0.0));
    // under the share-based concept, the units count only from 0.9 x 60 = 54
    let share_based = "IncrementalCommonSharesAttributableToShareBasedPaymentArrangements";
    assert_eq!(held(&with(share_based, class("ClassBUnitsMember"), 53.0)), Some(0.0));
    assert_eq!(held(&with(share_based, class("ClassBUnitsMember"), 54.0)), Some(5.0));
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
