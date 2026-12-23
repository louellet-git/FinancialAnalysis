//! Fixed answers of the outside owners (design `analysis/priors/outside_owners_design_2026-12-23.md`, section 8). No network,
//! no cache; the facts are made by hand.

use super::super::auto::tests::{inputs, market, table};
use super::super::auto::{build, AutoInputs, AutoModel, BuildOptions, Rules};
use super::*;
use mapcheck::facts::{CompanyFacts, Forms};
use mapcheck::mapper::resolve_period;

fn p(outside: f64, listed: f64) -> Profit {
    Profit { outside: Some(outside), listed: Some(listed) }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} against {b}");
}

/// N and A of five years: A = 100 each year, N = 10, 20, 30, 40, 70.
fn five() -> Vec<Profit> {
    [10.0, 20.0, 30.0, 40.0, 70.0].map(|n| p(n, 100.0 - n)).to_vec()
}

#[test]
fn the_method_and_the_last_year_have_the_hand_calculated_numbers() {
    assert_eq!(METHOD, Candidate::Sum3);
    let y = five();
    close(raw_part(&y, Candidate::LastYear).unwrap(), 0.70);
    close(raw_part(&y, Candidate::Sum3).unwrap(), 140.0 / 300.0);
    // the method uses the years that exist, two at least; the last year needs one
    let one = [Profit::default(), p(30.0, 70.0)];
    close(raw_part(&one, Candidate::LastYear).unwrap(), 0.30);
    assert_eq!(raw_part(&one, Candidate::Sum3), None);
    assert_eq!(raw_part(&[p(30.0, 70.0), Profit::default()], Candidate::LastYear), None);
    // a sum of A of 0 or less gives no number
    assert_eq!(raw_part(&[p(5.0, -55.0), p(5.0, 5.0)], Candidate::Sum3), None);
}

#[test]
fn the_part_is_cut_to_0_and_95_percent_and_below_2_percent_is_0() {
    close(cut_part(1.7), 0.95);
    assert_eq!(cut_part(-0.12), 0.0);
    assert_eq!(cut_part(0.0199), 0.0);
    close(cut_part(0.02), 0.02);
    // a series as MGM: one year of 60%, a negative sum of N over three years: h = 0
    let mgm = [p(-200.0, 400.0), p(-150.0, 300.0), p(-200.0, 700.0), p(-150.0, 500.0), p(312.0, 208.0)];
    assert_eq!(cut_part(raw_part(&mgm, Candidate::Sum3).unwrap()), 0.0);
    close(raw_part(&mgm, Candidate::LastYear).unwrap(), 0.6);
    // IBM: a part below 2%
    let ibm = [p(0.1, 60.0), p(0.2, 75.0), p(0.1, 60.0)];
    for c in Candidate::ALL {
        assert_eq!(cut_part(raw_part(&ibm, c).unwrap()), 0.0);
    }
}

#[test]
fn the_share_count_cut_has_the_numbers_of_the_design() {
    // (h, S, dilution, h_eff): h_eff = max(0, 1 - (1 - h) S / (S - dilution))
    for (name, h, s, d, want) in [
        ("RYAN", 0.70, 109.0, 9.0, 1.0 - 0.30 * 1.09),
        ("HESM", 0.48, 172.0, 72.0, 1.0 - 0.52 * 1.72),
        ("KNTK 2023", 0.25, 281.0, 181.0, 0.0),
        ("KNTK 2025", 0.66, 101.0, 1.0, 1.0 - 0.34 * 1.01),
        ("VIRT", 0.49, 100.0, 0.0, 0.49),
    ] {
        let (h_eff, ratio) = share_cut(h, s, Some(d));
        close(h_eff, want);
        close(ratio.unwrap(), s / (s - d));
        assert!(h_eff >= 0.0, "{name}");
    }
    close(share_cut(0.48, 172.0, Some(72.0)).0, 0.1056);
    // no basic count: h stays, with no S / B; a diluted count below the basic count is no dilution
    assert_eq!(share_cut(0.4, 100.0, None), (0.4, None));
    assert_eq!(share_cut(0.4, 100.0, Some(-3.0)), (0.4, Some(1.0)));
    // h = 0 stays exactly 0 with a dilution
    assert_eq!(share_cut(0.0, 103.0, Some(3.0)).0, 0.0);
}

#[test]
fn the_bands_and_the_labels() {
    assert_eq!([0.0, 0.049, 0.05, 0.149, 0.15, 0.35, 0.351].map(band), [None, None, Some(0), Some(0), Some(1), Some(1), Some(2)]);
    let a = Assessment { part: 0.2, h_eff: 0.2, s_over_b: Some(1.0), known: true, has_nci: true, book_part: Some(0.3) };
    assert_eq!(a.labels(), vec![TOO_HIGH]);
    assert!(Assessment { h_eff: 0.0, ..a }.labels().is_empty());
    let unknown = Assessment { has_nci: true, book_part: Some(0.10), ..Default::default() };
    assert_eq!(unknown.labels(), vec![NOT_KNOWN]);
    assert!(Assessment { has_nci: false, book_part: None, ..unknown }.labels().is_empty());
}

#[test]
fn the_data_check_warns_at_a_part_of_60_percent() {
    let a = Assessment { part: 0.6, h_eff: 0.6, s_over_b: Some(1.0), known: true, has_nci: true, book_part: Some(0.5) };
    assert!(a.warning().unwrap().contains("too high"));
    assert_eq!(Assessment { part: 0.09, h_eff: 0.09, ..a }.warning(), None);
    // the units are in the count: nothing is left
    assert_eq!(Assessment { h_eff: 0.0, ..a }.warning(), None);
    // no profit to measure: the book part gives the warning
    let unknown = Assessment { has_nci: true, book_part: Some(0.10), ..Default::default() };
    assert!(unknown.warning().unwrap().contains(NOT_KNOWN));
    assert_eq!(Assessment { book_part: Some(0.099), ..unknown }.warning(), None);
}

/// `inputs()` with outside owners: in each of the last five years the outside profit is `n` and the listed profit 100 - `n`.
fn owned(n: f64, diluted: f64, basic: f64) -> AutoInputs {
    let mut i = inputs();
    for y in &mut i.years {
        y.outside_profit = Some(n);
        y.net_income = Some(100.0 - n);
        y.shares_diluted = Some(diluted);
        y.shares_basic = Some(basic);
        y.shares = Some(diluted);
    }
    i.balance = Some(super::super::auto::BalanceData::from_year(i.years.last().unwrap()));
    let b = i.balance.as_mut().unwrap();
    b.minority = Some(3e8);
    b.equity = Some(7e8);
    i
}

fn model(i: &AutoInputs, rules: &Rules) -> AutoModel {
    build(i, &table(), &[], &market(), rules, BuildOptions::default()).unwrap()
}

#[test]
fn the_outside_owners_change_no_value_and_give_a_row_and_a_line() {
    let i = owned(60.0, 1e8, 1e8);
    let mut plain = inputs();
    plain.balance = i.balance.clone();
    let (with, without) = (model(&i, &Rules::default()), model(&plain, &Rules::default()));
    assert_eq!(with.toml, without.toml);
    assert_eq!(with.summary, without.summary);
    let row = with.rows.iter().find(|r| r.input.starts_with("outside owners")).unwrap();
    assert!(row.value.contains("0.600") && row.value.contains(TOO_HIGH), "{}", row.value);
    let lines = check_lines([&i], &Rules::default());
    assert!(lines.len() == 1 && lines[0].contains("have 0.60 of the profit"), "{lines:?}");
    // no noncontrolling interest, a part below 2%, a negative sum of N, units that are all in the count: no row and no line
    for i in [inputs(), owned(1.9, 1.03e8, 1e8), owned(-20.0, 1.03e8, 1e8), owned(48.0, 2e8, 1e8)] {
        assert!(model(&i, &Rules::default()).rows.iter().all(|r| !r.input.starts_with("outside owners")));
        assert!(check_lines([&i], &Rules::default()).is_empty());
    }
}

/// Company facts from a list of (tag, unit, start, end, value, filed).
pub(crate) type F<'a> = (&'a str, &'a str, Option<String>, String, f64, String);

pub(crate) fn facts_json(list: &[F]) -> String {
    let mut by: std::collections::BTreeMap<(&str, &str), Vec<serde_json::Value>> = Default::default();
    for (tag, unit, start, end, val, filed) in list {
        let mut f = serde_json::json!({"end": end, "val": val, "form": "10-K", "filed": filed, "accn": format!("a-{filed}"), "fy": end[..4].parse::<i64>().unwrap(), "fp": "FY"});
        if let Some(s) = start {
            f["start"] = serde_json::json!(s);
        }
        by.entry((tag, unit)).or_default().push(f);
    }
    let mut gaap = serde_json::Map::new();
    for ((tag, unit), v) in by {
        gaap.entry(tag.to_string()).or_insert_with(|| serde_json::json!({"units": {}}))["units"][unit] = serde_json::json!(v);
    }
    serde_json::json!({"cik": 1, "entityName": "Fixture", "facts": {"us-gaap": gaap}}).to_string()
}

pub(crate) fn facts(list: &[F]) -> CompanyFacts {
    serde_json::from_str(&facts_json(list)).unwrap()
}

#[test]
fn the_outside_profit_comes_from_its_tag_or_from_a_tagged_net_income_only() {
    let registry = Registry::embedded().unwrap();
    let y = |tag: &'static str, val: f64| -> F { (tag, "USD", Some("2024-01-01".into()), "2024-12-31".into(), val, "2025-02-01".into()) };
    let of = |list: &[F]| outside_profit(&registry, &resolve_period(&registry, &facts(list), "2024-12-31", Forms::Annual));
    assert_eq!(of(&[y("NetIncomeLossAttributableToNoncontrollingInterest", 30.0), y("NetIncomeLoss", 70.0)]), Some(30.0));
    assert_eq!(of(&[y("ProfitLoss", 100.0), y("NetIncomeLoss", 70.0)]), Some(30.0));
    // net_income from a formula (= net_income_incl_nci, or from net_income_to_common): no N
    assert_eq!(of(&[y("ProfitLoss", 100.0)]), None);
    assert_eq!(of(&[y("ProfitLoss", 100.0), y("NetIncomeLossAvailableToCommonStockholdersBasic", 70.0)]), None);
}
