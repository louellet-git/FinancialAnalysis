//! The tests of `targets.rs`.

use super::*;

fn uni() -> HashSet<String> {
    ["AAA", "BBB", "CCC", "DDD"].iter().map(|s| s.to_string()).collect()
}

fn file(date: &str, rows: &[(&str, f64)]) -> String {
    let mut s = format!("# source_commit = {TARGETS_SOURCE_COMMIT}\n{TARGETS_HEADER}\n");
    for (k, (t, w)) in rows.iter().enumerate() {
        s.push_str(&format!("{date},{t},{},{w},louellet-git\n", k + 1));
    }
    s
}

#[test]
fn the_rebalance_dates_of_rule_4_are_the_first_trading_day_on_or_after_the_20th() {
    // 2026-11-20 is a Friday; 2027-03-20 is a Saturday (the Monday 22nd); 2026-12-21 is not a rebalance month.
    assert_eq!(rebalance_date(2026, 11), "2026-11-20");
    assert_eq!(rebalance_date(2027, 3), "2027-03-22");
    assert!(is_rebalance_date("2026-11-20") && is_rebalance_date("2027-03-22"));
    assert!(!is_rebalance_date("2027-03-20") && !is_rebalance_date("2026-12-21") && !is_rebalance_date("2026-11-23"));
}

#[test]
fn the_date_check_of_the_targets_file() {
    let ok = file("2027-03-22", &[("AAA", 0.05), ("BBB", 0.05)]);
    assert_eq!(parse_targets(&ok, "2027-03-22", &uni(), None).unwrap().len(), 2);
    // Not a rebalance date: refused, unless it is the first-build date of the task.
    let first = file("2026-12-02", &[("AAA", 0.05)]);
    assert!(parse_targets(&first, "2026-12-02", &uni(), None).unwrap_err().contains("not a rebalance date"));
    assert!(parse_targets(&first, "2026-12-02", &uni(), Some("2026-12-02")).is_ok());
    assert!(parse_targets(&first, "2026-12-02", &uni(), Some("2026-12-03")).is_err());
    // A row of another date than the file.
    assert!(parse_targets(&file("2027-03-19", &[("AAA", 0.05)]), "2027-03-22", &uni(), None).unwrap_err().contains("not the date of the file"));
}

#[test]
fn a_targets_file_outside_6g_is_refused() {
    let d = "2027-03-22";
    let refused = |text: String, want: &str| {
        let e = parse_targets(&text, d, &uni(), None).unwrap_err();
        assert!(e.contains(want), "{want}: {e}");
    };
    refused(file(d, &[("AAA", 0.051)]), "above 0.05");
    refused(file(d, &[("AAA", -0.01)]), "a short");
    refused(file(d, &[("AAA", 0.05), ("AAA", 0.05)]), "twice");
    refused(file(d, &[("ZZZ", 0.05)]), "not in");
    refused(format!("# source_commit = {TARGETS_SOURCE_COMMIT}\nrebalance_date,ticker,rank,weight,written_by,close\n{d},AAA,1,0.05,louellet-git,10.0\n"), "the header");
    refused(file(d, &[("AAA", 0.05)]).replace("louellet-git", "not a login!"), "not a GitHub login");
    let big: HashSet<String> = (0..21).map(|k| format!("T{k}")).collect();
    let rows: Vec<(String, f64)> = (0..21).map(|k| (format!("T{k}"), 0.04)).collect();
    let text = file(d, &rows.iter().map(|(t, w)| (t.as_str(), *w)).collect::<Vec<_>>());
    assert!(parse_targets(&text, d, &big, None).unwrap_err().contains("more than 20"));
    // A sum above 100% needs more than 20 names at 5%: the count check comes first; with the names of a test universe the sum check acts alone.
    let rows: Vec<(String, f64)> = (0..20).map(|k| (format!("T{k}"), 0.05)).collect();
    let mut text = file(d, &rows.iter().map(|(t, w)| (t.as_str(), *w)).collect::<Vec<_>>());
    assert!(parse_targets(&text, d, &big, None).is_ok(), "20 x 5% = 100%");
    text = text.replacen("0.05", "0.0500001", 1);
    assert!(parse_targets(&text, d, &big, None).is_err(), "above 5% or above 100%");
}

#[test]
fn fa_algo_targets_drops_the_price_columns() {
    let csv = format!("{}\n2027-03-22,AAA,1,120.5000,100.0000,1.205000,2000000000,0.0500\n2027-03-22,BBB,2,50.0000,45.0000,1.111111,900000000,0.0500\n", crate::dcf::sleeve::CSV_HEADER);
    let out = from_sleeve_csv(&csv, "louellet-git", None).unwrap();
    assert_eq!(out, format!("# source_commit = {TARGETS_SOURCE_COMMIT}\n{TARGETS_HEADER}\n2027-03-22,AAA,1,0.0500,louellet-git\n2027-03-22,BBB,2,0.0500,louellet-git\n"));
    assert!(!out.contains("120.5") && !out.contains("100.0000"));
    assert_eq!(parse_targets(&out, "2027-03-22", &uni(), None).unwrap()[1].ticker, "BBB");
    assert!(from_sleeve_csv(&csv, "bad login", None).is_err());
    assert!(from_sleeve_csv("a,b\n", "louellet-git", None).is_err());
}

#[test]
fn the_exclusion_block_of_a_rebalance_is_recorded_and_checked() {
    let csv = format!("{}\n2027-03-22,AAA,1,120.5000,100.0000,1.205000,2000000000,0.0500\n", crate::dcf::sleeve::CSV_HEADER);
    let x = Exclusion { names: vec!["CCC".into()], by: "louellet-git".into(), on: "2027-03-22".into() };
    let out = from_sleeve_csv(&csv, "louellet-git", Some(&x)).unwrap();
    assert!(out.starts_with("# source_commit = b6109ad44a13b1830e88ce14ac1d17a25451db93\n# excluded_names = CCC\n# excluded_by = louellet-git\n# excluded_on = 2027-03-22\n# excluded_reason = envelope: the asset check refused the name (not tradable, a class share, or not fractionable with one share above 5% of the sleeve)\n"), "{out}");
    assert!(!out.contains("120.5"), "no price");
    assert_eq!(parse_exclusion(&out, &uni()).unwrap(), Some(x));
    assert_eq!(parse_targets(&out, "2027-03-22", &uni(), None).unwrap().len(), 1);
    // Each field is checked when present.
    for (from, to, want) in [
        ("excluded_reason = envelope: the asset check refused the name (not tradable, a class share, or not fractionable with one share above 5% of the sleeve)", "excluded_reason = one share is 1,500 USD", "excluded_reason"),
        ("excluded_by = louellet-git", "excluded_by = not a login", "not a GitHub login"),
        ("excluded_on = 2027-03-22", "excluded_on = soon", "not a date"),
        ("excluded_names = CCC", "excluded_names = ZZZ", "not in"),
        ("excluded_names = CCC", "excluded_names = AAA", "excluded and in the targets"),
        ("# excluded_on = 2027-03-22\n", "", "together"),
        ("# excluded_on = 2027-03-22\n", "# excluded_on = 2027-03-22\n# close = 120.5\n", "not known"),
    ] {
        let e = parse_targets(&out.replace(from, to), "2027-03-22", &uni(), None).unwrap_err();
        assert!(e.contains(want), "{want}: {e}");
    }
}

#[test]
fn the_cap_on_an_order_day_and_on_another_day() {
    // Order day 2027-03-22 (Monday) and the next 3 market days; then no new order.
    assert_eq!(order_day("2027-03-22", "2027-03-22"), Some(0));
    assert_eq!(order_day("2027-03-22", "2027-03-25"), Some(3));
    assert_eq!(order_day("2027-03-22", "2027-03-26"), None, "the 5th market day");
    assert_eq!(order_day("2027-03-22", "2027-03-27"), None, "a Saturday");
    assert_eq!(order_day("2027-03-22", "2027-03-19"), None, "before the date");
    // Good Friday 2027-03-26 is a holiday: the 3rd extra market day of a rebalance of Tuesday 2027-03-23 is Monday 2027-03-29.
    assert_eq!(order_day("2027-03-23", "2027-03-29"), Some(3));
    assert_eq!(order_day_cap(20), 44);
    assert_eq!(order_day_cap(3), 10);
    assert_eq!(order_day_cap(0), 4);
    assert_eq!(latest_targets_date(&["trading/runs/dcf-sleeve-paper-v1/targets-2026-12-02.csv".into(), "targets-2027-03-22.csv".into(), "README.md".into()], "2027-03-24"), Some("2027-03-22".into()));
    assert_eq!(latest_targets_date(&["targets-2027-03-22.csv".into()], "2027-03-21"), None);
}

#[test]
fn the_names_are_read_in_turn_because_20_names_at_each_poll_pass_the_budget() {
    let budget = crate::trading::algo::paper::REQUESTS_PER_MIN_PER_SLEEVE as f64;
    assert!(quote_reads_per_min(5.0, 20) > budget, "20 names at each poll of 5 s: 240 a minute");
    assert!(quote_reads_per_min(5.0, 1) <= budget / 2.0, "one name at each poll: 12 a minute, the rest for the trading requests");
    assert!(name_read_interval_secs(5.0, 20) >= 20.0, "each name about every 20 s or slower");
    assert_eq!(name_read_interval_secs(5.0, 20), 100.0);
}

#[test]
fn the_size_of_a_name_and_a_fractional_reject_that_becomes_whole_shares() {
    // Invented: a sleeve of 20,000 USD, 5% a name = 1,000 USD.
    assert_eq!(target_qty(0.05, 20_000.0, 300.0, SizeRule::FractionalLimit), 3.3333);
    assert_eq!(size_rule(Some(true), false), SizeRule::FractionalLimit);
    // The broker rejected the fractional order: the next order day sends whole shares, the nearest (3.33 -> 3).
    assert_eq!(size_rule(Some(true), true), SizeRule::WholeShares);
    assert_eq!(target_qty(0.05, 20_000.0, 300.0, SizeRule::WholeShares), 3.0);
    // The nearest is 4 (3.6), but 4 x 280 = 1,120 is above 5% of the sleeve: rounded down to 3.
    assert_eq!(target_qty(0.05, 20_000.0, 280.0, SizeRule::WholeShares), 3.0);
    // A flag that is not readable: whole shares (fail closed). One share above 5% of the sleeve: 0 shares (no skip rule in the rule file).
    assert_eq!(size_rule(None, false), SizeRule::WholeShares);
    assert_eq!(target_qty(0.05, 20_000.0, 1_500.0, SizeRule::WholeShares), 0.0);
    assert!(SizeRule::WholeShares.text().contains("whole shares") && SizeRule::FractionalLimit.text().contains("fractional limit"));
}

#[test]
fn the_plan_sells_first_buys_only_names_of_the_file_and_one_order_a_name() {
    let t = |x: &str, w: f64| Target { rebalance_date: "2027-03-22".into(), ticker: x.into(), rank: 1, weight: w, written_by: "louellet-git".into() };
    let targets = vec![t("AAA", 0.05), t("BBB", 0.05)];
    let held = vec![("CCC".to_string(), 2.5), ("BBB".to_string(), 5.0)];
    let px = |x: &str| match x {
        "AAA" => Some(100.0),
        "BBB" => Some(250.0),
        _ => None,
    };
    let ok = |_: &str| Some(AssetFacts { tradable: true, fractionable: true });
    let (p, notes) = plan(&targets, &held, 20_000.0, &px, &|_| SizeRule::FractionalLimit, &ok);
    assert!(notes.is_empty());
    // CCC is not in the file: sold in full; BBB is above its target 4: sell 1; AAA: buy 10. Sells first.
    assert_eq!(p.iter().map(|o| (o.ticker.as_str(), o.sell, o.qty)).collect::<Vec<_>>(), vec![("CCC", true, 2.5), ("BBB", true, 1.0), ("AAA", false, 10.0)]);
    let names: HashSet<&str> = p.iter().map(|o| o.ticker.as_str()).collect();
    assert_eq!(names.len(), p.len(), "one order a name");
    // A name with no price gets no order today.
    let (p, notes) = plan(&[t("DDD", 0.05)], &[], 20_000.0, &px, &|_| SizeRule::WholeShares, &ok);
    assert!(p.is_empty() && notes[0].contains("no price"));
    // At order time: a name that is not tradable, or not fractionable with one share above 5% of the sleeve: no order, an ALERT line, no
    // replacement. AAA costs 100 (0.5% of 20,000): not fractionable is fine; BBB is not tradable.
    let facts = |x: &str| Some(AssetFacts { tradable: x != "BBB", fractionable: false });
    let (p, notes) = plan(&targets, &[], 20_000.0, &px, &|_| SizeRule::WholeShares, &facts);
    assert_eq!(p.iter().map(|o| o.ticker.as_str()).collect::<Vec<_>>(), ["AAA"]);
    assert!(notes.iter().any(|n| n.starts_with("ALERT: BBB") && n.contains("not tradable")), "{notes:?}");
    let (p, notes) = plan(&[t("AAA", 0.05)], &[], 1_000.0, &px, &|_| SizeRule::WholeShares, &|_| Some(AssetFacts { tradable: true, fractionable: false }));
    assert!(p.is_empty() && notes[0].contains("above 5% of the sleeve"), "one share of 100 is above 5% of 1,000: {notes:?}");
}

#[test]
fn the_list_check_names_each_name_that_cannot_be_traded_and_gives_the_exclude_list() {
    // Invented: a sleeve of 20,000 USD (5% = 1,000). AAA: 1,500 a share, not fractionable; BBB: not tradable; CCC: fine; DDD: no reply.
    let names: Vec<String> = ["AAA", "BBB", "CCC", "DDD"].iter().map(|s| s.to_string()).collect();
    let mut facts = |x: &str| match x {
        "AAA" => Ok(AssetFacts { tradable: true, fractionable: false }),
        "BBB" => Ok(AssetFacts { tradable: false, fractionable: true }),
        "CCC" => Ok(AssetFacts { tradable: true, fractionable: false }),
        _ => Err("HTTP 500".to_string()),
    };
    let mut close = |x: &str| Ok(if x == "AAA" { 1_500.0 } else { 100.0 });
    let (bad, exclude) = check_list(&names, &mut facts, &mut close, 20_000.0);
    assert_eq!(exclude, "AAA,BBB,DDD");
    assert!(bad[0].1.contains("not fractionable") && bad[1].1.contains("not tradable") && bad[2].1.contains("fail closed"), "{bad:?}");
    // A class share is in the list with no read of the broker, and a targets file that holds one is refused.
    let (bad, exclude) = check_list(&["BF-B".to_string()], &mut |_| panic!("no read"), &mut |_| panic!("no read"), 20_000.0);
    assert!(exclude == "BF-B" && bad[0].1.contains("class share"), "{bad:?}");
    let file = |n: &str| format!("# source_commit = {TARGETS_SOURCE_COMMIT}\n{TARGETS_HEADER}\n2027-03-22,{n},1,0.05,louellet-git\n");
    let u: HashSet<String> = ["BF-B", "AAA"].iter().map(|s| s.to_string()).collect();
    assert!(parse_targets(&file("BF-B"), "2027-03-22", &u, None).unwrap_err().contains("class share"));
    assert_eq!(parse_targets(&file("AAA"), "2027-03-22", &u, None).unwrap().len(), 1);
    assert!(parse_asset(&serde_json::json!({"tradable": true, "fractionable": false})).is_ok());
    assert!(parse_asset(&serde_json::json!({"tradable": true})).is_err());
}

#[test]
fn the_close_of_a_fractional_position_after_a_rejected_fractional_limit_sell() {
    assert_eq!(close_steps(3.4567, false), vec![CloseStep::Limit(3.4567)]);
    let steps = close_steps(3.4567, true);
    assert_eq!(steps, vec![CloseStep::WholeLimit(3.0), CloseStep::MarketPart(0.4567)]);
    assert!(steps[1].text().contains("market close of the part"));
    assert_eq!(close_steps(0.25, true), vec![CloseStep::MarketPart(0.25)]);
    assert_eq!(close_steps(4.0, true), vec![CloseStep::Limit(4.0)], "a whole position needs no market part");
    // The market order of the part: only between 09:35 and 15:55, and only below one share.
    let (open, last) = (9 * 3600 + 35 * 60, 15 * 3600 + 55 * 60);
    assert!(market_part_allowed(0.4567, 10 * 3600, open, last));
    assert!(!market_part_allowed(0.4567, 9 * 3600 + 34 * 60, open, last) && !market_part_allowed(0.4567, last, open, last));
    assert!(!market_part_allowed(1.0, 10 * 3600, open, last));
}

#[test]
fn the_benchmark_list_is_checked_and_made_from_the_eligible_list() {
    let t = |x: &str| Target { rebalance_date: "2027-03-22".into(), ticker: x.into(), rank: 1, weight: 0.05, written_by: "louellet-git".into() };
    let eligible = "rebalance_date,ticker\n2027-03-22,AAA\n2027-03-22,BBB\n2027-03-22,CCC\n";
    let text = benchmark_from_eligible(eligible, "louellet-git").unwrap();
    assert!(text.starts_with("# written_by = louellet-git\n# source_commit = 515ad217f0a8446a9114e0c63319a539137ec773\nrebalance_date,ticker\n"), "{text}");
    // CCC was excluded from the choice: it is in the benchmark list and not in the targets.
    assert_eq!(parse_benchmark(&text, "2027-03-22", &uni(), &[t("AAA"), t("BBB")]).unwrap(), vec!["AAA", "BBB", "CCC"]);
    for (bad, want) in [
        (text.replace("2027-03-22,BBB", "2027-03-22,AAA"), "twice"),
        (text.replace("2027-03-22,CCC", "2027-03-22,ZZZ"), "not in"),
        (text.replace("2027-03-22,CCC", "2027-03-19,CCC"), "is not '2027-03-22"),
        (text.replace("515ad217f0a8446a9114e0c63319a539137ec773", "deadbeef"), "source_commit"),
        (text.replace("# written_by = louellet-git\n", ""), "written_by"),
        (text.replace("# written_by", "# close = 1\n# written_by"), "not known"),
    ] {
        let e = parse_benchmark(&bad, "2027-03-22", &uni(), &[t("AAA")]).unwrap_err();
        assert!(e.contains(want), "{want}: {e}");
    }
    assert!(parse_benchmark(&text, "2027-03-22", &uni(), &[t("DDD")]).unwrap_err().contains("the target DDD is not in the benchmark list"));
    let big: HashSet<String> = (0..1001).map(|k| format!("T{k}")).collect();
    let many = benchmark_from_eligible(&format!("rebalance_date,ticker\n{}", (0..1001).map(|k| format!("2027-03-22,T{k}\n")).collect::<String>()), "louellet-git").unwrap();
    assert!(parse_benchmark(&many, "2027-03-22", &big, &[]).unwrap_err().contains("1 to 1000"));
    assert!(benchmark_from_eligible("a,b\n", "louellet-git").is_err());
}

#[test]
fn the_targets_file_needs_its_source_commit_and_refuses_a_hash_line_after_the_header() {
    let d = "2027-03-22";
    let ok = file(d, &[("AAA", 0.05)]);
    assert!(parse_targets(&ok, d, &uni(), None).is_ok());
    assert!(parse_targets(&ok.replace(TARGETS_SOURCE_COMMIT, "515ad217f0a8446a9114e0c63319a539137ec773"), d, &uni(), None).unwrap_err().contains("source_commit"));
    assert!(parse_targets(&ok.replace(&format!("# source_commit = {TARGETS_SOURCE_COMMIT}\n"), ""), d, &uni(), None).unwrap_err().contains("source_commit"));
    let late = format!("{ok}# excluded_names = BBB\n");
    assert!(parse_targets(&late, d, &uni(), None).unwrap_err().contains("after the CSV header"));
    // The cap at 25 names is the maximum 44; 20 x 5% = 100% passes (the sum check is a backstop with a tolerance of 1e-9).
    assert_eq!(order_day_cap(25), 44);
    let big: HashSet<String> = (0..20).map(|k| format!("T{k}")).collect();
    let rows: Vec<(String, f64)> = (0..20).map(|k| (format!("T{k}"), 0.05)).collect();
    assert!(parse_targets(&file(d, &rows.iter().map(|(t, w)| (t.as_str(), *w)).collect::<Vec<_>>()), d, &big, None).is_ok());
    // A name with 0 shares at its price (whole shares, one share above 5%): an ALERT, not a silent 0.
    let t = Target { rebalance_date: d.into(), ticker: "AAA".into(), rank: 1, weight: 0.05, written_by: "louellet-git".into() };
    let (p, notes) = plan(&[t], &[], 20_000.0, &|_| Some(1_500.0), &|_| SizeRule::WholeShares, &|_| None);
    assert!(p.is_empty() && notes[0].starts_with("ALERT: AAA") && notes[0].contains("0 shares"), "{notes:?}");
}
