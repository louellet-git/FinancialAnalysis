//! The tests of `splits_rules.rs`.

use super::*;

fn sp(d: &str, new: f64, old: f64) -> Split {
    Split { ticker: "T".into(), ex_date: d.into(), old_rate: old, new_rate: new, factor: new / old, kind: "forward".into(), sec_check: String::new() }
}
fn cover(v: &[(&str, f64)]) -> Vec<(String, f64)> {
    v.iter().map(|(d, x)| (d.to_string(), *x)).collect()
}
fn data(c: &[(&str, f64)]) -> SecData {
    SecData { cover: cover(c), tag: vec![], first_filed: Some("2010-01-01".into()), recasts: vec![], counts: vec![] }
}
fn run(a: &[Split], d: &SecData) -> (Vec<SplitRow>, Vec<Event>) {
    rules_for_ticker("T", a, d, Some("2026-11-19"), "2009-01-01", &[])
}

#[test]
fn ratios() {
    assert_eq!(simple_ratio(0.3331, 0.05), Some((1.0, 3.0)));
    assert_eq!(simple_ratio(1.99, 0.03), Some((2.0, 1.0)));
    assert_eq!(simple_ratio(0.4725, 0.05), None);
    assert!(is_simple(25.0) && is_simple(0.1) && is_simple(1.25) && is_simple(1.0 / 15.0) && !is_simple(0.48732) && !is_simple(1.0306));
}

#[test]
fn cover_evidence() {
    let c = cover(&[("2020-01-31", 1000.0), ("2020-04-30", 2010.0)]);
    assert_eq!(evidence(&c, "2020-03-01", 2.0), Evidence::Confirms);
    assert!(matches!(evidence(&c, "2020-03-01", 0.48), Evidence::Step(_)));
    let flat = cover(&[("2020-01-31", 1000.0), ("2020-04-30", 1005.0)]);
    assert_eq!(evidence(&flat, "2020-03-01", 0.48), Evidence::Flat);
    assert_eq!(evidence(&flat, "2020-03-01", 1.03), Evidence::Flat, "a factor near 1 is not confirmed");
    assert_eq!(evidence(&flat, "2020-06-01", 2.0), Evidence::TooNew);
    assert_eq!(evidence(&flat, "2019-01-01", 2.0), Evidence::NoCover);
    assert_eq!(evidence(&[], "2020-03-01", 2.0), Evidence::NoCover);
}

#[test]
fn f1_price_factor_is_dropped_and_a_confirmed_row_stays() {
    let d = data(&[("2020-01-31", 1000.0), ("2020-04-30", 1002.0), ("2021-01-31", 2004.0), ("2021-04-30", 2000.0)]);
    let (rows, ev) = run(&[sp("2020-03-01", 0.48, 1.0), sp("2020-12-01", 2.0, 1.0)], &d);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].split.ex_date, "2020-12-01");
    assert_eq!(rows[0].source, SRC_COVER);
    assert_eq!(ev.len(), 1);
    assert!(ev[0].what == "dropped" && ev[0].why.starts_with("F1"));
}

#[test]
fn f3_the_step_replaces_a_price_factor() {
    let d = data(&[("2016-10-21", 989.8), ("2017-02-08", 329.7)]);
    let (rows, ev) = run(&[sp("2017-01-04", 0.48732, 1.0)], &d);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].split.old_rate, rows[0].split.new_rate, rows[0].split.kind.as_str()), (3.0, 1.0, "reverse"));
    assert_eq!(rows[0].source, SRC_CORRECTED);
    assert_eq!(ev[0].what, "corrected");
}

#[test]
fn f4_a_step_with_no_row_is_added() {
    let mut d = data(&[("2017-04-21", 170.0), ("2017-07-24", 345.0), ("2017-10-24", 344.0)]);
    // a merger gives the same step, but no later filing changes the earlier periods
    assert!(run(&[], &d).0.is_empty());
    d.recasts = vec![("2017-08-01".into(), 2.0)];
    let (rows, ev) = run(&[], &d);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].split.ex_date.as_str(), rows[0].split.factor, rows[0].source.as_str(), rows[0].ex_date_estimated), ("2017-07-24", 2.0, SRC_STEP, true));
    assert_eq!(ev[0].what, "added");
    // a row of the table in the interval explains the step
    let (rows, _) = run(&[sp("2017-06-30", 2.0, 1.0)], &d);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, SRC_COVER);
    // a step that goes back is a data fault
    let mut g = data(&[("2017-04-21", 170.0), ("2017-07-24", 345.0), ("2017-10-24", 171.0)]);
    g.recasts = d.recasts.clone();
    assert!(run(&[], &g).0.is_empty());
    // a step that is not a simple ratio is not a split
    let mut m = data(&[("2017-04-21", 170.0), ("2017-07-24", 310.0)]);
    m.recasts = d.recasts.clone();
    assert!(run(&[], &m).0.is_empty());
    // a gap of more than 250 days is not tested
    let mut w = data(&[("2016-04-21", 170.0), ("2017-07-24", 345.0)]);
    w.recasts = d.recasts.clone();
    assert!(run(&[], &w).0.is_empty());
}

#[test]
fn simple_factor_stays_when_the_cover_count_cannot_decide() {
    // no cover count at all (two share classes): a round factor stays, a price factor goes
    let none = data(&[]);
    let (rows, _) = run(&[sp("2018-03-01", 5.0, 4.0), sp("2018-04-01", 1.973, 1.0)], &none);
    assert_eq!((rows.len(), rows[0].source.as_str()), (1, SRC_NO_FACT));
    // a step that a merger can explain, and a round Alpaca factor: the row stays, not confirmed
    let step = data(&[("2018-07-31", 100.0), ("2018-11-26", 410.0)]);
    let (rows, ev) = run(&[sp("2018-10-05", 3.0, 1.0)], &step);
    assert_eq!((rows[0].split.factor, ev[0].what), (3.0, "kept"));
    // 1.5% from a simple ratio is no correction of a price factor
    let (rows, _) = run(&[sp("2018-10-05", 0.8824, 1.0)], &data(&[("2018-07-31", 100.0), ("2018-11-26", 203.0)]));
    assert!(rows.is_empty());
}

#[test]
fn a_step_before_the_alpaca_date_keeps_the_alpaca_date() {
    let mut d = data(&[("2019-01-31", 100.0), ("2019-04-30", 201.0), ("2019-07-31", 202.0)]);
    d.recasts = vec![("2019-05-10".into(), 2.0)];
    let (rows, ev) = run(&[sp("2019-06-04", 2.0, 1.0)], &d);
    assert_eq!((rows.len(), rows[0].split.ex_date.as_str(), rows[0].ex_date_estimated, rows[0].source.as_str()), (1, "2019-06-04", false, SRC_CORRECTED));
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].what, "corrected");
}

#[test]
fn a_flat_count_is_not_a_confirmation() {
    // DXC: factor 1.156, the count moves 1.3%
    let c = cover(&[("2018-05-11", 284.8), ("2018-07-31", 281.2)]);
    assert_eq!(evidence(&c, "2018-06-01", 1.156), Evidence::Flat);
}

#[test]
fn recasts_of_the_share_counts() {
    let w = |s: &str, e: &str, x: u64, f: &str, form: &str| serde_json::json!({"start": s, "end": e, "val": x, "filed": f, "form": form});
    let doc = |list: Vec<serde_json::Value>| serde_json::json!({"facts": {"us-gaap": {"WeightedAverageNumberOfSharesOutstandingBasic": {"units": {"shares": list}}}}});
    let v = doc(vec![
        w("2017-01-01", "2017-03-31", 100, "2017-05-01", "10-Q"),
        w("2017-01-01", "2017-03-31", 200, "2018-05-01", "10-Q"),
        w("2017-04-01", "2017-06-30", 100, "2017-08-01", "10-Q"),
        w("2017-04-01", "2017-06-30", 202, "2018-08-01", "10-Q"),
        w("2017-07-01", "2017-09-30", 100, "2017-11-01", "10-Q"),
        w("2017-07-01", "2017-09-30", 101, "2018-11-01", "10-Q"),
    ]);
    assert_eq!(recasts_from_json(&v), vec![("2018-05-01".to_string(), 2.0), ("2018-08-01".to_string(), 2.02)]);
    assert!(recast_confirms(&[("2018-05-01".into(), 2.0)], days("2018-01-31").unwrap(), days("2018-04-30").unwrap(), 2.05));
    assert!(!recast_confirms(&[("2018-05-01".into(), 2.0)], days("2018-01-31").unwrap(), days("2018-04-30").unwrap(), 3.0));
    assert!(!recast_confirms(&[("2017-05-01".into(), 2.0)], days("2018-01-31").unwrap(), days("2018-04-30").unwrap(), 2.0), "a filing before the step");
    // one period with a change is no recast
    let one = doc(vec![w("2017-01-01", "2017-03-31", 100, "2017-05-01", "10-Q"), w("2017-01-01", "2017-03-31", 200, "2018-05-01", "10-Q")]);
    assert!(recasts_from_json(&one).is_empty());
    // PNFP: a pro forma value of an 8-K and a value with the same filing date are no recast
    let pnfp = doc(vec![
        w("2025-01-01", "2025-12-31", 76_863_389, "2026-03-02", "10-K"),
        w("2025-01-01", "2025-12-31", 139_296_000, "2026-03-02", "10-K"),
        w("2024-01-01", "2024-12-31", 77_000_000, "2025-03-01", "10-K"),
        w("2024-01-01", "2024-12-31", 140_000_000, "2026-03-03", "8-K"),
        w("2023-01-01", "2023-12-31", 77_000_000, "2024-03-01", "10-K"),
        w("2023-01-01", "2023-12-31", 140_000_000, "2026-03-03", "8-K"),
    ]);
    assert!(recasts_from_json(&pnfp).is_empty());
}

#[test]
fn a_recast_confirms_a_row_and_a_flat_series_drops_a_reverse_row() {
    // GSAT: 1:15, no cover count, the periods before are recast
    let mut d = data(&[]);
    d.recasts = vec![("2025-08-07".into(), 1.0 / 15.0), ("2025-11-06".into(), 0.0667)];
    let (rows, ev) = run(&[sp("2025-02-11", 1.0, 15.0)], &d);
    assert_eq!((rows.len(), rows[0].source.as_str(), ev.len()), (1, SRC_RECAST, 0));
    // IDT: a reverse row with a flat count series
    let mut f = data(&[]);
    f.counts = vec![("2018-01-31".into(), 24.6), ("2018-04-30".into(), 24.65), ("2018-07-31".into(), 24.66)];
    let (rows, ev) = run(&[sp("2018-03-27", 1.0, 2.0)], &f);
    assert!(rows.is_empty());
    assert!(ev[0].why.contains("flat"));
    // the same series with a step stays; so does a series with no period after the ex date
    let mut g = data(&[]);
    g.counts = vec![("2018-01-31".into(), 49.2), ("2018-07-31".into(), 24.6)];
    assert_eq!(run(&[sp("2018-03-27", 1.0, 2.0)], &g).0.len(), 1);
    f.counts.truncate(1);
    assert_eq!(run(&[sp("2018-03-27", 1.0, 2.0)], &f).0.len(), 1);
    // a forward row is not tested by this rule
    let mut h = data(&[]);
    h.counts = vec![("2018-01-31".into(), 24.6), ("2018-07-31".into(), 24.6)];
    assert_eq!(run(&[sp("2018-03-27", 2.0, 1.0)], &h).0.len(), 1);
}

#[test]
fn first_filing_date_from_any_group() {
    // CORE: the facts have only the group `ffd`
    let v = serde_json::json!({"facts": {"ffd": {"X": {"units": {"USD": [{"end": "2026-09-30", "val": 1, "filed": "2026-11-16"}]}}}}});
    assert_eq!(sec_data_from_json(&v).first_filed.as_deref(), Some("2026-11-16"));
    let mut d = data(&[]);
    d.first_filed = Some("2026-11-16".into());
    assert!(run(&[sp("2016-06-28", 2.0, 1.0)], &d).0.is_empty());
}

#[test]
fn a_correction_drops_a_cover_step_row() {
    let mut d = data(&[("2026-01-31", 77.0), ("2026-04-30", 151.0), ("2026-07-31", 151.1)]);
    d.recasts = vec![("2026-05-06".into(), 1.96)];
    assert_eq!(run(&[], &d).0.len(), 1);
    let c = parse_corrections("ticker,ex_date,action,old_rate,new_rate,reason\nT,2026-04-30,drop,1,1,merger\n").unwrap();
    let (rows, ev) = rules_for_ticker("T", &[], &d, None, "2009-01-01", &c);
    assert!(rows.is_empty());
    assert!(ev[0].why.contains("correction file"));
}

#[test]
fn f5_ticker_reuse_is_dropped() {
    let mut d = data(&[("2016-12-31", 100.0)]);
    d.first_filed = Some("2016-11-25".into());
    let (rows, ev) = run(&[sp("2016-10-06", 2.0, 1.0)], &d);
    assert!(rows.is_empty());
    assert!(ev[0].why.starts_with("F5"));
}

#[test]
fn f6_status_and_a_new_split() {
    let d = data(&[("2026-07-31", 80.0)]);
    let (rows, _) = run(&[sp("2026-11-20", 0.125, 1.0)], &d);
    assert_eq!((rows[0].status.as_str(), rows[0].source.as_str()), ("pending", SRC_NO_FACT));
    // a new split with a factor that is not a simple ratio is dropped
    assert!(run(&[sp("2026-11-20", 0.4873, 1.0)], &d).0.is_empty());
    // a match row stays with no cover fact
    let mut m = data(&[]);
    m.tag = vec![("2021-07-19".into(), 4.0)];
    let (rows, _) = run(&[sp("2021-07-20", 4.0, 1.0)], &m);
    assert_eq!((rows[0].status.as_str(), rows[0].split.sec_check.as_str(), rows[0].source.as_str()), ("applied", "match", SRC_MATCH));
}

#[test]
fn correction_file() {
    let c = parse_corrections("ticker,ex_date,action,old_rate,new_rate,reason\nT,2020-03-01,set,3,1,test\nT,2020-04-01,drop,1,1,test\n").unwrap();
    let d = data(&[]);
    let (rows, ev) = rules_for_ticker("T", &[sp("2020-03-01", 0.48, 1.0), sp("2020-04-01", 2.0, 1.0)], &d, None, "2009-01-01", &c);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].split.factor, rows[0].source.as_str()), (1.0 / 3.0, SRC_FILE));
    assert_eq!(ev.len(), 2);
    assert!(parse_corrections("h\nT,bad,keep,1,1,x\n").is_err());
    assert!(builtin_corrections().len() < 50);
}

#[test]
fn sec_data_from_a_text() {
    let v = serde_json::json!({"facts": {"dei": {"EntityCommonStockSharesOutstanding": {"units": {"shares": [
        {"end": "2020-01-31", "val": 5, "filed": "2020-02-10"}, {"end": "2020-01-31", "val": 7, "filed": "2020-03-10"}, {"end": "2019-10-31", "val": 4, "filed": "2019-11-10"}]}}},
        "us-gaap": {"X": {"units": {"USD": [{"end": "2018-12-31", "val": 1, "filed": "2019-02-01"}]}}}}});
    let s = sec_data_from_json(&v);
    assert_eq!(s.cover, vec![("2019-10-31".to_string(), 4.0), ("2020-01-31".to_string(), 7.0)]);
    assert_eq!(s.first_filed.as_deref(), Some("2019-02-01"));
}
