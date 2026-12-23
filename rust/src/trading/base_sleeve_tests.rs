//! Tests of the base sleeve on synthetic series. The expected numbers are hand calculations: the band and the cost
//! are literal numbers here on purpose.

use super::*;

fn monthly(market: &[f64]) -> Series {
    let last = months(200_001, 209_912).nth(market.len() - 1).unwrap();
    Series { freq: Freq::Monthly, dates: month_ends(200_001, last), market: market.to_vec(), bill: vec![0.0; market.len()] }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} is not {b}");
}

#[test]
fn a_share_inside_the_band_is_not_traded() {
    // start 0.9994: market 0.59964, bills 0.39976. +22%: market 0.7315608, share 64.66% (4.66 points)
    let (v, trades) = simulate(&monthly(&[0.22, 0.0]), 0.6);
    assert_eq!(trades, 1);
    close(v[0], 0.9994);
    close(v[1], 1.131_320_8);
    close(v[2], 1.131_320_8);
}

#[test]
fn a_share_outside_the_band_is_traded_back_with_the_cost() {
    // +30%: market 0.779532, value 1.179292, share 66.10%. Trade 0.779532 - 0.6 * 1.179292 = 0.0719568
    let (v, trades) = simulate(&monthly(&[0.30, 0.0]), 0.6);
    assert_eq!(trades, 2);
    close(v[1], 1.179_292 - 0.000_071_956_8);
    // the bill return after the trade acts on 40% of the value
    let mut s = monthly(&[0.30, 0.0]);
    s.bill[1] = 0.01;
    close(simulate(&s, 0.6).0[2], v[1] * 1.004);
    // below the band it buys: -30%: market 0.419748, value 0.819508, traded 0.6 * 0.819508 - 0.419748 = 0.0719568
    let (v, trades) = simulate(&monthly(&[-0.30, 0.0]), 0.6);
    assert_eq!(trades, 2);
    close(v[1], 0.819_508 - 0.000_071_956_8);
}

#[test]
fn a_monthly_series_has_no_check_after_its_last_month() {
    assert_eq!(simulate(&monthly(&[0.0, 0.30]), 0.6).1, 1);
}

#[test]
fn a_daily_series_checks_on_the_first_trading_day_of_a_month_only() {
    let d = |m, day| days_from_civil(2001, m, day);
    let s = Series { freq: Freq::Daily, dates: vec![d(1, 30), d(1, 31), d(2, 1), d(2, 2)], market: vec![0.30, 0.0, 0.30], bill: vec![0.0; 3] };
    let (v, trades) = simulate(&s, 0.6);
    assert_eq!(trades, 2);
    close(v[1], 1.179_292);
    close(v[2], 1.179_292 - 0.000_071_956_8);
}

#[test]
fn the_start_allocation_costs() {
    close(simulate(&monthly(&[0.0]), 1.0).0[0], 0.999);
    close(simulate(&monthly(&[0.0]), 0.4).0[0], 0.9996);
}

#[test]
fn the_largest_fall_has_its_dates_and_the_time_below_the_peak() {
    // values: 0.999, 1.0989, 0.54945, 0.65934, 1.31868, 1.186812
    let s = monthly(&[0.1, -0.5, 0.2, 1.0, -0.1]);
    let r = stats(&s, 1.0);
    close(r.fall, 0.5);
    assert_eq!((s.label(r.peak), s.label(r.trough), r.recovered.map(|i| s.label(i))), ("2000-01".into(), "2000-02".into(), Some("2000-04".into())));
    assert_eq!((r.longest_months, r.longest_open, r.trades, r.worst_12m), (3.0, false, 1, None));
    let r = stats(&monthly(&[0.1, -0.5, 0.0, 0.0, 0.0]), 1.0);
    assert_eq!((r.recovered, r.longest_months, r.longest_open), (None, 4.0, true));
}

#[test]
fn return_volatility_and_worst_12_months() {
    let mut m = vec![0.0; 24];
    m[0] = 0.21;
    close(stats(&monthly(&m), 1.0).annual, (0.999_f64 * 1.21).sqrt() - 1.0);
    // returns +10% and -10%: sample standard deviation sqrt(0.02)
    close(stats(&monthly(&[0.1, -0.1]), 1.0).vol, 0.02_f64.sqrt() * 12_f64.sqrt());
    let mut m = vec![0.0; 13];
    (m[0], m[12]) = (-0.2, -0.1);
    close(stats(&monthly(&m), 1.0).worst_12m.unwrap(), -0.2);
}

#[test]
fn the_choice_needs_both_series_and_a_tie_at_l_passes() {
    let a = [0.50, 0.45, 0.40, 0.35, 0.30, 0.25, 0.20];
    let b = [0.55, 0.50, 0.45, 0.40, 0.35, 0.30, 0.25];
    // series 1 alone would give 70%; series 2 gives 60%, with a fall equal to L
    assert_eq!(choose(0.35, &a, &b), Some(60));
    assert_eq!(choose(0.35, &b, &a), Some(60));
    assert_eq!(choose(0.349, &a, &b), Some(50));
    assert_eq!(choose(0.22, &a, &b), None);
}

#[test]
fn the_stress_line_does_not_choose_and_is_printed_next_to_l() {
    let calm = monthly(&[0.0, -0.1, 0.0]);
    let crash = monthly(&[0.0, -0.8, 0.0]);
    let text = report(&[calm.clone(), calm.clone(), crash.clone()], 0.35);
    assert!(text.contains("Chosen w = 100%"), "{text}");
    assert!(text.contains("largest fall 80.0% at w = 100%, L = 35.0%: the past gives no upper limit."), "{text}");
    let text = report(&[crash, calm.clone(), calm], 0.20);
    assert!(!text.contains("Chosen w") && text.contains("No share is chosen"), "{text}");
}

#[test]
fn the_command_refuses_without_max_fall_and_reads_no_data() {
    let run = |a: &[&str]| command(Path::new("/nonexistent"), &a.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert!(run(&["--cache", "/nonexistent"]).unwrap_err().contains("--max-fall L is necessary"));
    for bad in ["0.35", "100", "-35", "nan", "x"] {
        assert!(run(&["--max-fall", bad]).unwrap_err().contains("--max-fall"), "{bad}");
    }
    close(parse_args(Path::new("r"), &["--max-fall".into(), "35".into()]).unwrap().0, 0.35);
}

#[test]
fn a_full_month_of_daily_bills_is_the_monthly_rate() {
    let rf: BTreeMap<i64, f64> = [(200_101, 0.01), (200_102, 0.02)].into();
    let d = |y, m, day| days_from_civil(y, m, day);
    close(bill_between(&rf, d(2000, 12, 31), d(2001, 1, 31)).unwrap(), 0.01);
    // after the last month: the last value
    close(bill_between(&rf, d(2001, 2, 28), d(2001, 3, 31)).unwrap(), 0.02);
    assert!(bill_between(&rf, d(2000, 11, 30), d(2000, 12, 31)).is_err());
}

/// A zip with one stored entry.
fn zip(text: &str) -> Vec<u8> {
    let mut b = vec![0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    b.extend((text.len() as u32).to_le_bytes());
    b.extend((text.len() as u32).to_le_bytes());
    b.extend([1, 0, 0, 0, b'a']);
    b.extend(text.as_bytes());
    b
}

/// A synthetic cache with one month left out of one of the four files (0: none).
fn cache(name: &str, skip_french: i64, skip_spy: i64, skip_shiller: i64, skip_tb: i64) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa_base_sleeve_{}_{name}", std::process::id()));
    for sub in ["macro/french", "macro/shiller", "macro/fred", "trading"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let mut french = String::from("text\n\n,Mkt-RF,SMB,HML,RMW,CMA,RF\n");
    for m in months(FRENCH_FIRST, 202_610).filter(|m| *m != skip_french) {
        french += &format!("{m}, 0.50, 0.00, 0.00, 0.00, 0.00, 0.25\n");
    }
    std::fs::write(dir.join(format!("macro/french/{FRENCH_PREFIX}_2000-01-01.zip")), zip(&french)).unwrap();
    let mut spy = String::from("Date,open,high,low,close,volume\n");
    for m in months(199_301, 199_306).filter(|m| *m != skip_spy) {
        spy += &format!("{}-15 00:00:00-05:00,1,1,1,100,1\n", month_text(m));
    }
    std::fs::write(dir.join("trading/SPY_1d.csv"), spy).unwrap();
    let mut shiller = String::from("month,price,dividend,earnings,cpi,gs10,estimate\n");
    for m in months(192_512, STRESS_LAST).filter(|m| *m != skip_shiller) {
        shiller += &format!("{},100,6,1,1,1,false\n", month_text(m));
    }
    std::fs::write(dir.join("macro/shiller/shiller_monthly.csv"), shiller).unwrap();
    let mut tb = String::from("observation_date,TB3MS\n");
    for m in months(TB3MS_FIRST, STRESS_LAST).filter(|m| *m != skip_tb) {
        tb += &format!("{}-01,1.2\n", month_text(m));
    }
    std::fs::write(dir.join("macro/fred/TB3MS.csv"), tb).unwrap();
    dir
}

#[test]
fn the_loaders_read_a_synthetic_cache() {
    let dir = cache("good", 0, 0, 0, 0);
    let [french, spy, stress] = load(&dir).unwrap();
    // 1963-07 to 2026-09 is 759 months; the month after it in the file is not used
    assert_eq!((french.market.len(), french.label(0), french.label(759)), (759, "1963-06".into(), "2026-09".into()));
    close(french.market[0], 0.0075);
    close(french.bill[0], 0.0025);
    assert_eq!((spy.market.len(), spy.market[0]), (5, 0.0));
    assert_eq!(stress.market.len(), 444);
    close(stress.market[0], 0.005);
    assert_eq!(stress.bill[95], 0.0); // 1933-12
    close(stress.bill[96], 0.001); // 1934-01
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_month_is_refused() {
    for (name, f, s, sh, tb, want) in [
        ("f", 200_003, 0, 0, 0, "2000-03 is missing"),
        ("l", FRENCH_LAST, 0, 0, 0, "2026-09 is missing"),
        ("s", 0, 199_303, 0, 0, "a month is missing"),
        ("h", 0, 0, 194_005, 0, "months are not consecutive"),
        ("t", 0, 0, 0, 194_005, "TB3MS: the month 1940-05"),
    ] {
        let dir = cache(name, f, s, sh, tb);
        let e = load(&dir).unwrap_err();
        assert!(e.contains(want), "{name}: {e}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// The real files parse. Prints row counts and dates only, never a return and never a mix result.
/// Run: `BASE_SLEEVE_REAL_CACHE=<store> cargo test ... -- --ignored --nocapture real_files`
#[test]
#[ignore]
fn real_files_parse() {
    let dir = PathBuf::from(std::env::var("BASE_SLEEVE_REAL_CACHE").expect("BASE_SLEEVE_REAL_CACHE"));
    for (i, s) in load(&dir).unwrap().iter().enumerate() {
        println!("series {}: {} returns, points {} to {}", i + 1, s.market.len(), iso(s.dates[0]), iso(s.dates[s.dates.len() - 1]));
    }
}
