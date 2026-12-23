//! The tests of `ranges.rs`.

use super::*;
use std::collections::BTreeMap;
use crate::macro_test::data::{fmt_date, parse_date};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn ewma_scale_by_hand() {
    // r = 0.02, 0.01: s2 = 0.0004; then 0.94 x 0.0004 + 0.06 x 0.0001 = 0.000382.
    let s = ewma_scales(&[0.02, 0.01], 0.94);
    assert!(close(s[0], 0.02));
    assert!(close(s[1], 0.000382_f64.sqrt()));
    // Monthly weight: 0.97 x 0.0004 + 0.03 x 0.0001 = 0.000391.
    assert!(close(ewma_scales(&[0.02, 0.01], 0.97)[1], 0.000391_f64.sqrt()));
}

#[test]
fn quantile_and_normal_fallback() {
    let v: Vec<f64> = (1..=24).rev().map(f64::from).collect();
    assert!(close(quantile7(&v, 0.5), 12.5)); // h = 11.5
    assert!(close(quantile7(&v, 0.1), 3.3)); // h = 2.3
    assert!(close(quantile7(&v, 0.0), 1.0));
    assert!(close(quantile7(&v, 1.0), 24.0));
    // 24 values: empirical. 23 values: normal (1.2815515...).
    assert!(close(shape_quantile(&v, 0.5), 12.5));
    assert!((shape_quantile(&v[..23], 0.9) - 1.2815515655).abs() < 1e-8);
    assert!(shape_quantile(&[], 0.5).abs() < 1e-9);
}

#[test]
fn pinball_by_hand() {
    assert!(close(pinball(0.02, 0.01, 0.9), 0.009));
    assert!(close(pinball(0.0, 0.01, 0.1), 0.009));
    assert!(close(pinball(0.01, 0.01, 0.3), 0.0));
    // Mean over 9 deciles of a constant quantile 0 and y = 1: mean of the deciles = 0.5.
    assert!(close(mean_pinball(1.0, &|_| 0.0), 0.5));
}

#[test]
fn coverage_se_and_band() {
    let se = coverage_se(0.8, 202);
    assert!((se - 0.028_1).abs() < 5e-5);
    let (lo, hi, m) = coverage_band(0.8, 202);
    assert!((lo - 0.745).abs() < 5e-4 && (hi - 0.855).abs() < 5e-4);
    assert!((m - 0.0788).abs() < 5e-4);
    let (lo, hi, m) = coverage_band(0.5, 82);
    assert!((lo - 0.392).abs() < 5e-4 && (hi - 0.608).abs() < 5e-4 && (m - 0.1546).abs() < 5e-4);
}

#[test]
fn bootstrap_is_deterministic_and_has_hand_cases() {
    // All d equal and positive: centred to 0, no draw reaches the mean: p = 1 / 10001.
    assert!(close(block_bootstrap_p(&[0.5; 12], 3, 10_000, SEED), 1.0 / 10_001.0));
    // All d zero: every draw reaches the mean 0: p = 1.
    assert!(close(block_bootstrap_p(&[0.0; 12], 3, 10_000, SEED), 1.0));
    let d = [0.3, -0.1, 0.2, 0.4, -0.2, 0.1, 0.5, 0.0, 0.2, 0.3];
    let (a, b) = (block_bootstrap_p(&d, 3, 2_000, SEED), block_bootstrap_p(&d, 3, 2_000, SEED));
    assert_eq!(a, b);
    assert!(a < 0.05, "p {a}");
    // A negative mean gives a large p.
    let neg: Vec<f64> = d.iter().map(|x| -x).collect();
    assert!(block_bootstrap_p(&neg, 3, 2_000, SEED) > 0.8);
}

/// Weekday closes (no holidays) from a start date to an end date, a fixed pseudo-random walk.
fn weekday_closes(from: &str, to: &str) -> Vec<(String, f64)> {
    let (a, b) = (parse_date(from).unwrap(), parse_date(to).unwrap());
    let mut out = vec![];
    let mut c = 100.0;
    let mut x: u64 = 12345;
    for d in a..=b {
        if (d + 3).rem_euclid(7) >= 5 {
            continue; // 1970-01-01 was a Thursday: (d + 3) mod 7 = 0 is Monday
        }
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((x >> 11) as f64 / (1u64 << 53) as f64) - 0.5;
        c *= (0.02 * u).exp();
        out.push((fmt_date(d), c));
    }
    out
}

#[test]
fn window_counts_of_r1() {
    let gld = weekday_closes("2016-11-28", "2026-11-25");
    let ura = weekday_closes("2016-11-21", "2026-11-20");
    let g = fund_targets(&gld, LAST_MONTH).unwrap();
    let u = fund_targets(&ura, LAST_MONTH).unwrap();
    let (gc, uc) = (&CASES[2], &CASES[3]);
    assert_eq!(primary_rows(&g, gc.cal.0, gc.cal.1).unwrap().len(), 34);
    assert_eq!(primary_rows(&g, gc.test.0, gc.test.1).unwrap().len(), 82);
    assert_eq!(primary_rows(&u, uc.cal.0, uc.cal.1).unwrap().len(), 46);
    assert_eq!(primary_rows(&u, uc.test.0, uc.test.1).unwrap().len(), 70);
    assert_eq!(g[0].month, "2017-03");
    assert_eq!(u[0].month, "2017-03");
    // The page counts of the windows themselves.
    assert_eq!(months_between("1975-01", "2009-12"), 420);
    assert_eq!(months_between("2010-01", LAST_MONTH), 202);
    assert_eq!(months_between("1992-01", "2012-12"), 252);
    assert_eq!(months_between("2013-01", LAST_MONTH), 166);
}

#[test]
fn data_after_the_cut_does_not_change_the_calibration() {
    let a = weekday_closes("2016-11-28", "2026-11-25");
    let mut b = a.clone();
    for (d, c) in b.iter_mut() {
        if d.as_str() > "2019-12-31" {
            *c *= 1000.0; // poison
        }
    }
    let cal = &CASES[2];
    let ta = fund_targets(&a, cal.cal.1).unwrap();
    let tb = fund_targets(&b, cal.cal.1).unwrap();
    assert_eq!(ta, tb);
    let (oa, ob) = (calibration_out(&ta, cal.cal).unwrap(), calibration_out(&tb, cal.cal).unwrap());
    assert_eq!(oa.cov, ob.cov);
    assert_eq!(oa.rows.len(), 34);
    assert_eq!(oa.first_range, "2017-03");
}

#[test]
fn monthly_targets_gap_and_warmup() {
    let mut m = BTreeMap::new();
    for i in 0..30 {
        m.insert(month_of_index(1992 * 12 + i), 100.0 + i as f64);
    }
    let t = monthly_targets(&m, "2099-12").unwrap();
    // 30 prices, 29 returns; a target needs an origin scale with 12 returns: targets from the 13th return.
    assert_eq!(t.len(), 29 - MONTHLY_WARMUP);
    assert_eq!(t[0].month, month_of_index(1992 * 12 + 13));
    m.remove("1992-05");
    assert!(monthly_targets(&m, "2099-12").unwrap_err().contains("gap"));
}

#[test]
fn expanding_shape_uses_only_earlier_targets() {
    // 30 targets, y = sigma x z. The 25th target has 24 earlier z values: empirical; the first 24 use the normal.
    let ts: Vec<Target> = (0..30).map(|i| Target { month: month_of_index(2000 * 12 + i), sigma: 1.0, y: (i as f64 - 14.5) / 10.0 }).collect();
    let rows = primary_rows(&ts, &ts[0].month, &ts[29].month).unwrap();
    assert!(close(rows[0].hi80, norm_inv(0.9)));
    assert!(close(rows[23].hi80, norm_inv(0.9)));
    let z: Vec<f64> = ts[..24].iter().map(|t| t.y).collect();
    assert!(close(rows[24].hi80, quantile7(&z, 0.9)));
}

/// Monthly prices "YYYY-MM" from `from` to `to`, a fixed pseudo-random walk (never flat).
fn monthly_prices(from: &str, to: &str) -> BTreeMap<String, f64> {
    let (a, b) = (month_index(from).unwrap(), month_index(to).unwrap());
    let mut x: u64 = 777;
    let mut c = 50.0;
    let mut m = BTreeMap::new();
    for i in a..=b {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        c *= (0.1 * (((x >> 11) as f64 / (1u64 << 53) as f64) - 0.5)).exp();
        m.insert(month_of_index(i), c);
    }
    m
}

fn same_ranges(a: &[Row], b: &[Row]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a, b);
}

#[test]
fn poison_after_the_cut_monthly_path_full_run() {
    let clean = monthly_prices("1960-01", "2026-10");
    let mut bad = clean.clone();
    for (i, (m, v)) in bad.iter_mut().enumerate() {
        if m.as_str() > "2009-12" {
            *v *= 1.0 + 40.0 * ((i % 7) as f64); // absurd, not constant
        }
    }
    let c = &CASES[0];
    let (a, b) = (monthly_targets(&clean, LAST_MONTH).unwrap(), monthly_targets(&bad, LAST_MONTH).unwrap());
    let upto = |t: &[Target]| t.iter().filter(|x| x.month.as_str() <= c.cal.1).cloned().collect::<Vec<_>>();
    assert_eq!(upto(&a), upto(&b));
    // The full-run primary rows (to the test end), cut at the calibration end, are the same.
    let cut = |t: &[Target]| primary_rows(t, c.cal.0, c.test.1).unwrap().into_iter().filter(|r| r.month.as_str() <= c.cal.1).collect::<Vec<_>>();
    same_ranges(&cut(&a), &cut(&b));
    // Static quantiles: the rows of the calibration months.
    same_ranges(&static_rows(&a, c.cal, c.cal.0, c.cal.1).unwrap(), &static_rows(&b, c.cal, c.cal.0, c.cal.1).unwrap());
    // The shape quantile at the last calibration month: the z of the calibration targets only.
    let z = |t: &[Target]| upto(t).iter().map(|x| x.y / x.sigma).collect::<Vec<_>>();
    assert_eq!(z(&a), z(&b));
    // The test rows do differ (the poison reaches the test months), so the test is not empty.
    assert_ne!(primary_rows(&a, c.test.0, c.test.1).unwrap(), primary_rows(&b, c.test.0, c.test.1).unwrap());
}

#[test]
fn poison_after_the_cut_fund_path_full_run() {
    let clean = weekday_closes("2016-11-28", "2026-11-25");
    let mut bad = clean.clone();
    for (i, (d, c)) in bad.iter_mut().enumerate() {
        if d.as_str() > "2019-12-31" {
            *c *= 1.0 + 40.0 * ((i % 5) as f64);
        }
    }
    let c = &CASES[2];
    let (a, b) = (fund_targets(&clean, LAST_MONTH).unwrap(), fund_targets(&bad, LAST_MONTH).unwrap());
    let upto = |t: &[Target]| t.iter().filter(|x| x.month.as_str() <= c.cal.1).cloned().collect::<Vec<_>>();
    assert_eq!(upto(&a), upto(&b));
    let cut = |t: &[Target]| primary_rows(t, c.cal.0, c.test.1).unwrap().into_iter().filter(|r| r.month.as_str() <= c.cal.1).collect::<Vec<_>>();
    same_ranges(&cut(&a), &cut(&b));
    same_ranges(&static_rows(&a, c.cal, c.cal.0, c.cal.1).unwrap(), &static_rows(&b, c.cal, c.cal.0, c.cal.1).unwrap());
    assert_ne!(primary_rows(&a, c.test.0, c.test.1).unwrap(), primary_rows(&b, c.test.0, c.test.1).unwrap());
}

#[test]
fn causality_monthly_scale_and_range_ignore_the_next_return() {
    let clean = monthly_prices("1990-01", "2000-12");
    let mut bad = clean.clone();
    *bad.get_mut("1998-06").unwrap() *= 1.5; // the price of the target month: only its return y may change
    let (a, b) = (monthly_targets(&clean, "2000-12").unwrap(), monthly_targets(&bad, "2000-12").unwrap());
    let i = a.iter().position(|t| t.month == "1998-06").unwrap();
    assert_eq!(a[..i], b[..i]);
    assert_eq!(a[i].sigma, b[i].sigma);
    assert_ne!(a[i].y, b[i].y);
    let (ra, rb) = (primary_rows(&a, "1993-01", "2000-12").unwrap(), primary_rows(&b, "1993-01", "2000-12").unwrap());
    let j = ra.iter().position(|r| r.month == "1998-06").unwrap();
    assert_eq!(ra[..j], rb[..j]);
    assert_eq!((ra[j].lo80, ra[j].hi80, ra[j].lo50, ra[j].hi50), (rb[j].lo80, rb[j].hi80, rb[j].lo50, rb[j].hi50));
}

#[test]
fn causality_fund_scale_ignores_the_first_close_of_the_target_month() {
    let clean = weekday_closes("2016-11-28", "2018-12-31");
    let mut bad = clean.clone();
    // The first close of 2018-06 moves: it is a day after the origin 2018-05-31. A look-ahead of one day in the scale would show.
    let k = bad.iter().position(|(d, _)| d.as_str() >= "2018-06-01").unwrap();
    bad[k].1 *= 1.2;
    let (a, b) = (fund_targets(&clean, "2018-12").unwrap(), fund_targets(&bad, "2018-12").unwrap());
    let i = a.iter().position(|t| t.month == "2018-06").unwrap();
    assert_eq!(a[..i], b[..i]);
    assert_eq!(a[i].sigma, b[i].sigma);
    assert_eq!(a[i].y, b[i].y); // month-end to month-end: the first close does not enter y
    assert_ne!(a[i + 1].sigma, b[i + 1].sigma); // the next origin does see it
    // The last close of 2018-06 moves: y of 2018-06 changes, its scale and range do not.
    let mut bad2 = clean.clone();
    let l = bad2.iter().rposition(|(d, _)| d.as_str() <= "2018-06-30").unwrap();
    bad2[l].1 *= 1.2;
    let c = fund_targets(&bad2, "2018-12").unwrap();
    assert_eq!(a[i].sigma, c[i].sigma);
    assert_ne!(a[i].y, c[i].y);
    let (ra, rc) = (primary_rows(&a, "2017-03", "2018-12").unwrap(), primary_rows(&c, "2017-03", "2018-12").unwrap());
    let j = ra.iter().position(|r| r.month == "2018-06").unwrap();
    assert_eq!(ra[..j], rc[..j]);
    assert_eq!((ra[j].lo80, ra[j].hi80, ra[j].lo50, ra[j].hi50), (rc[j].lo80, rc[j].hi80, rc[j].lo50, rc[j].hi50));
}

#[test]
fn zero_scale_is_an_error() {
    let ts = vec![Target { month: "2000-01".into(), sigma: 0.0, y: 0.0 }];
    assert!(primary_rows(&ts, "2000-01", "2000-12").unwrap_err().contains("scale"));
    let ts = vec![Target { month: "2000-01".into(), sigma: f64::NAN, y: 0.1 }];
    assert!(primary_rows(&ts, "2000-01", "2000-12").is_err());
    // A flat first year of prices: the scale at the first target is 0.
    let mut m = BTreeMap::new();
    for i in 0..40 {
        m.insert(month_of_index(1992 * 12 + i), if i < 14 { 100.0 } else { 100.0 + i as f64 });
    }
    let t = monthly_targets(&m, "2099-12").unwrap();
    assert_eq!(t[0].sigma, 0.0);
    assert!(calibration_out(&t, ("1992-01", "2099-12")).is_err());
    // Outside the window the zero is not read.
    assert!(primary_rows(&t, "1993-06", "2099-12").is_ok());
}

#[test]
fn coverage_of_no_rows_is_none() {
    assert!(coverage(&[]).is_none());
    let ts: Vec<Target> = vec![];
    assert!(calibration_out(&ts, ("2000-01", "2000-12")).is_err());
    assert!(test_out(&ts, ("2000-01", "2000-12"), ("2001-01", "2001-12")).is_err());
}

#[test]
fn calibration_counts_by_calendar() {
    let gold = monthly_targets(&monthly_prices("1960-01", "2026-10"), LAST_MONTH).unwrap();
    let c = &CASES[0];
    assert_eq!(primary_rows(&gold, c.cal.0, c.cal.1).unwrap().len(), 420);
    assert_eq!(primary_rows(&gold, c.test.0, c.test.1).unwrap().len(), 202);
    let u = monthly_targets(&monthly_prices("1992-01", "2026-10"), LAST_MONTH).unwrap();
    let c = &CASES[1];
    let rows = primary_rows(&u, c.cal.0, c.cal.1).unwrap();
    assert_eq!(rows.len(), 239);
    assert_eq!(rows[0].month, "1993-02");
    assert_eq!(primary_rows(&u, c.test.0, c.test.1).unwrap().len(), 166);
}

fn calendar_closes(from: &str, n: usize) -> Vec<(String, f64)> {
    let a = parse_date(from).unwrap();
    (0..n).map(|k| (fmt_date(a + k as i64), 100.0 * (1.0 + 0.001 * ((k * 7 % 11) as f64)))).collect()
}

#[test]
fn warmup_edge_59_against_60_daily_returns() {
    // 2020-01-01 start: the Feb-29 close has index 59 (59 returns): no range for March; the first target is April.
    let t = fund_targets(&calendar_closes("2020-01-01", 121), "2020-04").unwrap();
    assert_eq!(t[0].month, "2020-04");
    // 2019-12-31 start: the Feb-29 close has index 60 (60 returns): the first target is March.
    let t = fund_targets(&calendar_closes("2019-12-31", 122), "2020-04").unwrap();
    assert_eq!(t[0].month, "2020-03");
}

#[test]
fn month_end_on_a_holiday_and_a_short_month() {
    let mut c = weekday_closes("2019-10-01", "2020-06-30");
    // A short month: February 2020 keeps two closes. The end of April 2020 is a holiday gap: no close after 04-27.
    c.retain(|(d, _)| !(d.as_str() > "2020-02-04" && d.as_str() <= "2020-02-29") && !(d.as_str() > "2020-04-27" && d.as_str() <= "2020-04-30"));
    let at = |d: &str| c.iter().rev().find(|(x, _)| x.as_str() <= d).unwrap().1;
    let t = fund_targets(&c, "2020-06").unwrap();
    let y = |m: &str| t.iter().find(|x| x.month == m).unwrap().y;
    assert!(close(y("2020-02"), (at("2020-02-04") / at("2020-01-31")).ln()));
    assert!(close(y("2020-03"), (at("2020-03-31") / at("2020-02-04")).ln()));
    assert!(close(y("2020-04"), (at("2020-04-27") / at("2020-03-31")).ln()));
    assert!(close(y("2020-05"), (at("2020-05-29") / at("2020-04-27")).ln()));
}

fn flat_targets(cal_sigma: f64, cal_y: f64, test_sigma: f64, test_y: f64) -> Vec<Target> {
    (0..36)
        .map(|i| {
            let (s, y) = if i < 24 { (cal_sigma, cal_y) } else { (test_sigma, test_y) };
            Target { month: month_of_index(2000 * 12 + i), sigma: s, y: if i % 2 == 0 { y } else { -y } }
        })
        .collect()
}

#[test]
fn sign_of_mean_d_is_static_minus_primary() {
    let cal = ("2000-01", "2001-12");
    let test = ("2002-01", "2002-12");
    // Calm test months with a matching small scale: the primary is better than the wide static range: d > 0.
    let t = test_out(&flat_targets(0.5, 0.5, 0.01, 0.01), cal, test).unwrap();
    assert!(t.mean_d > 0.0 && t.loss_primary < t.loss_static);
    assert!(close(t.mean_d, t.loss_static - t.loss_primary));
    // Wild test months with a small scale: the static range is better: d < 0.
    let t = test_out(&flat_targets(0.5, 0.5, 0.01, 0.5), cal, test).unwrap();
    assert!(t.mean_d < 0.0 && t.loss_primary > t.loss_static);
    assert!(close(t.mean_d, t.loss_static - t.loss_primary));
    assert!(!t.calibrated);
}

#[test]
fn canonical_text_is_fixed_and_independent_of_the_read() {
    let mut m = BTreeMap::new();
    m.insert("2026-02".to_string(), 30.5);
    m.insert("2026-01".to_string(), 28.0);
    assert_eq!(canonical_text(&m), "2026-01,28\n2026-02,30.5\n");
    let h = crate::portfolio::harness::sha256_hex(canonical_text(&m).as_bytes());
    m.insert("2026-02".to_string(), 30.6);
    assert_ne!(h, crate::portfolio::harness::sha256_hex(canonical_text(&m).as_bytes()));
}
