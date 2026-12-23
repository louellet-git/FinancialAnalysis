//! Tests of the bank model on data made by hand (design `analysis/priors/bank_value_model_design_2026-12-22.md`, B2 to B5).
//! B1 (the form) is in `excess_return.rs`. No network. Only the ignored test of B2 reads a store.

use super::auto::*;
use super::auto_bank::*;
use super::auto_bank_cli::*;
use super::auto_cli::{screen_models, ScreenConfig};
use super::auto_utility::{universe_tickers, RoeYear, UtilityClass};
use super::excess_return::Excess;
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

fn utility_class() -> UtilityClass {
    UtilityClass { as_of: String::new(), companies: 38, roe_obs: 300, pairs: 300, median_roe: 0.10, payout_median: 0.5, payout_p10: 0.2, payout_p90: 0.9, net_p10: 0.2, net_p90: 0.9, phi: 0.5, phi_se: 0.08, sigma: 0.0, tau: 0.02 }
}

fn class(slope: f64, sigma_x: f64) -> BankClass {
    BankClass { base: utility_class(), slope, slope_banks: 38, halves: (2009, 2016, 2017, 2025), sigma_x, x_values: 300, x_mean: 0.0, x_year_mean: 0.0, x_t: 0.0, x_years: 17 }
}

/// Twelve fiscal years 2010 to 2021 of a made-up bank. Common equity 1000 at the end of 2010. Each year after: net income to
/// common = 10% of the equity of the year before, dividends to common 30% and buybacks 20% of it, other comprehensive income
/// 1% of the equity of the year before. So ROE = 10%, payout 0.5, x = 1%, and the equity grows by 6% a year.
fn steady_years() -> Vec<BankYear> {
    let mut equity: f64 = 1000.0;
    (2010..2022)
        .map(|year| {
            let income = (year > 2010).then_some(0.10 * equity);
            let oci = (year > 2010).then_some(0.01 * equity);
            if year > 2010 {
                equity *= 1.06;
            }
            BankYear {
                y: YearData {
                    end: format!("{year}-12-31"),
                    filed: format!("{}-02-15", year + 1),
                    revenue: Some(100.0),
                    net_income_common: income,
                    equity_common: Some(equity),
                    dividends: income.map(|n| 0.3 * n),
                    buybacks: income.map(|n| 0.2 * n),
                    ..Default::default()
                },
                net_interest_income: Some(30.0),
                total_assets: Some(1000.0),
                oci,
            }
        })
        .collect()
}

fn inputs_of(years: &[BankYear], c: Option<BankClass>) -> AutoInputs {
    let balance = BalanceData { end: "2022-03-31".into(), form: "10-Q".into(), shares: Some(100.0), equity_common: Some(2000.0), ..Default::default() };
    let pit = AutoInputs { ticker: "BNK".into(), template: "bank".into(), status: "PASS".into(), years: years.iter().map(|b| b.y.clone()).collect(), balance: Some(balance), ..Default::default() };
    AutoInputs { bank: Some(Box::new(Ok(BankData { inputs: pit.clone(), class: c }))), ..pit }
}

#[test]
fn the_three_rules_of_the_set() {
    let year = |nii: Option<f64>, assets: Option<f64>| BankYear { net_interest_income: nii, total_assets: assets, ..Default::default() };
    let ok = year(Some(50.0), Some(1000.0));
    assert!(set_rule("bank", Some(6021), Some(&ok)).is_ok());
    assert!(set_rule("bank", Some(6022), Some(&ok)).is_ok(), "exactly 5.0% is not above 5%");
    let why = |t: &str, sic: Option<u32>, y: &BankYear| set_rule(t, sic, Some(y)).unwrap_err();
    assert!(why("standard", Some(6021), &ok).contains("not bank"));
    assert!(why("bank", None, &ok).contains("no SIC code"));
    for sic in [6211, 6141, 6199, 3531, 6361] {
        assert!(why("bank", Some(sic), &ok).contains(&format!("SIC {sic}")));
    }
    assert!(why("bank", Some(6021), &year(Some(50.1), Some(1000.0))).contains("5.0% (limit 5%)"));
    assert!(why("bank", Some(6021), &year(None, Some(1000.0))).contains("not known"));
    assert!(why("bank", Some(6021), &year(Some(1.0), None)).contains("not known"));
    assert!(why("bank", Some(6021), &year(Some(1.0), Some(0.0))).contains("not known"));
}

/// The ROE, the payout, x and the change of B* of a fiscal year. 2011: ROE 100 / 1000 = 10%, payout (30 + 20) / 100 = 0.5,
/// x = 10 / 1000 = 1%, B* change = 100 + 10 - 30 - 20 = 60.
#[test]
fn a_bank_year_gives_the_roe_the_payout_x_and_the_change_of_b_star() {
    let rows = bank_rows(&steady_years());
    assert_eq!((rows[0].roe.roe, rows[0].x, rows[0].star), (None, None, None));
    near(rows[1].roe.roe.unwrap(), 0.10);
    near(rows[1].roe.payout.unwrap(), 0.5);
    near(rows[1].x.unwrap(), 0.01);
    near(rows[1].star.unwrap(), 60.0);
    near(rows[2].star.unwrap(), 63.6);
    // no other comprehensive income: no x and no B* (the term is not set to 0)
    let mut y = steady_years();
    y[1].oci = None;
    assert_eq!((bank_rows(&y)[1].x, bank_rows(&y)[1].star), (None, None));
    // a gap of two years: no x
    let mut y = steady_years();
    y.remove(1);
    assert_eq!(bank_rows(&y)[1].x, None);
}

/// Four banks, two years in each half. First-half means a, second-half means b = 0.06 + 0.5 (a - 0.10) + noise 0: slope 0.5.
#[test]
fn the_slope_of_the_two_halves() {
    let bank = |a: f64, b: f64| vec![(2014, a), (2015, a), (2016, b), (2017, b)];
    let set: Vec<_> = [0.06, 0.10, 0.14, 0.18].iter().map(|&a| bank(a, 0.06 + 0.5 * (a - 0.10))).collect();
    let (s, n, halves) = half_slope(&set);
    near(s, 0.5);
    assert_eq!((n, halves), (4, (2014, 2015, 2016, 2017)));
    // a negative slope is cut to 0, a slope above 1 to 1
    assert_eq!(half_slope(&[bank(0.05, 0.10), bank(0.15, 0.05)]).0, 0.0);
    assert_eq!(half_slope(&[bank(0.10, 0.05), bank(0.11, 0.15)]).0, 1.0);
    // no persistence to measure: one bank, or banks with the same first half
    assert_eq!(half_slope(&[bank(0.05, 0.10)]).0, 0.0);
    assert_eq!(half_slope(&[bank(0.10, 0.10), bank(0.10, 0.20)]).0, 0.0);
    // an odd number of years: the middle year is in the second half
    let odd: Vec<_> = [0.06, 0.14].iter().map(|&a| vec![(2014, a), (2015, a), (2016, a)]).collect();
    assert_eq!(half_slope(&odd).2, (2014, 2014, 2015, 2016));
    // a bank with no value in one half gives no point
    assert_eq!(half_slope(&[bank(0.06, 0.06), bank(0.14, 0.10), vec![(2014, 0.3)]]).1, 2);
}

/// 30 banks, 8 fiscal years 2011 to 2018. x of a company-year is m(year) + d with m = +1% in the even years and +3% in the
/// odd years and d = +-2% by the bank. The mean of x is 2%; the year means are 1% and 3%: mean 2%, standard deviation of the
/// 8 year means sqrt(8 x 0.0001 / 7), t = 0.02 / (sd / sqrt(8)) = 0.02 sqrt(7) / 0.01 = 5.29150262. The sum of the squares
/// of x around 2% is 240 x (0.0001 + 0.0004), so sigma_x = sqrt(0.12 / 239).
#[test]
fn the_class_numbers_of_x_are_the_values_of_a_known_set() {
    let set: Vec<(String, Vec<BankRow>)> = (0..30)
        .map(|c: usize| {
            let rows = (0..8)
                .map(|t: usize| {
                    let year = 2011 + t as i32;
                    let roe = RoeYear { end: format!("{year}-12-31"), filed: format!("{}-02-15", year + 1), year, roe: Some(0.08 + 0.001 * (c % 5) as f64 + 0.002 * (t % 3) as f64), payout: Some(0.5), net_payout: Some(0.5), equity: Some(1.0), shares: None };
                    let x = if year % 2 == 0 { 0.01 } else { 0.03 } + if c.is_multiple_of(2) { 0.02 } else { -0.02 };
                    BankRow { roe_real: roe.roe, roe, x: Some(x), star: None }
                })
                .collect();
            (format!("B{c:02}"), rows)
        })
        .collect();
    let c = bank_class(&set, None, None).unwrap();
    assert_eq!((c.x_values, c.x_years, c.base.pairs), (240, 8, 210));
    near(c.x_mean, 0.02);
    near(c.x_year_mean, 0.02);
    assert!((c.x_t - 2.0 * 7f64.sqrt()).abs() < 1e-9, "{}", c.x_t);
    near(c.sigma_x, (0.12f64 / 239.0).sqrt());
    assert!(c.x_mean_is_not_zero() && c.x_text().contains("MORE THAN 2 FROM 0"));
    // the cut: label years up to 2017 (7 years, 180 pairs); a filing after the date is not read
    assert_eq!(bank_class(&set, None, Some(2017)).unwrap().x_values, 210);
    assert_eq!(bank_class(&set, Some("2018-12-31"), None).unwrap().x_values, 210);
    // the poison: a later year does not change the numbers of the date
    let mut late = set.clone();
    for (_, rows) in late.iter_mut() {
        let mut y = rows[7].clone();
        y.roe.year = 2019;
        y.roe.end = "2019-12-31".into();
        y.roe.filed = "2020-02-15".into();
        y.x = Some(9.0);
        rows.push(y);
    }
    assert_eq!(bank_class(&late, Some("2019-06-30"), None).unwrap(), bank_class(&set, Some("2019-06-30"), None).unwrap());
}

/// The full fade with 3 years: B0 = 100, r0 = 14%, mu = 10%, phi = 0.5, pi = 0.5, k = 8%. The ROE of year 1 is 12%; the
/// straight line to k is 12%, 10%, 8%. B = 100, 106, 111.3. Spreads: 4 / 1.08 + 0.02 x 106 / 1.08^2 + 0 = 3.703703703704 +
/// 1.817558299040; the value is 105.521262002743.
#[test]
fn the_full_fade_is_the_hand_calculation() {
    let ex = Excess { b0: 100.0, r0: 0.14, mu: 0.10, phi: 0.5, sigma: 0.03, sigma_x: 0.05, payout: 0.5, payout_yield: None, k: 0.08, g_cap: 0.03, years: 3 };
    near(full_fade(&ex), 105.521262002743);
}

/// The weight of the own mean is the smaller of the weight of the window and the slope; the value is for each share of the
/// balance sheet; the company gets the class numbers of x.
#[test]
fn the_model_of_a_bank_takes_the_smaller_weight() {
    let years = steady_years();
    let rules = Rules::default();
    let of = |slope: f64| build_bank(&inputs_of(&years[2..], Some(class(slope, 0.05))), &market("2022-06-30", None), &rules).unwrap();
    let window = utility_class();
    let window = UtilityClass { sigma: 0.03, ..window };
    // sigma = 0 in the made-up class: the weight of the window is 1, so the slope is the weight
    assert_eq!(utility_class().own_weight(9), 1.0);
    assert!(window.own_weight(9) < 1.0);
    let m = of(0.25);
    let u = m.utility.as_ref().unwrap();
    near(u.weight, 0.25);
    near(u.ex.mu, 0.25 * 0.10 + 0.75 * 0.10);
    assert_eq!((u.ex.sigma_x, u.ex.b0, u.shares, m.summary.size.as_str()), (0.05, 2000.0, 100.0, "bank"));
    near(u.ex.k, 0.045 + 0.0441);
    near(u.ex.payout, 0.5);
    assert!(m.rows.iter().any(|r| r.input == "bank: mean of x") && m.warnings.iter().any(|w| w.contains("survivor bias")));
    assert_eq!(of(0.0).utility.unwrap().weight, 0.0);
    // a smaller weight of the window wins over the slope
    let mut c = class(1.0, 0.05);
    c.base = window.clone();
    let m = build_bank(&inputs_of(&years[2..], Some(c)), &market("2022-06-30", None), &rules).unwrap();
    near(m.utility.unwrap().weight, window.own_weight(9));
}

#[test]
fn a_company_outside_the_set_has_no_value_and_a_reason() {
    let years = steady_years();
    let rules = Rules { bank_model: true, ..Rules::default() };
    let mut out = inputs_of(&years, Some(class(0.3, 0.02)));
    out.bank = Some(Box::new(Err("SIC 6211: a broker".into())));
    let mkt = market("2022-06-30", Some(20.0));
    let build_it = |i: &AutoInputs| build(i, &super::auto::tests::table(), &[], &mkt, &rules, BuildOptions::default()).unwrap_err();
    let r = build_it(&out);
    assert!(matches!(&r, Refusal::BankSet(w) if w.contains("6211")) && r.to_string().contains("SIC 6211"), "{r:?}");
    // the key of the screen is the key of before the bank model, and before the bank step the refusal is the old one
    assert_eq!(r.key(), "template bank: no model");
    out.bank = None;
    assert_eq!(build_it(&out), Refusal::Template("bank".into()));
    // no class numbers, and a history that is too short
    let none = inputs_of(&years, None);
    assert!(matches!(build_it(&none), Refusal::NoPriors(_)));
    assert!(matches!(build_it(&inputs_of(&years[..2], Some(class(0.3, 0.02)))), Refusal::ShortHistory(_)));
    // the screen takes a bank: the row of the excess-return model
    let cfg = ScreenConfig { table: &super::auto::tests::table(), fade: &[], rules: rules.clone(), sims: 200, seed: 7, implied_rate: false };
    let mut c = class(0.3, 0.02);
    c.base.sigma = 0.03;
    let (rows, _) = screen_models(&[inputs_of(&years, Some(c))], &|_t: &str| mkt.clone(), &cfg, Some(1)).unwrap();
    let v = rows[0].outcome.as_ref().unwrap();
    assert_eq!((v.size.as_str(), rows[0].template.as_str()), ("bank", "bank"));
    assert!(v.p10 < v.p50 && v.p50 < v.p90);
}

/// B5: three times the closes of the stock (the stock and the price) give the same value.
#[test]
fn b5_three_times_the_closes_give_the_same_value() {
    let friday = mapcheck::dates::parse("2020-01-03").unwrap();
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
    let rules = Rules::default();
    let mut c = class(0.3, 0.02);
    c.base.sigma = 0.03;
    let inp = inputs_of(&steady_years(), Some(c));
    let value_of = |stock: &[(String, f64)]| {
        let beta = regression_beta(stock, &index, &as_of, 260, rules.beta_weight, "test").unwrap();
        let mut mkt = market("2022-06-30", Some(stock.last().unwrap().1));
        mkt.beta = Some(beta.clone());
        (beta.adjusted, build_bank(&inp, &mkt, &rules).unwrap().utility.unwrap().evaluate(500, 7).unwrap())
    };
    let ((b1, v1), (b3, v3)) = (value_of(&series(1.0, &own)), value_of(&series(3.0, &own)));
    assert!((b1 - b3).abs() < 1e-12 && b1 != 1.0, "{b1} {b3}");
    assert_eq!(v1, v3);
}

/// B3 and B4 on the steady bank, with no shocks (sigma = sigma_x = 0), slope 0 (mu = the class median 10%), cut 2016. The
/// base years are 2016 to 2018 (three later years exist). The ROE is 10% in each year, so the three forecasts have no error.
/// B*(T+1) / B(T) - 1 = x + (ROE - 0.3 ROE - 0.2 ROE) = 0.01 + 0.05 = 0.06; the model has x = 0: 0.05. So B* is above the
/// band [0.05, 0.05] and the equity as filed too. With r0 = 16% (the ROE of the base year changed) the forecasts differ:
/// see the next test.
#[test]
fn b3_and_b4_on_a_steady_bank() {
    let years = steady_years();
    let rules = Rules::default();
    let o = origins(&years, 2016, &rules);
    assert_eq!(o.iter().map(|o| o.year).collect::<Vec<_>>(), vec![2016, 2017, 2018]);
    near(o[0].r0, 0.10);
    near(o[0].star[0].unwrap(), 0.06);
    near(o[0].star[2].unwrap(), 1.06f64.powi(3) - 1.0);
    near(o[0].equity[1].unwrap(), 1.06f64.powi(2) - 1.0);
    let s = company_scores(&years, &class(0.0, 0.0), 2016, 10, 7, &rules, None);
    assert_eq!(s.n, [3, 3, 3]);
    for h in 0..3 {
        for f in 0..3 {
            near(s.mae(f, h), 0.0);
        }
        assert_eq!((s.cells[1][h].n, s.cells[1][h].above), (3, 3), "B* above the band of x = 0");
        assert_eq!((s.cells[2][h].n, s.cells[2][h].above), (3, 3));
    }
}

/// The errors of B4 by hand. The ROE of 2016 is 16% (the other years 10%), base year 2016 only (cut 2016, the years end at
/// 2019). Class median 8%, slope 0, so mu = 8%; phi = 0.5: the median of the model is 12%, 10%, 9%. The real ROE is 10%.
/// Errors of the model 2, 0, 1 points; of the last ROE 6 points; of the class median 2 points. B4 at this cut: the model
/// (mean 1 point) is below both rules (6 and 2 points).
#[test]
fn b4_the_errors_are_the_hand_calculation() {
    let mut years = steady_years();
    years.truncate(10);
    let before = years[5].y.equity_common.unwrap();
    years[6].y.net_income_common = Some(0.16 * before);
    let mut c = class(0.0, 0.0);
    c.base.median_roe = 0.08;
    let s = company_scores(&years, &c, 2016, 10, 7, &Rules::default(), None);
    assert_eq!(s.n, [1, 1, 1]);
    for (h, model) in [0.02, 0.0, 0.01].into_iter().enumerate() {
        near(s.mae(0, h), model);
        near(s.mae(1, h), 0.06);
        near(s.mae(2, h), 0.02);
    }
    near(s.mae_all(0), 0.01);
    assert!(s.b4());
    // the model above one of the two rules is not a pass: B4 needs both
    let mut worse = s.clone();
    worse.abs[2] = [0.0; 3];
    assert!(!worse.b4());
    // a year after the base year does not change the forecasts of the base year, and a base year reads no later year
    let mut poison = years.clone();
    poison[9].y.net_income_common = Some(0.39 * poison[8].y.equity_common.unwrap());
    let p = company_scores(&poison, &c, 2016, 10, 7, &Rules::default(), None);
    assert_eq!((p.abs[1][0], p.abs[1][1]), (s.abs[1][0], s.abs[1][1]));
}

// ---------------------------------------------------------------------------------------------
// A store made by hand: company facts and SIC files
// ---------------------------------------------------------------------------------------------

struct Store(PathBuf);

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The options of one made-up company.
#[derive(Clone, Copy)]
struct Shape {
    sic: u32,
    nii_share: Option<f64>,
    deposits_share: f64,
}

const BANK: Shape = Shape { sic: 6022, nii_share: Some(0.03), deposits_share: 0.7 };

fn fact(year: i32, value: f64, flow: bool, filed: &str) -> Value {
    let mut f = json!({"end": format!("{year}-12-31"), "val": value, "accn": format!("0000000000-{filed}"), "fy": year, "fp": "FY", "form": "10-K", "filed": filed});
    if flow {
        f["start"] = json!(format!("{year}-01-01"));
    }
    f
}

/// The company facts of the fiscal years 2009 to 2019 of company number `n`, each year filed on 15 February of the next.
fn facts(n: usize, shape: Shape) -> Value {
    let mut tags: std::collections::BTreeMap<&str, Vec<Value>> = Default::default();
    let mut equity = 1000e6;
    for year in 2009..2020 {
        let filed = format!("{}-02-15", year + 1);
        let roe = 0.07 + 0.004 * (n % 9) as f64 + 0.005 * ((n + 3 * year as usize) % 4) as f64;
        let income = roe * equity;
        let oci = 0.01 * equity * (((n + year as usize) % 3) as f64 - 1.0);
        equity += 0.5 * income + oci;
        let assets = 10.0 * equity;
        let mut put = |tag: &'static str, value: f64, flow: bool| tags.entry(tag).or_default().push(fact(year, value, flow, &filed));
        put("Assets", assets, false);
        put("Deposits", shape.deposits_share * assets, false);
        put("StockholdersEquity", equity + 100e6, false);
        put("PreferredStockValue", 100e6, false);
        put("CashAndCashEquivalentsAtCarryingValue", 0.1 * assets, false);
        put("NetIncomeLoss", income + 5e6, true);
        put("NetIncomeLossAvailableToCommonStockholdersBasic", income, true);
        put("ComprehensiveIncomeNetOfTax", income + 5e6 + oci, true);
        if let Some(s) = shape.nii_share {
            put("InterestIncomeExpenseNet", s * assets, true);
        }
        put("NoninterestIncome", 0.01 * assets, true);
        put("PaymentsOfDividends", 0.3 * income + 5e6, true);
        put("DividendsPreferredStockCash", 5e6, true);
        put("PaymentsForRepurchaseOfCommonStock", 0.2 * income, true);
        put("WeightedAverageNumberOfDilutedSharesOutstanding", 100e6, true);
    }
    let gaap: serde_json::Map<String, Value> = tags
        .into_iter()
        .map(|(t, v)| {
            let unit = if t.starts_with("WeightedAverage") { "shares" } else { "USD" };
            (t.to_string(), json!({ "units": { unit: v } }))
        })
        .collect();
    json!({"cik": n, "entityName": format!("Company {n}"), "facts": {"us-gaap": gaap}})
}

fn write_company(dir: &Path, ticker: &str, sic: u32, facts: &Value) {
    let d = dir.join(ticker);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("company_facts.json"), facts.to_string()).unwrap();
    std::fs::write(d.join("sec_8k_earnings.json"), json!({"sic": sic, "sic_description": "test"}).to_string()).unwrap();
}

const BANKS: usize = 30;

/// 30 banks of the set and four companies outside it, under tickers of the two universe lists. Returns the store, the
/// tickers of the set and the others.
fn store(name: &str) -> (Store, Vec<String>, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("fa-bank-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tickers = universe_tickers();
    let (set, rest) = tickers.split_at(BANKS);
    for (n, t) in set.iter().enumerate() {
        write_company(&dir, t, BANK.sic, &facts(n, BANK));
    }
    let others = [Shape { sic: 6211, ..BANK }, Shape { nii_share: Some(0.06), ..BANK }, Shape { nii_share: None, ..BANK }, Shape { deposits_share: 0.0, ..BANK }];
    for (n, (t, shape)) in rest.iter().zip(others).enumerate() {
        write_company(&dir, t, shape.sic, &facts(BANKS + n, shape));
    }
    (Store(dir), set.to_vec(), rest[..4].to_vec())
}

/// The inputs of `ticker` with the bank step on the date.
fn attached(dir: &Path, ticker: &str, template: &str, as_of: &str) -> AutoInputs {
    let mut i = vec![AutoInputs { ticker: ticker.into(), template: template.into(), status: "PASS".into(), ..Default::default() }];
    attach_bank(&mut i, dir, mapcheck::dates::parse(as_of).unwrap(), None);
    i.remove(0)
}

fn value_of(dir: &Path, ticker: &str, as_of: &str) -> (Excess, f64) {
    let i = attached(dir, ticker, "bank", as_of);
    let m = build_bank(&i, &market(as_of, None), &Rules::default()).unwrap();
    let u = m.utility.unwrap();
    (u.ex, u.at_means().unwrap().value / u.shares)
}

/// B2 on a store made by hand: the step gives the class of the 30 banks, and the four others get their reason.
#[test]
fn b2_the_set_of_a_made_up_store() {
    let (s, set, others) = store("set");
    let i = attached(&s.0, &set[0], "bank", "2020-06-30");
    let data = i.bank.unwrap().unwrap();
    let c = data.class.unwrap();
    assert_eq!((c.base.companies, c.base.pairs), (30, 30 * 9));
    assert_eq!((data.inputs.years.len(), data.inputs.template.as_str()), (10, "bank"));
    // dividends to common: the tag of all classes less the preferred dividends; the common equity without preferred stock
    let last = data.inputs.years.last().unwrap();
    near(last.dividends.unwrap() / last.net_income_common.unwrap(), 0.3);
    let reason = |t: &str| attached(&s.0, t, "bank", "2020-06-30").bank.unwrap().unwrap_err();
    assert!(reason(&others[0]).contains("SIC 6211"));
    assert!(reason(&others[1]).contains("6.0% (limit 5%)"));
    assert!(reason(&others[2]).contains("not known"));
    assert!(reason(&others[3]).contains("not bank"));
    // no bank in the inputs: the step does nothing
    assert!(attached(&s.0, &set[0], "standard", "2020-06-30").bank.is_none());
}

/// No look-ahead: a fact that was filed after the date changes nothing; the same fact filed on the date changes the value. Two
/// facts: the equity of the own balance sheet, and the net income of another bank of the class.
#[test]
fn a_fact_filed_after_the_date_changes_nothing_and_on_the_date_changes_the_value() {
    let (s, set, _) = store("pit");
    let date = "2019-06-30";
    let base = value_of(&s.0, &set[0], date);
    let add = |n: usize, tag: &str, value: f64, flow: bool, filed: &str| {
        let mut f = facts(n, BANK);
        f["facts"]["us-gaap"][tag]["units"]["USD"].as_array_mut().unwrap().push(fact(2018, value, flow, filed));
        write_company(&s.0, &set[n], BANK.sic, &f);
    };
    for (n, tag, value, flow) in [(0, "StockholdersEquity", 5000e6, false), (1, "NetIncomeLossAvailableToCommonStockholdersBasic", 500e6, true)] {
        add(n, tag, value, flow, "2019-07-01");
        assert_eq!(value_of(&s.0, &set[0], date), base, "{tag} filed after the date");
        add(n, tag, value, flow, date);
        let on = value_of(&s.0, &set[0], date);
        assert!(on.0 != base.0 && (on.1 - base.1).abs() > 1e-6, "{tag} filed on the date: {on:?} vs {base:?}");
        write_company(&s.0, &set[n], BANK.sic, &facts(n, BANK));
    }
}

/// The pit report on a store made by hand: the counts mode prints no score; the full report has the two cuts, the pooled
/// table, and the B3 and B4 rows. A blind cut is refused.
#[test]
fn the_pit_report_runs_on_a_made_up_store() {
    let (s, _, _) = store("report");
    let rules = Rules::default();
    let counts = pit_report(&s.0, &[2016], 50, 7, &rules, true).unwrap();
    assert!(counts.contains("30 banks in the set") && counts.contains("Base years (label year: companies): 2016: 30; total 30"), "{counts}");
    assert!(!counts.contains("B3 |") && !counts.contains("B4 |") && !counts.contains("Class numbers"), "{counts}");
    assert!(counts.contains("SIC 6021 or 6022 and not in the set at the cut: "), "{counts}");
    let full = pit_report(&s.0, &CUTS.map(|c| c - 1), 50, 7, &rules, false).unwrap();
    for text in ["=== CUT 2016 ===", "=== CUT 2019 ===", "ALL CUTS POOLED", "B3 | (b) B*", "B4 | | mean 1 to 3", "B4 (at BOTH cuts)", "class mean of x", "slope of the mean ROE"] {
        assert!(full.contains(text), "{text}: {full}");
    }
    let blind = pit_report(&s.0, &[2013], 50, 7, &rules, false).unwrap_err().to_string();
    assert!(blind.contains("blind years"), "{blind}");
}

#[test]
fn comprehensive_income_is_the_parent_tag_else_the_total_less_the_noncontrolling_income() {
    let registry = Registry::embedded().unwrap();
    let get = |tags: &[(&str, f64)]| {
        let gaap: serde_json::Map<String, Value> = tags.iter().map(|(t, v)| (t.to_string(), json!({"units": {"USD": [fact(2019, *v, true, "2020-02-15")]}}))).collect();
        let f: mapcheck::facts::CompanyFacts = serde_json::from_value(json!({"cik": 1, "entityName": "x", "facts": {"us-gaap": gaap}})).unwrap();
        let p = mapcheck::mapper::resolve_period_with(&registry, &f, "2019-12-31", mapcheck::facts::Forms::Annual, None);
        let y = BankYear::from_period(&registry, &p, &super::share_basis::Basis { splits: &[], ticker: "X", to: "" });
        (p.get(&registry, "comprehensive_income"), y.oci, y.y.dividends)
    };
    let (ni, incl, nci) = (("NetIncomeLoss", 100.0), ("ComprehensiveIncomeNetOfTaxIncludingPortionAttributableToNoncontrollingInterest", 130.0), ("NetIncomeLossAttributableToNoncontrollingInterest", 10.0));
    assert_eq!(get(&[ni, ("ComprehensiveIncomeNetOfTax", 90.0), incl, nci]).0, Some(90.0));
    assert_eq!(get(&[ni, ("ComprehensiveIncomeNetOfTax", 90.0)]).1, Some(-10.0));
    assert_eq!(get(&[ni, incl, nci]).0, Some(120.0));
    assert_eq!(get(&[ni, incl]).0, Some(130.0));
    assert_eq!(get(&[ni, nci]).0, None);
    // dividends to common: the tag of all classes less the preferred dividends; a tag of common dividends as it is
    let preferred = ("DividendsPreferredStockCash", 7.0);
    assert_eq!(get(&[ni, ("PaymentsOfDividends", 40.0), preferred]).2, Some(33.0));
    assert_eq!(get(&[ni, ("PaymentsOfDividendsCommonStock", 40.0), preferred]).2, Some(40.0));
    assert_eq!(get(&[ni, ("DividendsCommonStockCash", 40.0), preferred]).2, Some(40.0));
}

/// B2 on a real store: the set is the 35 deposit banks and the 3 custody banks of the study, and no other ticker of the two
/// lists. It prints no value and no score. Run: `FA_STORE=<cache> FA_AS_OF=2026-12-22 cargo test --release b2_the_set_of_the_store -- --ignored`.
#[test]
#[ignore = "reads a store: set FA_STORE"]
fn b2_the_set_of_the_store() {
    let dir = PathBuf::from(std::env::var("FA_STORE").expect("FA_STORE"));
    let as_of = std::env::var("FA_AS_OF").unwrap_or_else(|_| "2026-12-22".into());
    let mut inputs: Vec<AutoInputs> = universe_tickers().into_iter().map(|ticker| AutoInputs { ticker, template: "bank".into(), ..Default::default() }).collect();
    attach_bank(&mut inputs, &dir, mapcheck::dates::parse(&as_of).unwrap(), None);
    let got: std::collections::BTreeSet<&str> = inputs.iter().filter(|i| matches!(i.bank.as_deref(), Some(Ok(_)))).map(|i| i.ticker.as_str()).collect();
    let deposit = "BAC C JPM PNC TFC USB WFC BOKF BPOP CBC CBSH CFG CFR COLB EWBC FCNCA FHN FITB FNB GBCI HBAN HOMB KEY MTB ONB PB PNFP RF SSB UBSI UMBF VLY WAL WTFC ZION";
    let want: std::collections::BTreeSet<&str> = deposit.split_whitespace().chain(["BNY", "STT", "NTRS"]).collect();
    assert_eq!(want.len(), 38);
    assert_eq!(got, want, "not in the set: {:?}; extra: {:?}", want.difference(&got).collect::<Vec<_>>(), got.difference(&want).collect::<Vec<_>>());
}

/// The estimates leave out a ROE outside -50% to +60%; the real value of the test keeps it (amendment 1 of the design). ROE by hand:
/// -45 / 100 = -45% (in both); 130 / 100 = 130% (real only).
#[test]
fn the_real_roe_of_the_test_has_no_limits() {
    let y = |end: &str, ni: f64| BankYear { y: YearData { end: end.into(), filed: end.into(), net_income_common: Some(ni), equity_common: Some(100.0), ..Default::default() }, ..Default::default() };
    let rows = bank_rows(&[y("2020-12-31", 10.0), y("2021-12-31", -45.0), y("2022-12-31", 130.0)]);
    assert_eq!((rows[1].roe.roe, rows[1].roe_real), (Some(-0.45), Some(-0.45)));
    assert_eq!((rows[2].roe.roe, rows[2].roe_real), (None, Some(1.3)));
}

/// `bank_model=0` gives the refusal of an engine with no bank model, also for a member of the set.
#[test]
fn with_the_rule_off_a_member_of_the_set_has_no_model() {
    let mut i = AutoInputs { ticker: "T".into(), template: "bank".into(), ..Default::default() };
    i.bank = Some(Box::new(Err("a reason".into())));
    let get = |on: bool| build(&i, &super::auto::tests::table(), &[], &Market::default(), &Rules { bank_model: on, ..Rules::default() }, BuildOptions { valuation: true, ..BuildOptions::default() }).unwrap_err();
    assert_eq!(get(false), Refusal::Template("bank".into()));
    assert_eq!(get(true), Refusal::BankSet("a reason".into()));
    assert!(!Rules::default().bank_model, "the model failed B3 and B4: a person must ask for it");
    assert!(get(false).to_string().contains("--rules bank_model=1"));
}

/// The information rows leave out one outcome: the ROE of 2023, and each cumulative growth that contains 2023. Base year 2021.
#[test]
fn an_outcome_that_is_left_out_leaves_the_other_horizons() {
    let y = |end: &str| BankYear { y: YearData { end: end.into(), filed: end.into(), net_income_common: Some(10.0), equity_common: Some(100.0), dividends: Some(4.0), ..Default::default() }, oci: Some(1.0), ..Default::default() };
    let years: Vec<BankYear> = (2018..=2024).map(|n| y(&format!("{n}-12-31"))).collect();
    let mut o = origins(&years, 2021, &Rules::default()).remove(0);
    assert_eq!(o.year, 2021);
    o.without(2023);
    assert_eq!((o.roe[0].is_some(), o.roe[1], o.roe[2].is_some()), (true, None, true));
    assert_eq!((o.star[0], o.star[1], o.star[2]), (Some(0.07), None, None));
}
