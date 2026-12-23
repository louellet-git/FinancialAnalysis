//! Tests of the insurer model on data made by hand (design `analysis/priors/insurer_value_model_design_2026-12-23.md`, C1 to
//! C4 and section 11). C1 (the form) is in `excess_return.rs`. No network. Only the ignored test of C2 reads a store.

use super::auto::*;
use super::auto_insurer::*;
use super::auto_insurer_cli::*;
use super::auto_utility_cli::Cell;
use mapcheck::facts::CompanyFacts;
use mapcheck::registry::Registry;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

fn market(as_of: &str, price: Option<f64>) -> Market {
    Market {
        as_of: as_of.into(),
        curve: Some(CurveNumbers { date: as_of.into(), beta0: 0.0, beta1: 0.0, beta2: 0.0, beta3: 0.0, tau1: 1.0, tau2: 1.0, zero10: 0.045 }),
        price,
        price_source: "test".into(),
        beta: Some(BetaFit { raw: 1.0, adjusted: 1.0, weeks: 260, first: String::new(), last: String::new(), market: "test".into() }),
    }
}

// ---------------------------------------------------------------------------------------------
// A store made by hand
// ---------------------------------------------------------------------------------------------

struct Store(PathBuf);

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fact(year: i32, value: f64, flow: bool, filed: &str) -> Value {
    let mut f = json!({"end": format!("{year}-12-31"), "val": value, "accn": format!("0000000000-{filed}"), "fy": year, "fp": "FY", "form": "10-K", "filed": filed});
    if flow {
        f["start"] = json!(format!("{year}-01-01"));
    }
    f
}

fn file_of(n: usize, tags: std::collections::BTreeMap<&str, Vec<Value>>) -> Value {
    let gaap: serde_json::Map<String, Value> = tags.into_iter().map(|(t, v)| (t.to_string(), json!({ "units": { if t.starts_with("WeightedAverage") { "shares" } else { "USD" }: v } }))).collect();
    json!({"cik": n, "entityName": format!("Company {n}"), "facts": {"us-gaap": gaap}})
}

/// The fiscal years 2009 to 2025 of company `n`, each year filed on 15 February of the next year. From fiscal year `from` on,
/// the values of the outcomes (net income, comprehensive income, equity, AOCI, dividends, buybacks) are multiplied by factors.
fn facts(n: usize, from: i32) -> Value {
    let mut tags: std::collections::BTreeMap<&str, Vec<Value>> = Default::default();
    let (mut b, mut aoci) = (1000e6, 0.0);
    for year in 2009..2026 {
        let filed = format!("{}-02-15", year + 1);
        let roe = 0.08 + 0.004 * (n % 7) as f64 + 0.01 * ((n * 3 + year as usize * 5) % 11) as f64 - 0.05 + 0.02 * ((year % 3) - 1) as f64;
        let income = roe * b;
        let paid = (0.04 + 0.002 * ((n + year as usize) % 5) as f64) * b;
        b += income - paid;
        let before = aoci;
        aoci = 20e6 * (((n + year as usize) % 4) as f64 - 2.0);
        let (ni_f, eq_f) = if year >= from { (2.0, 3.0) } else { (1.0, 1.0) };
        let mut put = |tag: &'static str, value: f64, flow: bool| tags.entry(tag).or_default().push(fact(year, value, flow, &filed));
        put("Assets", 20e9, false);
        put("Revenues", 1e9, true);
        put("PremiumsEarnedNet", 0.8e9, true);
        put("StockholdersEquity", eq_f * (b + aoci), false);
        put("AccumulatedOtherComprehensiveIncomeLossNetOfTax", eq_f * aoci, false);
        put("NetIncomeLoss", ni_f * income, true);
        put("ComprehensiveIncomeNetOfTax", ni_f * (income + aoci - before), true);
        put("PaymentsOfDividends", eq_f * 0.6 * paid, true);
        put("PaymentsForRepurchaseOfCommonStock", eq_f * 0.4 * paid, true);
        put("WeightedAverageNumberOfDilutedSharesOutstanding", 100e6, true);
    }
    file_of(n, tags)
}

const COMPANIES: usize = 40;

fn write_facts(dir: &Path, ticker: &str, f: &Value) {
    let d = dir.join(ticker);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("company_facts.json"), f.to_string()).unwrap();
}

fn write_store(dir: &Path, from: i32) {
    for (n, t) in insurer_tickers().iter().take(COMPANIES).enumerate() {
        write_facts(dir, t, &facts(n, from));
    }
}

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("fa-insurer-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_store(&dir, i32::MAX);
    Store(dir)
}

fn parsed(v: &Value) -> CompanyFacts {
    serde_json::from_value(v.clone()).unwrap()
}

// ---------------------------------------------------------------------------------------------
// C2: the set and the AOCI rule
// ---------------------------------------------------------------------------------------------

/// The three cases of the AOCI rule, and no value of zero. 2010: the tag (AOCI 30). 2011: no tag, comprehensive income 120
/// and net income 100: AOCI = 30 + 20 = 50. 2012: no tag and no comprehensive income: no row. 2013: no tag, but the year
/// before has no value: no row. 2014: the tag again.
#[test]
fn c2_the_three_cases_of_the_aoci_rule() {
    let mut tags: std::collections::BTreeMap<&str, Vec<Value>> = Default::default();
    for year in 2010..2015 {
        let filed = format!("{}-02-15", year + 1);
        let mut put = |tag: &'static str, value: f64, flow: bool| tags.entry(tag).or_default().push(fact(year, value, flow, &filed));
        put("Assets", 9000.0, false);
        put("Revenues", 500.0, true);
        put("PremiumsEarnedNet", 400.0, true);
        put("StockholdersEquity", 1000.0, false);
        put("PreferredStockValue", 100.0, false);
        put("NetIncomeLoss", 100.0, true);
        put("PaymentsOfDividends", 25.0, true);
        put("DividendsPreferredStockCash", 5.0, true);
        if year == 2010 || year == 2014 {
            put("AccumulatedOtherComprehensiveIncomeLossNetOfTax", 30.0, false);
        }
        if year == 2011 || year == 2013 {
            put("ComprehensiveIncomeNetOfTax", 120.0, true);
        }
    }
    let v = view(&Registry::embedded().unwrap(), &parsed(&file_of(1, tags)), None).unwrap();
    assert_eq!(v.template, "insurer");
    let got: Vec<(&str, f64, f64)> = v.years.iter().map(|r| (&r.y.end[..4], r.aoci, r.y.equity_common.unwrap())).collect();
    assert_eq!(got, vec![("2010", 30.0, 870.0), ("2011", 50.0, 850.0), ("2014", 30.0, 870.0)]);
    // dividends to common: 25 of all classes less 5 preferred; no buyback line: 0
    assert_eq!((v.years[0].y.dividends, v.years[0].y.buybacks), (Some(20.0), Some(0.0)));
    assert_eq!(v.last_end, "2014-12-31");
}

#[test]
fn c2_the_set_rule() {
    assert!(set_rule("insurer", Some(6331)).is_ok() && set_rule("insurer", Some(6300)).is_ok() && set_rule("insurer", Some(6499)).is_ok());
    assert!(set_rule("insurer", None).is_ok(), "no code in the store: not removed");
    for sic in [6211, 6282, 6500] {
        assert!(set_rule("insurer", Some(sic)).unwrap_err().contains(&format!("SIC {sic}")));
    }
    assert!(set_rule("standard", Some(6331)).unwrap_err().contains("not insurer"));
}

/// C2 on a store: the rule with all facts gives the set of the design (62 tickers, no BLK and no AMP). It prints no value.
/// Run: `FA_STORE=<cache> cargo test --release c2_the_set_of_the_store -- --ignored`.
#[test]
#[ignore = "reads a store: set FA_STORE"]
fn c2_the_set_of_the_store() {
    let dir = PathBuf::from(std::env::var("FA_STORE").expect("FA_STORE"));
    let registry = Registry::embedded().unwrap();
    let got: Vec<String> = insurer_tickers()
        .into_iter()
        .filter(|t| candidate_facts(&dir, t).and_then(|f| view(&registry, &f, None)).is_some_and(|v| set_rule(v.template, mapcheck::sec::company_sic(&dir, t).map(|s| s.0)).is_ok()))
        .collect();
    assert_eq!(got.len(), 62, "{got:?}");
    assert!(!got.iter().any(|t| t == "BLK" || t == "AMP"));
}

/// The class has the least cell of the table (150 pairs, 25 companies). 30 companies with the years to 2014 give 4 pairs each
/// (120): none. With the years to 2016 they give 6 each (180). 24 companies are too few.
#[test]
fn the_class_needs_the_least_cell_of_the_table() {
    let registry = Registry::embedded().unwrap();
    let set = |n: usize, date: &str| -> Vec<(String, Vec<InsurerYear>)> { (0..n).map(|i| (format!("T{i}"), view(&registry, &parsed(&facts(i, i32::MAX)), Some(date)).unwrap().years)).collect() };
    assert!(insurer_class(&set(30, "2015-06-30")).is_none());
    let c = insurer_class(&set(30, "2017-06-30")).unwrap();
    assert_eq!((c.base.companies, c.base.pairs, c.pool.len()), (30, 180, 180));
    assert!(insurer_class(&set(24, "2025-06-30")).is_none());
}

// ---------------------------------------------------------------------------------------------
// The model: C3, C4 and the dispatch
// ---------------------------------------------------------------------------------------------

fn attached(dir: &Path, ticker: &str, as_of: &str) -> AutoInputs {
    let mut i = vec![AutoInputs { ticker: ticker.into(), template: "insurer".into(), status: "PASS".into(), ..Default::default() }];
    attach_insurer(&mut i, dir, mapcheck::dates::parse(as_of).unwrap(), None);
    i.remove(0)
}

fn on() -> Rules {
    Rules { insurer_model: true, ..Rules::default() }
}

#[test]
fn the_model_is_off_by_default_and_refuses_a_company_outside_the_set() {
    let s = store("dispatch");
    let ticker = &insurer_tickers()[0];
    let i = attached(&s.0, ticker, "2020-06-30");
    let table = super::auto::tests::table();
    let mkt = market("2020-06-30", None);
    let off = build(&i, &table, &[], &mkt, &Rules::default(), BuildOptions::default()).unwrap_err();
    assert_eq!(off, Refusal::Template("insurer".into()));
    let m = build(&i, &table, &[], &mkt, &on(), BuildOptions::default()).unwrap();
    assert_eq!(m.summary.size, "insurer");
    let u = m.utility.unwrap();
    assert!(u.ex.payout_yield.is_some() && !u.pool.is_empty() && u.aoci.is_some());
    let v = u.evaluate(300, 7).unwrap();
    assert!(v.p10 < v.p50 && v.p50 < v.p90);
    let outside = AutoInputs { insurer: Some(Box::new(Err("a reason".into()))), ..i };
    assert_eq!(build_insurer(&outside, &mkt, &on()).unwrap_err(), Refusal::InsurerSet("a reason".into()));
}

/// C3: a fact filed after the date of the model does not change the model, and facts cut at the date give the same model.
#[test]
fn c3_no_look_ahead() {
    let s = store("c3");
    let ticker = insurer_tickers()[0].clone();
    let as_of = "2020-06-30";
    let value = |dir: &Path| {
        let m = build_insurer(&attached(dir, &ticker, as_of), &market(as_of, None), &on()).unwrap();
        let u = m.utility.unwrap();
        (u.ex, u.shares, u.aoci, u.pool.clone())
    };
    let full = value(&s.0);
    // poison: every company gets other values in the years filed after the date
    write_store(&s.0, 2020);
    assert_eq!(value(&s.0), full);
    // truncation
    for (n, t) in insurer_tickers().iter().take(COMPANIES).enumerate() {
        let cut = parsed(&facts(n, i32::MAX)).filed_up_to(as_of);
        let mut tags = facts(n, i32::MAX);
        for c in tags["facts"]["us-gaap"].as_object_mut().unwrap().values_mut() {
            for unit in c["units"].as_object_mut().unwrap().values_mut() {
                unit.as_array_mut().unwrap().retain(|f| f["filed"].as_str().unwrap() <= as_of);
            }
        }
        assert_eq!(parsed(&tags).annual_filing_dates(), cut.annual_filing_dates());
        write_facts(&s.0, t, &tags);
    }
    assert_eq!(value(&s.0), full);
}

/// C4: three times the closes of the stock (the stock and the price) give the same value.
#[test]
fn c4_three_times_the_closes_give_the_same_value() {
    let s = store("c4");
    let friday = mapcheck::dates::parse("2015-01-02").unwrap();
    let series = |scale: f64, f: &dyn Fn(usize) -> f64| -> Vec<(String, f64)> {
        let mut p = 100.0 * scale;
        (0..300)
            .map(|k| {
                if k > 0 {
                    p *= 1.0 + f(k);
                }
                (mapcheck::dates::format(friday + 7 * k as i64), p)
            })
            .collect()
    };
    let mr = |k: usize| ((k * 37 % 61) as f64 - 30.0) / 1000.0;
    let own = |k: usize| 0.6 * mr(k) + ((k * 11 % 17) as f64 - 8.0) / 2000.0;
    let index = series(1.0, &mr);
    let as_of = mapcheck::dates::format(friday + 7 * 299);
    let inp = attached(&s.0, &insurer_tickers()[0], &as_of);
    let value_of = |stock: &[(String, f64)]| {
        let beta = regression_beta(stock, &index, &as_of, 260, on().beta_weight, "test").unwrap();
        let mut mkt = market(&as_of, Some(stock.last().unwrap().1));
        mkt.beta = Some(beta.clone());
        (beta.adjusted, build_insurer(&inp, &mkt, &on()).unwrap().utility.unwrap().evaluate(300, 7).unwrap())
    };
    let ((b1, v1), (b3, v3)) = (value_of(&series(1.0, &own)), value_of(&series(3.0, &own)));
    assert!((b1 - b3).abs() < 1e-12 && b1 != 1.0, "{b1} {b3}");
    assert_eq!(v1, v3);
}

// ---------------------------------------------------------------------------------------------
// The test of the model: the outcomes, the counts, the simulation, the score
// ---------------------------------------------------------------------------------------------

/// An outcome is from the first 10-K of its year: a later restatement does not change it.
#[test]
fn an_outcome_is_from_the_first_10k() {
    let registry = Registry::embedded().unwrap();
    let base = facts(0, i32::MAX);
    let before = outcomes(&registry, &parsed(&base));
    let mut restated = base.clone();
    for c in restated["facts"]["us-gaap"].as_object_mut().unwrap().values_mut() {
        for unit in c["units"].as_object_mut().unwrap().values_mut() {
            let list = unit.as_array_mut().unwrap();
            let mut again = list.iter().find(|f| f["end"] == "2015-12-31").unwrap().clone();
            again["val"] = json!(7.0);
            again["filed"] = json!("2030-01-01");
            list.push(again);
        }
    }
    assert_eq!(outcomes(&registry, &parsed(&restated)), before);
    let o = before[&2015].unwrap();
    assert!(o.b_open > 0.0 && (o.b_close - o.b_open - o.flow).abs() < 1.0, "clean surplus of the made data: {o:?}");
    assert_eq!(before[&2009], Err(NO_OPEN));
}

/// Section 11, point 4: the simulation and the score are separate, and when all outcome values change (net income,
/// comprehensive income, equity, AOCI, dividends, buybacks of each year after the first cut, 2016), the numbers of the simulation do
/// not move. The score moves (the poison is effective).
#[test]
fn the_simulation_does_not_move_when_all_outcome_values_change() {
    let s = store("poison");
    let simulate = || simulate_report(&s.0, 40, 2000, 7).unwrap();
    let score = || score_report(&s.0, &DESIGN_LIMITS, true, 100, 7).unwrap();
    let (a, b) = (simulate(), score());
    write_store(&s.0, 2017);
    assert_eq!(simulate(), a);
    assert_ne!(score(), b);
    assert!(a.contains("COUNT P1 (ROE at T+1): 360 company-years of 40 companies"), "{a}");
    assert!(a.contains("RECORD seed: 7") && a.contains("DECIDES "), "{a}");
    let (limits, _) = parse_simulation(&a).unwrap();
    assert!((0..4).all(|c| (0..4).all(|x| limits[c][x].0 >= CAP_LIMITS[c][x].0 - 0.005 && limits[c][x].1 <= CAP_LIMITS[c][x].1 + 0.005)));
    for text in ["P2 the same with all of AOCI", "P4 the same with all of AOCI", "CHANGE OF THE EQUITY IN A YEAR", "CHANGE OF BASIS OF 2023", "BASE YEARS WITH NO OUTCOME", "CANNOT show the loss"] {
        assert!(b.contains(text), "{text}\n{b}");
    }
}

/// The counts hold the reason of each missing outcome: the last outcome year of the made data is 2025.
#[test]
fn the_counts_have_the_reasons_of_the_missing_outcomes() {
    let s = store("counts");
    let registry = Registry::embedded().unwrap();
    let cands = load(&s.0);
    let sets = vec![cut_set(&registry, &cands, 2024)];
    let counts = cell_counts(&registry, &cands, &sets);
    assert_eq!((counts.bases.len(), counts.companies), (COMPANIES, COMPANIES));
    let b = &counts.bases[0];
    assert_eq!((b.roe, b.growth, b.why), ([true, false, false], [true, false, false], [None, Some(NO_10K), Some(NO_10K)]));
    // 4 fiscal years with a row are not enough for a base year
    assert!(cut_set(&registry, &cands, 2011).bases.is_empty());
    assert_eq!(cut_set(&registry, &cands, 2014).bases.len(), COMPANIES);
}

/// The estimator of the common part, by hand. Two years of three values: (1, 2, 3) and (3, 4, 5). Grand mean 3; between =
/// 3 (2-3)^2 + 3 (4-3)^2 = 6, MSB = 6; within = 2 + 2 = 4, MSW = 1; n0 = 3; rho = 5 / 8, cut to 0.5. With (1, 2, 3) and
/// (2, 3, 4): MSB = 1.5, MSW = 1, rho = 0.5 / 3.5.
#[test]
fn the_common_part_is_the_one_way_estimator() {
    let of = |a: [f64; 3], b: [f64; 3]| common_part(&a.iter().map(|&x| (2010, x)).chain(b.iter().map(|&x| (2011, x))).collect::<Vec<_>>());
    near(of([1.0, 2.0, 3.0], [3.0, 4.0, 5.0]), 0.5);
    near(of([1.0, 2.0, 3.0], [2.0, 3.0, 4.0]), 0.5 / 3.5);
    near(of([1.0, 2.0, 3.0], [1.0, 2.0, 3.0]), 0.0);
    assert_eq!(common_part(&[(2010, 1.0), (2010, 2.0)]), 0.0);
}

#[test]
fn the_wrong_bands_and_the_one_widening() {
    let band = Band { q: [-1.0, 1.0, 4.0], sd: 2.0 };
    assert_eq!(band.wrong(0), [-1.0, 1.0, 4.0]);
    assert_eq!(band.wrong(1), [-2.0, 1.0, 5.5]);
    let narrow = band.wrong(2);
    near(narrow[0], 1.0 - 2.0 / 1.5);
    near(narrow[2], 3.0);
    assert_eq!(band.wrong(3), [-0.4, 1.6, 4.6]);
    assert_eq!(band.wrong(4), [-1.6, 0.4, 3.4]);
    let mut range = DESIGN_LIMITS;
    range[0] = [(65.0, 88.0), (1.0, 12.0), (6.0, 30.0), (45.0, 55.0)];
    let w = widen(&range);
    assert_eq!(w[0], [(70.0, 88.0), (3.0, 15.0), (5.0, 20.0), (40.0, 60.0)]);
    assert_eq!(w[1], DESIGN_LIMITS[1]);
}

/// The rule of the decision. A correct model that passes all draws keeps the design limits; wrong models outside them in all
/// draws give "can decide". A wrong model that passes in more than 20% gives "cannot decide".
#[test]
fn the_decision_of_the_simulation() {
    let good = [[80.0, 10.0, 10.0, 50.0]; 4];
    let bad = [[99.0, 0.5, 0.5, 50.0]; 4];
    let draw: Draw = [good, bad, bad, bad, bad];
    let draws = vec![draw; 10];
    assert_eq!((chance(&draws, 0, &DESIGN_LIMITS), chance(&draws, 1, &DESIGN_LIMITS)), (100.0, 0.0));
    assert_eq!(decide(&draws), (DESIGN_LIMITS, true));
    let mut weak = draws.clone();
    weak.iter_mut().take(3).for_each(|d| d[3] = good);
    assert!(!decide(&weak).1, "30% of the draws pass the high median");
    // a correct model outside the design limits in all draws: the limits widen; outside the cap: cannot decide
    let off = [[92.0, 4.0, 4.0, 50.0]; 4];
    let (limits, can) = decide(&vec![[off, bad, bad, bad, bad]; 10]);
    assert_eq!(limits[0][0], (75.0, 90.0));
    assert!(!can);
}

#[test]
fn the_score_needs_the_record() {
    let mut record = String::from("RECORD store commit: x\nRECORD seed: 7\n");
    for (c, cell) in ["P1", "P2", "P3", "P4"].iter().enumerate() {
        record.push_str(&format!("LIMIT {cell} inside 75.00 85.00 below 5.00 15.00 above 5.00 15.00 below50 40.00 {}.00\n", 60 + c));
    }
    record.push_str("DECIDES no (text)\n");
    let (limits, can) = parse_simulation(&record).unwrap();
    assert!(!can && limits[3][3] == (40.0, 63.0) && limits[0] == DESIGN_LIMITS[0]);
    assert!(parse_simulation("LIMIT P1 inside 1 2").is_err());
    assert!(parse_simulation(&record.replace("LIMIT P3", "LIMIT X")).is_err());
    let run = |args: &[&str]| {
        let a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
        super::auto_insurer_cli::command(Path::new("/nonexistent"), &a).unwrap_err().to_string()
    };
    assert!(run(&["--template", "insurer", "--score"]).contains("needs --simulation FILE"));
    assert!(run(&["--template", "insurer", "--score", "--simulation", "/nonexistent"]).contains("/nonexistent"));
    assert!(run(&["--template", "insurer"]).contains("exactly one"));
    assert!(run(&["--template", "insurer", "--simulate", "--score"]).contains("exactly one"));
}

/// Section 12, point 1: the score years of the insurer (2016 to 2024) pass the guard of the blind years, and a first cut of 2015
/// is refused.
#[test]
fn the_score_years_pass_the_blind_guard_and_a_first_cut_of_2015_is_refused() {
    assert_eq!((FIRST_CUT, *CUTS_T1.start(), *CUTS_T3.start()), (2016, 2016, 2016));
    assert!(score_guard(FIRST_CUT).is_ok());
    let why = score_guard(2015).unwrap_err().to_string();
    assert!(why.contains("blind years") && why.contains("2015"), "{why}");
}

/// The cells of the score by hand: four companies-years at T+1 of the cut 2017 with a band (0, 1, 2).
#[test]
fn the_score_tables_count_the_cells() {
    let q = [0.0, 1.0, 2.0];
    let obs: Vec<Obs> = [-1.0, 0.5, 1.5, 3.0]
        .iter()
        .map(|&x| Obs { ticker: "ACGL".into(), cut: 2017, h: 1, roe: Some((x, q)), growth: Some((x, q)), with_aoci: Some((x + 5.0, q)), last_roe: Some(x + 2.0), class_median: x - 2.0 })
        .collect();
    let text = score_tables(&obs, &DESIGN_LIMITS, true);
    assert!(text.contains("P1 ROE T+1, cuts 2016 to 2024 | 4 | 25.0 | 50.0 | 25.0 | 50.0 | FAIL"), "{text}");
    assert!(text.contains("P2 the same with all of AOCI in the equity (information only) | 4 | 0.0 | 0.0 | 100.0 | 0.0 | none"), "{text}");
    assert!(text.contains("P3 ROE T+3, cuts 2016 to 2022 | 0 |"), "{text}");
    // errors of the median: 2, 0.5, 0.5, 2 (mean 1.25); of the last ROE and of the class median: 2
    assert!(text.contains("C5 in P1 | 4 | 125.00 | 200.00 | 200.00 | pass"), "{text}");
    assert!(text.contains("property, T+1 (the cuts of P1), ROE | 4 |"), "{text}");
    let mut cell = Cell::default();
    cell.add(2.0, q);
    assert_eq!((cell.inside, cell.above), (1, 0), "the ends of the band are inside");
}
