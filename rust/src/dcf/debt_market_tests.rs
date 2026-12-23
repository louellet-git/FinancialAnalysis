//! Tests of the debt at market value (`debt_market.rs`, A-048) with fixed answers. No network and no cache.

use super::auto_pit::parse_rules;
use super::auto::tests::{inputs, plain_rules, table};
use super::auto::{build, AutoInputs, AutoModel, BuildOptions, CurveNumbers, Market, Rules};
use super::auto_implied::deterministic_value;
use super::debt_market::{evaluate, market_ratio, BookCase, DebtNote, Outcome};
use super::process::PathsSpec;
use mapcheck::facts::{CompanyFacts, Forms};
use mapcheck::mapper::resolve_period;
use mapcheck::registry::Registry;

/// A flat zero curve of `pct` percent.
fn flat(date: &str, pct: f64) -> CurveNumbers {
    CurveNumbers { date: date.into(), beta0: pct, beta1: 0.0, beta2: 0.0, beta3: 0.0, tau1: 1.0, tau2: 2.0, zero10: pct / 100.0 }
}

/// Fair value 90 on a book value of 100 (F = 0.9), a ladder, a coupon of 5 / 100 = 5%.
fn note() -> DebtNote {
    DebtNote {
        end: "2025-12-31".into(),
        filed: "2026-02-15".into(),
        fair: Some(90.0e6),
        pair_book: Some(100.0e6),
        long_term: None,
        short_term: None,
        discount: None,
        book: Some(100.0e6),
        book_before: Some(100.0e6),
        ladder: [Some(10.0e6), Some(10.0e6), Some(10.0e6), Some(10.0e6), Some(10.0e6), Some(50.0e6)],
        interest: Some(5.0e6),
    }
}

#[test]
fn m_of_a_flat_curve_is_the_hand_calculation() {
    // zero 4% and spread 1.5%: the yield is 5.5% (continuous); coupon 4%, so 0.02 each half year
    let d = |t: f64| (-0.055f64 * t).exp();
    let half = 1.02 * d(0.5);
    let one_and_a_half = 0.02 * (d(1.5) + d(1.0) + d(0.5)) + d(1.5);
    let m = market_ratio(&flat("d", 4.0), &[1.0, 3.0, 0.0, 0.0, 0.0, 0.0], 0.04, 0.015);
    assert!((m - (half + 3.0 * one_and_a_half) / 4.0).abs() < 1e-12, "{m}");
}

#[test]
fn a_coupon_at_the_yield_gives_one_and_the_limits_hold() {
    // continuous yield y and a coupon each half year: c = 2 (e^(y/2) - 1) is the par coupon
    let c = 2.0 * ((0.055f64 / 2.0).exp() - 1.0);
    let ladder = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    assert!((market_ratio(&flat("d", 4.0), &ladder, c, 0.015) - 1.0).abs() < 1e-12);
    // the limits of M
    let long = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    assert_eq!(market_ratio(&flat("d", 30.0), &long, 0.005, 0.015), 0.6);
    assert_eq!(market_ratio(&flat("d", 0.0), &long, 0.15, 0.015), 1.4);
}

#[test]
fn r_is_f_on_the_date_of_the_10k_and_falls_when_the_yields_rise() {
    let n = note();
    let e = flat("2025-12-31", 4.0);
    let Outcome::Market { f, md, me, r, book } = evaluate(Some(&n), Some(&e), Some(&e), "2026-06-01", 0.015) else { panic!("no market case") };
    assert_eq!((f, md, book), (0.9, me, 100.0e6));
    assert!((r - 0.9).abs() < 1e-12, "{r}");
    let Outcome::Market { r: later, .. } = evaluate(Some(&n), Some(&e), Some(&flat("d", 6.0)), "2026-06-01", 0.015) else { panic!("no market case") };
    assert!(later < 0.9, "{later}");
    // the dollars: (R - 1) x the book value in F, and not more than the debt of the model
    let c = evaluate(Some(&n), Some(&e), Some(&e), "2026-06-01", 0.015);
    assert!((c.correction(150.0e6) + 10.0e6).abs() < 1e-3);
    assert!((c.correction(40.0e6) + 4.0e6).abs() < 1e-3);
    assert_eq!(c.correction(0.0), 0.0);
}

#[test]
fn each_missing_or_bad_value_gives_the_book_value() {
    let e = flat("2025-12-31", 4.0);
    let why = |edit: &dyn Fn(&mut DebtNote), as_of: &str| {
        let mut n = note();
        edit(&mut n);
        match evaluate(Some(&n), Some(&e), Some(&e), as_of, 0.015) {
            Outcome::Book(why) => why.to_string(),
            o => panic!("{o:?}"),
        }
    };
    let day = "2026-06-01";
    assert!(why(&|n| n.fair = None, day).contains("no reported fair value"));
    assert!(why(&|n| n.pair_book = None, day).contains("mixed pair"));
    assert!(why(&|n| n.fair = Some(59.0e6), day).contains("outside 0.6 to 1.4"));
    assert!(why(&|n| n.fair = Some(141.0e6), day).contains("outside 0.6 to 1.4"));
    assert!(why(&|n| n.ladder = [Some(1.0), Some(1.0), None, None, None, Some(0.0)], day).contains("fewer than 3"));
    assert!(why(&|n| n.interest = Some(0.4e6), day).contains("0.5% to 15%"));
    assert!(why(&|n| n.interest = Some(16.0e6), day).contains("0.5% to 15%"));
    assert!(why(&|n| n.book_before = None, day).contains("no coupon"));
    // point in time: a 10-K filed after the model date is not used
    assert!(why(&|_| {}, "2026-02-14").contains("filed after the model date"));
    assert!(matches!(evaluate(Some(&note()), Some(&e), Some(&e), "2026-02-15", 0.015), Outcome::Market { .. }));
    assert_eq!(evaluate(None, None, None, day, 0.015), Outcome::Book("no 10-K values"));
    assert_eq!(evaluate(Some(&note()), None, Some(&e), day, 0.015), Outcome::Book("no GSW curve on the date of the 10-K"));
    assert_eq!(evaluate(Some(&note()), Some(&e), None, day, 0.015), Outcome::Book("no curve on the model date"));
}

#[test]
fn the_amount_after_year_5_is_the_book_value_less_the_five_amounts() {
    let e = flat("2025-12-31", 4.0);
    let mut a = note();
    a.ladder[5] = None;
    assert_eq!(evaluate(Some(&a), Some(&e), Some(&flat("d", 6.0)), "", 0.015), evaluate(Some(&note()), Some(&e), Some(&flat("d", 6.0)), "", 0.015));
}

fn with_debt(fair: Option<f64>) -> AutoInputs {
    let mut i = inputs();
    // the debt of the model is 200M; the fair value is on a book value of 100M
    i.debt_note = Some(DebtNote { fair, ..note() });
    i.debt_curve = Some(flat("2025-12-31", 4.0));
    i
}

fn market(price: Option<f64>) -> Market {
    Market { as_of: "2026-11-19".into(), curve: Some(flat("2026-11-19", 6.0)), price, ..Default::default() }
}

fn model(i: &AutoInputs, m: &Market, rules: &Rules) -> AutoModel {
    build(i, &table(), &[], m, rules, BuildOptions::default()).unwrap()
}

fn value(m: &AutoModel) -> f64 {
    deterministic_value(&PathsSpec::from_toml(&m.toml).unwrap()).unwrap().0
}

/// The default rules of the test table (the fixed point of the equity weight, A-039) with `debt_market` as given.
fn rules(debt_market: bool) -> Rules {
    Rules { debt_market, ew_fixed_point: true, ..plain_rules() }
}

#[test]
fn the_value_moves_by_the_dollars_of_the_debt_and_the_weight_stays() {
    let i = with_debt(Some(90.0e6));
    let (on, off) = (model(&i, &market(None), &rules(true)), model(&i, &market(None), &rules(false)));
    let c = evaluate(i.debt_note.as_ref(), i.debt_curve.as_ref(), market(None).curve.as_ref(), "2026-11-19", 0.015).correction(2.0e8);
    assert!(c < -10.0e6, "{c}");
    assert!((on.summary.net_debt - off.summary.net_debt - c).abs() < 1e-6);
    assert!((value(&on) - value(&off) + c / off.summary.shares).abs() < 1e-9);
    assert_eq!((on.summary.equity_weight, on.summary.debt, on.summary.rf), (off.summary.equity_weight, off.summary.debt, off.summary.rf));
    let line = on.rows.iter().find(|r| r.input == "debt at market value").expect("one line of --explain");
    assert!(line.value.starts_with("reported fair value with ladder: F 0.9000, M(d) "), "{}", line.value);
    assert!(off.rows.iter().all(|r| r.input != "debt at market value"));
}

#[test]
fn no_fair_value_gives_the_values_of_the_rule_off() {
    for i in [with_debt(None), inputs()] {
        let (on, off) = (model(&i, &market(Some(40.0)), &rules(true)), model(&i, &market(Some(40.0)), &rules(false)));
        assert_eq!((&on.toml, &on.summary, &on.warnings), (&off.toml, &off.summary, &off.warnings));
        let without: Vec<_> = on.rows.iter().filter(|r| r.input != "debt at market value").cloned().collect();
        assert_eq!(without, off.rows);
    }
}

#[test]
fn the_price_is_not_an_input_of_the_correction() {
    let i = with_debt(Some(90.0e6));
    let (a, b) = (model(&i, &market(Some(10.0)), &rules(true)), model(&i, &market(Some(1000.0)), &rules(true)));
    assert_eq!((a.summary.net_debt, &a.toml), (b.summary.net_debt, &b.toml));
}

#[test]
fn the_rule_is_off_by_default_and_the_text_turns_it_on() {
    assert!(!Rules::default().debt_market);
    assert!(parse_rules("debt_market=1").unwrap().debt_market);
    assert!(!parse_rules("debt_market=off").unwrap().debt_market);
}

/// The note of a 10-K with these balances (tag, value, accession).
fn from_facts(tags: &[(&str, f64, &str)]) -> DebtNote {
    let fact = |val: f64, accn: &str, start: Option<&str>| serde_json::json!({"units": {"USD": [{"start": start, "end": "2025-12-31", "val": val, "form": "10-K", "filed": if accn == "A" { "2026-02-15" } else { "2026-03-20" }, "accn": accn}]}});
    let mut gaap = serde_json::Map::new();
    gaap.insert("Revenues".into(), fact(1000.0, "A", Some("2025-01-01")));
    for &(tag, val, accn) in tags {
        gaap.insert(tag.into(), fact(val, accn, None));
    }
    let facts: CompanyFacts = serde_json::from_value(serde_json::json!({"cik": 1, "entityName": "ACME", "facts": {"us-gaap": gaap}})).unwrap();
    let registry = Registry::embedded().unwrap();
    let p = resolve_period(&registry, &facts, "2025-12-31", Forms::Annual);
    DebtNote::from_periods(&registry, &p, None)
}

#[test]
fn only_a_pair_of_the_same_scope_from_one_filing_gives_f() {
    // the first pair with both values wins
    let n = from_facts(&[("DebtInstrumentFairValue", 95.0, "A"), ("DebtInstrumentCarryingAmount", 101.0, "A"), ("LongTermDebtFairValue", 90.0, "A"), ("LongTermDebt", 100.0, "A")]);
    assert_eq!((n.fair, n.pair_book, n.book), (Some(90.0), Some(100.0), Some(100.0)));
    // the second pair; the book value of the coupon keeps the sequence of the test (LongTermDebt first)
    let n = from_facts(&[("DebtInstrumentFairValue", 95.0, "A"), ("DebtInstrumentCarryingAmount", 101.0, "A"), ("LongTermDebt", 100.0, "A")]);
    assert_eq!((n.fair, n.pair_book, n.book, n.long_term), (Some(95.0), Some(101.0), Some(100.0), Some(100.0)));
    // the book value and the balance sheet amounts of a different filing do not count
    let n = from_facts(&[("DebtInstrumentFairValue", 95.0, "B"), ("DebtInstrumentCarryingAmount", 101.0, "B"), ("LongTermDebt", 80.0, "A"), ("ShortTermBorrowings", 5.0, "A")]);
    assert_eq!((n.pair_book, n.long_term, n.short_term), (Some(101.0), None, None));
    assert_eq!(n.book_in_f(), Some((BookCase::Note, Some(101.0))));
    // mixed pairs: a fair value and no book value of its scope
    for tags in [
        [("LongTermDebtFairValue", 90.0, "A"), ("LongTermDebtNoncurrent", 100.0, "A")],
        [("DebtInstrumentFairValue", 90.0, "A"), ("LongTermDebt", 100.0, "A")],
        [("LongTermDebtFairValue", 90.0, "A"), ("LongTermDebt", 100.0, "B")],
    ] {
        let n = from_facts(&tags);
        assert_eq!((n.fair, n.pair_book), (Some(90.0), None), "{tags:?}");
        let e = flat("2025-12-31", 4.0);
        assert!(matches!(evaluate(Some(&n), Some(&e), Some(&e), "", 0.015), Outcome::Book(w) if w.contains("mixed pair")), "{tags:?}");
    }
}

#[test]
fn the_book_value_at_the_start_is_the_column_of_the_same_filing() {
    let row = |end: &str, val: f64, accn: &str, filed: &str| serde_json::json!({"end": end, "val": val, "form": "10-K", "filed": filed, "accn": accn});
    let usd = |rows: Vec<serde_json::Value>| serde_json::json!({"units": {"USD": rows}});
    let facts: CompanyFacts = serde_json::from_value(serde_json::json!({"cik": 1, "entityName": "ACME", "facts": {"us-gaap": {
        "LongTermDebtFairValue": usd(vec![row("2025-12-31", 90.0, "B", "2026-02-15")]),
        "LongTermDebt": usd(vec![row("2024-12-31", 70.0, "A", "2025-02-15"), row("2025-12-31", 100.0, "B", "2026-02-15")]),
        "LongTermDebtNoncurrent": usd(vec![row("2024-12-31", 80.0, "B", "2026-02-15")]),
    }}}))
    .unwrap();
    let registry = Registry::embedded().unwrap();
    let year = |end: &str| resolve_period(&registry, &facts, end, Forms::Annual);
    let n = DebtNote::from_periods(&registry, &year("2025-12-31"), Some(&year("2024-12-31")));
    assert_eq!((n.book, n.book_before), (Some(100.0), Some(80.0)));
}

/// The note of a 10-K with a fair value of 90, a note amount `nb` and these other balances; all values in millions.
fn filing(nb: f64, others: &[(&str, f64, &str)]) -> DebtNote {
    let mut tags = vec![("DebtInstrumentFairValue", 0.9 * nb, "A"), ("DebtInstrumentCarryingAmount", nb, "A")];
    tags.extend_from_slice(others);
    from_facts(&tags)
}

/// `F` of the model for the note, with a ladder and a coupon added (`None`: the book value stays).
fn f_of(mut n: DebtNote) -> Option<f64> {
    let full = note();
    (n.ladder, n.interest, n.book_before) = (full.ladder, n.pair_book.map(|b| 0.05 * b), n.pair_book);
    n.book = n.pair_book;
    let e = flat("2025-12-31", 4.0);
    match evaluate(Some(&n), Some(&e), Some(&e), "", 0.015) {
        Outcome::Market { f, .. } => Some(f),
        Outcome::Book(why) => {
            assert!(why.contains("two scopes that the facts do not explain"), "{why}");
            None
        }
    }
}

const NET: &str = "DebtInstrumentUnamortizedDiscountPremiumAndDebtIssuanceCostsNet";
const NET_DISCOUNT: &str = "DebtInstrumentUnamortizedDiscountPremiumNet";

#[test]
fn a_note_that_gives_the_principal_loses_the_issue_discount() {
    // UNP: the note 33.49 billion, the balance sheet 31.81, the discount and cost 1.68
    let n = filing(33_490.0, &[("LongTermDebt", 31_810.0, "A"), (NET, 1_680.0, "A")]);
    // with LongTermDebt as the only tag of the balance sheet, B is that value
    assert_eq!(n.book_in_f(), Some((BookCase::Principal, Some(31_810.0))));
    let f = f_of(n).expect("case 2");
    assert!((f - 0.9 * 33_490.0 / 31_810.0).abs() < 1e-12, "{f}");
    // the second tag of the discount, and the first one wins
    let second = filing(33_490.0, &[("LongTermDebt", 31_810.0, "A"), (NET_DISCOUNT, 1_680.0, "A")]);
    assert_eq!(second.discount, Some(1_680.0));
    let both = filing(33_490.0, &[("LongTermDebt", 31_810.0, "A"), (NET_DISCOUNT, 900.0, "A"), (NET, 1_680.0, "A")]);
    assert_eq!(both.discount, Some(1_680.0));
    // within 1% of the long-term debt alone, with short-term borrowings in B
    let alone = filing(33_490.0, &[("LongTermDebt", 31_810.0, "A"), ("ShortTermBorrowings", 500.0, "A"), (NET, 1_680.0, "A")]);
    assert_eq!(alone.book_in_f(), Some((BookCase::Principal, Some(31_810.0))));
    // a discount that does not explain the gap
    let other = filing(33_490.0, &[("LongTermDebt", 31_810.0, "A"), (NET, 500.0, "A")]);
    assert_eq!(other.book_in_f(), Some((BookCase::TwoScopes, None)));
}

#[test]
fn the_note_stays_when_it_is_not_more_than_one_percent_above_the_balance_sheet() {
    // MDLZ 2019: the note 18.43 also holds the short-term debt of 2.6 (the balance sheet: 15.88 + 2.6)
    let n = filing(18_430.0, &[("LongTermDebt", 15_880.0, "A"), ("ShortTermBorrowings", 2_600.0, "A"), (NET, 100.0, "A")]);
    assert_eq!(n.book_in_f(), Some((BookCase::Note, Some(18_430.0))));
    assert_eq!(f_of(n), Some(0.9));
    // as TMO: 39.459 against 39.172 is a gap of 0.73%
    let n = filing(39_459.0, &[("LongTermDebt", 39_172.0, "A"), (NET, 287.0, "A")]);
    assert_eq!(n.book_in_f(), Some((BookCase::Note, Some(39_459.0))));
    // the limit is 1% above B
    assert_eq!(filing(101.0, &[("LongTermDebt", 100.0, "A")]).book_in_f(), Some((BookCase::Note, Some(101.0))));
    assert_eq!(filing(101.1, &[("LongTermDebt", 100.0, "A")]).book_in_f(), Some((BookCase::TwoScopes, None)));
    // no amount of the balance sheet, also with short-term borrowings alone
    for others in [vec![], vec![("ShortTermBorrowings", 5.0, "A")]] {
        let n = filing(100.0, &others);
        assert_eq!(n.book_in_f(), Some((BookCase::Note, Some(100.0))), "{others:?}");
        assert_eq!(f_of(n), Some(0.9));
    }
}

#[test]
fn a_gap_that_the_facts_do_not_explain_keeps_the_book_value() {
    // a gap above 1% and no discount
    assert_eq!(f_of(filing(110.0, &[("LongTermDebt", 100.0, "A")])), None);
    // a discount of a different filing does not count
    let n = filing(110.0, &[("LongTermDebt", 100.0, "A"), (NET, 10.0, "B")]);
    assert_eq!((n.discount, f_of(n)), (None, None));
    // the same discount from the same filing
    let f = f_of(filing(110.0, &[("LongTermDebt", 100.0, "A"), (NET, 10.0, "A")])).unwrap();
    assert!((f - 99.0 / 100.0).abs() < 1e-12, "{f}");
    // a premium (a negative number) is not a discount
    assert_eq!(f_of(filing(90.0 + 20.0, &[("LongTermDebt", 100.0, "A"), (NET, -10.0, "A")])), None);
}

#[test]
fn the_two_lines_of_the_long_term_debt_give_b() {
    // no tag of the total: the noncurrent line and the current part of the same filing
    let n = filing(130.0, &[("LongTermDebtNoncurrent", 90.0, "A"), ("LongTermDebtCurrent", 10.0, "A"), ("ShortTermBorrowings", 5.0, "A")]);
    assert_eq!((n.long_term, n.balance()), (Some(100.0), Some(105.0)));
    // one line alone is not the long-term debt
    let n = filing(130.0, &[("LongTermDebtNoncurrent", 90.0, "A")]);
    assert_eq!(n.long_term, None);
}

#[test]
fn the_paper_sleeve_has_the_debt_at_book_value() {
    assert!(!super::sleeve::screen_rules().debt_market);
}

/// The lender rule (A-055) has the same paths: `fa dcf pit`, `fa dcf returns` and value-rank make their inputs with no mapping
/// report, so the flag is false and the rule changes nothing there.
#[test]
fn the_point_in_time_paths_have_no_lender_flag() {
    let years = inputs().years;
    let (on, off) = (Rules::default(), Rules { lender_refusal: false, ..Rules::default() });
    assert!(on.lender_refusal && !AutoInputs::default().lender);
    let b = years.len() - 1;
    let pit = |rules: &Rules| super::auto_pit::model_at("ACME", &years, b, &table(), &[], rules).unwrap();
    assert_eq!((pit(&on).toml, pit(&on).summary), (pit(&off).toml, pit(&off).summary));
    let run = |rules: &Rules| {
        let table = table();
        let p = super::auto_returns::RetParams { table: &table, fade: &[], rules, curves: None, index: None, lag: 0, paths: 50, seed: 7 };
        super::auto_returns::model_dist_why("ACME", &years, "2026-03-02", 40.0, &[], &p).unwrap()
    };
    assert_eq!(run(&on), run(&off));
}

/// `fa dcf pit`, `fa dcf returns` and the strategy value-rank make their inputs with no 10-K note: `debt_market=1` gives the
/// values of the default rules.
#[test]
fn the_point_in_time_paths_have_no_note_and_a_correction_of_zero() {
    let years = inputs().years;
    let (on, off) = (Rules { debt_market: true, ..Rules::default() }, Rules::default());
    assert!(!off.debt_market);
    let b = years.len() - 1;
    let pit = |rules: &Rules| super::auto_pit::model_at("ACME", &years, b, &table(), &[], rules).unwrap();
    assert_eq!((pit(&on).toml, pit(&on).summary), (pit(&off).toml, pit(&off).summary));
    let run = |rules: &Rules| {
        let table = table();
        let p = super::auto_returns::RetParams { table: &table, fade: &[], rules, curves: None, index: None, lag: 0, paths: 50, seed: 7 };
        super::auto_returns::model_dist_why("ACME", &years, "2026-03-02", 40.0, &[], &p).unwrap()
    };
    assert_eq!(run(&on), run(&off));
    // the inputs of that path have no note: the case of the model is the book value, with a correction of 0
    let none = evaluate(None, None, Some(&flat("d", 6.0)), "2026-03-02", 0.015);
    assert_eq!(none.correction(2.0e8), 0.0);
}
