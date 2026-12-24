//! Tests of the base sleeve on synthetic series. The expected numbers are hand calculations: the band and the cost
//! are literal numbers here on purpose.

use super::*;

pub(super) fn monthly(market: &[f64]) -> Series {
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
    let r = stats(&s, 1.0).unwrap();
    close(r.fall, 0.5);
    assert_eq!((s.label(r.peak), s.label(r.trough), r.recovered.map(|i| s.label(i))), ("2000-01".into(), "2000-02".into(), Some("2000-04".into())));
    assert_eq!((r.longest_months, r.longest_open, r.trades, r.worst_12m), (3.0, false, 1, None));
    let r = stats(&monthly(&[0.1, -0.5, 0.0, 0.0, 0.0]), 1.0).unwrap();
    assert_eq!((r.recovered, r.longest_months, r.longest_open), (None, 4.0, true));
}

#[test]
fn return_volatility_and_worst_12_months() {
    let mut m = vec![0.0; 24];
    m[0] = 0.21;
    close(stats(&monthly(&m), 1.0).unwrap().annual, (0.999_f64 * 1.21).sqrt() - 1.0);
    // returns +10% and -10%: sample standard deviation sqrt(0.02)
    close(stats(&monthly(&[0.1, -0.1]), 1.0).unwrap().vol, 0.02_f64.sqrt() * 12_f64.sqrt());
    let mut m = vec![0.0; 13];
    (m[0], m[12]) = (-0.2, -0.1);
    close(stats(&monthly(&m), 1.0).unwrap().worst_12m.unwrap(), -0.2);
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
    let (text, w) = report(&[calm.clone(), calm.clone(), crash.clone()], 0.35).unwrap();
    assert_eq!(w, Some(100));
    assert!(text.contains("largest fall 80.0% at w = 100%, L = 35.0%: the past gives no upper limit."), "{text}");
    let (text, w) = report(&[crash.clone(), calm, crash], 0.20).unwrap();
    assert_eq!(w, None);
    // at 40%: 0.9996 to 0.3998 * 0.2 + 0.5998 bills, a fall of 32.0%
    assert!(text.contains("No share is chosen") && text.contains("largest fall 32.0% at w = 40%, L = 20.0%"), "{text}");
}

#[test]
fn a_series_with_fewer_than_2_returns_is_refused() {
    assert_eq!(stats(&monthly(&[0.1]), 1.0).unwrap_err(), "a series needs 2 returns or more, not 1");
    let one = monthly(&[0.1]);
    assert!(report(&[one.clone(), one.clone(), one], 0.35).is_err());
}

const GOOD: &str = "max_fall = 35\ndate = \"2000-01-02\"\nby_whom = \"someone\"\nwords = \"test words\"\n";

pub(super) fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

/// A new git repository with the limit file committed with `text`.
fn repo_with(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa_base_sleeve_repo_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/sleeves")).unwrap();
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(LIMIT_FILE), text).unwrap();
    git(&dir, &["add", LIMIT_FILE]);
    git(&dir, &["commit", "-qm", "limit"]);
    dir
}

#[test]
fn a_committed_limit_file_is_read() {
    let dir = repo_with("good", GOOD);
    let want = Limit { max_fall: 0.35, date: "2000-01-02".into(), by_whom: "someone".into(), words: "test words".into() };
    assert_eq!(read_limit(&dir).unwrap(), want);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_limit_file_that_is_not_there_or_not_committed_is_refused_before_the_data() {
    let refused = |dir: &Path, want: &str| {
        let e = command(dir, &["--cache".to_string(), "/nonexistent".to_string()]).unwrap_err();
        assert!(e.starts_with(LIMIT_FILE) && e.contains(want), "{e}");
    };
    refused(Path::new("/nonexistent"), "the file is not there");
    let dir = repo_with("changed", GOOD);
    std::fs::write(dir.join(LIMIT_FILE), GOOD.replace("35", "60")).unwrap();
    refused(&dir, "not committed");
    git(&dir, &["add", LIMIT_FILE]);
    refused(&dir, "not committed");
    git(&dir, &["rm", "-q", "--cached", "-f", LIMIT_FILE]);
    refused(&dir, "not committed");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_empty_or_bad_field_is_refused() {
    for (name, text, want) in [
        ("m1", GOOD.replace("max_fall = 35\n", ""), "'max_fall' is missing"),
        ("m2", GOOD.replace("date = \"2000-01-02\"\n", ""), "'date' is missing"),
        ("m3", GOOD.replace("by_whom = \"someone\"\n", ""), "'by_whom' is missing"),
        ("m4", GOOD.replace("words = \"test words\"\n", ""), "'words' is missing"),
        ("e1", GOOD.replace("2000-01-02", ""), "'date' is empty"),
        ("e2", GOOD.replace("someone", "  "), "'by_whom' is empty"),
        ("e3", GOOD.replace("test words", ""), "'words' is empty"),
        ("b1", GOOD.replace("35", "0.35"), "in percent"),
        ("b2", GOOD.replace("35", "100"), "in percent"),
        ("b3", GOOD.replace("35", "-35"), "in percent"),
        ("b4", GOOD.replace("35", "nan"), "in percent"),
        ("b5", GOOD.replace("35", "\"35\""), "not a number"),
        ("b6", GOOD.replace("2000-01-02", "2000-13-02"), "not YYYY-MM-DD"),
        ("b7", GOOD.replace("max_fall = 35", "max_fall ="), "not TOML"),
    ] {
        let dir = repo_with(name, &text);
        let e = read_limit(&dir).unwrap_err();
        assert!(e.contains(want), "{name}: {e}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn the_command_takes_no_max_fall_option() {
    let e = command(Path::new("/nonexistent"), &["--max-fall".to_string(), "35".to_string()]).unwrap_err();
    assert_eq!(e, "unknown option '--max-fall'");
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

/// Days of a synthetic daily file: each Monday to Friday from 1993-01-04 to 2026-10-09.
fn weekdays() -> impl Iterator<Item = Date> {
    (days_from_civil(1993, 1, 4)..=days_from_civil(2026, 10, 9)).filter(|d| super::super::calendar::weekday(*d) < 5)
}

/// A synthetic cache. `keep` leaves days out of the daily file; a month is left out of one of the other files (0: none).
pub(super) fn cache(name: &str, keep: &dyn Fn(Date) -> bool, skip_french: i64, skip_shiller: i64, skip_tb: i64) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fa_base_sleeve_{}_{name}", std::process::id()));
    for sub in ["macro/french", "macro/shiller", "macro/fred"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let mut french = String::from("text\n\n,Mkt-RF,SMB,HML,RMW,CMA,RF\n");
    for m in months(FRENCH_FIRST, 202_610).filter(|m| *m != skip_french) {
        french += &format!("{m}, 0.50, 0.00, 0.00, 0.00, 0.00, 0.25\n");
    }
    std::fs::write(dir.join(format!("macro/french/{FRENCH_PREFIX}_2000-01-01.zip")), zip(&french)).unwrap();
    let mut daily = String::from("text\n\n,Mkt-RF,SMB,HML,RF\n");
    for d in weekdays().filter(|d| keep(*d)) {
        daily += &format!("{}, 0.05, 0.00, 0.00, 0.01\n", iso(d).replace('-', ""));
    }
    daily += "\nCopyright\n";
    std::fs::write(dir.join(format!("macro/french/{DAILY_PREFIX}_2000-01-01.zip")), zip(&daily)).unwrap();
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
    let dir = cache("good", &|_| true, 0, 0, 0);
    let [french, daily, stress] = load(&dir).unwrap();
    // 1963-07 to 2026-09 is 759 months; the month after it in the file is not used
    assert_eq!((french.market.len(), french.label(0), french.label(759)), (759, "1963-06".into(), "2026-09".into()));
    close(french.market[0], 0.0075);
    close(french.bill[0], 0.0025);
    let n = daily.market.len();
    assert_eq!((daily.label(0), daily.label(1), daily.label(n)), ("1993-01-29".into(), "1993-02-01".into(), "2026-09-30".into()));
    close(daily.market[0], 0.0006);
    close(daily.bill[n - 1], 0.0001);
    assert!(report(&[french, daily, stress.clone()], 0.35).unwrap().0.contains("start 1993-01-29, first return 1993-02-01, last 2026-09-30"));
    assert_eq!(stress.market.len(), 444);
    close(stress.market[0], 0.005);
    assert_eq!(stress.bill[95], 0.0); // 1933-12
    close(stress.bill[96], 0.001); // 1934-01
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_bad_series_2_is_refused() {
    let d = days_from_civil;
    let refused = |name: &str, keep: &dyn Fn(Date) -> bool, want: &str| {
        let dir = cache(name, keep, 0, 0, 0);
        let e = load_daily(&dir).unwrap_err();
        assert!(e.ends_with(want), "{name}: {e}");
        std::fs::remove_dir_all(dir).unwrap();
    };
    refused("start", &|x| x != d(1993, 2, 1), "series 2 starts after 1993-02-01");
    refused("base", &|x| x >= d(1993, 2, 1), "no day in 1993-01: series 2 starts after 1993-02-01");
    refused("end", &|x| x != d(2026, 9, 30) && x < d(2026, 10, 1), "series 2 ends before 2026-09-30, the last day of the last month of series 1");
    refused("empty", &|x| month_of(x) != 200_003, "the month 2000-03 has 0 days, fewer than 15");
    // 2000-03 has 23 weekdays: without the days 1 to 13 it has 14, without 1 to 10 it has 15
    refused("short", &|x| !(d(2000, 3, 1)..=d(2000, 3, 13)).contains(&x), "the month 2000-03 has 14 days, fewer than 15");
    let dir = cache("fifteen", &|x| !(d(2000, 3, 1)..=d(2000, 3, 10)).contains(&x), 0, 0, 0);
    assert!(load_daily(&dir).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_month_is_refused() {
    for (name, f, sh, tb, want) in [
        ("f", 200_003, 0, 0, "2000-03 is missing"),
        ("l", FRENCH_LAST, 0, 0, "2026-09 is missing"),
        ("h", 0, 194_005, 0, "months are not consecutive"),
        ("t", 0, 0, 194_005, "TB3MS: the month 1940-05"),
    ] {
        let dir = cache(name, &|_| true, f, sh, tb);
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
        println!("series {}: {} returns, point 0 {}, first return {}, last {}", i + 1, s.market.len(), iso(s.dates[0]), iso(s.dates[1]), iso(s.dates[s.dates.len() - 1]));
    }
}
