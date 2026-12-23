//! The tests of `fund_gold.rs`.

use super::*;

/// A trimmed text that follows the layout of the 10-Q of 2026-06-30 (the numbers of that filing for the statement; the
/// sentence on the gold is the real one).
const TEXT: &str = "Item 1. Financial Statements Statements of Financial Condition At June 30, 2026 (Amounts in 000's of US$) \
        ASSETS Investments in Gold, at fair value $ 130,098,696 $ 124,430,281 Gold receivable $ — $ 140,834 Total Assets $ 130,098,696 $ 124,571,115 \
        LIABILITIES Accounts payable to Sponsor $ 45,418 $ 38,255 Gold payable — — Total Liabilities $ 45,418 $ 38,255 \
        Net Assets $ 130,053,278 $ 124,532,860 Shares issued and outstanding (1) 352,000,000 353,700,000 Net asset value per Share $ 369.47 $ 352.09 \
        (1) Authorized share capital is unlimited. At June 30, 2026, the amount of gold owned by the Trust and held by the Custodians was 32,314,227.7 ounces, \
        100% of which is allocated gold in the form of London Good Delivery gold bars with a market value of $130,098,696,246 , based on the LBMA Gold Price PM on June 30, 2026 (cost— $95,236,108,571).";

fn doc() -> DocValues {
    parse_doc(&flat_text(TEXT)).unwrap()
}

#[test]
fn the_text_gives_the_values_of_the_filing() {
    let d = doc();
    assert_eq!(d.ounces, 32_314_227.7);
    assert_eq!(d.market_value, 130_098_696_246.0);
    assert_eq!(d.price_date, "2026-06-30");
    assert_eq!((d.payable, d.net_assets, d.shares, d.nav_reported), (45_418_000.0, 130_053_278_000.0, 352_000_000.0, 369.47));
    // The dash is zero: the receivable of the current period is 0 (the 140,834 is the prior period). The gold payable is 0.
    assert_eq!((d.gold_receivable, d.gold_payable), (0.0, 0.0));
    // A receivable in the current period and a gold payable are read in thousands.
    let t = TEXT.replace("Gold receivable $ — $ 140,834", "Gold receivable $ 140,834 $ —").replace("Gold payable — —", "Gold payable 17,000 —");
    let d = parse_doc(&flat_text(&t)).unwrap();
    assert_eq!((d.gold_receivable, d.gold_payable), (140_834_000.0, 17_000_000.0));
    // The label can have capital letters (the 10-Q of 2025-03-31: "Gold Receivable $ 143,639").
    let t = TEXT.replace("Gold receivable $ — $ 140,834", "Gold Receivable $ 143,639 $ —");
    assert_eq!(parse_doc(&flat_text(&t)).unwrap().gold_receivable, 143_639_000.0);
    // The older statements have no such rows: 0.
    let t = TEXT.replace("Gold receivable $ — $ 140,834 ", "").replace("Gold payable — — ", "");
    let d = parse_doc(&flat_text(&t)).unwrap();
    assert_eq!((d.gold_receivable, d.gold_payable, d.net_assets), (0.0, 0.0, 130_053_278_000.0));
}

#[test]
fn html_becomes_text_and_a_bad_text_is_refused() {
    let t = flat_text("<p>Net&nbsp;Assets <b>$</b>\u{a0}1,5&#8217;</p>\n<td>x</td>");
    assert_eq!(t, "Net Assets $ 1,5\u{2019} x");
    assert!(parse_doc("nothing").is_err());
    let bad = TEXT.replace("ounces", "grams");
    assert!(parse_doc(&bad).unwrap_err().contains("ounces"));
    let no_lbma = TEXT.replace("LBMA Gold Price PM", "some price");
    assert!(parse_doc(&no_lbma).is_err());
    assert_eq!(date_at(" September 30, 2025 (cost"), Some("2025-09-30".into()));
    assert_eq!(date_at("Smarch 30, 2025"), None);
}

#[test]
fn identity_and_cent_grid_of_the_real_numbers() {
    let p = Point { period_end: "2026-06-30".into(), form: "10-Q".into(), accession: "x".into(), filed: "".into(), doc: doc(), fee_q: Some(149_764_000.0), xbrl_note: String::new() };
    // market value / ounces = 4026.05 (the price on the cent grid, to the rounding of the ounces).
    assert!((p.price() - 4026.05).abs() < 1e-3, "{}", p.price());
    assert!(p.cent_grid_error() < CENT_GRID_TOLERANCE, "{}", p.cent_grid_error());
    // ounces per share x price - fee per share = (value - payable) / shares = 369.4814 against the reported 369.47.
    let want = (130_098_696_246.0 - 45_418_000.0) / 352_000_000.0;
    assert!((p.nav_identity() - want).abs() < 1e-9);
    assert!((p.nav_identity() - 369.47).abs() < NAV_DIFF_FLAG, "{}", p.nav_identity());
    assert!((p.nav() - 130_053_278_000.0 / 352_000_000.0).abs() < 1e-12);
}

/// A constructed pair of points with round numbers (not a filing): 100 ounces for 10 shares at the price 2000,
/// then 99 ounces (the fee) at the price 2200, fee payable 1000 then 1100, shares 10 both times.
fn pair() -> (Point, Point) {
    let mk = |oz: f64, price: f64, pay: f64| {
        let mv = oz * price;
        let doc = DocValues { ounces: oz, market_value: mv, price_date: "2026-01-02".into(), payable: pay, gold_receivable: 0.0, gold_payable: 0.0, net_assets: mv - pay, shares: 10.0, nav_reported: 0.0 };
        Point { period_end: "2026-01-02".into(), form: "10-Q".into(), accession: "x".into(), filed: "".into(), doc, fee_q: None, xbrl_note: String::new() }
    };
    (mk(100.0, 2000.0, 1000.0), mk(99.0, 2200.0, 1100.0))
}

#[test]
fn gold_in_settlement_is_part_of_the_ounces_per_share() {
    // 100 ounces held at 2000, 10 shares; a creation of 1 share is booked with 20000 receivable (the gold is not yet in
    // the trust; the share count has it): 11 shares would be wrong without it. Here: shares 10, receivable 20000, payable 1000.
    let (mut a, _) = pair();
    a.doc.gold_receivable = 20_000.0;
    a.doc.net_assets = a.doc.market_value + 20_000.0 - 1_000.0;
    assert!((a.oz_per_share() - 11.0).abs() < 1e-12);
    assert!((a.nav_identity() - 21_900.0).abs() < 1e-9 && (a.nav() - 21_900.0).abs() < 1e-9);
    // A gold payable (redemption: the shares are gone, the gold is still held) lowers the adjusted ounces.
    a.doc.gold_receivable = 0.0;
    a.doc.gold_payable = 40_000.0;
    a.doc.net_assets = a.doc.market_value - 40_000.0 - 1_000.0;
    assert!((a.oz_per_share() - 8.0).abs() < 1e-12 && (a.nav_identity() - a.nav()).abs() < 1e-9);
}

#[test]
fn the_parts_add_to_the_nav_return_with_a_known_split() {
    let (a, b) = pair();
    let d = decompose(&a, &b);
    // NAV0 = (200000 - 1000) / 10 = 19900. NAV1 = (217800 - 1100) / 10 = 21670. Return 21670 / 19900 - 1.
    assert!((d.nav_ret - (21670.0 / 19900.0 - 1.0)).abs() < 1e-14);
    assert!((d.g - 0.1).abs() < 1e-14 && (d.d + 0.01).abs() < 1e-14);
    assert!((d.cross + 0.001).abs() < 1e-14);
    // payable effect = (f0 (1.1)(0.99) - f1) / NAV0 = (100 x 1.089 - 110) / 19900 per share units: f0 = 100, f1 = 110, NAV0 = 19900.
    assert!((d.payable - (100.0 * 1.089 - 110.0) / 19900.0).abs() < 1e-14, "{}", d.payable);
    // The split is exact: nothing is left but the arithmetic.
    assert!(d.rounding.abs() < 1e-14, "{}", d.rounding);
    assert!((d.rest() - (d.cross + d.payable)).abs() < 1e-14);
    // Layer 1: the identity gives the NAV exactly.
    assert!((a.nav_identity() - 19900.0).abs() < 1e-9 && (b.nav_identity() - 21670.0).abs() < 1e-9);
}

#[test]
fn a_weekend_period_end_has_the_last_business_day() {
    assert_eq!(business_day_on_or_before("2023-12-31").as_deref(), Some("2023-12-29"));
    assert_eq!(business_day_on_or_before("2023-09-30").as_deref(), Some("2023-09-29"));
    assert_eq!(business_day_on_or_before("2024-06-30").as_deref(), Some("2024-06-28"));
    assert_eq!(business_day_on_or_before("2025-03-31").as_deref(), Some("2025-03-31"));
    // 2023-12-29 to 2024-03-28 is 90 days; to the business day of 2024-03-31 (2024-03-29) it is 91.
    assert_eq!(parse_date("2024-03-29").unwrap() - parse_date("2023-12-29").unwrap(), 91);
}

#[test]
fn a_value_in_parentheses_is_negative_and_a_wrong_sign_is_refused() {
    assert_eq!(num_after("x Gold payable ( 5,000 ) y", "Gold payable", 0).map(|v| v.0), Some(-5000.0));
    assert_eq!(num_after("x Gold payable $ 5,000 y", "Gold payable", 0).map(|v| v.0), Some(5000.0));
    let t = TEXT.replace("Accounts payable to Sponsor $ 45,418", "Accounts payable to Sponsor $ ( 45,418 )");
    assert!(parse_doc(&flat_text(&t)).unwrap_err().contains("wrong sign"));
}

#[test]
fn a_filing_with_a_hard_flag_is_named() {
    let p = Point { period_end: "2026-06-30".into(), form: "10-Q".into(), accession: "x".into(), filed: "".into(), doc: doc(), fee_q: None, xbrl_note: String::new() };
    assert!(hard_flags(&p).is_empty(), "{:?}", hard_flags(&p));
    let mut bad = p.clone();
    bad.doc.gold_receivable = 50_000_000.0;
    assert!(hard_flags(&bad).iter().any(|f| f.contains("net assets")), "{:?}", hard_flags(&bad));
}

#[test]
fn premium_and_its_change_agree() {
    let (l0, l1) = (premium(101.0, 100.0), premium(103.0, 101.0));
    assert!((l0 - 0.01).abs() < 1e-15);
    // The price return 3/101... : price 101 -> 103, NAV 100 -> 101: the ratio form is the change of the level.
    let (diff, ratio) = super::super::fund_attribution::premium_change(103.0 / 101.0 - 1.0, 101.0 / 100.0 - 1.0);
    assert!(((1.0 + l1) / (1.0 + l0) - 1.0 - ratio).abs() < 1e-15);
    assert!((diff - (103.0 / 101.0 - 1.0 - 0.01)).abs() < 1e-15);
}

#[test]
fn the_facts_give_the_quarter_fee_and_the_cross_check() {
    let facts: Value = serde_json::from_str(
        r#"{"facts":{"us-gaap":{
              "SponsorFees":{"units":{"USD":[
                {"start":"2025-10-01","end":"2026-06-30","val":455828000.0},
                {"start":"2026-04-01","end":"2026-06-30","val":149764000.0}]}},
              "AssetsNet":{"units":{"USD":[{"end":"2026-06-30","val":130053278000.0}]}},
              "SharesOutstanding":{"units":{"shares":[{"end":"2026-06-30","val":352000000.0}]}},
              "NetAssetValuePerShare":{"units":{"USD/shares":[{"end":"2026-06-30","val":369.47}]}}}}}"#,
    )
    .unwrap();
    // The 9-month fact is not a quarter.
    assert_eq!(fee_quarter(&facts, "2026-06-30"), Some(149_764_000.0));
    assert_eq!(fee_quarter(&facts, "2026-03-31"), None);
    let html = format!("<html><body><p>{TEXT}</p></body></html>");
    let f = Filing { form: "10-Q".into(), period_end: "2026-06-30".into(), filed: "2026-08-04".into(), accession: "0001437749-26-025680".into(), doc: "x.htm".into() };
    let p = point_of(&f, &html, &facts).unwrap();
    assert_eq!(p.xbrl_note, "");
    assert_eq!(p.fee_q, Some(149_764_000.0));
    // A different XBRL value is named.
    let bad = serde_json::to_string(&facts).unwrap().replace("130053278000.0", "130053279999.0");
    let p = point_of(&f, &html, &serde_json::from_str(&bad).unwrap()).unwrap();
    assert!(p.xbrl_note.contains("AssetsNet"), "{}", p.xbrl_note);
    // A price date far from the period end is refused.
    let f2 = Filing { period_end: "2026-07-31".into(), ..f };
    assert!(point_of(&f2, &html, &facts).is_err());
}

#[test]
fn the_filing_list_keeps_10q_and_10k_only() {
    let j = r#"{"cik":"1222333","name":"SPDR GOLD TRUST","filings":{"recent":{
          "form":["10-K","10-K/A","10-Q","8-K","10-Q"],
          "reportDate":["2025-09-30","2024-09-30","2025-06-30","","2025-06-30"],
          "filingDate":["2025-11-25","2024-12-19","2025-08-06","2025-08-01","2025-08-07"],
          "accessionNumber":["0001437749-25-036305","0001437749-24-037938","0001437749-25-024998","0001437749-25-000001","0001437749-25-000002"],
          "primaryDocument":["gld20250930_10k.htm","a.htm","gld20250630_10q.htm","x.htm","../evil.htm"]}}}"#;
    let (name, v) = parse_submissions(j).unwrap();
    // The 10-K/A is named, not read.
    let am = parse_amendments(j);
    assert_eq!((am.len(), am[0].form.as_str(), am[0].filed.as_str()), (1, "10-K/A", "2024-12-19"));
    assert_eq!(name, "SPDR GOLD TRUST");
    assert_eq!(v.iter().map(|f| f.accession.as_str()).collect::<Vec<_>>(), ["0001437749-25-036305", "0001437749-25-024998"]);
    assert!(parse_submissions(&j.replace("1222333", "999")).is_err());
    assert_eq!(start_date("2026-09-30").as_deref(), Some("2023-09-30"));
    assert_eq!(doc_url(&v[0]), "https://www.sec.gov/Archives/edgar/data/1222333/000143774925036305/gld20250930_10k.htm");
}

#[test]
fn the_close_is_the_last_one_up_to_five_days_back() {
    let row = |d: &str, c: f64| PricePoint { date: d.into(), open: c, high: c, low: c, close: c, volume: 1 };
    let rows = vec![row("2026-01-02", 10.0), row("2026-01-05", 11.0)];
    assert_eq!(close_before(&rows, "2026-01-05"), Some(("2026-01-05".into(), 11.0, Some(0.0))));
    // A Sunday: the close of the Friday before.
    assert_eq!(close_before(&rows, "2026-01-04"), Some(("2026-01-02".into(), 10.0, Some(0.0))));
    // The high-low range of the day as a fraction of the close.
    let wide = vec![PricePoint { date: "2026-01-02".into(), open: 10.0, high: 10.5, low: 9.5, close: 10.0, volume: 1 }];
    assert_eq!(close_before(&wide, "2026-01-02").unwrap().2, Some(0.1));
    assert_eq!(close_before(&rows, "2026-01-01"), None);
    assert_eq!(close_before(&rows, "2026-01-11"), None);
}

#[test]
fn the_monthly_arithmetic_and_the_averaging_error() {
    let months = months_between("2025-12", "2026-03");
    assert_eq!(months, ["2025-12", "2026-01", "2026-02", "2026-03"]);
    assert_eq!(month_end("2024-02").as_deref(), Some("2024-02-29"));
    assert_eq!(month_end("2026-13"), None);
    // GLD month-end closes 100, 110, 99, 99; World Bank averages 100, 105, 105, 105.
    let close: std::collections::HashMap<&str, f64> = [("2025-12", 100.0), ("2026-01", 110.0), ("2026-02", 99.0), ("2026-03", 99.0)].into();
    let wb: std::collections::BTreeMap<String, f64> = [("2025-12", 100.0), ("2026-01", 105.0), ("2026-02", 105.0), ("2026-03", 105.0)].iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let rows = monthly_rows(&months, &|m| close.get(m).copied(), &wb, "2026-02");
    assert_eq!(rows[0].gld_ret, None);
    assert!((rows[1].gld_ret.unwrap() - 0.10).abs() < 1e-15 && (rows[1].wb_chg.unwrap() - 0.05).abs() < 1e-15);
    assert!((rows[1].diff.unwrap() - 0.05).abs() < 1e-15);
    assert!((rows[2].gld_ret.unwrap() + 0.10).abs() < 1e-15 && rows[2].wb_chg == Some(0.0));
    assert!(rows[2].break_month && !rows[1].break_month && !rows[0].break_month);
    // The quarter 2025-12 to 2026-03: the World Bank change is 105/100 - 1 = 5%; layer 2 says -1%: the error is +6 pp.
    let q = quarter_compare(&rows, &[("2025-12".into(), "2026-03".into(), -0.01, "2026-03-31".into())]);
    assert!((q[0].wb_chg.unwrap() - 0.05).abs() < 1e-15 && (q[0].wb_sum.unwrap() - 0.05).abs() < 1e-15);
    assert!((q[0].error.unwrap() - 0.06).abs() < 1e-15 && q[0].contains_break);
    // A month with no World Bank value gives no error, not a wrong one.
    let mut wb2 = wb.clone();
    wb2.remove("2026-03");
    let rows = monthly_rows(&months, &|m| close.get(m).copied(), &wb2, "2026-02");
    let q = quarter_compare(&rows, &[("2025-12".into(), "2026-03".into(), -0.01, "x".into())]);
    assert_eq!((q[0].wb_chg, q[0].error), (None, None));
}
