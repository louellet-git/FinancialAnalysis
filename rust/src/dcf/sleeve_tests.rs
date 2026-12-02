//! Tests of `fa dcf sleeve` (`sleeve.rs`), written before the first run: the eligibility rules, the rank and its tie, the
//! skip of a failed name, the data cut, and that price points after the cut are not read.

use super::sleeve::*;
use crate::market::prices::PricePoint;

fn cand(t: &str, p50: Option<f64>, rev: f64, close: Option<f64>, dv: Option<f64>) -> Candidate {
    Candidate { ticker: t.into(), p50, base_revenue: rev, close, dollar_volume: dv }
}

#[test]
fn each_eligibility_rule_removes_a_name() {
    let ok = |t: &str, r: f64| cand(t, Some(r * 10.0), 1e9, Some(10.0), Some(20e6));
    let c = vec![
        ok("GOOD", 1.0),
        cand("NOVALUE", None, 1e9, Some(10.0), Some(20e6)),
        cand("NEG", Some(-1.0), 1e9, Some(10.0), Some(20e6)),
        cand("BIG", Some(50.0), 30e9, Some(10.0), Some(20e6)),
        cand("NOCLOSE", Some(50.0), 1e9, None, Some(20e6)),
        cand("CHEAP", Some(50.0), 1e9, Some(4.99), Some(20e6)),
        cand("THIN", Some(50.0), 1e9, Some(10.0), Some(9.99e6)),
        cand("SHORT", Some(50.0), 1e9, Some(10.0), None),
    ];
    let p = select(&c);
    assert_eq!(p.iter().map(|x| x.ticker.as_str()).collect::<Vec<_>>(), vec!["GOOD"]);
    assert_eq!(p[0].weight, 0.05);
}

#[test]
fn the_rank_is_p50_over_close_with_a_tie_by_ticker_and_twenty_names() {
    // 25 eligible names: ratio 25 - i; names B and A share the top ratio; a failed name with the highest ratio is skipped
    let mut c: Vec<Candidate> = (0..25).map(|i| cand(&format!("T{i:02}"), Some((25 - i) as f64 * 10.0), 1e9, Some(10.0), Some(20e6))).collect();
    c.push(cand("B", Some(300.0), 1e9, Some(10.0), Some(20e6)));
    c.push(cand("A", Some(300.0), 1e9, Some(10.0), Some(20e6)));
    c.push(cand("FAIL", Some(1e6), 1e9, Some(10.0), Some(1.0)));
    let p = select(&c);
    assert_eq!(p.len(), NAMES);
    assert_eq!((p[0].ticker.as_str(), p[1].ticker.as_str(), p[2].ticker.as_str()), ("A", "B", "T00"));
    assert_eq!(p[19].ticker, "T17");
    assert!(p.windows(2).all(|w| w[0].ratio >= w[1].ratio));
    assert_eq!(p.iter().map(|x| x.rank).collect::<Vec<_>>(), (1..=20).collect::<Vec<_>>());
}

#[test]
fn the_data_cut_is_the_trading_day_before_the_date() {
    let idx: Vec<(String, f64)> = ["2026-11-18", "2026-11-19", "2026-11-20", "2026-11-23"].iter().map(|d| (d.to_string(), 1.0)).collect();
    assert_eq!(data_cut(&idx, "2026-11-23").as_deref(), Some("2026-11-20"));
    assert_eq!(data_cut(&idx, "2026-11-21").as_deref(), Some("2026-11-20"));
    assert_eq!(data_cut(&idx, "2026-11-18"), None);
}

fn pt(d: &str, close: f64, volume: i64) -> PricePoint {
    PricePoint { date: d.into(), open: close, high: close, low: close, close, volume }
}

#[test]
fn points_after_the_cut_are_not_read() {
    let days: Vec<String> = (1..=25).map(|i| format!("2026-10-{i:02}")).collect();
    let base: Vec<PricePoint> = days.iter().enumerate().map(|(i, d)| pt(d, 10.0 + i as f64, 1_000_000)).collect();
    let cut = "2026-10-22";
    let (c0, v0) = close_and_volume(&base, cut);
    assert_eq!(c0, Some(31.0));
    // the 20 days 2026-10-03 to 2026-10-22: closes 12 to 31, dollar volume median (21 + 22) / 2 million
    assert_eq!(v0, Some(21.5e6));
    let mut later = base.clone();
    for p in later.iter_mut().filter(|p| p.date.as_str() > cut) {
        p.close = 1e6;
        p.volume = 0;
    }
    assert_eq!(close_and_volume(&later, cut), (c0, v0));
    // no close on the cut day: no close; fewer than 20 days: no volume
    assert_eq!(close_and_volume(&base, "2026-10-26").0, None);
    assert_eq!(close_and_volume(&base[..10], "2026-10-10").1, None);
}

#[test]
fn the_csv_has_the_header_of_the_order_task() {
    let p = select(&[cand("X", Some(20.0), 1e9, Some(10.0), Some(20e6))]);
    let s = csv("2026-12-01", &p);
    assert_eq!(s, "rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight\n2026-12-01,X,1,20.0000,10.0000,2.000000,1000000000,0.0500\n");
}

/// A facts file with the cover-page facts of the check: a public float at `float_end`, share counts (end, value, form, filed).
fn facts(float: f64, float_end: &str, float_filed: &str, shares: &[(&str, f64, &str, &str)]) -> serde_json::Value {
    let sh: Vec<serde_json::Value> = shares.iter().map(|(e, v, f, d)| serde_json::json!({"end": e, "val": v, "form": f, "filed": d})).collect();
    serde_json::json!({"facts": {"dei": {
        "EntityPublicFloat": {"units": {"USD": [{"end": float_end, "val": float, "form": "10-K", "filed": float_filed}]}},
        "EntityCommonStockSharesOutstanding": {"units": {"shares": sh}}
    }}})
}

/// A CTVA-type fault: the price file is on another basis (about one fifth). The float of the 10-K cover over the close
/// times the shares is far above 1: a flag. The same company with a close on the right basis: no flag.
#[test]
fn a_price_basis_fault_is_flagged() {
    let f = facts(50.6e9, "2025-06-30", "2026-02-12", &[("2025-07-25", 685e6, "10-Q", "2025-08-01"), ("2026-01-31", 680e6, "10-K", "2026-02-12"), ("2026-11-05", 667e6, "10-Q", "2026-11-12")]);
    let wrong = vec![pt("2025-06-27", 13.0, 1), pt("2025-06-30", 13.2, 1)];
    let (flags, _) = check_facts(&f, &wrong, "2026-11-20");
    assert_eq!(flags.len(), 1, "{flags:?}");
    assert!(flags[0].starts_with("price basis: public float / (close x shares) = 5.60"), "{}", flags[0]);
    let right = vec![pt("2025-06-30", 74.0, 1)];
    assert!(check_facts(&f, &right, "2026-11-20").0.is_empty());
    // facts filed after the cut are not read: the float of 2026-02-12 does not exist on 2026-01-15
    let (flags, notes) = check_facts(&f, &wrong, "2026-01-15");
    assert!(flags.is_empty() && notes.iter().any(|n| n.starts_with("price basis not checked")), "{flags:?} {notes:?}");
}

/// A split or a merger since the last 10-K: the cover share count changes by more than the limit.
#[test]
fn a_share_change_since_the_last_10k_is_flagged() {
    let f = facts(9.0e9, "2025-06-30", "2026-02-12", &[("2025-07-31", 100e6, "10-Q", "2025-08-05"), ("2026-01-31", 100e6, "10-K", "2026-02-12"), ("2026-10-31", 200e6, "10-Q", "2026-11-05")]);
    let close = vec![pt("2025-06-30", 90.0, 1)];
    let (flags, _) = check_facts(&f, &close, "2026-11-20");
    assert_eq!(flags.len(), 1, "{flags:?}");
    assert!(flags[0].starts_with("share count since the last 10-K: 2.00 times"), "{}", flags[0]);
    assert!(check_facts(&f, &close, "2026-10-01").0.is_empty());
}

fn many(n: usize) -> Vec<Candidate> {
    (0..n).map(|i| cand(&format!("T{i:02}"), Some((n - i) as f64 * 10.0), 1e9, Some(10.0), Some(20e6))).collect()
}

/// Rule 7, the fixed answer of the replacement: a flagged name is skipped and the next name takes its place.
#[test]
fn a_flagged_name_is_replaced_by_the_next_one() {
    let sel = select_checked(&many(22), &|t| if t == "T00" || t == "T04" { vec!["fault".into()] } else { vec![] }, &|_| true);
    let names: Vec<&str> = sel.picks.iter().map(|p| p.ticker.as_str()).collect();
    let want: Vec<String> = (0..22).filter(|i| *i != 0 && *i != 4).map(|i| format!("T{i:02}")).collect();
    assert_eq!(names, want.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(sel.picks.iter().map(|p| p.rank).collect::<Vec<_>>(), (1..=20).collect::<Vec<_>>());
    assert_eq!(sel.skipped, vec![("T00".to_string(), 1, vec!["fault".to_string()]), ("T04".to_string(), 5, vec!["fault".to_string()])]);
    assert_eq!((sel.unchecked, sel.refuse), (0, None));
}

/// More than 3 flags, or fewer than 20 names after the check: REFUSE (no trade on that date).
#[test]
fn too_many_flags_or_too_few_names_refuse() {
    let sel = select_checked(&many(30), &|t| if ["T01", "T02", "T03", "T05"].contains(&t) { vec!["fault".into()] } else { vec![] }, &|_| true);
    assert!(sel.refuse.as_deref().is_some_and(|r| r.starts_with("4 names flagged")), "{:?}", sel.refuse);
    let sel = select_checked(&many(20), &|t| if t == "T07" { vec!["fault".into()] } else { vec![] }, &|_| true);
    assert!(sel.refuse.as_deref().is_some_and(|r| r.starts_with("19 names after the data check")), "{:?}", sel.refuse);
    assert!(select_checked(&many(20), &|_| vec![], &|_| true).refuse.is_none());
}

/// The numbers of the code are the numbers of the rule file (the file has no fields for them: its text says them).
#[test]
fn the_constants_are_the_numbers_of_the_rule_file() {
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../trading/hypotheses/dcf-sleeve-paper-v1.toml")).unwrap();
    for (n, phrase) in [(NAMES, "the 20 eligible names"), (MAX_FLAGS, "more than 3 of the 20"), (VOLUME_DAYS, "the 20 trading days"), (MAX_UNCHECKED, "more than 10 of the 20 picks")] {
        assert!(text.contains(phrase), "{n}: '{phrase}'");
    }
    assert_eq!((MAX_REVENUE, MIN_CLOSE, MIN_DOLLAR_VOLUME), (30e9, 5.0, 10e6));
    for phrase in ["below 30 billion US$", "5 US$ or more", "10 million US$ or more", "id = \"dcf-sleeve-paper-v1\""] {
        assert!(text.contains(phrase), "'{phrase}'");
    }
    assert_eq!(RULE_ID, "dcf-sleeve-paper-v1");
    assert_eq!((FLOAT_RATIO, SHARE_CHANGE), ((0.1, 1.25), (0.8, 1.25)));
    for phrase in ["0.1 to 1.25", "0.8 to 1.25"] {
        assert!(text.contains(phrase), "'{phrase}'");
    }
}

/// More than 10 of the 20 picks with the price basis not checked: REFUSE; 10 is still a list.
#[test]
fn too_many_unchecked_picks_refuse() {
    // `checked(k)`: the names T00 to T(k-1) have the price basis not checked
    let unchecked = |k: usize| move |t: &str| t[1..].parse::<usize>().unwrap() >= k;
    let sel = select_checked(&many(20), &|_| vec![], &unchecked(10));
    assert_eq!((sel.unchecked, sel.refuse.is_none()), (10, true));
    let sel = select_checked(&many(20), &|_| vec![], &unchecked(11));
    assert_eq!(sel.unchecked, 11);
    assert!(sel.refuse.as_deref().is_some_and(|r| r.starts_with("11 of the picks with the price basis not checked")), "{:?}", sel.refuse);
}

/// A 10-K cover count older than 15 months is not the last 10-K: the share change is not checked (the PR case, a company
/// with two classes of shares and no plain count on its newer 10-K covers).
#[test]
fn an_old_10k_count_is_not_checked() {
    let f = facts(9.0e9, "2025-06-30", "2026-02-12", &[("2022-02-18", 284.8e6, "10-K", "2022-02-24"), ("2025-07-31", 800e6, "10-Q", "2025-08-07"), ("2026-10-31", 838.7e6, "10-Q", "2026-11-05")]);
    let close = vec![pt("2025-06-30", 11.25, 1)];
    let (flags, notes) = check_facts(&f, &close, "2026-11-20");
    assert!(flags.is_empty(), "{flags:?}");
    assert!(notes.iter().any(|n| n.starts_with("share change not checked: the last 10-K cover count (2022-02-18)")), "{notes:?}");
}

#[test]
fn a_later_build_refuses_the_v1_rule_and_names_the_pinned_commit() {
    // asked by Quality and Risk on 2026-12-01: the list of v1 comes only from the engine of b6109ad
    let why = pinned_refusal(RULE_ID).expect("v1 is pinned");
    assert!(why.contains("b6109ad") && why.contains("515ad21") && why.contains("utility"), "{why}");
    assert!(pinned_refusal("dcf-sleeve-paper-v2").is_none());
}

#[test]
fn the_command_with_the_v1_rule_file_stops_at_the_guard_with_exit_2() {
    // the cache path does not exist, so the test also needs the error text: without the guard, the run stops later
    // with "no SPY series in the cache" (the mutant found by Quality and Risk)
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dir = std::env::temp_dir().join(format!("fa_sleeve_pin_{}", std::process::id()));
    let out = dir.join("targets.csv");
    let rule = repo.join("trading/hypotheses/dcf-sleeve-paper-v1.toml");
    let args: Vec<String> = ["--rule", rule.to_str().unwrap(), "--date", "2026-11-23", "--cache", dir.join("no_cache").to_str().unwrap(), "--out", out.to_str().unwrap(), "--log", dir.join("log.csv").to_str().unwrap()]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let err = run(&repo, &args).expect_err("the guard stops the run").to_string();
    assert!(err.contains("pinned to the engine of commit b6109ad"), "{err}");
    assert_eq!(command(&repo, &args), 2);
    assert!(!out.exists(), "no target file");
}
