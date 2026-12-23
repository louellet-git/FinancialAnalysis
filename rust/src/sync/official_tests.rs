//! Tests of `official.rs`: fixed answers, no network. The text has the form of the "Monthly Averages" package read on
//! 2026-12-23 (3 of its 30 columns). The values are made up.

use super::*;

const TB: &str = "H15/H15/RIFSGFSM03_N.M";

const HEADER: &str = r#""Series Description","Federal funds effective rate","3-month Treasury bill secondary market rate   discount basis","Market yield on U.S. Treasury securities at 10-year   constant maturity, quoted on investment basis"
"Unit:","Percent:_Per_Year","Percent:_Per_Year","Percent:_Per_Year"
"Multiplier:","1","1","1"
"Currency:","NA","NA","NA"
"Unique Identifier: ","H15/H15/RIFSPFF_N.M","H15/H15/RIFSGFSM03_N.M","H15/H15/RIFLGFCY10_N.M"
"Time Period","RIFSPFF_N.M","RIFSGFSM03_N.M","RIFLGFCY10_N.M"
"#;

/// The package with one row for each month from 1933-12 to `last` (the 10-year yield from 1953-04).
fn package(last: &str) -> String {
    let mut s = HEADER.to_string();
    for m in month_index("1933-12").unwrap()..=month_index(last).unwrap() {
        let tb = if m < month_index("1934-01").unwrap() { String::new() } else { format!("{:.2}", (m % 500) as f64 / 100.0) };
        let ten = if m < month_index("1953-04").unwrap() { "" } else { "4.50" };
        s.push_str(&format!("{},1.00,{tb},{ten}\n", month_text(m)));
    }
    s
}

fn day(t: &str) -> i64 {
    dates::parse(t).unwrap()
}

fn ask(cache: &Path, today: &str, text: &str) -> Result<(Status, String), String> {
    run(cache, day(today), |url| {
        assert_eq!(url, H15_URL);
        Ok(text.to_string())
    })
}

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("fa-official-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn read(cache: &Path, name: &str) -> String {
    std::fs::read_to_string(dir(cache).join(name)).unwrap_or_default()
}

#[test]
fn the_parser_takes_one_column_and_refuses_a_bad_column_unit_or_month() {
    let parse = |rows: &str| parse_h15(&format!("{HEADER}{rows}"), TB, "1934-01");
    let good = parse("1933-12,1.00,,\n1934-01,1.00,0.72,\n1934-02,1.00,0.62,\n1934-03,1.00,ND,\n").unwrap();
    assert_eq!(good, [("1934-01".to_string(), "0.72".to_string()), ("1934-02".to_string(), "0.62".to_string())]);
    for (rows, why) in [
        ("1934-02,1.00,0.62,\n", "1934-02 where 1934-01"),                       // the history starts late
        ("1934-01,1.00,0.72,\n1934-02,1.00,,\n1934-03,1.00,0.24,\n", "1934-03 where 1934-02"), // a hole
        ("1934-02,1.00,0.62,\n1934-01,1.00,0.72,\n", "where 1934-01"),           // the order
        ("1934-01,1.00,0.72,\n1934-01,1.00,0.72,\n", "1934-01 where 1934-02"),   // a month two times
        ("1934-13,1.00,0.72,\n", "bad month"),
        ("1934-01,1.00,x,\n", "not a number"),
        ("", "no value"),
    ] {
        let e = parse(rows).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert!(parse_h15(HEADER, "H15/H15/OTHER", "1934-01").unwrap_err().contains("no column"));
    let index = HEADER.replace("\"Unit:\",\"Percent:_Per_Year\",\"Percent:_Per_Year\"", "\"Unit:\",\"Percent:_Per_Year\",\"Index\"");
    assert!(parse_h15(&index, TB, "1934-01").unwrap_err().contains("unit"));
}

#[test]
fn a_bad_answer_changes_no_file_and_a_revision_is_reported_and_kept() {
    let cache = tmp("store");
    assert_eq!(state(&cache, day("2026-12-02")), State::Missing);
    let text = package("2026-11");
    assert_eq!(ask(&cache, "2026-12-02", &text).unwrap(), (Status::Updated, "TB3MS, GS10 to 2026-11".to_string()));
    // The readers of the repo read the files as they are.
    let (tb, ten) = (read(&cache, "TB3MS.csv"), read(&cache, "GS10.csv"));
    assert!(tb.starts_with("observation_date,TB3MS\n1934-01-01,") && tb.lines().last().unwrap().starts_with("2026-11-01,"));
    assert!(ten.starts_with("observation_date,GS10\n1953-04-01,4.50\n"));
    assert!(crate::macro_test::signal_b::tb3ms_months(&tb).unwrap().contains_key("2026-11"));
    assert!(crate::dcf::market::read_fred_monthly(&ten, "GS10.csv").is_ok());
    let record: Value = serde_json::from_str(&read(&cache, "h15.meta.json")).unwrap();
    assert_eq!((&record["address"], &record["bytes"]), (&json!(H15_URL), &json!(text.len())));
    assert_eq!(record["sha256"], json!(sha256_hex(text.as_bytes())));
    assert_eq!(record["read_utc"].as_str().unwrap().len(), 16);
    assert_eq!(ask(&cache, "2026-12-02", &text).unwrap().0, Status::Current);

    // Shorter, a month not there, the second series bad, and no answer: nothing changes.
    let without = |from: &str| text.lines().filter(|l| !l.starts_with(from)).map(|l| format!("{l}\n")).collect::<String>();
    let longer_tb_and_bad_ten = package("2026-12").replacen("1953-05,1.00,", "1953-05,1.00,9", 1).replacen(",4.50\n", ",x\n", 1);
    for bad in [package("2026-10"), without("2000-05"), longer_tb_and_bad_ten] {
        assert!(ask(&cache, "2026-12-02", &bad).is_err());
        assert_eq!((read(&cache, "TB3MS.csv"), read(&cache, "GS10.csv")), (tb.clone(), ten.clone()));
    }
    assert_eq!(run(&cache, day("2026-12-02"), |_| Err("HTTP 403".into())).unwrap_err(), "HTTP 403");
    assert_eq!(read(&cache, "revisions.log"), "");

    // The Board changes one old value: the file has the new value, the note and the log have both.
    let (month, was) = tb.lines().find(|l| l.starts_with("2026-10")).unwrap().split_once(',').unwrap();
    let revised = text.replacen(&format!("{},1.00,{was},", &month[..7]), "2026-10,1.00,9.99,", 1);
    let (status, note) = ask(&cache, "2026-12-02", &revised).unwrap();
    assert_eq!(status, Status::Updated);
    assert!(note.ends_with(&format!("1 revised (revisions.log), first: TB3MS 2026-10 {was} -> 9.99")), "{note}");
    assert!(read(&cache, "TB3MS.csv").contains("2026-10-01,9.99\n"));
    ask(&cache, "2026-12-02", &text).unwrap();
    let log = read(&cache, "revisions.log");
    assert_eq!(log.lines().count(), 2, "{log}");
    assert!(log.contains(&format!("TB3MS 2026-10 {was} -> 9.99")) && log.contains(&format!("9.99 -> {was}")), "{log}");
}

#[test]
fn a_month_is_due_from_day_1_and_late_after_day_8() {
    let cache = tmp("late");
    let text = package("2026-11");
    ask(&cache, "2026-12-31", &text).unwrap();
    assert!(state(&cache, day("2026-12-31")).is_current(), "December is not due before January");
    assert_eq!(state(&cache, day("2027-01-01")), State::Old { date: Some("2026-12-31".into()), why: "2026-12 is due".into() });
    assert_eq!(ask(&cache, "2027-01-05", &text).unwrap().0, Status::NotYet);
    assert!(state(&cache, day("2027-01-05")).is_current(), "asked one time a day");
    assert!(!state(&cache, day("2027-01-06")).is_current());
    assert_eq!(ask(&cache, "2027-01-08", &text).unwrap().0, Status::NotYet);
    let e = ask(&cache, "2027-01-09", &text).unwrap_err();
    assert!(e.starts_with("late: no 2026-12 in TB3MS, GS10 to 2026-11"), "{e}");
    assert!(!state(&cache, day("2027-01-09")).is_current(), "a late month is asked again");
}
