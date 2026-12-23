//! Tests of the REIT model (design `analysis/priors/reit_value_model_design_2026-12-23.md`): T1 fixed answers, T2 the set,
//! T5 no use of a price, T6 poison and cut, the poison test of the simulation, and the score code on made-up data only.

use super::auto::*;
use super::auto_reit::*;
use super::auto_reit_cli::*;
use super::share_basis::Basis;
use mapcheck::registry::Registry;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

// ---------------------------------------------------------------------------------------------
// A made-up store
// ---------------------------------------------------------------------------------------------

struct Store(PathBuf);
impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const FIRST: i32 = 2009;
const LAST: i32 = 2025;
const COMPANIES: usize = 14;

/// The common growth of a year (a crash in 2020) and a small own part.
fn made_growth(n: usize, year: i32) -> f64 {
    let common = if year == 2020 { -0.20 } else { 0.03 + 0.01 * ((year % 3) as f64 - 1.0) };
    common + 0.004 * (((n * 7 + year as usize * 13) % 11) as f64 - 5.0)
}

/// How a company differs from a member of the set.
#[derive(Clone, Copy)]
struct Shape {
    /// Investment property / total assets.
    property: f64,
    /// Income tax / net income.
    tax: f64,
}
const REIT: Shape = Shape { property: 0.8, tax: 0.0 };

/// The facts of one made-up company. `f(y)` = (net income + depreciation) / 100 shares grows by `made_growth`; the dividend
/// is 70% of it. `change(year)` multiplies the income, the depreciation and the dividend of a year.
fn facts(n: usize, shape: Shape, change: &dyn Fn(i32) -> f64) -> Json {
    let mut tags: std::collections::BTreeMap<&str, (&str, Vec<Json>)> = Default::default();
    let mut f = 2.0 + 0.1 * n as f64;
    for year in FIRST..=LAST {
        if year > FIRST {
            f *= 1.0 + made_growth(n, year);
        }
        let (start, end, filed) = (format!("{year}-01-01"), format!("{year}-12-31"), format!("{}-02-20", year + 1));
        let mut add = |tag: &'static str, unit: &'static str, value: f64, flow: bool| {
            let mut fact = json!({"end": end, "val": value, "form": "10-K", "filed": filed, "fy": year, "fp": "FY", "accn": format!("a-{n}-{year}")});
            if flow {
                fact["start"] = json!(start);
            }
            tags.entry(tag).or_insert((unit, Vec::new())).1.push(fact);
        };
        let x = change(year);
        let ffo = f * 100.0 * x;
        let income = 0.6 * ffo;
        add("Revenues", "USD", 1000.0, true);
        add("NetIncomeLoss", "USD", income, true);
        add("NetCashProvidedByUsedInOperatingActivities", "USD", ffo, true);
        add("DepreciationDepletionAndAmortization", "USD", ffo - income, true);
        add("IncomeTaxExpenseBenefit", "USD", shape.tax * income, true);
        add("InterestExpense", "USD", 30.0, true);
        add("WeightedAverageNumberOfDilutedSharesOutstanding", "shares", 100.0, true);
        add("CommonStockDividendsPerShareDeclared", "USD/shares", 0.7 * f * x, true);
        add("Assets", "USD", 10_000.0, false);
        add("RealEstateInvestmentPropertyNet", "USD", shape.property * 10_000.0, false);
        add("StockholdersEquity", "USD", 4000.0, false);
        add("LongTermDebt", "USD", 4000.0, false);
        add("CashAndCashEquivalentsAtCarryingValue", "USD", 100.0, false);
    }
    let gaap: serde_json::Map<String, Json> = tags.into_iter().map(|(t, (unit, v))| (t.to_string(), json!({"units": {unit: v}}))).collect();
    json!({"cik": n, "entityName": format!("MADE {n}"), "facts": {"us-gaap": gaap}})
}

fn ticker(n: usize) -> String {
    format!("MADE{n:02}")
}

fn write_company(dir: &Path, t: &str, facts: &Json) {
    std::fs::create_dir_all(dir.join(t)).unwrap();
    std::fs::write(dir.join(t).join("company_facts.json"), facts.to_string()).unwrap();
}

/// `COMPANIES` members, and one company that pays tax and one with little property.
fn store(name: &str, change: &dyn Fn(usize, i32) -> f64) -> (Store, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("fa-reit-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut tickers = Vec::new();
    for n in 0..COMPANIES + 2 {
        let shape = match n - n.min(COMPANIES) {
            _ if n < COMPANIES => REIT,
            0 => Shape { tax: 0.5, ..REIT },
            _ => Shape { property: 0.1, ..REIT },
        };
        write_company(&dir, &ticker(n), &facts(n, shape, &|y| change(n, y)));
        tickers.push(ticker(n));
    }
    (Store(dir), tickers)
}

fn market(beta: f64, price: Option<f64>) -> Market {
    Market {
        as_of: "2026-06-30".into(),
        curve: Some(CurveNumbers { date: "2026-06-30".into(), beta0: 0.0, beta1: 0.0, beta2: 0.0, beta3: 0.0, tau1: 1.0, tau2: 1.0, zero10: 0.045 }),
        price,
        price_source: "test".into(),
        beta: Some(BetaFit { raw: beta, adjusted: beta, weeks: 260, first: String::new(), last: String::new(), market: "test".into() }),
    }
}

/// The class and the company of a date, from a made-up store.
fn model_of(dir: &Path, tickers: &[String], own: &str, date: &str, m: &Market) -> ReitModel {
    let registry = Registry::embedded().unwrap();
    let splits = Splits::default();
    let cands = load(dir, tickers);
    let set = members(&registry, &cands, dir, &splits, date);
    let slices: Vec<&[ReitYear]> = set.iter().map(|x| x.1.as_slice()).collect();
    let class = class_numbers(&slices, i32::MAX).unwrap();
    let c = cands.iter().find(|c| c.ticker == own).unwrap();
    build_form(&view(&registry, c, dir, &splits, date).unwrap().years, &class, m, &Rules::default()).unwrap()
}

// ---------------------------------------------------------------------------------------------
// T1: fixed answers
// ---------------------------------------------------------------------------------------------

/// f0 = 2, p = 0.5, k = 10%, gT = 2%, growth 10% and 5%: f = 2.2, 2.31. V = 1.1/1.1 + 1.155/1.21 + 1.155 x 1.02 / 0.08 / 1.21
/// = 1 + 0.954545454545 + 12.170454545455 = 14.125.
#[test]
fn t1_the_value_with_the_shocks_off_is_the_hand_calculation() {
    let v = Form { f0: 2.0, payout: 0.5, k: 0.10, g_terminal: 0.02 }.value(&[0.10, 0.05]).unwrap();
    near(v.value, 14.125);
    near(v.pv_terminal, 14.72625 / 1.21);
}

#[test]
fn t1_all_paid_and_no_growth_is_ffo_over_k() {
    near(Form { f0: 3.0, payout: 1.0, k: 0.08, g_terminal: 0.0 }.value(&[0.0; 10]).unwrap().value, 3.0 / 0.08);
    assert!(Form { f0: 3.0, payout: 1.0, k: 0.03, g_terminal: 0.025 }.value(&[0.0; 10]).unwrap_err().contains("below 1 point"));
    assert!(Form { f0: 0.0, payout: 1.0, k: 0.08, g_terminal: 0.0 }.value(&[0.0; 10]).is_err());
}

fn period(values: &[(&str, f64, &str)]) -> mapcheck::mapper::PeriodData {
    let registry = Registry::embedded().unwrap();
    let n = registry.variables.len();
    let mut p = mapcheck::mapper::PeriodData { end: "2024-12-31".into(), forms: mapcheck::facts::Forms::Annual, filed: Some("2025-02-20".into()), filed_of: vec![None; n], values: vec![None; n], sources: vec![None; n], raw_extras: Default::default(), form: None };
    for (name, value, source) in values {
        let i = registry.var(name);
        p.values[i] = Some(*value);
        p.sources[i] = Some(source.to_string());
    }
    p
}

const PLAIN: Basis<'static> = Basis { splits: &[], ticker: "", to: "" };

/// The lines of the 10-K replace `da_total`. The model keeps the company-facts value: FFO = 100 + 50, 10 shares.
#[test]
fn t1_the_depreciation_is_the_company_facts_value_when_the_10k_lines_replace_da_total() {
    let registry = Registry::embedded().unwrap();
    let base = [
        ("net_income_to_common", 100.0, "us-gaap/X"),
        ("da_total", 80.0, "10-K lines 0000000001-25-000001: us-gaap/Depreciation"),
        ("da_total_companyfacts", 50.0, "us-gaap/DepreciationDepletionAndAmortization"),
        ("shares_diluted", 10.0, "us-gaap/X"),
    ];
    near(reit_year(&registry, &period(&base), &PLAIN).ffo.unwrap(), 150.0);
}

/// Income to common 100, depreciation 50, gain 20, impairment 5, common equity 900, noncontrolling 100: s = 0.9,
/// FFO = 100 + 0.9 x (50 - 20 + 5) = 131.5; 10 shares: 13.15. Dividends of all classes 60 less preferred 10: 5 a share.
/// E = 110 + 30 + 2 + 50 - 20 + 5 = 177; claims = 500 + 100 - 40 = 560; NAV at 5% = (3540 - 560) / 10 = 298.
#[test]
fn t1_a_made_up_filing_gives_the_hand_ffo_dividend_and_net_asset_value() {
    let tag = "us-gaap/X";
    let base = [
        ("net_income_to_common", 100.0, tag),
        ("net_income_incl_nci", 110.0, tag),
        ("da_total", 50.0, "us-gaap/DepreciationDepletionAndAmortization"),
        ("da_total_companyfacts", 50.0, "us-gaap/DepreciationDepletionAndAmortization"),
        ("gain_on_real_estate_sale", 20.0, tag),
        ("real_estate_impairment", 5.0, tag),
        ("asset_impairment", 99.0, tag),
        ("equity", 900.0, tag),
        ("noncontrolling_interest", 100.0, tag),
        ("shares_diluted", 10.0, tag),
        ("dividends_paid", -60.0, "us-gaap/PaymentsOfDividends"),
        ("preferred_dividends", 10.0, tag),
        ("interest_expense", 30.0, tag),
        ("income_tax_expense", 2.0, tag),
        ("total_debt", 500.0, tag),
        ("cash_and_equivalents", 40.0, tag),
        ("total_assets", 1000.0, tag),
        ("proceeds_sale_real_estate", 100.0, tag),
    ];
    let registry = Registry::embedded().unwrap();
    let y = reit_year(&registry, &period(&base), &PLAIN);
    near(y.ffo.unwrap(), 131.5);
    near(y.ffo_ps.unwrap(), 13.15);
    near(y.dps.unwrap(), 5.0);
    near(y.ebitda.unwrap(), 177.0);
    let n = nav(&y, Some(20.0)).unwrap();
    near(n.rows[0].1, 298.0);
    near(n.implied.unwrap(), 177.0 / 760.0);
    // the gain rule: proceeds above 1% of the assets and no gain tag
    let no_gain: Vec<_> = base.iter().filter(|x| x.0 != "gain_on_real_estate_sale").copied().collect();
    let y = reit_year(&registry, &period(&no_gain), &PLAIN);
    assert_eq!((y.ffo, y.why), (None, Some(GAIN_RULE)));
    // below 1%: FFO with a gain of 0
    let mut small = no_gain.clone();
    small.last_mut().unwrap().1 = 9.0;
    near(reit_year(&registry, &period(&small), &PLAIN).ffo.unwrap(), 100.0 + 0.9 * 55.0);
    // Schedule III before Depreciation, when the total tag gives no value
    let other: Vec<_> = base.iter().filter(|x| x.0 != "da_total_companyfacts").copied().chain([("real_estate_depreciation_schedule_iii", 40.0, tag), ("depreciation", 1.0, tag)]).collect();
    near(reit_year(&registry, &period(&other), &PLAIN).ffo.unwrap(), 100.0 + 0.9 * (40.0 - 20.0 + 5.0));
}

/// A 2-for-1 split after the filing: the share count is doubled and the dividend a share is halved.
#[test]
fn t1_the_dividend_a_share_goes_through_the_share_basis() {
    let split = crate::market::splits::Split { ticker: "MADE".into(), ex_date: "2025-06-01".into(), old_rate: 1.0, new_rate: 2.0, factor: 2.0, kind: "forward".into(), sec_check: String::new() };
    let splits = [split];
    let basis = Basis { splits: &splits, ticker: "MADE", to: "2026-01-01" };
    let registry = Registry::embedded().unwrap();
    let p = period(&[("net_income", 100.0, "x"), ("depreciation", 0.0, "x"), ("shares_diluted", 10.0, "x"), ("dividend_per_share", 4.0, "x")]);
    let y = reit_year(&registry, &p, &basis);
    near(y.ffo_ps.unwrap(), 5.0);
    near(y.dps.unwrap(), 2.0);
}

/// The paid tag is before the declared tag: some filers give a near-zero value in the declared tag (PLD).
#[test]
fn t1_the_paid_dividend_tag_is_before_the_declared_tag() {
    let dir = std::env::temp_dir().join(format!("fa-reit-test-dps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let s = Store(dir);
    let mut made = facts(0, REIT, &|_| 1.0);
    let declared = made["facts"]["us-gaap"]["CommonStockDividendsPerShareDeclared"].clone();
    let mut small = declared.clone();
    small["units"]["USD/shares"].as_array_mut().unwrap().iter_mut().for_each(|f| f["val"] = json!(0.01));
    made["facts"]["us-gaap"]["CommonStockDividendsPerShareDeclared"] = small;
    made["facts"]["us-gaap"]["CommonStockDividendsPerShareCashPaid"] = declared;
    write_company(&s.0, "MADE00", &made);
    let registry = Registry::embedded().unwrap();
    let cands = load(&s.0, &[ticker(0)]);
    let y = view(&registry, &cands[0], &s.0, &Splits::default(), "2026-06-30").unwrap().years.pop().unwrap();
    near(y.dps.unwrap() / y.ffo_ps.unwrap(), 0.7);
}

/// Three years, two companies: g = +10% and +30% in one year. Hand: the median of all is mu.
#[test]
fn t1_the_class_numbers_and_the_draws() {
    let years = |f: [f64; 3]| -> Vec<ReitYear> { f.iter().enumerate().map(|(i, x)| ReitYear { end: format!("{}-12-31", 2011 + i), year: 2011 + i as i32, ffo_ps: Some(*x), dps: Some(0.5 * x), ..Default::default() }).collect() };
    let sets: Vec<Vec<ReitYear>> = (0..12).map(|n| years(if n < 6 { [1.0, 1.1, 1.21] } else { [1.0, 1.3, 1.69] })).collect();
    let slices: Vec<&[ReitYear]> = sets.iter().map(Vec::as_slice).collect();
    let c = class_numbers(&slices, 2013).unwrap();
    near(c.mu, 0.2);
    assert_eq!(c.c.len(), 2);
    near(c.c[0].1, 0.0);
    assert_eq!(c.e.len(), 24);
    assert!(c.e.iter().all(|e| (e.abs() - 0.1).abs() < 1e-9));
    near(payout(&sets[0], &c).unwrap(), 0.5);
    // a path: each growth is mu + c + e = 10% or 30%
    assert!(c.ratio_paths(3, 100, 7, 1.0).iter().all(|p| [1.1f64, 1.3].iter().any(|g| (p[0] - g).abs() < 1e-9)));
    // the width multiplies c and e: 0 gives the drift only
    near(c.ratio_paths(3, 1, 7, 0.0)[0][2], 1.2f64.powi(3));
    // the growth of the estimates is clipped
    near(growth(&years([1.0, 3.0, 0.1]), 1).unwrap(), 0.5);
    near(growth(&years([1.0, 3.0, 0.1]), 2).unwrap(), -0.5);
}

// ---------------------------------------------------------------------------------------------
// T2: the set
// ---------------------------------------------------------------------------------------------

#[test]
fn t2_the_set_of_a_made_up_store() {
    let (s, tickers) = store("set", &|_, _| 1.0);
    let registry = Registry::embedded().unwrap();
    let cands = load(&s.0, &tickers);
    let found: Vec<(&str, Result<(), String>)> = cands.iter().map(|c| (c.ticker.as_str(), set_rule(&view(&registry, c, &s.0, &Splits::default(), "2026-06-30").unwrap()))).collect();
    assert_eq!(found.iter().filter(|x| x.1.is_ok()).count(), COMPANIES);
    let why = |n: usize| found.iter().find(|x| x.0 == ticker(n)).unwrap().1.clone().unwrap_err();
    assert!(why(COMPANIES).contains("not taxed as a REIT"), "{}", why(COMPANIES));
    assert!(why(COMPANIES + 1).contains("not reit"), "{}", why(COMPANIES + 1));
    let mut v = view(&registry, &cands[0], &s.0, &Splits::default(), "2026-06-30").unwrap();
    v.fail = true;
    assert!(set_rule(&v).unwrap_err().contains("FAIL"));
}

/// The 93 tickers of the study of the design (section 1). The written rules of section 2 give 88 of them.
const DESIGN_SET: &str = "AAT ADC AHR AKR ALX AMH AMT APLE ARE BNL BRX BXP CBL CCI CDP COLD CPT CSR CTRE CUBE CURB CUZ DEI DHC DLR DOC DRH EGP ELS EPR EPRT EQIX ESBA ESRT ESS EXR FCPT FR FRT GLPI GNL GTY HIW HR HST IIPR INVH IRM IRT IVT KIM KRC KRG LAMR LINE LTC MAA MAC NHI NHP NNN NTST O OHI OUT PDM PEB PECO PK PLD PSA REG REXR RHP RLJ SBAC SBRA SLG SMA SPG STAG SUI TRNO UDR UE UMH VICI VMRK VNO VTR WELL WPC XHR";

/// T2 on a real store. It prints no value and no score.
/// Run: `FA_STORE=<cache> FA_AS_OF=2026-12-23 cargo test --release t2_the_set_of_the_store -- --ignored`.
#[test]
#[ignore = "reads a store: set FA_STORE"]
fn t2_the_set_of_the_store() {
    let dir = PathBuf::from(std::env::var("FA_STORE").expect("FA_STORE"));
    let date = std::env::var("FA_AS_OF").unwrap_or_else(|_| "2026-12-23".into());
    let registry = Registry::embedded().unwrap();
    let splits = Splits::load(&dir);
    let cands = load(&dir, &universe_tickers());
    let got: std::collections::BTreeSet<&str> = members(&registry, &cands, &dir, &splits, &date).iter().map(|x| cands[x.0].ticker.as_str()).collect();
    let mut want: std::collections::BTreeSet<&str> = DESIGN_SET.split_whitespace().collect();
    assert_eq!(want.len(), 93);
    // The written rule (tax of 3 years, summed) takes out five tickers that the study of the design kept: the study looked at
    // the median of the yearly ratios and took out HHH, JOE and CXW by hand. The rule is not changed to get the 93.
    for t in ["CCI", "DHC", "GNL", "NHP", "SLG"] {
        assert!(want.remove(t));
    }
    assert_eq!(got, want, "not in the set: {:?}; extra: {:?}", want.difference(&got).collect::<Vec<_>>(), got.difference(&want).collect::<Vec<_>>());
}

// ---------------------------------------------------------------------------------------------
// T5 and T6
// ---------------------------------------------------------------------------------------------

#[test]
fn t5_three_times_the_closes_give_the_same_value() {
    let (s, tickers) = store("price", &|_, _| 1.0);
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
    let as_of = mapcheck::dates::format(friday + 7 * 299);
    let index = series(1.0, &mr);
    let value = |stock: &[(String, f64)]| {
        let beta = regression_beta(stock, &index, &as_of, 260, Rules::default().beta_weight, "test").unwrap();
        let mut m = market(1.0, Some(stock.last().unwrap().1));
        m.beta = Some(beta.clone());
        (beta.adjusted, model_of(&s.0, &tickers, &ticker(0), "2026-06-30", &m).evaluate(500, 7).unwrap())
    };
    let ((b1, v1), (b3, v3)) = (value(&series(1.0, &own)), value(&series(3.0, &own)));
    assert!((b1 - b3).abs() < 1e-12 && b1 != 1.0, "{b1} {b3}");
    assert_eq!(v1, v3);
}

/// An absurd fact filed after the date changes nothing: the same class, model and values.
#[test]
fn t6_an_absurd_fact_filed_after_the_date_changes_no_output() {
    let (clean, tickers) = store("clean", &|_, _| 1.0);
    let (poison, _) = store("poison", &|_, year| if year >= 2024 { 1000.0 } else { 1.0 });
    // the facts of the years up to 2023 are filed by February 2024
    let date = "2024-06-30";
    let of = |dir: &Path| model_of(dir, &tickers, &ticker(3), date, &market(1.0, None));
    let (a, b) = (of(&clean.0), of(&poison.0));
    assert_eq!(a, b);
    assert_eq!(a.evaluate(500, 7).unwrap(), b.evaluate(500, 7).unwrap());
    assert_eq!(a.end, "2023-12-31");
    // and the poison is seen after its filing date
    assert_ne!(of_later(&clean.0, &tickers), of_later(&poison.0, &tickers));
}

fn of_later(dir: &Path, tickers: &[String]) -> ReitModel {
    model_of(dir, tickers, &ticker(3), "2025-06-30", &market(1.0, None))
}

/// A paid dividend that a 10-K filed after the date restates (and the paid dividend of a later year) does not change the
/// payout of the date. `t6` above changes the declared tag only; this test is for the paid tag.
#[test]
fn t6_a_paid_dividend_filed_after_the_date_of_the_cut_does_not_change_the_payout() {
    let (clean, tickers) = store("paid-clean", &|_, _| 1.0);
    let (poison, _) = store("paid-poison", &|_, _| 1.0);
    let paid = |dir: &Path, restate: bool| {
        let mut made = facts(3, REIT, &|_| 1.0);
        let mut tag = made["facts"]["us-gaap"].as_object_mut().unwrap().remove("CommonStockDividendsPerShareDeclared").unwrap();
        if restate {
            let list = tag["units"]["USD/shares"].as_array_mut().unwrap();
            for year in 2021..=2023 {
                list.push(json!({"start": format!("{year}-01-01"), "end": format!("{year}-12-31"), "val": 999.0, "form": "10-K", "filed": "2025-02-20", "fy": 2024, "fp": "FY", "accn": "later"}));
            }
        }
        made["facts"]["us-gaap"]["CommonStockDividendsPerShareCashPaid"] = tag;
        write_company(dir, &ticker(3), &made);
    };
    paid(&clean.0, false);
    paid(&poison.0, true);
    let of = |dir: &Path, date: &str| model_of(dir, &tickers, &ticker(3), date, &market(1.0, None)).form.payout;
    // the date of the cut 2023
    let date = cut_date(2023);
    near(of(&clean.0, &date), 0.7);
    near(of(&poison.0, &date), 0.7);
    let registry = Registry::embedded().unwrap();
    let cands = load(&poison.0, &[ticker(3)]);
    // the restatement is real: a later date reads it (the payout itself is cut to the class limits, thus read the years)
    let dps_2023 = |date: &str| view(&registry, &cands[0], &poison.0, &Splits::default(), date).unwrap().years.iter().find(|y| y.year == 2023).unwrap().dps.unwrap();
    assert!(dps_2023(&date) < 10.0);
    near(dps_2023("2025-06-30"), 999.0);
    // and the real dividend of a year comes from the first 10-K of that year
    let o = outcomes(&registry, &cands[0], &poison.0, &Splits::default());
    near(o[&2023].dps.unwrap() / o[&2023].ffo_ps.unwrap(), 0.7);
}

/// Blocks of 3 consecutive values, starts 0 to 4 of 7 values, no wrap. Picks 4, 0, 2 give the years 5-7, 1-3, 3-4 (cut at 8).
#[test]
fn the_block_draw_has_fixed_answers() {
    let c: Vec<(i32, f64)> = (0..7).map(|i| (2009 + i, (i + 1) as f64)).collect();
    let mut picks = [4usize, 0, 2].into_iter();
    let mut asked = Vec::new();
    let got = block_shocks(&c, 8, |n| {
        asked.push(n);
        picks.next().unwrap()
    });
    assert_eq!(got, [5.0, 6.0, 7.0, 1.0, 2.0, 3.0, 3.0, 4.0]);
    assert_eq!(asked, [5, 5, 5]);
    // three values: one start only
    assert_eq!(block_shocks(&c[..3], 4, |n| n - 1), [1.0, 2.0, 3.0, 1.0]);
}

// ---------------------------------------------------------------------------------------------
// The simulation and the score (made-up data only)
// ---------------------------------------------------------------------------------------------

/// The lines of a simulation that hold its numbers (not the path of the store).
fn numbers(text: &str) -> String {
    text.lines().filter(|l| !l.starts_with("RECORD command") && !l.starts_with("RECORD store commit")).collect::<Vec<_>>().join("\n")
}

/// All outcome values change (each company-year of 2017 and later by its own factor); the numbers of the simulation do not
/// move. The score of the same stores does move, so the change is real.
#[test]
fn the_numbers_of_the_simulation_do_not_move_when_the_outcome_values_change() {
    let (clean, tickers) = store("sim-clean", &|_, _| 1.0);
    let (poison, _) = store("sim-poison", &|n, year| if year > 2016 { 1.0 + 0.9 * ((n * 31 + year as usize * 17) % 13) as f64 } else { 1.0 });
    let run = |dir: &Path| simulate_report(dir, &tickers, 40, 2000, 7).unwrap();
    let (a, b) = (run(&clean.0), run(&poison.0));
    assert_eq!(numbers(&a), numbers(&b));
    assert!(a.contains("COUNT P1 (f(T+h)/f(T) at T+1): 126 base years of 14 companies"), "{a}");
    assert!(a.contains("COUNT P3 (f(T+h)/f(T) at T+3): 98 base years of 14 companies"), "{a}");
    let (limits, can) = parse_simulation(&a).unwrap();
    let score = |dir: &Path| score_report(dir, &tickers, &limits, can, 2000, 7).unwrap();
    let (x, y) = (score(&clean.0), score(&poison.0));
    assert_ne!(x, y);
    assert!(x.contains("RESULT: coverage") && x.contains("T4 in P3") && x.contains("BRANCHES"), "{x}");
}

#[test]
fn a_file_that_is_not_a_simulation_record_is_refused() {
    assert!(parse_simulation("LIMIT P1 inside 1 2").is_err());
    let head = "REIT MODEL: SIMULATION\nRECORD seed: 7\nRECORD store commit: x\n";
    let lines: String = CELLS.iter().map(|c| format!("LIMIT {} inside 70 90 below 3 20 above 3 20 below50 35 65\n", c.0)).collect();
    assert_eq!(parse_simulation(&format!("{head}{lines}DECIDES no (text)")).unwrap(), (CAP_LIMITS, false));
    assert!(parse_simulation(&format!("{head}{lines}")).is_err());
}

/// The widening: to the range when it is wider, not past the cap, never narrower.
#[test]
fn the_limits_widen_one_time_up_to_the_cap() {
    let mut range = DESIGN_LIMITS;
    range[0] = [(72.0, 95.0), (7.0, 9.0), (1.0, 18.0), (38.0, 66.0)];
    assert_eq!(widen(&range)[0], [(72.0, 90.0), (5.0, 15.0), (3.0, 18.0), (38.0, 65.0)]);
}

/// Each model passes or fails by hand: 100 draws with all shares at the middle of the limits, but the wrong models outside.
#[test]
fn the_decision_needs_a_passing_correct_model_and_failing_wrong_models() {
    let good = [[80.0, 10.0, 10.0, 50.0]; 4];
    let bad = [[95.0, 2.0, 3.0, 50.0]; 4];
    let draws: Vec<Draw> = vec![[good, bad, bad, bad, bad]; 100];
    assert_eq!(decide(&draws), (DESIGN_LIMITS, true));
    let draws: Vec<Draw> = vec![[good, good, bad, bad, bad]; 100];
    assert!(!decide(&draws).1);
}

/// The wrong bands: wider and narrower about the drift, and a shift of 0.3 standard deviations.
#[test]
fn the_wrong_bands() {
    let class = ReitClass { mu: 0.0, c: vec![(2011, 0.0)], e: vec![-0.1, 0.1], growth_values: 2, companies: 1, payout_p10: 0.5, payout_p90: 0.9, payout_values: 1 };
    let b = model_bands(&class, 4000, 7);
    near(b[0][0][0], 0.9);
    near(b[0][0][2], 1.1);
    near(b[1][0][2], 1.15);
    near(b[2][0][2], 1.0 + 0.1 / 1.5);
    assert!((b[3][0][1] - b[0][0][1] - 0.03).abs() < 1e-3 && (b[0][0][1] - b[4][0][1] - 0.03).abs() < 1e-3);
}

/// Made-up observations: 20 base years at each horizon; 16 inside, 2 below, 2 above, 10 below P50.
#[test]
fn the_score_tables_have_the_hand_answers() {
    let q = [0.9, 1.0, 1.1];
    let real = |i: usize| match i {
        0 => 0.5,
        1 => -0.2,
        2..=9 => 0.95,
        10..=17 => 1.05,
        _ => 1.5,
    };
    let obs: Vec<Obs> = [1usize, 3].iter().flat_map(|&h| (0..20).map(move |i| Obs { ticker: "A".into(), cut: 2016, h, ffo: Some((real(i), q)), dividend: Some((real(i).max(0.0), q)), own_growth: 2.0, why: None })).collect();
    let text = score_tables(&obs, &DESIGN_LIMITS, true);
    assert!(text.contains("P1 f(T+h)/f(T) T+1, cuts 2016 to 2024 | 20 | 80.0 | 10.0 | 10.0 | 50.0 | pass"), "{text}");
    assert!(text.contains("P4 dividend(T+h)/f(T) T+3, cuts 2016 to 2022 | 20 | 80.0 | 10.0 | 10.0 | 50.0 | pass"), "{text}");
    // errors of the model median 1.0: 0.05 for 16, 0.5, 1.2, 0.5, 0.5; "f stays" is the same; own growth 2.0 is worse
    assert!(text.contains("T4 in P1 | 20 | 0.0500 | 0.0500 |"), "{text}");
    assert!(text.contains("T4 FAIL"), "a model that only equals 'f stays' does not pass: {text}");
    assert!(text.contains("labelled screen"), "{text}");
}
