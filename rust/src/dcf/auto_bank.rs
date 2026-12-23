//! The value model of a deposit or custody bank: the excess return on common equity of `excess_return.rs` with the second
//! shock `x` (other comprehensive income), filled from the company and from the class of the banks (ticket
//! `T-20261119-evaluator-bank`; design `analysis/priors/bank_value_model_design_2026-12-22.md`; model document
//! `docs/models/bank-excess-return.md`; records A-045 and A-046). The evaluator is `auto_utility::build_excess`; this file
//! gives it the set, the numbers of the class and the fiscal years.
//!
//! The set (design section 1): the template `bank`, the SIC code 6021 or 6022, and net interest income / total assets of the
//! last fiscal year known and not above 5%. The SIC code is the code of today.
//!
//! The facts are cut at the date of the model: only a fact that was filed on or before the date is read (the own company and
//! the class). The price of the stock is never an input.

use super::auto::*;
use super::auto_cli::MAP_PERIODS;
use super::auto_utility::*;
use super::excess_return::Excess;
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

/// The SIC codes of the set: the commercial banks.
pub const SIC_CODES: [u32; 2] = [6021, 6022];
/// Net interest income over total assets of the last fiscal year: a bank above this value is a lender and is not in the set.
pub const NII_ASSETS_MAX: f64 = 0.05;
/// A ROE outside these limits is not used in an estimate (the limits of the study of 2026-11-20). The real values of the
/// point-in-time test have no limits (`BankRow::roe_real`).
pub const BANK_ROE_LIMITS: (f64, f64) = (-0.50, 0.60);
/// The label of the output: the result of the one run of 2026-12-22 (`analysis/priors/bank_value_model_result_2026-12-22.md`).
pub const BANNER_BANK: &str = "B3 and B4 FAILED: the ranges of the ROE and of the equity are not validated, and the median ROE is not better than the last ROE; a screen, not for a decision. The price is for comparison only.";

// ---------------------------------------------------------------------------------------------
// One fiscal year and one company
// ---------------------------------------------------------------------------------------------

/// One fiscal year of a bank.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BankYear {
    /// The year of the automatic model. `dividends` holds the dividends to COMMON here.
    pub y: YearData,
    pub net_interest_income: Option<f64>,
    pub total_assets: Option<f64>,
    /// Other comprehensive income: `comprehensive_income - net_income`.
    pub oci: Option<f64>,
}

/// The dividends to common: `dividends_paid`, less `preferred_dividends` when the value comes from the tag of all classes
/// (`PaymentsOfDividends`; the other tags of the variable are common only).
pub(super) fn dividends_to_common(registry: &Registry, p: &PeriodData) -> Option<f64> {
    let total = p.get(registry, "dividends_paid")?.abs();
    let source = p.source(registry, "dividends_paid");
    let all_classes = source == "us-gaap/PaymentsOfDividends" || source.starts_with("us-gaap/PaymentsOfDividends (");
    let preferred = if all_classes { p.get(registry, "preferred_dividends").unwrap_or(0.0).abs() } else { 0.0 };
    Some((total - preferred).max(0.0))
}

impl BankYear {
    pub fn from_period(registry: &Registry, p: &PeriodData, basis: &super::share_basis::Basis) -> BankYear {
        let mut y = YearData::from_period(registry, p, basis);
        y.dividends = dividends_to_common(registry, p);
        BankYear {
            y,
            net_interest_income: p.get(registry, "net_interest_income"),
            total_assets: p.get(registry, "total_assets"),
            oci: p.get(registry, "comprehensive_income").zip(p.get(registry, "net_income")).map(|(c, n)| c - n),
        }
    }
}

/// The three rules of the set on the date (design section 1). `template` is the template on the date, `sic` the code of
/// today, `last` the last fiscal year. `Err`: the reason of the first rule that fails.
pub fn set_rule(template: &str, sic: Option<u32>, last: Option<&BankYear>) -> Result<(), String> {
    if template != "bank" {
        return Err(format!("the template on the date is '{template}', not bank"));
    }
    sic_rule(sic)?;
    let share = last.and_then(|y| y.net_interest_income.zip(y.total_assets)).filter(|(_, a)| *a > 0.0).map(|(n, a)| n / a);
    match share {
        None => Err("net interest income / total assets of the last fiscal year is not known: the set needs it".into()),
        Some(s) if s > NII_ASSETS_MAX => Err(format!("net interest income / total assets of the last fiscal year is {:.1}% (limit {:.0}%): a lender, not a deposit or custody bank", s * 100.0, NII_ASSETS_MAX * 100.0)),
        Some(_) => Ok(()),
    }
}

/// The second rule of the set: the SIC code.
pub fn sic_rule(sic: Option<u32>) -> Result<(), String> {
    match sic {
        None => Err("no SIC code in the cache (sec_8k_earnings.json): the set needs 6021 or 6022".into()),
        Some(s) if !SIC_CODES.contains(&s) => Err(format!("SIC {s}: the bank model values the commercial banks (6021, 6022) only (a broker has no persistence of the ROE; the lenders are too few)")),
        Some(_) => Ok(()),
    }
}

pub(super) fn sic_of(cache: &Path, ticker: &str) -> Option<u32> {
    mapcheck::sec::company_sic(cache, ticker).map(|(s, _)| s)
}

/// One fiscal year of the bank with the numbers of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct BankRow {
    /// The ROE and the payout (the definitions of `roe_years`, with the dividends to common).
    pub roe: RoeYear,
    /// The ROE with no limits: the real value that the point-in-time test scores.
    pub roe_real: Option<f64>,
    /// Other comprehensive income over the common equity of the year before.
    pub x: Option<f64>,
    /// The change of the book equity of the model, `B*(t) - B*(t-1)`: net income to common + other comprehensive income
    /// (`x(t) B(t-1)`) - dividends to common - buybacks. Share issues are not in it.
    pub star: Option<f64>,
}

pub fn bank_rows(years: &[BankYear]) -> Vec<BankRow> {
    let plain: Vec<YearData> = years.iter().map(|b| b.y.clone()).collect();
    let real = roe_years_in(&plain, (f64::NEG_INFINITY, f64::INFINITY));
    roe_years_in(&plain, BANK_ROE_LIMITS)
        .into_iter()
        .enumerate()
        .map(|(i, roe)| {
            let b = &years[i];
            let before = i.checked_sub(1).map(|j| &years[j].y).filter(|p| gap_days(&p.end, &b.y.end).is_some_and(|g| (350..=380).contains(&g)));
            let x = b.oci.zip(before.and_then(|p| p.equity_common)).filter(|(_, e)| *e > 0.0).map(|(o, e)| o / e);
            let star = match (b.y.net_income_common, b.oci, b.y.dividends) {
                (Some(n), Some(o), Some(d)) => Some(n + o - d - b.y.buybacks.unwrap_or(0.0)),
                _ => None,
            };
            BankRow { roe, roe_real: real[i].roe, x, star }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The class numbers
// ---------------------------------------------------------------------------------------------

/// The numbers of the class of the banks on one date or cut.
#[derive(Debug, Clone, PartialEq)]
pub struct BankClass {
    /// The numbers that each class has (`auto_utility::class_numbers`): median ROE, payout, `phi`, `sigma`, `tau`.
    pub base: UtilityClass,
    /// The slope of the second-half mean of the ROE on the first-half mean over the banks, cut to 0 to 1.
    pub slope: f64,
    pub slope_banks: usize,
    /// First and last label year of the first half and of the second half.
    pub halves: (i32, i32, i32, i32),
    /// Standard deviation of `x` over the company-years.
    pub sigma_x: f64,
    pub x_values: usize,
    /// Mean of `x` over the company-years.
    pub x_mean: f64,
    /// The mean of the year means of `x`, its t value and the number of years.
    pub x_year_mean: f64,
    pub x_t: f64,
    pub x_years: usize,
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Sample standard deviation (`n - 1`); `NaN` for fewer than 2 values.
fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return f64::NAN;
    }
    let m = mean(v);
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// The slope of persistence (design section 2). The fiscal (label) years that have a ROE value are split at the middle: the
/// first `n / 2` years, then the other years (with an odd number the middle year is in the second half). Each bank with a
/// value in both halves gives one point; the slope of the second-half mean on the first-half mean is cut to 0 to 1. With
/// fewer than 2 points, or no spread of the first-half means, the slope is 0. Returns the slope, the banks and the halves.
pub fn half_slope(set: &[Vec<(i32, f64)>]) -> (f64, usize, (i32, i32, i32, i32)) {
    let years: Vec<i32> = set.iter().flatten().map(|v| v.0).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let cut = years.len() / 2;
    if cut == 0 {
        return (0.0, 0, (0, 0, 0, 0));
    }
    let halves = (years[0], years[cut - 1], years[cut], years[years.len() - 1]);
    let points: Vec<(f64, f64)> = set
        .iter()
        .filter_map(|bank| {
            let half = |lo: i32, hi: i32| bank.iter().filter(|(y, _)| (lo..=hi).contains(y)).map(|v| v.1).collect::<Vec<_>>();
            let (a, b) = (half(halves.0, halves.1), half(halves.2, halves.3));
            (!a.is_empty() && !b.is_empty()).then(|| (mean(&a), mean(&b)))
        })
        .collect();
    if points.len() < 2 {
        return (0.0, points.len(), halves);
    }
    let (mx, my) = (mean(&points.iter().map(|p| p.0).collect::<Vec<_>>()), mean(&points.iter().map(|p| p.1).collect::<Vec<_>>()));
    let cov: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let var: f64 = points.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
    let slope = if var > 1e-18 { (cov / var).clamp(0.0, 1.0) } else { 0.0 };
    (slope, points.len(), halves)
}

/// The class numbers of a set of banks `(ticker, rows)`: only the years filed on or before `as_of` and with a label year up
/// to `max_year` (`None`: no filter). `None` back: fewer company-years than the least cell of the table, or no `x`.
pub fn bank_class(set: &[(String, Vec<BankRow>)], as_of: Option<&str>, max_year: Option<i32>) -> Option<BankClass> {
    let keep = |r: &&BankRow| as_of.is_none_or(|d| !r.roe.filed.is_empty() && r.roe.filed.as_str() <= d) && max_year.is_none_or(|m| r.roe.year <= m);
    let roes: Vec<(String, Vec<RoeYear>)> = set.iter().map(|(t, rows)| (t.clone(), rows.iter().filter(keep).map(|r| r.roe.clone()).collect())).collect();
    let base = class_numbers(&roes, as_of, None, max_year)?;
    let pairs: Vec<Vec<(i32, f64)>> = roes.iter().map(|(_, ys)| ys.iter().filter_map(|y| y.roe.map(|r| (y.year, r))).collect()).collect();
    let (slope, slope_banks, halves) = half_slope(&pairs);
    let mut all = Vec::new();
    let mut by_year: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    for r in set.iter().flat_map(|(_, rows)| rows.iter().filter(keep)) {
        if let Some(x) = r.x {
            all.push(x);
            by_year.entry(r.roe.year).or_default().push(x);
        }
    }
    let sigma_x = sd(&all);
    if !sigma_x.is_finite() {
        return None;
    }
    let year_means: Vec<f64> = by_year.values().map(|v| mean(v)).collect();
    let x_year_mean = mean(&year_means);
    let x_t = x_year_mean / (sd(&year_means) / (year_means.len() as f64).sqrt());
    Some(BankClass { base, slope, slope_banks, halves, sigma_x, x_values: all.len(), x_mean: mean(&all), x_year_mean, x_t, x_years: year_means.len() })
}

impl BankClass {
    /// True when the t value of the class mean of `x` is more than 2 from 0 (design, "The mean of x").
    pub fn x_mean_is_not_zero(&self) -> bool {
        self.x_t.abs() > 2.0
    }

    /// The class mean of `x` with its t value, for a report.
    pub fn x_text(&self) -> String {
        format!(
            "class mean of x {:.2}% ({} company-years); mean of the {} year means {:.2}%, t = {:.2}{}",
            self.x_mean * 100.0,
            self.x_values,
            self.x_years,
            self.x_year_mean * 100.0,
            self.x_t,
            if self.x_mean_is_not_zero() { " (MORE THAN 2 FROM 0: the model sets the mean of x to 0; the data do not agree)" } else { "" }
        )
    }

    pub fn slope_text(&self) -> String {
        let (a, b, c, d) = self.halves;
        format!("slope of the mean ROE of {c}-{d} on {a}-{b}, {} banks, cut to 0 to 1: {:.3}", self.slope_banks, self.slope)
    }
}

// ---------------------------------------------------------------------------------------------
// The data of the date
// ---------------------------------------------------------------------------------------------

/// The data of one bank of the set on the date of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct BankData {
    /// The inputs from the facts filed on or before the date (the dividends of `years` are the dividends to common).
    pub inputs: AutoInputs,
    /// `None`: fewer company-years than the least cell of the table.
    pub class: Option<BankClass>,
}

/// The bank step of `AutoInputs`: the data of a member of the set, or the reason why the company is not in it.
pub type BankAttach = Result<BankData, String>;

/// The inputs and the bank years of a member, or the reason why it is not in the set.
type Gated = Result<(AutoInputs, Vec<BankYear>), String>;

/// The facts of a ticker that were filed on or before `as_of`: the inputs, the bank years and the template.
fn load_filed(registry: &Registry, cache: &Path, ticker: &str, splits: &[crate::market::splits::Split], as_of: &str, day: i64) -> (AutoInputs, Vec<BankYear>) {
    let report = mapcheck::run::check_ticker_filed(registry, cache, ticker, CLASS_PERIODS, day, true, Some(as_of));
    let to = super::share_basis::to_for(cache, ticker, splits);
    let inputs = inputs_from_report(registry, &report, splits, &to);
    let basis = super::share_basis::Basis { splits, ticker, to: &to };
    let years = report.company.as_ref().filter(|_| is_usd(&report.currency)).map(|c| c.annual.iter().map(|p| BankYear::from_period(registry, p, &basis)).collect()).unwrap_or_default();
    (inputs, years)
}

/// The data of one member: the inputs with the own window of `MAP_PERIODS` fiscal years (the window of the automatic model).
fn member_data(mut inputs: AutoInputs, years: &[BankYear], class: Option<BankClass>) -> BankData {
    inputs.years = years[years.len().saturating_sub(MAP_PERIODS)..].iter().map(|b| b.y.clone()).collect();
    BankData { inputs, class }
}

/// Give each input of the template `bank` its bank data on the date, or the reason why it is not in the set. The class is
/// the members of the set in the two universe lists. Nothing is read when no input is a bank.
pub fn attach_bank(inputs: &mut [AutoInputs], cache: &Path, as_of_day: i64, jobs: Option<usize>) {
    if !inputs.iter().any(|i| i.template == "bank") {
        return;
    }
    let mut run = || {
        if let Err(x) = attach_all(inputs, cache, as_of_day) {
            eprintln!("fa: the data of the banks: {x}");
        }
    };
    match jobs.and_then(|n| rayon::ThreadPoolBuilder::new().num_threads(n.max(1)).build().ok()) {
        Some(pool) => pool.install(&mut run),
        None => run(),
    }
}

fn attach_all(inputs: &mut [AutoInputs], cache: &Path, as_of_day: i64) -> Result<(), String> {
    let registry = Registry::embedded()?;
    let splits = super::share_basis::load_or_warn(cache);
    let as_of = mapcheck::dates::format(as_of_day);
    let gate = |ticker: &str| -> Gated {
        let sic = sic_of(cache, ticker);
        sic_rule(sic)?;
        let (i, years) = load_filed(&registry, cache, ticker, &splits, &as_of, as_of_day);
        set_rule(&i.template, sic, years.last())?;
        Ok((i, years))
    };
    let own: Vec<(usize, Gated)> =
        inputs.par_iter().enumerate().filter(|(_, i)| i.template == "bank").map(|(n, i)| (n, gate(&i.ticker))).collect();
    let class = if own.iter().any(|(_, r)| r.is_ok()) {
        let set: Vec<(String, Vec<BankRow>)> = universe_tickers().par_iter().filter_map(|t| gate(t).ok().map(|(_, y)| (t.clone(), bank_rows(&y)))).collect();
        bank_class(&set, Some(&as_of), None)
    } else {
        None
    };
    for (n, r) in own {
        inputs[n].bank = Some(Box::new(r.map(|(i, years)| member_data(i, &years, class.clone()))));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// One company: the model
// ---------------------------------------------------------------------------------------------

/// The value of equity with a full fade (design B6): the ROE goes in a straight line from the ROE of year 1 at the means to
/// `k` in year N, `x` = 0, and there is no terminal value.
pub fn full_fade(ex: &Excess) -> f64 {
    let first = ex.mu + ex.phi * (ex.r0 - ex.mu);
    let (mut value, mut equity, mut disc) = (ex.b0, ex.b0, 1.0);
    for t in 0..ex.years {
        let share = if ex.years > 1 { t as f64 / (ex.years - 1) as f64 } else { 0.0 };
        let r = first + (ex.k - first) * share;
        disc *= 1.0 + ex.k;
        value += (r - ex.k) * equity / disc;
        equity *= ex.payout_yield.map_or_else(|| 1.0 + r * (1.0 - ex.payout), |d| 1.0 + r - d);
    }
    value
}

/// Make the model of a company of the template `bank` with the bank step (`AutoInputs::bank`). A company outside the set:
/// `Refusal::BankSet`. A member: the refusals of `build_excess`.
pub fn build_bank(inputs: &AutoInputs, market: &Market, rules: &Rules) -> Result<AutoModel, Refusal> {
    let data = match inputs.bank.as_deref() {
        Some(Ok(d)) => d,
        other => {
            // the same sequence of checks as the path model, so that the key of the refusal does not change
            if !is_usd(&inputs.currency) {
                return Err(Refusal::Currency(inputs.currency.clone()));
            }
            if inputs.status == "ERROR" {
                return Err(Refusal::NoData(inputs.error.clone().unwrap_or_else(|| "the data cannot be read".into())));
            }
            return Err(match other {
                Some(Err(why)) => Refusal::BankSet(why.clone()),
                _ => Refusal::Template("bank".into()),
            });
        }
    };
    let class = data.class.as_ref();
    let spec = ExcessSpec {
        kind: "bank",
        class: class.map(|c| &c.base),
        no_class: "no class numbers of the banks on this date (fewer company-years than the least cell of the table)",
        roe_limits: BANK_ROE_LIMITS,
        weight_cap: class.map(|c| c.slope),
        sigma_x: class.map_or(0.0, |c| c.sigma_x),
        yields: None,
        model_text: "excess return on common equity (bank: deposit and custody banks)",
        model_doc: "docs/models/bank-excess-return.md",
        formula: "V = B0 + sum (r(t) + x(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^N; TV = B(N) (mu - k) / (k - g); x = 0 at the means",
        class_source: "the banks of the set in the two universe lists, facts filed on or before the date",
        payout_source: "(dividends to common + repurchases_common_stock) / net income to common, the last 5 years (gross)",
        weight_rule: "w = the smaller of tau^2 / (tau^2 + sigma^2 mvf) and the slope of the two halves",
    };
    let mut model = build_excess(&data.inputs, market, rules, &spec)?;
    let c = class.expect("a model needs the class numbers");
    let mut row = |input: &str, value: String, source: &str, rule: &str| model.rows.push(ExplainRow { input: input.into(), value, source: source.into(), rule: rule.into() });
    row("the set", "in the set".into(), "template bank; SIC 6021 or 6022 (the code of today); net interest income / total assets not above 5%", "record A-046");
    row("bank: persistence of the mean ROE", c.slope_text(), "class numbers", "the cap of the weight of the own mean (record A-045)");
    row("bank: shock x", format!("sigma_x {:.2}%", c.sigma_x * 100.0), "comprehensive_income - net_income over the common equity at the start of the year", "x ~ N(0, sigma_x^2): the mean is set to 0 (record A-045)");
    row("bank: mean of x", c.x_text(), "class numbers", "printed; the model uses 0");
    if c.x_mean_is_not_zero() {
        model.warnings.push(c.x_text());
    }
    model.warnings.push("the class is the banks of the two lists today (survivor bias: a bank that failed or was bought is not in it), and the SIC code is the code of today".into());
    Ok(model)
}
