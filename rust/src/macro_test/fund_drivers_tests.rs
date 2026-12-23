//! The tests of `fund_drivers.rs`.

use super::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn groups_are_the_record_r3_lists() {
    assert_eq!(URA_M.len() + URA_R.len(), 16);
    assert!(URA_M.iter().all(|t| !URA_R.contains(t)));
    let map = parse_map(MAP_CSV);
    for t in URA_M.iter().chain(URA_R.iter()) {
        assert!(map.values().any(|v| v == t), "{t} not in the ticker map");
    }
}

#[test]
fn month_end_list() {
    let d = month_ends();
    assert_eq!(d.len(), 37);
    assert_eq!(d[0], "2023-10-31");
    assert_eq!(d[1], "2023-11-30");
    assert_eq!(d[3], "2024-01-31");
    assert_eq!(d[4], "2024-02-29");
    assert_eq!(d[36], "2026-10-31");
}

/// OLS with intercept: x = 0,1,2 and y = 1,3,2 give slope 0.5, intercept 1.5, R2 0.25; intercept x n x 100 = 450 pp.
#[test]
fn ols_fixed_answer() {
    let x = rows_of(&[&[0.0, 1.0, 2.0]], 3);
    let f = ols(&x, &[1.0, 3.0, 2.0]).unwrap();
    assert!(close(f.beta[0], 1.5) && close(f.beta[1], 0.5) && close(f.r2, 0.25));
}

/// Newey-West lag 1 for x = 0,1,2, y = 1,3,2 (hand calculation in the test text of the module note):
/// S = [[0.5, 0.5], [0.5, 1]], slope row of (X'X)^-1 = (-0.5, 0.5), variance 0.125.
#[test]
fn newey_west_lag_one_fixed_answer() {
    let x = rows_of(&[&[0.0, 1.0, 2.0]], 3);
    let f = ols(&x, &[1.0, 3.0, 2.0]).unwrap();
    let se = nw_se(&x, &f, 1);
    assert!(close(se[1], 0.125_f64.sqrt()), "{}", se[1]);
}

/// y = 1,3,2,4; start 2; predictions 2 and 3 for rows 2 and 3.
/// Benchmarks: mean(1,3) = 2 and mean(1,3,2) = 2. SSE = 0 + 1 = 1; SST = 0 + 4 = 4; R2 = 0.75; sum of errors = 1.
#[test]
fn oos_r2_fixed_answer() {
    let (r2, e) = oos_stats(&[1.0, 3.0, 2.0, 4.0], &[2.0, 3.0], 2);
    assert!(close(r2, 0.75) && close(e, 1.0), "{r2} {e}");
    // A perfect line gives OOS R2 = 1 through the expanding fit.
    let xv: Vec<f64> = (0..8).map(|i| (i * i % 5) as f64 + i as f64).collect();
    let y: Vec<f64> = xv.iter().map(|v| 1.0 + 2.0 * v).collect();
    let p = expanding_preds(&rows_of(&[&xv], 8), &y, 4).unwrap();
    assert!((oos_stats(&y, &p, 4).0 - 1.0).abs() < 1e-8);
}

#[test]
fn placebo_count_and_p() {
    assert_eq!(shifts(36, MONTHLY_MIN_SHIFT).len(), 25);
    assert_eq!(shifts(36, MONTHLY_MIN_SHIFT).first(), Some(&6));
    assert_eq!(shifts(36, MONTHLY_MIN_SHIFT).last(), Some(&30));
    assert_eq!(shifts(12, QUARTERLY_MIN_SHIFT).len(), 9);
    assert_eq!(shifts(12, QUARTERLY_MIN_SHIFT).last(), Some(&10));
    assert!(close(placebo_p(0, 25), 1.0 / 26.0));
    assert!(close(placebo_p(0, 9), 0.1));
    assert!(close(placebo_p(1, 9), 0.2));
    assert!(close(placebo_p(2, 25), 3.0 / 26.0));
}

/// A driver that equals the outcome: no shift reaches R2 = 1, so count is 0 and p is 1/26 (monthly).
#[test]
fn placebo_in_a_model() {
    let y: Vec<f64> = (0..36).map(|i| ((i * 7 + 3) % 11) as f64 - 5.0).collect();
    let labels: Vec<String> = month_ends()[1..].to_vec();
    let m = analyse("T", &y, &["A"], &[&y], &labels, false).unwrap();
    assert!(close(m.r2, 1.0));
    assert_eq!((m.shifts, m.shifts_at_or_above), (25, 0));
    assert!(close(m.placebo_p, 1.0 / 26.0));
    assert_eq!(m.df, 34);
    assert!(m.oos.is_some());
}

#[test]
fn word_rule() {
    assert_eq!(words(false, Some(0.1), 0.05), "consistent with the drivers");
    assert_eq!(words(false, Some(-0.1), 0.05), "not shown with these drivers");
    assert_eq!(words(false, Some(0.1), 0.10), "not shown with these drivers");
    assert_eq!(words(false, None, 0.01), "not shown with these drivers");
    // URA-F: p at or below 0.10 and no OOS check.
    assert_eq!(words(true, None, 0.1), "consistent with the drivers");
    assert_eq!(words(true, None, 0.2), "not shown with these drivers");
}

/// Group return with drift. A: weight 1, closes 100, 110, 121, 121. B: weight 3, closes 100, 100, 100, 200.
/// Month 1: weights 1 and 3: (1 x 0.10 + 3 x 0) / 4 = 0.025.
/// Month 2: A has drifted to 1.1, B stays 3: (1.1 x 0.10 + 0) / 4.1.
/// Month 3: A 1.21, B 3: (0 + 3 x 1.0) / 4.21.
#[test]
fn group_return_with_drift() {
    let r = group_month_returns(&[(1.0, [100.0, 110.0, 121.0, 121.0]), (3.0, [100.0, 100.0, 100.0, 200.0])]);
    assert!(close(r[0], 0.025));
    assert!((r[1] - 0.11 / 4.1).abs() < 1e-12, "{}", r[1]);
    assert!((r[2] - 3.0 / 4.21).abs() < 1e-12, "{}", r[2]);
    // Without drift month 3 would be (1 x 0 + 3 x 1) / 4 = 0.75: the drift test is not the same number.
    assert!((r[2] - 0.75).abs() > 0.03);
    // One member: its own return.
    let one = group_month_returns(&[(0.07, [10.0, 11.0, 9.9, 9.9])]);
    assert!(close(one[0], 0.1) && (one[1] + 0.1).abs() < 1e-12 && one[2].abs() < 1e-12);
}

#[test]
fn identity_of_equal_series() {
    let a = [0.01, -0.02, 0.03, 0.0];
    let i = identity(&a, &a).unwrap();
    assert!(close(i.correlation, 1.0) && close(i.slope, 1.0) && i.mean_abs_difference_pp.abs() < 1e-12);
}

#[test]
fn without_a_u_reader_the_uranium_models_are_not_run() {
    let e = no_u_reader().err().unwrap();
    assert!(e.contains("U not available"));
}

// ---- record R4 and review tests ----

#[test]
fn f_window_is_the_twelve_public_quarters() {
    let d = f_dates();
    assert_eq!(d.len(), 37);
    assert_eq!(d[0], "2023-07-31");
    assert_eq!(d[3], "2023-10-31");
    assert_eq!(d[33], "2026-04-30");
    assert_eq!(d[36], "2026-07-31");
    assert_eq!(shifts(N_MONTHS / 3, QUARTERLY_MIN_SHIFT).len(), 9);
}

#[test]
fn fewer_than_twelve_quarters_is_an_error() {
    let map = parse_map(MAP_CSV);
    let e = foreign_outcomes(&[], "C000", &map, &f_dates()).unwrap_err();
    assert!(e.contains("12 quarters") && e.contains("2023-07-31") && e.contains("0 of 12"), "{e}");
}

fn frow(name: &str, isin: &str, group: Group, w0: f64, contrib: f64) -> crate::market::fund_attribution::Row {
    crate::market::fund_attribution::Row {
        name: name.into(),
        isin: isin.into(),
        group,
        ticker: None,
        method: crate::market::fund_attribution::Method::Isin,
        w0,
        p0: 1.0,
        p1: 1.0,
        ret: 0.0,
        contrib,
        bal_ratio: 1.0,
        split: None,
        trade_est: 0.0,
        flag: None,
    }
}

/// Foreign rows: A weight 0.2 part 0.02 (return 10%); Daewoo weight 0.1 part 0.03 (30%). A US row is ignored.
/// All: 0.05 / 0.3 = 1/6. Without Daewoo: 0.02 / 0.2 = 0.1.
#[test]
fn daewoo_is_excluded_from_the_r1_outcome() {
    let q = Quarter {
        d1: "2024-01-31".into(),
        rows: vec![frow("A", "KR0000000001", Group::Foreign, 0.2, 0.02), frow("Daewoo E&C", DAEWOO_ISIN, Group::Foreign, 0.1, 0.03), frow("US", "US0000000001", Group::Us, 0.5, 0.5)],
        ..Quarter::default()
    };
    assert!(close(foreign_return(&q, false).unwrap(), (1.0 + 1.0 / 6.0_f64).ln()));
    assert!(close(foreign_return(&q, true).unwrap(), 1.1_f64.ln()));
    let only = Quarter { rows: vec![frow("Daewoo E&C", DAEWOO_ISIN, Group::Foreign, 0.1, 0.03)], ..Quarter::default() };
    assert!(foreign_return(&only, true).is_err());
}

/// x = 0,1,2,3 and y = 0,2,1,3: slope 0.8, intercept 0.3, residuals -0.3, 0.9, -0.9, 0.3.
/// Lag 3, weights 3/4, 1/2, 1/4. S0 = [[1.8, 2.7], [2.7, 4.86]]; Gamma1 = [[-2.7, -4.05], [-4.05, -6.48]];
/// Gamma2 = [[1.08, 1.62], [1.62, 1.62]]; Gamma3 = [[-0.18, -0.27], [-0.27, 0]].
/// S = [[0.27, 0.405], [0.405, 0.81]]. (X'X)^-1 = [[0.7, -0.3], [-0.3, 0.2]].
/// Slope variance = 0.09 x 0.27 - 2 x 0.06 x 0.405 + 0.04 x 0.81 = 0.0081; se 0.09.
/// Intercept variance = 0.49 x 0.27 - 2 x 0.21 x 0.405 + 0.09 x 0.81 = 0.0351.
#[test]
fn newey_west_lag_three_by_hand() {
    let x = rows_of(&[&[0.0, 1.0, 2.0, 3.0]], 4);
    let f = ols(&x, &[0.0, 2.0, 1.0, 3.0]).unwrap();
    assert!(close(f.beta[0], 0.3) || (f.beta[0] - 0.3).abs() < 1e-12);
    assert!((f.beta[1] - 0.8).abs() < 1e-12);
    let se = nw_se(&x, &f, 3);
    assert!((se[1] - 0.09).abs() < 1e-12, "{}", se[1]);
    assert!((se[0] - 0.0351_f64.sqrt()).abs() < 1e-12, "{}", se[0]);
}

fn rep(date: &str, w: [f64; 3]) -> Report {
    let h = |name: &str, isin: &str, v: f64| crate::market::fund_holdings::Holding {
        name: name.into(),
        cusip: String::new(),
        isin: isin.into(),
        val_usd: v,
        pct_val: 0.0,
        balance: 1.0,
        units: "NS".into(),
        currency: "USD".into(),
        exchange_rt: None,
        ticker: String::new(),
        asset_cat: "EC".into(),
        country: "CA".into(),
        payoff: "Long".into(),
    };
    Report {
        series_id: "S".into(),
        report_date: date.into(),
        form: "NPORT-P".into(),
        rep_pd_end: date.into(),
        tot_assets: Some(100.0),
        tot_liabs: Some(0.0),
        net_assets: Some(100.0),
        monthly: vec![],
        flows: [None, None, None],
        holdings: vec![h("Cameco", "CA13321L1085", w[0]), h("NexGen", "CA65340P1062", w[1]), h("Centrus", "US15643U1043", w[2])],
        bad_numbers: 0,
    }
}

fn pp_of(closes: [f64; 4]) -> Option<Vec<PricePoint>> {
    let d = ["2023-07-31", "2023-08-31", "2023-09-30", "2023-10-31"];
    Some(d.iter().zip(closes).map(|(d, c)| PricePoint { date: (*d).into(), open: c, high: c, low: c, close: c, volume: 1 }).collect())
}

fn fixture_prices() -> Prices {
    let mut p = Prices::new();
    p.insert("CCJ".into(), pp_of([100.0, 110.0, 121.0, 121.0]));
    p.insert("NXE".into(), pp_of([100.0, 100.0, 100.0, 200.0]));
    p.insert("LEU".into(), pp_of([10.0, 10.0, 10.0, 10.0]));
    p
}

fn q_dates() -> Vec<String> {
    vec!["2023-07-31".into(), "2023-08-31".into(), "2023-09-30".into(), "2023-10-31".into()]
}

/// The weights of the quarter come from the report dated at its start. The report at the end has other weights (CCJ 30,
/// NXE 10): using it would give month 1 = (0.3 x 0.1 + 0)/0.4 = 0.075, not 0.025.
#[test]
fn weights_come_from_the_start_report_only() {
    let reports = vec![rep("2023-07-31", [10.0, 30.0, 10.0]), rep("2023-10-31", [30.0, 10.0, 10.0])];
    assert_eq!(weight_report(&reports, "2023-07-31").unwrap().report_date, "2023-07-31");
    assert!(weight_report(&reports, "2023-08-31").is_none());
    assert!(weight_report(&reports[1..], "2023-07-31").is_none());
    let map = parse_map(MAP_CSV);
    let o = group_outcomes(&reports, &fixture_prices(), &map, &q_dates()).unwrap();
    assert!(close(o.m[0], 1.025_f64.ln()), "{}", o.m[0]);
    assert!((o.m[1] - (1.0 + 0.11 / 4.1_f64).ln()).abs() < 1e-12);
    assert!((o.m[2] - (1.0 + 3.0 / 4.21_f64).ln()).abs() < 1e-12);
    assert!(close(o.r[0], 0.0));
    assert!(o.notes.is_empty());
    // Without the report of the quarter start: an error, not the later report.
    assert!(group_outcomes(&reports[1..], &fixture_prices(), &map, &q_dates()).is_err());
}

/// NexGen has no close: it is left out, the note names it and the kept weight sum (0.1 of the fund; left out 0.3).
#[test]
fn a_member_without_a_close_is_named_in_a_note() {
    let reports = vec![rep("2023-07-31", [10.0, 30.0, 10.0])];
    let mut p = fixture_prices();
    p.insert("NXE".into(), None);
    let o = group_outcomes(&reports, &p, &parse_map(MAP_CSV), &q_dates()).unwrap();
    assert_eq!(o.notes.len(), 1);
    assert!(o.notes[0].contains("NXE") && o.notes[0].contains("0.1000") && o.notes[0].contains("0.3000") && o.notes[0].contains("renormalised"), "{}", o.notes[0]);
    // CCJ alone: its own return.
    assert!(close(o.m[0], 1.1_f64.ln()));
}

/// 10-year real yield 1.80, 1.95, 1.70 percent on 2024-01-31, 2024-02-29, 2024-03-29 (the month end 03-31 is a Sunday).
/// Changes in percentage points: +0.15 and -0.25.
#[test]
fn real_yield_change_in_pp_from_a_fixture() {
    let dir = std::env::temp_dir().join(format!("fa_fund_drivers_real_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("rates")).unwrap();
    for y in 2023..=2026 {
        let body = if y == 2024 { "01/31/2024,1.80\n02/29/2024,1.95\n03/29/2024,1.70\n" } else { "06/30/2023,1.0\n" };
        std::fs::write(dir.join("rates").join(format!("treasury_real_{y}.csv")), format!("Date,\"10 YR\"\n{body}")).unwrap();
    }
    let d: Vec<String> = vec!["2024-01-31".into(), "2024-02-29".into(), "2024-03-31".into()];
    let r = real_yield_changes(&dir, &d).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!((r[0] - 0.15).abs() < 1e-9 && (r[1] + 0.25).abs() < 1e-9, "{r:?}");
}

fn wave(i: usize, k: usize) -> f64 {
    (((i * 37 + k * 11 + i * i * 3) % 17) as f64 - 8.0) / 100.0
}

/// A fake U reader and fake outcomes run the URA path through `run_core`: three URA models, the sensitivity line,
/// GLD, the read date and the SHA-256 line, the real count of models, and no words line for the sensitivity.
#[test]
fn fake_u_reader_runs_the_ura_path_end_to_end() {
    let col = |k: usize, n: usize| -> Vec<f64> { (0..n).map(|i| wave(i, k)).collect() };
    let ura = || {
        Ok(UraOutcomes { m: col(1, 36), r: col(2, 36), f: col(3, 12), f_ex_daewoo: col(4, 12), notes: vec!["a note".into()] })
    };
    let inp = Inputs { s: col(5, 36), c: col(6, 36), d: col(7, 36), gld: col(8, 36), r: Ok(col(9, 36)), g: Ok(col(8, 36)), ura: &ura };
    let u = || {
        let mut months = BTreeMap::new();
        for (i, d) in month_ends_from((2023, 7), 40).iter().enumerate() {
            months.insert(d[..7].to_string(), 100.0 * (1.0 + wave(i, 12) / 2.0));
        }
        Ok(URead { months, read_date: "2026-11-27".into(), sha256: "ab12".repeat(16) })
    };
    let res = run_core(inp, &u).unwrap();
    assert_eq!(res.models.len(), 4);
    assert_eq!(res.models[2].name, "URA-F");
    assert_eq!(res.models[2].n, 12);
    assert_eq!(res.models[2].shifts, 9);
    assert!(res.sensitivity_f_without_daewoo.is_some());
    assert!(res.gld_identity.is_some());
    let t = report_text(&res);
    assert!(t.contains("U read on 2026-11-27; SHA-256 of the series bytes abab") || t.contains(&format!("SHA-256 of the series bytes {}", "ab12".repeat(16))), "{t}");
    assert!(t.contains("Models that ran: 4"));
    assert_eq!(t.matches("  words:").count(), 4);
    assert!(t.contains("sensitivity line only"));
    assert!(t.contains("note: a note"));
    // Without the reader: no URA models, GLD stays.
    let ura2 = || -> Result<UraOutcomes, String> { panic!("not called") };
    let inp2 = Inputs { s: col(5, 36), c: col(6, 36), d: col(7, 36), gld: col(8, 36), r: Ok(col(9, 36)), g: Err("x".into()), ura: &ura2 };
    let res2 = run_core(inp2, &no_u_reader).unwrap();
    assert_eq!(res2.models.len(), 1);
    assert!(report_text(&res2).contains("U not available"));
}
