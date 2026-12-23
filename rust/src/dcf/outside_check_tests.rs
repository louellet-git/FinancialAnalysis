//! Tests of test O1 on synthetic company facts only: the counts, the point-in-time cut (poison and truncation), the strength
//! number and the pass rules with hand-calculated numbers.

use super::super::outside_owners::tests::{facts, facts_json, F};
use super::*;

/// The facts of a company with the fiscal years `years` (calendar years, filed on 15 February of the next year). `n(y)`: the
/// outside profit of a year; all profit is 100. `diluted` and `basic`: the share counts.
fn list(years: std::ops::RangeInclusive<i32>, n: &dyn Fn(i32) -> f64) -> Vec<F<'static>> {
    let mut out: Vec<F> = Vec::new();
    for y in years {
        let (start, end, filed) = (format!("{y}-01-01"), format!("{y}-12-31"), format!("{}-02-15", y + 1));
        let flow = |tag: &'static str, unit: &'static str, v: f64| -> F<'static> { (tag, unit, Some(start.clone()), end.clone(), v, filed.clone()) };
        let stock = |tag: &'static str, v: f64| -> F<'static> { (tag, "USD", None, end.clone(), v, filed.clone()) };
        out.extend([
            flow("Revenues", "USD", 1000.0),
            flow("NetIncomeLoss", "USD", 100.0 - n(y)),
            flow("NetIncomeLossAttributableToNoncontrollingInterest", "USD", n(y)),
            flow("WeightedAverageNumberOfDilutedSharesOutstanding", "shares", 100.0),
            flow("WeightedAverageNumberOfSharesOutstandingBasic", "shares", 100.0),
            stock("Assets", 5000.0),
            stock("AssetsCurrent", 1000.0),
            stock("StockholdersEquity", 2000.0),
            stock("MinorityInterest", 500.0),
        ]);
    }
    out
}

fn obs_of(list: &[F], cuts: &[i32]) -> Vec<Obs> {
    observations(&Registry::embedded().unwrap(), &facts(list), cuts)
}

#[test]
fn a_company_year_has_the_candidates_at_the_date_and_the_truth_after_it() {
    // a part of 0.20 to 2014, then 0.40
    let l = list(2008..=2020, &|y| if y <= 2014 { 20.0 } else { 40.0 });
    let o = obs_of(&l, &[2015]);
    assert_eq!(o.len(), 1);
    // the date is 2015-12-31: the years to 2014 are known; the truth is 2015, 2016 and 2017
    for h in o[0].h {
        assert!((h - 0.2).abs() < 1e-12);
    }
    assert_eq!(o[0].truth, Ok(0.4));
    // fewer than five years at the date, and a company that stopped filing, give no company-year
    assert!(obs_of(&list(2012..=2020, &|_| 20.0), &[2015]).is_empty());
    assert!(obs_of(&list(2005..=2012, &|_| 20.0), &[2015]).is_empty());
    // a part below 0.05 in all candidates does not count
    assert!(obs_of(&list(2008..=2020, &|_| 4.0), &[2015]).is_empty());
    // no three later years
    assert_eq!(obs_of(&list(2008..=2016, &|_| 20.0), &[2015])[0].truth, Err(LeftOut::NoLaterYears));
}

#[test]
fn the_truth_cuts_and_takes_no_n_as_0() {
    let p = |n: Option<f64>, listed: f64| Profit { outside: n, listed: Some(listed) };
    assert_eq!(truth_of(&[p(Some(30.0), 70.0), p(None, 100.0), p(None, 100.0)]), (Ok(0.1), 2));
    // for information: without the years that have no N
    assert_eq!(truth_with_n(&[p(Some(30.0), 70.0), p(None, 100.0), p(None, 100.0)]), Some(0.3));
    assert_eq!(truth_with_n(&[p(None, 100.0); 3]), None);
    assert_eq!(truth_of(&[p(Some(-30.0), 130.0); 3]).0, Ok(0.0));
    assert_eq!(truth_of(&[p(Some(10.0), -40.0); 3]).0, Err(LeftOut::NoLaterProfit));
    assert_eq!(truth_of(&[p(Some(10.0), 40.0); 2]).0, Err(LeftOut::NoLaterYears));
}

/// The poison test (O3): later filings that give the past years again with a different N, A and share counts, and new years.
#[test]
fn a_later_filing_does_not_change_the_part_at_the_date() {
    let clean = list(2008..=2015, &|_| 20.0);
    // the clean list cut at the date (truncation): the filings of 2016 and later are not there
    let mut poisoned = clean.clone();
    for (tag, unit, start, end, val, filed) in &clean {
        let bad = match *tag {
            "NetIncomeLoss" => 9000.0,
            "NetIncomeLossAttributableToNoncontrollingInterest" => 7000.0,
            "WeightedAverageNumberOfDilutedSharesOutstanding" => 900.0,
            "WeightedAverageNumberOfSharesOutstandingBasic" => 3.0,
            _ => *val,
        };
        assert!(filed.len() == 10);
        poisoned.push((tag, unit, start.clone(), end.clone(), bad, "2019-03-01".into()));
    }
    let dir = std::env::temp_dir().join(format!("fa-outside-poison-{}", std::process::id()));
    let run = |l: &[F]| {
        std::fs::create_dir_all(dir.join("ACME")).unwrap();
        std::fs::write(dir.join("ACME").join("company_facts.json"), facts_json(l)).unwrap();
        let day = mapcheck::dates::parse("2016-12-31").unwrap();
        let (inputs, _) = super::super::auto_cli::map_inputs_pit(&dir, &["ACME".to_string()], "2016-12-31", day, Some(1)).unwrap();
        let rules = super::super::auto::Rules { outside_owners: true, ..Default::default() };
        super::super::outside_owners::assess_inputs(&inputs[0], &rules).unwrap()
    };
    let a = run(&clean);
    assert!((a.part - 0.2).abs() < 1e-12 && (a.h_eff - 0.2).abs() < 1e-12 && a.s_over_b == Some(1.0), "{a:?}");
    assert_eq!(a, run(&poisoned));
    // the same for the past part of the test
    assert_eq!(obs_of(&clean, &[2015]).iter().map(|o| o.h).collect::<Vec<_>>(), obs_of(&poisoned, &[2015]).iter().map(|o| o.h).collect::<Vec<_>>());
    // the poison is real: with a later date the part changes
    let day = mapcheck::dates::parse("2019-12-31").unwrap();
    let (late, _) = super::super::auto_cli::map_inputs_pit(&dir, &["ACME".to_string()], "2019-12-31", day, Some(1)).unwrap();
    assert!((super::super::outside_owners::assess_inputs(&late[0], &Default::default()).unwrap().part - 0.2).abs() > 0.2);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn company(ticker: &str, obs: Vec<Obs>) -> Company {
    Company { ticker: ticker.into(), cik: ticker.into(), obs }
}

fn one(cut: i32, h: [f64; 2], truth: f64) -> Obs {
    Obs { cut, h, truth: Ok(truth), no_n_years: 0, truth_with_n: Some(truth) }
}

/// 40 companies, each with one company-year of the strength years and one of the proof years: truth 0.25; the last year is
/// wrong by -0.20 and the method by +0.01.
fn set() -> Vec<Company> {
    (0..40)
        .map(|k| {
            let t = 0.25 + 0.001 * f64::from(k % 3);
            let h = [t - 0.20, t + 0.01];
            company(&format!("T{k:02}"), vec![one(2016, h, t), one(2019, h, t)])
        })
        .collect()
}

#[test]
fn the_expected_half_width_has_the_hand_calculated_number() {
    let rows: Vec<Row> = (0..4).map(|k| Row { company: k, h: if k % 2 == 0 { 0.30 } else { 0.20 }, a: 0.0, truth: 0.25 }).collect();
    // standard error of the mean of (h - truth): sqrt(4 x 0.0025 x 4/3) / 4; 16 proof companies halve it
    let want = 1.959964 * (4.0f64 * 0.0025 * 4.0 / 3.0).sqrt() / 4.0 * 0.5 / 0.25;
    assert!((expected_half_width(&rows, 16).unwrap() - want).abs() < 1e-12);
    assert_eq!(expected_half_width(&rows[..1], 16), None);
    assert_eq!(expected_half_width(&rows, 1), None);
}

#[test]
fn the_strength_print_has_no_error_and_no_bias() {
    let a = set();
    let text = strength_report(&a);
    assert!(text.contains("band 0.15 to 0.35: 40 proof companies; half-width 0.0"), "{text}");
    assert!(text.contains("band above 0.35: 0 proof companies; half-width not computable: CANNOT pass"), "{text}");
    assert!(text.contains("without the ten names:") && text.contains(": can pass"), "{text}");
    for word in ["absolute", "bias", "mean (h", "candidate", "last year", "median"] {
        assert!(!text.contains(word), "{word}: {text}");
    }
    // the truth of the proof years does not move one character: the proof gives a count only
    let mut b = a.clone();
    for c in &mut b {
        for o in c.obs.iter_mut().filter(|o| o.cut == 2019) {
            o.truth = Ok(0.9);
        }
    }
    assert_eq!(text, strength_report(&b));
}

/// `strength` and `proof` use the guard of the blind years with their cut years, before any read.
#[test]
fn strength_and_proof_refuse_a_blind_cut_year() {
    let cuts: Vec<i32> = STRENGTH_CUTS.iter().chain(&PROOF_CUTS).copied().collect();
    assert!(guard("proof", &cuts).is_ok());
    assert!(guard("strength", &cuts).is_ok());
    for mode in ["strength", "proof"] {
        let bad: Vec<i32> = CHOICE_CUTS.iter().chain(&cuts).copied().collect();
        assert!(guard(mode, &bad).unwrap_err().0.contains("blind years"));
        assert!(guard(mode, &[2015]).is_err());
    }
    // there is no choice run and no other candidate
    let dir = std::env::temp_dir();
    for args in [&["choose"][..], &["proof", "--candidate", "2"]] {
        let args: Vec<String> = args.iter().map(|x| x.to_string()).collect();
        assert!(run(&dir, &args).is_err(), "{args:?}");
    }
}

#[test]
fn the_pass_values_have_the_hand_calculated_numbers() {
    // h = 0.30 against a truth of 0.25 and h = 0.20 against 0.25; (a) is 0.10 wrong
    let r = |company, h: f64| Row { company, h, a: 0.35, truth: 0.25 };
    let rows: Vec<Row> = (0..10).flat_map(|k| [r(2 * k, 0.30), r(2 * k + 1, 0.20)]).collect();
    let b = band_result(&rows, 500, 1).unwrap();
    assert_eq!((b.company_years, b.companies), (20, 20));
    // |0.70 / 0.75 - 1| = 0.0667 and |0.80 / 0.75 - 1| = 0.0667
    assert!((b.listed_error - 0.05 / 0.75).abs() < 1e-12);
    assert!(b.bias.abs() < 1e-12);
    assert!((b.mae - 0.05).abs() < 1e-12 && (b.mae_last_year - 0.10).abs() < 1e-12 && (b.mae_zero - 0.25).abs() < 1e-12);
    assert_eq!(b.pass, [true; 3]);
    let i = b.interval.unwrap();
    assert!(i.0 < 0.0 && i.1 > 0.0 && i.0 > -0.2 && i.1 < 0.2);
    // the same seed gives the same interval; one company has none
    assert_eq!(b.interval, bootstrap_interval(&rows, 500, 1));
    assert_eq!(bootstrap_interval(&rows[..1], 500, 1), None);
    // rule 3 fails when (a) is better
    let worse: Vec<Row> = rows.iter().map(|r| Row { a: 0.25, ..*r }).collect();
    assert!(!band_result(&worse, 100, 1).unwrap().pass[2]);
}

#[test]
fn a_band_passes_only_when_both_prints_pass() {
    let text = proof_text(&set(), 200);
    assert!(text.contains("method sum of 3 years"), "{text}");
    assert!(text.contains("BAND 0.15 to 0.35: PASS"), "{text}");
    assert!(text.contains("BAND 0.05 to 0.15 (rule 1 passes almost by default"), "{text}");
    assert_eq!(text.matches("without the ten names:").count(), 3, "{text}");
    // with a seen name the two prints differ: RYAN has a proof truth far from h in many years
    let mut bad = set();
    bad.push(company("RYAN", vec![one(2019, [0.25; 2], 0.0); 200]));
    let text = proof_text(&bad, 200);
    assert!(text.contains("BAND 0.15 to 0.35: FAIL"), "{text}");
}

#[test]
fn the_counts_hold_no_error_and_a_different_truth_changes_nothing() {
    let mut a = set();
    a.push(company("RYAN", vec![Obs { cut: 2019, h: [0.6; 2], truth: Err(LeftOut::NoLaterProfit), no_n_years: 0, truth_with_n: None }]));
    let mut b = a.clone();
    for c in &mut b {
        for o in &mut c.obs {
            o.truth = o.truth.map(|_| 0.9);
        }
    }
    let text = count_text(&a);
    assert_eq!(text, count_text(&b));
    assert!(!text.contains("mean") && !text.contains("median of |"), "{text}");
    assert!(text.contains("sum of 3 years | above 0.35 | 0 | 0 | 0 | 1"), "{text}");
    assert!(text.contains("WITHOUT THE TEN NAMES"));
    assert!(text.contains("sum of 3 years | 0.15 to 0.35 | 40 | 40 | 0 | 0"), "{text}");
    assert!(!text.contains("sum of 5") && !text.contains("median of 5"), "{text}");
}

/// The command on a cache folder: the mode is not read as a ticker.
#[test]
fn the_command_reads_the_companies_of_the_cache() {
    let dir = std::env::temp_dir().join(format!("fa-outside-command-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("ACME")).unwrap();
    std::fs::write(dir.join("ACME").join("company_facts.json"), facts_json(&list(2008..=2025, &|_| 20.0))).unwrap();
    // the cut of 2012 has only four years at the date (FY2011 is filed in 2012: 2008 to 2011)
    let args: Vec<String> = ["count", "--cache", dir.to_str().unwrap()].map(String::from).to_vec();
    let text = run(&dir, &args).unwrap();
    assert!(text.contains("choice (cut years 2012 to 2015): 3 company-years with the method or the last year at or above 0.05, 1 companies"), "{text}");
    assert!(text.contains("proof (cut years 2018 to 2022): 5 company-years"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn two_share_classes_are_one_company() {
    let mut list = vec![company("GOOGL", Vec::new()), company("GOOG", Vec::new()), company("X", Vec::new())];
    list[0].cik = "1".into();
    list[1].cik = "1".into();
    assert_eq!(one_for_each_cik(list).iter().map(|c| c.ticker.as_str()).collect::<Vec<_>>(), ["GOOG", "X"]);
}

#[test]
fn the_years_with_no_n_change_the_information_only() {
    let a = set();
    let mut b = a.clone();
    for c in &mut b {
        c.obs[1].truth_with_n = Some(0.50);
    }
    let (x, y) = (proof_text(&a, 200), proof_text(&b, 200));
    let head = |s: &str| s.split("FOR INFORMATION").next().unwrap().to_string();
    assert_eq!(head(&x), head(&y));
    assert_ne!(x, y);
    let gap = |s: &str| s.split("rule 2 without").nth(1).unwrap().split("FOR INFORMATION").next().unwrap().to_string();
    // h is about 0.261 and the truth 0.50: about -0.478
    assert!(gap(&y).contains("mean truth -0.47"), "{}", gap(&y));
    // a company-year with no later year with N leaves the information, and the left-out ones stay left out
    b[0].obs[1].truth_with_n = None;
    assert!(gap(&proof_text(&b, 200)).contains("39 company-years"));
}
