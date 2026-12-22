//! Fixed answers by hand calculation, on constructed series only.

use super::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn m(i: usize) -> String {
    month_of_index(2000 * 12 + i as i64)
}

fn ends(c: &[f64]) -> Vec<MonthEnd> {
    c.iter().enumerate().map(|(i, &close)| MonthEnd { month: m(i), date: format!("{}-28", m(i)), close }).collect()
}

/// TB3MS in percent a year, month 0 upward.
fn rates(v: &[(usize, f64)]) -> BTreeMap<String, f64> {
    let mut r: BTreeMap<String, f64> = (0..40).map(|i| (m(i), 0.0)).collect();
    for &(i, x) in v {
        r.insert(m(i), x);
    }
    r
}

#[test]
fn month_ends_take_the_last_close_and_stop_at_a_gap() {
    let d = |s: &str, c: f64| (s.to_string(), c);
    let rows = [d("2000-01-03", 1.0), d("2000-01-31", 2.0), d("2000-02-28", 3.0), d("2000-03-01", 9.0)];
    let e = month_ends(&rows, "2000-02").unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!((e[0].close, e[0].date.as_str(), e[1].close), (2.0, "2000-01-31", 3.0));
    assert!(month_ends(&[d("2000-01-31", 1.0), d("2000-03-31", 1.0)], "2000-12").unwrap_err().contains("2000-02"));
    assert!(month_ends(&[d("2000-01-31", 0.0)], "2000-12").is_err());
}

#[test]
fn rule_return12_by_hand() {
    // c12 = 99 < c0 = 100: flat. c12 = 101: long. c12 = 100: not above 0: flat.
    let mut c = vec![80.0; 13];
    c[0] = 100.0;
    for (last, long) in [(99.0, false), (101.0, true), (100.0, false)] {
        c[12] = last;
        assert_eq!(signal(Rule::Return12, &ends(&c), 12), Some(long), "{last}");
    }
    assert_eq!(signal(Rule::Return12, &ends(&c), 11), None);
}

#[test]
fn rule_mean10_by_hand() {
    // Months 1 to 9 = 100, month 10 = 101: mean of the last 10 = 100.1, long. Month 0 = 1000 must not count
    // (a mean of 11 closes is 182: flat).
    let mut c = vec![100.0; 11];
    c[0] = 1000.0;
    c[10] = 101.0;
    assert_eq!(signal(Rule::Mean10, &ends(&c), 10), Some(true));
    // All equal: not above: flat.
    assert_eq!(signal(Rule::Mean10, &ends(&[5.0; 10]), 9), Some(false));
    assert_eq!(signal(Rule::Mean10, &ends(&[5.0; 10]), 8), None);
    // The two rules differ: c0 = 100, then 80, then c12 = 99. R1: 99 < 100 flat; R2: mean 81.9, long.
    let mut d = vec![80.0; 13];
    d[0] = 100.0;
    d[12] = 99.0;
    assert_eq!(signal(Rule::Return12, &ends(&d), 12), Some(false));
    assert_eq!(signal(Rule::Mean10, &ends(&d), 12), Some(true));
}

fn path() -> Vec<f64> {
    let mut c = vec![100.0; 9];
    c.extend([110.0, 99.0, 200.0, 220.0, 220.0]); // months 9 to 13
    c
}

#[test]
fn timing_bill_and_costs_by_hand() {
    // Signals (R2): end of month 9: 110 > 101, long for month 10. End of 10: 99 < 100.9, flat for month 11.
    // End of 11: 200 > 110.9, long for month 12. End of 12: 220 > 122.9, long for month 13.
    // Bill: month m earns TB3MS of m-1: 1.2, 2.4, 3.6, 0 percent = 0.001, 0.002, 0.003, 0 a month. Cost 0.001.
    let rf = rates(&[(9, 1.2), (10, 2.4), (11, 3.6)]);
    let got = run(Rule::Mean10, &ends(&path()), &rf, &[], &m(10), &m(13), 0.001).unwrap();
    let want = [
        (true, -0.101, -0.101, 0.001),               // -10%, entry of both
        (false, 0.001, 200.0 / 99.0 - 1.0, 0.002),   // bill 0.002 less the exit; the fund month is missed
        (true, 0.099, 0.1, 0.003),                   // +10% less the entry; buy and hold pays no more
        (true, 0.0, 0.0, 0.0),                       // stays long: no cost
    ];
    assert_eq!(got.len(), 4);
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g.long, w.0, "{g:?}");
        assert!(close(g.rule, w.1) && close(g.hold, w.2) && close(g.rf, w.3), "{g:?} want {w:?}");
    }
    // Double cost: the three switches cost 0.002.
    let two = run(Rule::Mean10, &ends(&path()), &rf, &[], &m(10), &m(13), 0.002).unwrap();
    assert!(close(two[0].rule, -0.102) && close(two[1].rule, 0.0) && close(two[2].rule, 0.098) && close(two[3].rule, 0.0));
    assert!(close(two[0].hold, -0.102) && close(two[2].hold, 0.1));
    // A missing bill month stops.
    let mut short = rf.clone();
    short.remove(&m(11));
    assert!(run(Rule::Mean10, &ends(&path()), &short, &[], &m(10), &m(13), 0.001).unwrap_err().contains("TB3MS"));
}

#[test]
fn distribution_adds_to_the_month_of_the_ex_date_and_leaves_the_signal() {
    // 9.9 on a start close of 99 in month 11 = +10 points of return; month 10 and 12 stay.
    let d = [Distribution { ex_date: format!("{}-15", m(11)), amount: 9.9 }];
    let rf = rates(&[]);
    let a = run(Rule::Mean10, &ends(&path()), &rf, &[], &m(10), &m(12), 0.0).unwrap();
    let b = run(Rule::Mean10, &ends(&path()), &rf, &d, &m(10), &m(12), 0.0).unwrap();
    assert!(close(b[1].hold, a[1].hold + 0.1));
    assert!(close(b[1].rule, a[1].rule), "flat in month 11: no distribution");
    assert_eq!((a[0].hold, a[2].hold), (b[0].hold, b[2].hold));
    assert!(a.iter().zip(&b).all(|(x, y)| x.long == y.long));
}

#[test]
fn no_look_ahead_poison_after_the_decision_month() {
    let c: Vec<f64> = (0..36).map(|i| 100.0 + 10.0 * f64::from(i).sin() + f64::from(i)).collect();
    let rf = rates(&[]);
    for rule in [Rule::Return12, Rule::Mean10] {
        let clean = run(rule, &ends(&c), &rf, &[], &m(13), &m(35), 0.001).unwrap();
        for t in 14..34 {
            // Every close after month t and every bill value from month t+1 is changed.
            let mut p = c.clone();
            p.iter_mut().skip(t + 1).enumerate().for_each(|(k, x)| *x = if k % 2 == 0 { *x * 1000.0 } else { *x / 1000.0 });
            let mut r2 = rf.clone();
            (t + 1..40).for_each(|i| {
                r2.insert(m(i), 99.0);
            });
            let bad = run(rule, &ends(&p), &r2, &[], &m(13), &m(35), 0.001).unwrap();
            let k = t - 13; // the index of holding month t
            assert_eq!(&clean[..=k], &bad[..=k], "{t}");
            assert_eq!(clean[k + 1].long, bad[k + 1].long, "the position of month t+1 is known at the end of t ({t})");
            assert_ne!(clean[k + 1].hold, bad[k + 1].hold);
        }
    }
}

#[test]
fn window_is_107_months_and_later_data_is_not_read() {
    // Daily rows from 2016-11 to 2026-11, one a month, then the same with a different November 2026.
    let rows = |nov: f64| -> Vec<(String, f64)> {
        let first = month_index("2016-11").unwrap();
        let last = month_index("2026-11").unwrap();
        (first..=last).map(|i| (format!("{}-20", month_of_index(i)), if i == last { nov } else { 100.0 + (i - first) as f64 })).collect()
    };
    let e = month_ends(&rows(1.0), LAST_HOLD).unwrap();
    assert_eq!(e, month_ends(&rows(1e6), LAST_HOLD).unwrap());
    let rf: BTreeMap<String, f64> = (month_index("2016-01").unwrap()..=month_index("2026-12").unwrap()).map(|i| (month_of_index(i), 1.0)).collect();
    for rule in [Rule::Return12, Rule::Mean10] {
        let got = run(rule, &e, &rf, &[], FIRST_HOLD, LAST_HOLD, 0.001).unwrap();
        assert_eq!(got.len(), 107);
        assert_eq!((got[0].month.as_str(), got[106].month.as_str()), ("2017-12", "2026-10"));
    }
}

#[test]
fn sharpe_and_drawdown_by_hand() {
    // mean 0.01, deviations 0.01, -0.02, 0.01: variance 0.0006/2 = 0.0003; 0.01 / sqrt(0.0003) x sqrt(12) = 2.
    assert!(close(sharpe(&[0.02, -0.01, 0.02]), 2.0));
    // mean 0.02, sd 0.01: 2 sqrt(12).
    assert!(close(sharpe(&[0.03, 0.01, 0.02]), 2.0 * 12f64.sqrt()));
    assert_eq!(sharpe(&[0.01; 5]), 0.0);
    // Wealth 1.1, 0.55, 0.66, 0.594 against the peak 1.1: the largest fall is 50%.
    assert!(close(max_drawdown(&[0.1, -0.5, 0.2, -0.1]), 0.5));
    assert!(close(max_drawdown(&[-0.2]), 0.2));
}

#[test]
fn bootstrap_on_constructed_cases() {
    // a repeats 0.03, 0.01 and b repeats 0.01, -0.01 (12 months). Every circular block of 6 holds 3 of each pair,
    // so each draw has the observed difference. Sharpe a = 0.02 / sqrt(0.0012 / 11) x sqrt(12) = 2 sqrt(11); b = 0.
    let a: Vec<f64> = (0..12).map(|i| if i % 2 == 0 { 0.03 } else { 0.01 }).collect();
    let b: Vec<f64> = (0..12).map(|i| if i % 2 == 0 { 0.01 } else { -0.01 }).collect();
    let t = sharpe_diff_test(&a, &b, 6, 10_000, SEED);
    assert!(close(t.diff, 2.0 * 11f64.sqrt()), "{t:?}");
    // Centred draws are 0, below the difference: no count.
    assert!(close(t.p, 1.0 / 10_001.0), "{t:?}");
    assert!(t.se < 1e-9);
    // Swapped: the difference is negative and each centred draw (0) is at or above it.
    assert!(close(sharpe_diff_test(&b, &a, 6, 10_000, SEED).p, 1.0));
    // Pairing: the same series on both sides gives a difference of 0 in every draw: p = 1. Unpaired draws do not.
    let x: Vec<f64> = (0..107).map(|i| f64::from(i).sin() * 0.05).collect();
    let same = sharpe_diff_test(&x, &x, 6, 500, SEED);
    assert_eq!((same.diff, same.p, same.se), (0.0, 1.0, 0.0));
}

#[test]
fn pass_rule_needs_both_conditions() {
    assert!(passes(0.20, 0.0124));
    assert!(!passes(0.1999, 0.001));
    assert!(!passes(0.5, 0.0125));
}

#[test]
fn tb3ms_month_is_the_month_of_the_row() {
    let t = tb3ms_months("observation_date,TB3MS\n2017-11-01,1.23\n2017-12-01,1.32\n").unwrap();
    assert_eq!((t["2017-11"], t["2017-12"], t.len()), (1.23, 1.32, 2));
}

#[test]
fn hypothesis_file_holds_the_values_of_the_code() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(HYPOTHESIS);
    let v: toml::Value = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let p = &v["params"];
    let int = |k: &str| p[k].as_integer().unwrap();
    assert_eq!((int("block"), int("draws"), int("seed"), int("trials_page")), (BLOCK as i64, DRAWS as i64, SEED as i64, TRIALS_PAGE as i64));
    assert!(close(int("cost_bp_gld") as f64 / 1e4, FUNDS[0].1) && close(int("cost_bp_ura") as f64 / 1e4, FUNDS[1].1));
    assert!(close(p["min_sharpe_diff"].as_float().unwrap(), MIN_DIFF) && close(p["p_pass"].as_float().unwrap(), P_PASS));
    assert_eq!(&v["start"].as_str().unwrap()[..7], FIRST_HOLD);
    assert_eq!(&v["end"].as_str().unwrap()[..7], LAST_HOLD);
}

#[test]
fn each_verdict_says_low_power_and_a_pass_gives_no_order() {
    for pass in [true, false] {
        let t = verdict_text(pass);
        assert!(t.contains("low power") && t.contains("42% GLD") && t.contains("31% URA") && t.contains("18% branch 2") && t.contains("0.30"), "{t}");
    }
    assert!(verdict_text(true).contains("not evidence of an edge") && verdict_text(true).contains("no order"));
    assert!(verdict_text(false).starts_with("FAIL"));
    // The registered file keeps the true power of page Table 8, branch 2.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(HYPOTHESIS);
    let v: toml::Value = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(v["entry"]["power_value"].as_float(), Some(0.18));
}

/// The whole report from the files of a constructed cache: each verdict carries the words of the ruling.
#[test]
fn report_reads_the_files_and_prints_each_verdict() {
    let dir = std::env::temp_dir().join(format!("fa-signal-b-{}", std::process::id()));
    let write = |p: &str, text: String| {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    };
    let (first, last) = (month_index("2016-11").unwrap(), month_index("2026-11").unwrap());
    // A price that only rises: each rule is long in each month, equal to buy and hold (difference 0, p = 1: FAIL).
    let rows: Vec<String> = (first..=last).map(|i| {
        let c = 100.0 * 1.01f64.powi((i - first) as i32) * if i % 2 == 0 { 1.002 } else { 1.0 };
        format!("{{\"date\":\"{}-20\",\"open\":{c},\"high\":{c},\"low\":{c},\"close\":{c},\"volume\":1}}", month_of_index(i))
    }).collect();
    write("GLD/prices.json", format!("[{}]", rows.join(",")));
    write("URA/prices.json", format!("[{}]", rows.join(",")));
    write("URA/distributions.json", r#"{"source":"t","fetched":"t","address":"t","note":"t","distributions":[{"ex_date":"2020-12-01","amount":1.0}]}"#.into());
    let tb: String = (first..=last).map(|i| format!("{}-01,1.0\n", month_of_index(i))).collect();
    write("macro/fred/TB3MS.csv", format!("observation_date,TB3MS\n{tb}"));
    let out = report(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(out.matches("N = 107 months, 107 long (100.0%), 1 switches").count(), 4, "{out}");
    assert_eq!(out.matches("difference +0.000; one-sided p 1.0000").count(), 4, "{out}");
    assert_eq!(out.matches("VERDICT").count(), 4);
    for l in out.lines().filter(|l| l.contains("VERDICT")) {
        assert!(l.contains("FAIL") && l.contains(LOW_POWER), "{l}");
    }
    assert_eq!(out.matches("with distributions: Sharpe").count(), 2, "URA only");
    assert!(out.contains("(25)") && out.contains("(37)"), "calibration months of GLD and URA: {out}");
    assert_eq!(out.matches("signal B is removed for").count(), 2);
}
