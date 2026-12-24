//! The tests of `splits.rs`.

use super::*;

fn sp(t: &str, d: &str, f: f64) -> Split {
    Split { ticker: t.into(), ex_date: d.into(), old_rate: 1.0, new_rate: f, factor: f, kind: "forward".into(), sec_check: String::new() }
}
fn row(s: Split) -> SplitRow {
    SplitRow::new(s, SRC_MATCH, "applied", false)
}

#[test]
fn parse_a_reply() {
    let page: Value = serde_json::from_str(
        r#"{"corporate_actions":{"forward_splits":[{"symbol":"BKNG","ex_date":"2026-04-06","old_rate":1,"new_rate":25,"process_date":"2026-04-06","record_date":"2026-03-30","payable_date":"2026-04-02"},{"symbol":"BAD","ex_date":"2026-04-06","old_rate":0,"new_rate":25}],
            "reverse_splits":[{"symbol":"BRK.B","ex_date":"2020-01-02","old_rate":10,"new_rate":1}]},"next_page_token":null}"#,
    )
    .unwrap();
    let rows = parse_page(&page).unwrap();
    assert_eq!(rows.len(), 2, "a zero rate is left out");
    assert_eq!((rows[0].ticker.as_str(), rows[0].factor, rows[0].kind.as_str()), ("BKNG", 25.0, "forward"));
    assert_eq!((rows[1].ticker.as_str(), rows[1].factor, rows[1].kind.as_str()), ("BRK-B", 0.1, "reverse"));
    assert!(parse_page(&serde_json::json!({"corporate_actions": null})).unwrap().is_empty());
    assert!(parse_page(&serde_json::json!({"message": "forbidden"})).unwrap_err().contains("forbidden"));
    assert_eq!(crate::market::alpaca::api_symbol("BRK-B"), "BRK.B");
}

#[test]
fn factor_of_a_range() {
    let s = vec![sp("BKNG", "2026-04-06", 25.0), sp("NVDA", "2021-07-20", 4.0), sp("NVDA", "2024-06-10", 10.0)];
    assert_eq!(split_factor(&s, "BKNG", "2018-01-05", "2026-11-21"), 25.0);
    assert_eq!(split_factor(&s, "NVDA", "2020-01-01", "2026-11-21"), 40.0);
    assert_eq!(split_factor(&s, "NVDA", "2021-07-20", "2026-11-21"), 10.0, "after is exclusive");
    assert_eq!(split_factor(&s, "NVDA", "2020-01-01", "2024-06-10"), 40.0, "to is inclusive");
    assert_eq!(split_factor(&s, "NVDA", "2020-01-01", "2024-06-09"), 4.0);
    assert_eq!(split_factor(&s, "IBM", "2000-01-01", "2026-11-21"), 1.0);
    assert_eq!(split_factor(&s, "NVDA", "2025-01-01", "2020-01-01"), 1.0, "after > to: no split");
    let r = vec![Split { kind: "reverse".into(), factor: 0.1, ..sp("X", "2022-03-01", 0.1) }, sp("X", "2023-03-01", 2.0)];
    assert!((split_factor(&r, "X", "2022-01-01", "2024-01-01") - 0.2).abs() < 1e-12);
}

#[test]
fn pending_split_is_not_in_the_prices() {
    let s = vec![sp("SNDK", "2026-11-20", 0.125)];
    assert_eq!(split_factor_for_prices(&s, "SNDK", "2025-01-01", "2026-11-19"), 1.0);
    assert_eq!(split_factor_for_prices(&s, "SNDK", "2025-01-01", "2026-11-20"), 0.125);
}

#[test]
fn sec_rules() {
    let facts = vec![("2021-07-19".to_string(), 4.0), ("2024-05-31".to_string(), 10.0)];
    assert_eq!(sec_check("2021-07-20", 4.0, &facts), "match");
    assert_eq!(sec_check("2024-06-10", 10.0, &facts), "match");
    assert_eq!(sec_check("2021-07-20", 5.0, &facts), "mismatch");
    assert_eq!(sec_check("2015-01-01", 2.0, &facts), "no_sec_fact");
    assert_eq!(sec_check("2021-07-20", 4.0, &[]), "no_sec_fact");
    // the window: 120 days is inside, 121 is outside
    assert_eq!(sec_check("2021-11-16", 4.0, &facts), "match");
    assert_eq!(sec_check("2021-11-17", 4.0, &facts), "no_sec_fact");
    // a reverse split: the SEC value can be the inverse, or a rounded form
    let rf = vec![("2022-03-01".to_string(), 10.0)];
    assert_eq!(sec_check("2022-03-02", 0.1, &rf), "match");
    assert_eq!(sec_check("2022-03-02", 0.1, &[("2022-03-01".to_string(), 0.1)]), "match");
    assert_eq!(sec_check("2022-03-02", 0.1, &[("2022-03-01".to_string(), 5.0)]), "mismatch");
    assert_eq!(sec_check("2022-03-02", 1.0 / 15.0, &[("2022-03-01".to_string(), 0.067)]), "match", "1% tolerance");
    assert_eq!(sec_check("2022-03-02", 1.0 / 15.0, &[("2022-03-01".to_string(), 0.07)]), "match", "0.07 is 1/15 to 2 places");
    assert_eq!(sec_check("2022-03-02", 1.0 / 15.0, &[("2022-03-01".to_string(), 0.08)]), "mismatch");
    // 5:4 as 0.25 (the factor minus 1)
    assert_eq!(sec_check("2022-03-02", 1.25, &[("2022-03-01".to_string(), 0.25)]), "match");
}

#[test]
fn sec_facts_from_a_text() {
    let v = serde_json::json!({"facts": {"us-gaap": {SEC_TAG: {"units": {"pure": [{"end": "2021-07-19", "val": 4}]}}}}});
    assert_eq!(sec_facts_from_json(&v), vec![("2021-07-19".to_string(), 4.0)]);
    assert!(sec_facts_from_json(&serde_json::json!({})).is_empty());
    assert!(sec_facts(Path::new("/nonexistent-cache"), "XXX").is_empty(), "a missing file gives no facts");
}

#[test]
fn csv_form() {
    let mut rows = vec![row(sp("NVDA", "2024-06-10", 10.0)), row(sp("BKNG", "2026-04-06", 25.0)), row(sp("BKNG", "2026-04-06", 25.0))];
    rows.push(row(Split { kind: "reverse".into(), old_rate: 10.0, new_rate: 1.0, factor: 0.1, ..sp("AAA", "2022-01-03", 0.1) }));
    sort_dedupe_rows(&mut rows);
    rows[1].split.sec_check = "match".into();
    rows[2].status = "pending".into();
    rows[2].ex_date_estimated = true;
    let csv = to_csv(&rows);
    assert_eq!(
        csv,
        "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check,source,status,ex_date_estimated\n\
             AAA,2022-01-03,10,1,0.1,reverse,,alpaca corporate actions; checked against SEC,applied,false\n\
             BKNG,2026-04-06,1,25,25,forward,match,alpaca corporate actions; checked against SEC,applied,false\n\
             NVDA,2024-06-10,1,10,10,forward,,alpaca corporate actions; checked against SEC,pending,true\n"
    );
    assert_eq!(from_csv(&csv).unwrap(), rows);
}

#[test]
fn csv_bad_input() {
    assert!(from_csv("a,b\n").is_err(), "bad header");
    let h = HEADER;
    let bad_factor = format!("{h}\nA,2020-01-02,1,2,0,forward,,s,applied,false\n");
    assert!(from_csv(&bad_factor).unwrap_err().contains("positive"));
    let nan = format!("{h}\nA,2020-01-02,1,2,NaN,forward,,s,applied,false\n");
    assert!(from_csv(&nan).is_err());
    let few = format!("{h}\nA,2020-01-02,1,2\n");
    assert!(from_csv(&few).unwrap_err().contains("fields"));
    let date = format!("{h}\nA,2020-13-xx,1,2,2,forward,,s,applied,false\n");
    assert!(from_csv(&date).is_err());
    let status = format!("{h}\nA,2020-01-02,1,2,2,forward,,s,later,false\n");
    assert!(from_csv(&status).is_err());
    // an old file with 7 or 8 fields, and a lower case ticker
    let old = "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check\nbkng,2026-04-06,1,25,25,forward,match\n";
    let r = from_csv(old).unwrap();
    assert_eq!((r[0].split.ticker.as_str(), r[0].status.as_str()), ("BKNG", "applied"));
    assert!(load_splits(Path::new("/nonexistent-cache")).is_err(), "a missing file is an error");
}

#[test]
fn a_row_that_cites_a_filing_stays_and_a_different_ratio_is_named() {
    assert!(cites_filing("alpaca corporate actions; confirmed by SEC filing text 0001437749-26-037390"));
    for text in [SRC_NO_FACT, SRC_RECAST, "", "2026-11-17", "00014377-26-037390"] {
        assert!(!cites_filing(text), "{text}");
    }
    let from = |s: Split, source: &str, status: &str| SplitRow::new(s, source, status, false);
    let cited = "alpaca corporate actions; confirmed by SEC filing text 0001437749-26-037390";
    let stored = [
        from(sp("AAA", "2026-11-17", 5.0), cited, "pending"),
        from(sp("BBB", "2026-11-20", 8.0), cited, "applied"),
        from(sp("CCC", "2020-01-02", 2.0), cited, "applied"),
        from(sp("DDD", "2020-01-02", 2.0), SRC_NO_FACT, "applied"),
        from(sp("ZZZ", "2020-01-02", 3.0), SRC_NO_FACT, "applied"),
    ];
    // The run asks AAA to DDD and not ZZZ. AAA: the same split. BBB: a different ratio and date. CCC: no row. DDD: no citation.
    let mut rows = vec![from(sp("AAA", "2026-11-17", 5.0), SRC_NO_FACT, "applied"), from(sp("BBB", "2026-11-23", 4.0), SRC_NO_FACT, "applied"), from(sp("DDD", "2020-01-02", 2.0), SRC_MATCH, "applied")];
    let asked: Vec<String> = ["AAA", "BBB", "CCC", "DDD"].map(String::from).to_vec();
    let texts = keep_stored(&stored, &asked, &mut rows);
    let got: Vec<(&str, &str, f64, bool, &str)> = rows.iter().map(|r| (r.split.ticker.as_str(), r.split.ex_date.as_str(), r.split.factor, r.source == cited, r.status.as_str())).collect();
    assert_eq!(
        got,
        [
            ("AAA", "2026-11-17", 5.0, true, "applied"),
            ("BBB", "2026-11-20", 8.0, true, "applied"),
            ("CCC", "2020-01-02", 2.0, true, "applied"),
            ("DDD", "2020-01-02", 2.0, false, "applied"),
            ("ZZZ", "2020-01-02", 3.0, false, "applied"),
        ]
    );
    assert_eq!(rows[3].source, SRC_MATCH, "a row with no citation takes the source of the run");
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].starts_with("BBB 2026-11-20 factor 8: the run gives 2026-11-23 factor 4.") && texts[1].starts_with("CCC 2020-01-02 factor 2: the run gives no split."), "{texts:?}");
}

#[test]
fn two_cited_rows_of_one_ticker_ten_days_apart_both_stay() {
    let cited = |d: &str, f: f64, n: u32| SplitRow::new(sp("AAA", d, f), format!("SEC filing text 0001437749-26-{n:06}").as_str(), "pending", false);
    let stored = [cited("2026-03-02", 0.1, 1), cited("2026-03-12", 3.0, 2)];
    let new = |d: &str, f: f64| SplitRow::new(sp("AAA", d, f), SRC_NO_FACT, "applied", false);
    let asked = ["AAA".to_string()];
    let applied: Vec<SplitRow> = stored.iter().map(|r| SplitRow { status: "applied".into(), ..r.clone() }).collect();
    // The run gives both, one, or none of them.
    for (run, want, texts) in [
        (vec![new("2026-03-02", 0.1), new("2026-03-12", 3.0)], vec![applied[0].clone(), applied[1].clone()], 0),
        (vec![new("2026-03-12", 3.0)], vec![stored[0].clone(), applied[1].clone()], 1),
        (vec![], stored.to_vec(), 2),
    ] {
        let mut rows = run;
        let got = keep_stored(&stored, &asked, &mut rows);
        assert_eq!(rows, want);
        assert_eq!(got.len(), texts, "{got:?}");
    }
}
