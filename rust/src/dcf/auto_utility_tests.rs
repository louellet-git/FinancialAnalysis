//! Tests of the utility evaluator on data made by hand (fixed answers). No network and no cache. The excess-return form has
//! its own tests in `excess_return.rs` (U1).

use super::auto::*;
use super::auto_cli::{screen_models, ScreenConfig};
use super::auto_implied::{point, point_at_premium, ImpliedConfig};
use super::auto_utility::*;
use super::excess_return::Excess;
use super::nprandom::Pcg64;

const FY: [&str; 6] = ["2019-12-31", "2020-12-31", "2021-12-31", "2022-12-31", "2023-12-31", "2024-12-31"];

fn class() -> UtilityClass {
    UtilityClass { as_of: String::new(), companies: 34, roe_obs: 300, pairs: 300, median_roe: 0.10, payout_median: 0.5, payout_p10: 0.3, payout_p90: 0.9, net_p10: 0.3, net_p90: 0.9, phi: 0.2, phi_se: 0.09, sigma: 0.058, tau: 0.0 }
}

fn market(zero10: f64, beta: Option<f64>, price: Option<f64>) -> Market {
    Market {
        as_of: "2026-11-20".into(),
        curve: Some(CurveNumbers { date: "2026-11-20".into(), beta0: 0.0, beta1: 0.0, beta2: 0.0, beta3: 0.0, tau1: 1.0, tau2: 1.0, zero10 }),
        price,
        price_source: "test".into(),
        beta: beta.map(|b| BetaFit { raw: b, adjusted: b, weeks: 260, first: String::new(), last: String::new(), market: "test".into() }),
    }
}

/// Six fiscal years of a made-up utility. The ROE of each year after the first is exactly 10% (net income to common = 10% of the
/// equity of the year before); the payout (dividends + buybacks) is exactly 0.5 of net income; the share issues are 0.1 of it, so the net payout is 0.4 and is not used.
fn utility_inputs() -> AutoInputs {
    let mut equity = 1000e6;
    let mut years = Vec::new();
    for (i, end) in FY.iter().enumerate() {
        let ni = 0.10 * equity;
        if i > 0 {
            equity *= 1.05;
        }
        years.push(YearData {
            end: (*end).into(),
            filed: String::new(),
            revenue: Some(1e9),
            net_income_common: Some(ni),
            equity_common: Some(equity),
            dividends: Some(0.5 * ni),
            buybacks: Some(0.0),
            stock_issuance: Some(0.1 * ni),
            ..Default::default()
        });
    }
    // the 10-K of a fiscal year is filed in the next calendar year: 2019 -> 2020-02-15, ..., 2024 -> 2025-02-15
    for y in years.iter_mut() {
        let next = y.end[..4].parse::<i32>().unwrap() + 1;
        y.filed = format!("{next}-02-15");
    }
    let balance = BalanceData { end: "2025-03-31".into(), form: "10-Q".into(), shares: Some(100e6), equity_common: Some(1500e6), ..Default::default() };
    AutoInputs { ticker: "UTIL".into(), name: "Made-up utility".into(), template: "utility".into(), status: "PASS".into(), years, balance: Some(balance), utility_class: Some(class()), ..Default::default() }
}

#[test]
fn the_roe_and_the_payout_of_a_year_follow_the_definitions() {
    let y = |end: &str, ni: f64, eq: f64| YearData { end: end.into(), filed: "2025-01-01".into(), net_income_common: Some(ni), equity_common: Some(eq), dividends: Some(60.0), buybacks: Some(10.0), stock_issuance: Some(20.0), ..Default::default() };
    let rows = roe_years(&[y("2020-12-31", 90.0, 1000.0), y("2021-12-31", 120.0, 1050.0), y("2023-12-31", 100.0, 1000.0), y("2024-12-31", 500.0, 1100.0), y("2025-12-31", -50.0, 1000.0)]);
    // no year before: no ROE; the payout is (60 + 10) / 90 (gross); net of the issues 50 / 90
    assert_eq!(rows[0].roe, None);
    assert!((rows[0].payout.unwrap() - 70.0 / 90.0).abs() < 1e-12 && (rows[0].net_payout.unwrap() - 50.0 / 90.0).abs() < 1e-12);
    // 120 / 1000 = 12%; the payout (60 + 10) / 120 and the payout net of share issues (60 + 10 - 20) / 120
    assert!((rows[1].roe.unwrap() - 0.12).abs() < 1e-12);
    assert!((rows[1].payout.unwrap() - 70.0 / 120.0).abs() < 1e-12);
    assert!((rows[1].net_payout.unwrap() - 50.0 / 120.0).abs() < 1e-12);
    // a gap of two years (2021-12-31 to 2023-12-31): no ROE
    assert_eq!(rows[2].roe, None);
    // 500 / 1000 = 50% is outside the limit of 40%: no ROE
    assert_eq!(rows[3].roe, None);
    // a loss: the ROE is -50 / 1100 (the equity of the year before), and there is no payout (net income not above 0)
    assert!((rows[4].roe.unwrap() + 50.0 / 1100.0).abs() < 1e-12);
    assert_eq!(rows[4].payout, None);
    // the label year is the calendar year of the middle of the fiscal year
    assert_eq!(rows[1].year, 2021);
    assert_eq!(roe_years(&[YearData { end: "2021-03-31".into(), ..Default::default() }])[0].year, 2020);
}

#[test]
fn a_fiscal_year_whose_end_is_not_a_date_gives_no_roe_and_no_payout() {
    let year = |end: &str| YearData { end: end.into(), net_income_common: Some(120.0), dividends: Some(70.0), equity_common: Some(1000.0), ..Default::default() };
    let good = roe_years(&[year("2020-12-31"), year("2021-12-31")]);
    assert!(good[1].roe.is_some() && good[1].payout.is_some());
    let bad = roe_years(&[year("2020-12-31"), year("2021-13-31")]);
    assert_eq!((bad[1].year, bad[1].roe, bad[1].payout, bad[1].net_payout), (0, None, None, None));
    assert_eq!(bad.len(), 2); // one row for each year stays
}

/// 30 companies, nine ROE values each: the value is 0.06 + 0.02 m with m = (c + 2 t) mod 5, so each of the five values is in 54 of 270 company-years: the median
/// is 10% exactly. The payout of the company-year number i of 300 is i / 299: a straight line, so P10 = 0.1, P50 = 0.5 and P90 = 0.9 exactly (the
/// percentile has the index (n - 1) q).
#[test]
fn the_class_median_and_the_payout_percentiles_are_the_values_of_a_known_set() {
    let mut set = Vec::new();
    let mut i = 0usize;
    for c in 0..30 {
        let mut years = Vec::new();
        for t in 0..10 {
            let roe = (t > 0).then(|| 0.06 + 0.02 * ((c + 2 * t) % 5) as f64);
            years.push(RoeYear { end: format!("{}-12-31", 2010 + t), filed: format!("{}-02-15", 2011 + t), year: 2010 + t, roe, payout: Some(i as f64 / 299.0), net_payout: Some(i as f64 / 299.0 + 0.1), equity: Some(1.0), shares: None });
            i += 1;
        }
        set.push((format!("U{c:02}"), years));
    }
    let cl = class_numbers(&set, None, None, None).unwrap();
    assert_eq!((cl.companies, cl.roe_obs, cl.pairs), (30, 270, 240));
    assert!((cl.median_roe - 0.10).abs() < 1e-12, "{}", cl.median_roe);
    assert!((cl.payout_p10 - 0.1).abs() < 1e-12 && (cl.payout_median - 0.5).abs() < 1e-12 && (cl.payout_p90 - 0.9).abs() < 1e-12, "{cl:?}");
    assert!((cl.net_p10 - 0.2).abs() < 1e-12 && (cl.net_p90 - 1.0).abs() < 1e-12);
    // the filters. Label years up to 2017: 6 pairs for each company, 180 pairs (the least cell is 150). From 2017: 2 pairs, 60.
    assert_eq!(class_numbers(&set, None, None, Some(2017)).unwrap().pairs, 180);
    assert!(class_numbers(&set, None, Some(2017), None).is_none());
    // a filing after the date is out: the 10-K of the year 2016 is filed 2017-02-15 (5 pairs, 150); the 10-K of 2013 is filed 2014-02-15 (2 pairs, 60)
    assert_eq!(class_numbers(&set, Some("2017-12-31"), None, None).unwrap().pairs, 150);
    assert!(class_numbers(&set, Some("2014-12-31"), None, None).is_none());
}

/// A panel from the process of the design: mu_c = 10% + a company shift (sd 0.7 points), phi 0.2, sigma 5.8 points; 80 companies of 12 years
/// from a fixed seed. The estimates come back near the numbers of the process (the least-squares estimate with 880 pairs has a standard
/// error near 0.04 for phi, and 0.15 points for sigma): the tolerances are three standard errors.
#[test]
fn the_class_numbers_recover_the_process_that_made_the_data() {
    let mut rng = Pcg64::new(11);
    let mut set = Vec::new();
    for c in 0..80 {
        let mu = 0.10 + rng.normal(0.0, 0.007);
        let mut r = mu;
        let mut years = Vec::new();
        for t in 0..12 {
            r = mu + 0.2 * (r - mu) + rng.normal(0.0, 0.058);
            years.push(RoeYear { end: format!("{}-12-31", 2010 + t), filed: format!("{}-02-15", 2011 + t), year: 2010 + t, roe: (t > 0).then_some(r), payout: Some(0.6), net_payout: Some(0.6), equity: Some(1.0), shares: None });
        }
        set.push((format!("U{c:02}"), years));
    }
    let cl = class_numbers(&set, None, None, None).unwrap();
    assert_eq!(cl.pairs, 80 * 10);
    assert!((cl.phi - 0.2).abs() < 0.12, "phi {}", cl.phi);
    assert!((cl.sigma - 0.058).abs() < 0.005, "sigma {}", cl.sigma);
    assert!((cl.median_roe - 0.10).abs() < 0.01, "median {}", cl.median_roe);
    assert!(cl.tau < 0.03, "tau {}", cl.tau);
}

/// The weight of the own mean: tau = 0.7 points, sigma = 5.8 points, phi = 0.2. With n values the variance of the mean of an AR(1) in
/// steady state is sigma^2 mvf / n-terms: mvf(0.2, 11) = 0.136664945 (exact fractions), w = 0.000049 / (0.000049 + 0.003364 x 0.136664945) =
/// 0.096316224; mvf(0.2, 4) = 0.35, w = 0.039954338. No value: 0.
#[test]
fn the_weight_of_the_own_mean_is_the_closed_form() {
    let c = UtilityClass { tau: 0.007, ..class() };
    assert!((c.own_weight(11) - 0.0963162238486605).abs() < 1e-12, "{}", c.own_weight(11));
    assert!((c.own_weight(4) - 0.03995433789954338).abs() < 1e-12);
    assert_eq!(c.own_weight(0), 0.0);
    assert_eq!(class().own_weight(11), 0.0, "no spread of the company means: the class mean");
}

/// Six ROE values with a mean of 12%, a class median of 10.1% and tau 0.7 points: w(6) = 0.0566992257 (exact fractions), so
/// mu = 0.101 + w x 0.019 = 0.1020772853. The payout is the median of the last five years (0.5, 0.6, 0.7, 0.8, 1.2 give 0.7), cut to the class
/// P10 0.48 and P90 1.04.
#[test]
fn the_own_numbers_are_the_shrunk_mean_and_the_cut_median_payout() {
    let c = UtilityClass { tau: 0.007, median_roe: 0.101, payout_p10: 0.48, payout_p90: 1.04, ..class() };
    let row = |roe: f64, payout: f64| RoeYear { end: String::new(), filed: String::new(), year: 0, roe: Some(roe), payout: Some(payout), net_payout: None, equity: None, shares: None };
    let series: Vec<RoeYear> = [(0.14, 0.2), (0.10, 0.5), (0.12, 0.6), (0.13, 0.7), (0.11, 0.8), (0.12, 1.2)].iter().map(|(r, p)| row(*r, *p)).collect();
    let f = own_fit(&series, &c);
    assert_eq!(f.roe_n, 6);
    assert!((f.roe_mean - 0.12).abs() < 1e-12);
    assert!((f.weight - 0.0566992256505754).abs() < 1e-12);
    assert!((f.mu - 0.10207728528736093).abs() < 1e-12);
    assert_eq!(f.r0, Some(0.12));
    assert!((f.payout - 0.7).abs() < 1e-12 && (f.payout_own.unwrap() - 0.7).abs() < 1e-12);
    // a payout above P90 and below P10 is cut; no payout value gives the class median
    let cut = |p: f64| own_fit(&(0..5).map(|_| row(0.1, p)).collect::<Vec<_>>(), &c).payout;
    assert!((cut(1.5) - 1.04).abs() < 1e-12 && (cut(0.1) - 0.48).abs() < 1e-12);
    let none = own_fit(&[RoeYear { payout: None, ..row(0.1, 0.0) }], &c);
    assert!((none.payout - 0.5).abs() < 1e-12 && none.payout_own.is_none());
}

/// The model of the made-up utility with a closed formula. ROE 10% in all years and `mu` = 10% (the class has no spread of company means:
/// w = 0), r(0) = 10%, so r(t) = 10% in all years. Payout 0.5, so B(t) = B(0) x^t with x = 1.05. Curve 4.5%, beta 0.5, ERP 4.41%:
/// k = 0.045 + 0.5 x 0.0441 = 6.705%. L = min(4.0%, 4.5%) = 4%; g = min(4%, 10% x 0.5) = 4%. B(0) = 1500M, 100M shares. Geometric sum
/// with q = x / (1 + k): V = B0 + (mu - k) B0 / (1 + k) (1 - q^10) / (1 - q) + B0 x^10 (mu - k) / (k - g) / (1 + k)^10.
#[test]
fn the_model_of_a_utility_is_the_closed_formula() {
    let m = build_utility(&utility_inputs(), &market(0.045, Some(0.5), None), &Rules::default()).unwrap();
    let u = m.utility.as_ref().unwrap();
    let (b0, mu, k, g, x) = (1500e6_f64, 0.10_f64, 0.06705_f64, 0.04_f64, 1.05_f64);
    assert!((u.ex.k - k).abs() < 1e-12 && (u.ex.b0 - b0).abs() < 1e-3 && (u.ex.mu - mu).abs() < 1e-12 && (u.ex.growth() - g).abs() < 1e-12, "{:?}", u.ex);
    assert!((u.ex.payout - 0.5).abs() < 1e-9 && (u.ex.r0 - 0.10).abs() < 1e-9);
    let q = x / (1.0 + k);
    let v = b0 + (mu - k) * b0 / (1.0 + k) * (1.0 - q.powi(10)) / (1.0 - q) + b0 * x.powi(10) * (mu - k) / (k - g) / (1.0 + k).powi(10);
    let got = u.at_means().unwrap().value;
    assert!((got / v - 1.0).abs() < 1e-9, "{got} vs {v}");
    assert!((u.shares - 100e6).abs() < 1.0);
    // the summary, the value for each share and the paths
    assert_eq!(m.summary.size, "utility");
    assert!(m.toml.is_empty());
    let value = u.evaluate(2000, 7).unwrap();
    assert!((value.at_means - v / 100e6).abs() < 1e-6 && (value.book - 15.0).abs() < 1e-9);
    assert!(value.p10 < value.p50 && value.p50 < value.p90);
    assert!(value.k_minus.as_ref().unwrap() > &value.at_means && value.k_plus.as_ref().unwrap() < &value.at_means);
}

#[test]
fn a_utility_with_no_class_no_equity_no_shares_a_short_history_or_a_small_spread_has_no_value() {
    let mkt = market(0.045, Some(0.5), None);
    let rules = Rules::default();
    let no_class = AutoInputs { utility_class: None, ..utility_inputs() };
    assert!(matches!(build_utility(&no_class, &mkt, &rules), Err(Refusal::NoPriors(_))));
    let mut no_equity = utility_inputs();
    no_equity.balance.as_mut().unwrap().equity_common = Some(-5.0);
    assert!(matches!(build_utility(&no_equity, &mkt, &rules), Err(Refusal::Missing(v)) if v[0].starts_with("equity")));
    let mut no_shares = utility_inputs();
    no_shares.balance.as_mut().unwrap().shares = None;
    assert!(matches!(build_utility(&no_shares, &mkt, &rules), Err(Refusal::Missing(v)) if v == vec!["shares_diluted".to_string()]));
    let mut short = utility_inputs();
    short.years.truncate(2);
    assert!(matches!(build_utility(&short, &mkt, &rules), Err(Refusal::ShortHistory(_))));
    // k = 4.0% and L = min(4.0%, 4.0%): k - g = 0
    assert!(matches!(build_utility(&utility_inputs(), &market(0.04, Some(0.0), None), &rules), Err(Refusal::Excess(_))));
    let mut usd = utility_inputs();
    usd.currency = "EUR".into();
    assert!(matches!(build_utility(&usd, &mkt, &rules), Err(Refusal::Currency(_))));
    // the dispatch of `build`: the template utility goes to this model, and an engine with the template standard does not
    let dispatched = build(&utility_inputs(), &super::auto::tests::table(), &[], &mkt, &rules, BuildOptions::default()).unwrap();
    assert!(dispatched.utility.is_some());
}

/// U5: the price is never an input. Three times the closes of the stock (the stock and the price): the same weekly returns, so the same
/// beta, so the same value. The price of the market data does not enter either.
#[test]
fn u5_three_times_the_closes_give_the_same_value() {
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
    let (one, three) = (series(1.0, &own), series(3.0, &own));
    let as_of = mapcheck::dates::format(friday + 7 * 299);
    let rules = Rules::default();
    let value_of = |stock: &[(String, f64)]| {
        let beta = regression_beta(stock, &index, &as_of, 260, rules.beta_weight, "test").unwrap();
        let mut mkt = market(0.045, None, Some(stock.last().unwrap().1));
        mkt.beta = Some(beta.clone());
        mkt.as_of = "2026-11-20".into();
        let m = build_utility(&utility_inputs(), &mkt, &rules).unwrap();
        (beta.adjusted, m.utility.unwrap().evaluate(500, 7).unwrap())
    };
    let (b1, v1) = value_of(&one);
    let (b3, v3) = value_of(&three);
    assert!((b1 - b3).abs() < 1e-12 && b1 != 1.0, "{b1} {b3}");
    assert_eq!(v1, v3);
    // a price of the market inputs three times as high, or none: the same value at the means
    let at = |price: Option<f64>| build_utility(&utility_inputs(), &market(0.045, Some(0.7), price), &rules).unwrap().utility.unwrap().at_means().unwrap().value;
    assert_eq!(at(Some(40.0)), at(Some(120.0)));
    assert_eq!(at(None), at(Some(40.0)));
}

/// Point in time: a company-year that was filed after the date changes neither the class numbers nor the value. (The poison test:
/// the later year is absurd.)
#[test]
fn a_fiscal_year_filed_after_the_date_changes_neither_the_class_numbers_nor_the_value() {
    let mut set = Vec::new();
    for c in 0..30 {
        let years: Vec<RoeYear> = (0..10)
            .map(|t| RoeYear { end: format!("{}-12-31", 2010 + t), filed: format!("{}-02-15", 2011 + t), year: 2010 + t, roe: (t > 0).then(|| 0.06 + 0.02 * ((c + 2 * t) % 5) as f64), payout: Some(0.5 + 0.01 * (c % 7) as f64), net_payout: Some(0.6), equity: Some(1.0), shares: None })
            .collect();
        set.push((format!("U{c:02}"), years));
    }
    let date = "2020-06-30";
    let before = class_numbers(&set, Some(date), None, None).unwrap();
    // the poison: an absurd fiscal year (ROE 39%, payout 9) of each company that was filed after the date
    let mut late_only = set.clone();
    for (_, years) in late_only.iter_mut() {
        years.push(RoeYear { end: "2020-12-31".into(), filed: "2021-02-15".into(), year: 2020, roe: Some(0.39), payout: Some(9.0), net_payout: Some(9.0), equity: Some(1.0), shares: None });
    }
    assert_eq!(class_numbers(&late_only, Some(date), None, None).unwrap(), before, "a year filed after the date is not in the class");
    assert_ne!(class_numbers(&late_only, None, None, None).unwrap(), before, "with no date the poison is in");

    // the value: a later year in the history of the company, filed after the model date
    let base = utility_inputs();
    let mut poison = utility_inputs();
    poison.years.push(YearData { end: "2025-12-31".into(), filed: "2026-02-15".into(), revenue: Some(1e9), net_income_common: Some(-255e6), equity_common: Some(1e6), dividends: Some(9e9), buybacks: Some(0.0), stock_issuance: Some(0.0), ..Default::default() });
    let mut mkt = market(0.045, Some(0.5), None);
    mkt.as_of = "2025-06-30".into();
    let a = build_utility(&base, &mkt, &Rules::default()).unwrap();
    let b = build_utility(&poison, &mkt, &Rules::default()).unwrap();
    assert_eq!(a.utility.as_ref().unwrap().ex, b.utility.as_ref().unwrap().ex);
    // with the date after the filing the poison is in
    mkt.as_of = "2026-11-20".into();
    let c = build_utility(&poison, &mkt, &Rules::default()).unwrap();
    assert_ne!(a.utility.as_ref().unwrap().ex.r0, c.utility.as_ref().unwrap().ex.r0);
}

/// The screen and the implied search take a utility: the row has the value of the excess-return model, the implied point is the value at the means,
/// and a premium so low that k - g is below 1 point is a value above any price (no value of the engine), not an error.
#[test]
fn the_screen_and_the_implied_search_take_a_utility() {
    let inp = utility_inputs();
    let mkt = market(0.045, Some(0.5), Some(25.0));
    let cfg = ScreenConfig { table: &super::auto::tests::table(), fade: &[], rules: Rules::default(), sims: 500, seed: 7, implied_rate: false };
    let (rows, _) = screen_models(std::slice::from_ref(&inp), &|_t: &str| mkt.clone(), &cfg, Some(1)).unwrap();
    let v = rows[0].outcome.as_ref().unwrap();
    assert_eq!((v.size.as_str(), rows[0].template.as_str()), ("utility", "utility"));
    assert!(v.p10 < v.p50 && v.p50 < v.p90 && v.p50 > 0.0);
    assert!((v.model_rate - 0.06705).abs() < 1e-12 && v.tv_share > 0.0 && v.tv_share < 1.0 && v.g_start.is_nan());
    assert!(v.share_below.is_some() && v.price == Some(25.0));
    let model = build_utility(&inp, &mkt, &Rules::default()).unwrap();
    let at_means = model.utility.as_ref().unwrap().at_means().unwrap().value / 100e6;
    let (p, sm) = point(&inp, &super::auto::tests::table(), &[], &mkt, &Rules::default()).unwrap();
    assert!((p.value - at_means).abs() < 1e-9 && (p.rate - 0.06705).abs() < 1e-12 && sm.size == "utility");
    let cfg_i = ImpliedConfig { table: &super::auto::tests::table(), fade: &[], rules: Rules::default(), cache: None };
    assert!(point_at_premium(&inp, &cfg_i, &mkt, -0.04).unwrap().is_none(), "k below g: no value, above any price");
    assert!(point_at_premium(&inp, &cfg_i, &mkt, 0.0441).unwrap().is_some());
    // the value at a premium goes down as the premium goes up
    let (lo, hi) = (point_at_premium(&inp, &cfg_i, &mkt, 0.03).unwrap().unwrap(), point_at_premium(&inp, &cfg_i, &mkt, 0.06).unwrap().unwrap());
    assert!(lo.value > hi.value);
    // the form is general: the same inputs by hand give the same value
    let ex = model.utility.unwrap().ex;
    assert_eq!(Excess { ..ex }.at_means().unwrap().value / 100e6, at_means);
}

#[test]
fn the_two_universe_lists_give_the_tickers_with_no_double() {
    let t = universe_tickers();
    assert!(t.len() > 900 && t.len() <= 1010, "{}", t.len());
    assert!(t.contains(&"DUK".to_string()) && t.contains(&"IBM".to_string()));
    let set: std::collections::HashSet<&String> = t.iter().collect();
    assert_eq!(set.len(), t.len());
}

/// U3 compares the book value for each share, not the total equity: a share issue that doubles the equity and the shares in the year after the
/// base year (2020) leaves the book value for each share at its +5%, which is inside the band of the model (ROE 10%, payout 0.5: +5% a year), and the total
/// equity at +110%, above P90. The class numbers of the made-up class are used (phi 0.2, sigma 5.8 points).
#[test]
fn the_equity_test_uses_the_book_value_for_each_share() {
    use super::auto_utility_cli::company_cells;
    let mut years = utility_inputs().years;
    for (i, y) in years.iter_mut().enumerate() {
        y.shares = Some(if i >= 2 { 200e6 } else { 100e6 });
        if i >= 2 {
            y.equity_common = y.equity_common.map(|e| e * 2.0);
        }
    }
    let (cells, _) = company_cells(&years, &class(), 2020, 2000, 7, &Rules::default());
    let c = cells.iter().find(|(year, _)| *year == 2020).expect("the base year 2020").1;
    // c[0]: ROE; c[1]: book value for each share; c[2]: total equity. Horizon T+1 is index 0.
    assert_eq!((c[1][0].n, c[1][0].inside), (1, 1), "{:?}", c[1][0]);
    assert_eq!((c[2][0].n, c[2][0].above), (1, 1), "{:?}", c[2][0]);
}
