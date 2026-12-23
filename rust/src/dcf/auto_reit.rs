//! The value model of an equity REIT (template `reit`): funds from operations (FFO) for each diluted share grows by a class
//! drift, a common yearly shock and a company residual, and the value is the present value of the dividend, a fixed share of
//! FFO (design `analysis/priors/reit_value_model_design_2026-12-23.md`, sections 3, 7 and 8; model document
//! `docs/models/reit-ffo.md`; records A-051 and A-052). Off by default (`--rules reit_model=1`).
//!
//! The same function (`reit_year`) makes FFO for the estimates, for the model and for the test.
//! The price of the stock is never an input. It gives the beta (returns only) and the rows "for comparison".

use super::auto::*;
use super::auto_utility::gap_days;
use super::excess_return::MIN_K_MINUS_G;
use super::nprandom::Pcg64;
use super::share_basis::Basis;
use super::stats::{median, percentile, sorted_copy};
use mapcheck::checks::filer_template;
use mapcheck::facts::CompanyFacts;
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use mapcheck::run::Status;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

/// All lists of `rust/mapcheck/universe` with tickers (the names of today: survivor bias).
pub const UNIVERSE: [&str; 8] = [
    include_str!("../../mapcheck/universe/sp500.txt"),
    include_str!("../../mapcheck/universe/next500.txt"),
    include_str!("../../mapcheck/universe/next1000.txt"),
    include_str!("../../mapcheck/universe/sp100.txt"),
    include_str!("../../mapcheck/universe/top500.txt"),
    include_str!("../../mapcheck/universe/panel32.txt"),
    include_str!("../../mapcheck/universe/batch50.txt"),
    include_str!("../../mapcheck/universe/earlier_registrants.txt"),
];

/// The set rule 2: the income tax of the last `TAX_YEARS` years is not above this share of (net income + depreciation + tax).
pub const TAX_LIMIT: f64 = 0.10;
pub const TAX_YEARS: usize = 3;
/// Growth values in the estimates are limited to this size (clipped).
pub const GROWTH_LIMIT: f64 = 0.50;
/// A year gives a common shock only with this many growth values.
pub const MIN_YEAR_VALUES: usize = 10;
/// The years of the own payout; the model needs all of them.
pub const PAYOUT_YEARS: usize = 3;
/// The sale proceeds above this share of total assets with no gain tag: the year has no FFO.
pub const PROCEEDS_SHARE: f64 = 0.01;
/// The warning of section 7, point 5.
pub const BASE_WARNING: f64 = 0.50;
/// The capitalization rates of the net asset value table.
pub const CAP_RATES: [f64; 4] = [0.05, 0.06, 0.07, 0.08];
/// Fiscal years that the mapping reads: all that the facts have.
const PERIODS: usize = 40;
/// The tags that `filer_template` reads for `reit`: a company with none of them is never a REIT, on any date.
const PROPERTY_TAGS: [&str; 5] = ["RealEstateInvestmentPropertyNet", "RealEstateInvestmentPropertyAtCost", "RealEstateGrossAtCarryingValue", "NetInvestmentInLeaseExcludingAccruedInterestAfterAllowanceForCreditLoss", "NetInvestmentInLease"];

pub const BANNER_REIT: &str = "REIT model: a screen, not for a decision. It FAILED its point-in-time test (its median is not better than the FFO that stays for 1 year). Off by default.";

pub const NO_DEPRECIATION: &str = "no depreciation tag";
pub const NO_INCOME: &str = "no net income";
pub const NO_SHARES: &str = "no diluted share count";
pub const GAIN_RULE: &str = "the gain rule (sale proceeds and no gain tag)";
pub const NO_NCI_SHARE: &str = "a noncontrolling interest with common equity not above 0";

pub fn universe_tickers() -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    UNIVERSE
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(|l| l.split('#').next().and_then(|l| l.split_whitespace().next()))
        .for_each(|t| {
            seen.insert(t.to_uppercase());
        });
    seen.into_iter().collect()
}

/// The label year of a fiscal year end (the calendar year of the middle of the year).
pub fn label(end: &str) -> i32 {
    super::backtest::add_days(end, -182).get(..4).and_then(|x| x.parse().ok()).unwrap_or(0)
}

/// True when the two ends are one fiscal year apart.
fn follows(from: &str, to: &str) -> bool {
    gap_days(from, to).is_some_and(|g| (350..=380).contains(&g))
}

// ---------------------------------------------------------------------------------------------
// One fiscal year
// ---------------------------------------------------------------------------------------------

/// One fiscal year of a REIT.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReitYear {
    pub end: String,
    pub year: i32,
    /// FFO in dollars and for each diluted share (on the share basis of today), or why the year has none.
    pub ffo: Option<f64>,
    pub ffo_ps: Option<f64>,
    pub why: Option<&'static str>,
    /// Dividend on one common share (on the share basis of today).
    pub dps: Option<f64>,
    /// For the set rule 2.
    pub tax: f64,
    pub pre_tax_cash_income: f64,
    /// For the net asset value: `E` (before the capitalization rate), debt, preferred, noncontrolling, cash, diluted shares.
    pub ebitda: Option<f64>,
    pub debt: Option<f64>,
    pub preferred: f64,
    pub noncontrolling: f64,
    pub cash: f64,
    pub shares: Option<f64>,
}

/// The numbers of one fiscal year from the standard variables (design section 4).
pub fn reit_year(registry: &Registry, p: &PeriodData, basis: &Basis) -> ReitYear {
    let get = |name: &str| p.get(registry, name);
    let factor = |name: &str| basis.factor(p.filed_of(registry, name).or(p.filed.as_deref()).unwrap_or(&p.end));
    let tax = get("income_tax_expense").unwrap_or(0.0);
    let income = get("net_income_to_common").or_else(|| get("net_income").map(|n| n - get("preferred_dividends").unwrap_or(0.0).abs()));
    // the first total depreciation tag (not its formula), else Schedule III, else Depreciation. The company-facts
    // value: the tested model did not use the lines of the 10-K (`da_total`).
    let depreciation = get("da_total_companyfacts")
        .filter(|_| p.source(registry, "da_total_companyfacts").starts_with("us-gaap/"))
        .or_else(|| get("real_estate_depreciation_schedule_iii"))
        .or_else(|| get("depreciation"));
    let impairment = get("real_estate_impairment")
        .or_else(|| get("asset_impairment"))
        .map(f64::abs)
        .unwrap_or_else(|| get("long_lived_impairment_held").unwrap_or(0.0).abs() + get("long_lived_impairment_to_dispose").unwrap_or(0.0).abs());
    let (continuing, discontinued) = (get("gain_on_real_estate_sale"), get("gain_on_disposal_discontinued"));
    let gain = continuing.unwrap_or(0.0) + discontinued.unwrap_or(0.0);
    let proceeds = get("proceeds_sale_real_estate").unwrap_or(0.0).abs().max(get("proceeds_sale_ppe").unwrap_or(0.0).abs());
    let gain_missing = continuing.is_none() && discontinued.is_none() && proceeds > 0.0 && get("total_assets").is_none_or(|a| proceeds > PROCEEDS_SHARE * a);
    let preferred = get("preferred_equity").unwrap_or(0.0).abs();
    let nci = get("noncontrolling_interest").unwrap_or(0.0);
    let common = get("equity").map(|e| e - preferred);
    // the common share of depreciation, gains and impairments
    let share = if nci <= 0.0 { Some(1.0) } else { common.filter(|c| *c > 0.0).map(|c| c / (c + nci)) };
    let shares = get("shares_diluted").filter(|s| *s > 0.0).map(|s| s * factor("shares_diluted"));
    let (ffo, why) = match (income, depreciation, share) {
        (None, _, _) => (None, Some(NO_INCOME)),
        (_, None, _) => (None, Some(NO_DEPRECIATION)),
        _ if gain_missing => (None, Some(GAIN_RULE)),
        (_, _, None) => (None, Some(NO_NCI_SHARE)),
        (Some(i), Some(d), Some(s)) => (Some(i + s * (d - gain + impairment)), None),
    };
    let ffo_ps = ffo.zip(shares).map(|(f, s)| f / s);
    let why = why.or(if shares.is_none() { Some(NO_SHARES) } else { None });
    let dps = get("dividend_per_share").map(|d| d.abs() / factor("dividend_per_share")).or_else(|| {
        let total = get("dividends_paid")?.abs();
        // `PaymentsOfDividends` has all classes of stock
        let all_classes = p.source(registry, "dividends_paid").starts_with("us-gaap/PaymentsOfDividends") && !p.source(registry, "dividends_paid").starts_with("us-gaap/PaymentsOfDividendsCommonStock");
        let common = if all_classes { total - get("preferred_dividends").unwrap_or(0.0).abs() } else { total };
        shares.map(|s| common.max(0.0) / s)
    });
    let income_all = get("net_income_incl_nci").or_else(|| get("net_income").map(|n| n + get("net_income_noncontrolling").unwrap_or(0.0)));
    let ebitda = income_all.zip(depreciation).map(|(n, d)| n + get("interest_expense").unwrap_or(0.0).abs() + tax + d - gain + impairment);
    let debt = get("total_debt").or_else(|| match (get("secured_debt"), get("unsecured_debt")) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    });
    ReitYear {
        end: p.end.clone(),
        year: label(&p.end),
        ffo,
        ffo_ps,
        why,
        dps,
        tax,
        pre_tax_cash_income: income_all.unwrap_or(0.0) + depreciation.unwrap_or(0.0) + tax,
        ebitda,
        debt,
        preferred,
        noncontrolling: nci,
        cash: get("cash_and_equivalents").unwrap_or(0.0),
        shares,
    }
}

// ---------------------------------------------------------------------------------------------
// The data of a date and the set
// ---------------------------------------------------------------------------------------------

/// A company that can be in the set on some date.
pub struct Candidate {
    pub ticker: String,
    pub facts: CompanyFacts,
}

/// The facts of a ticker with a property tag of the template; else `None`.
pub fn candidate_facts(cache: &Path, ticker: &str) -> Option<CompanyFacts> {
    let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, ticker)?).ok()?;
    let gaap = facts.facts.get("us-gaap")?;
    PROPERTY_TAGS.iter().any(|t| gaap.contains_key(*t)).then_some(facts)
}

pub fn load(cache: &Path, tickers: &[String]) -> Vec<Candidate> {
    tickers.par_iter().filter_map(|t| candidate_facts(cache, t).map(|facts| Candidate { ticker: t.clone(), facts })).collect()
}

/// The share basis of one ticker (owned, for the threads).
#[derive(Debug, Clone, Default)]
pub struct Splits {
    pub table: Vec<crate::market::splits::Split>,
}

impl Splits {
    pub fn load(cache: &Path) -> Splits {
        Splits { table: super::share_basis::load_or_warn(cache) }
    }

    pub fn to(&self, cache: &Path, ticker: &str) -> String {
        super::share_basis::to_for(cache, ticker, &self.table)
    }
}

/// One company on a date: the facts filed on or before it.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub template: String,
    pub fail: bool,
    pub currency: String,
    /// Oldest first.
    pub years: Vec<ReitYear>,
}

pub fn view(registry: &Registry, c: &Candidate, cache: &Path, splits: &Splits, date: &str) -> Option<View> {
    let day = mapcheck::dates::parse(date)?;
    let facts = c.facts.filed_up_to(date);
    let report = mapcheck::run::check_facts(registry, &c.ticker, &facts, PERIODS, day, true);
    let company = report.company.as_ref()?;
    let to = splits.to(cache, &c.ticker);
    let basis = Basis { splits: &splits.table, ticker: &c.ticker, to: &to };
    let mut years: Vec<ReitYear> = company.annual.iter().map(|p| reit_year(registry, p, &basis)).collect();
    years.sort_by(|a, b| a.end.cmp(&b.end));
    // the template of the last fiscal year
    let template = company.annual.iter().max_by(|a, b| a.end.cmp(&b.end)).map(|p| filer_template(registry, p).to_string())?;
    Some(View { template, fail: report.status == Status::Fail, currency: report.currency.clone(), years })
}

/// The rules of the set on a date (design section 2). `Err`: why the company is not in the set.
pub fn set_rule(v: &View) -> Result<(), String> {
    if v.template != "reit" {
        return Err(format!("the template on the date is '{}', not reit", v.template));
    }
    if v.fail {
        return Err("the mapping status is FAIL".into());
    }
    if !is_usd(&v.currency) {
        return Err(format!("the values are in {}, not dollars", v.currency));
    }
    let last = &v.years[v.years.len().saturating_sub(TAX_YEARS)..];
    let (tax, base): (f64, f64) = last.iter().fold((0.0, 0.0), |a, y| (a.0 + y.tax, a.1 + y.pre_tax_cash_income));
    if tax > TAX_LIMIT * base.max(0.0) {
        return Err(format!("the income tax of {} years ({:.0}) is above {:.0}% of net income + depreciation + tax ({:.0}): not taxed as a REIT", last.len(), tax, TAX_LIMIT * 100.0, base));
    }
    Ok(())
}

/// The members of the set on a date: (index of the candidate, fiscal years).
pub fn members(registry: &Registry, cands: &[Candidate], cache: &Path, splits: &Splits, date: &str) -> Vec<(usize, Vec<ReitYear>)> {
    cands
        .par_iter()
        .enumerate()
        .filter_map(|(i, c)| view(registry, c, cache, splits, date).filter(|v| set_rule(v).is_ok()).map(|v| (i, v.years)))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The class numbers
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ReitClass {
    /// The median of all growth values.
    pub mu: f64,
    /// `(label year, m(y) - mu)`, oldest first: the common shocks. Only years with `MIN_YEAR_VALUES` values or more.
    pub c: Vec<(i32, f64)>,
    /// The residuals `g - m(y)` of those years.
    pub e: Vec<f64>,
    pub growth_values: usize,
    pub companies: usize,
    pub payout_p10: f64,
    pub payout_p90: f64,
    pub payout_values: usize,
}

/// The growth of FFO a share from the year before, clipped to the limits. `None`: no year before, or its FFO is not above 0.
pub fn growth(years: &[ReitYear], i: usize) -> Option<f64> {
    let y = years.get(i)?;
    let before = years.get(i.checked_sub(1)?)?;
    if !follows(&before.end, &y.end) {
        return None;
    }
    let base = before.ffo_ps.filter(|f| *f > 0.0)?;
    Some((y.ffo_ps? / base - 1.0).clamp(-GROWTH_LIMIT, GROWTH_LIMIT))
}

/// The class numbers from the fiscal years of the members with a label year up to `max_year`. `None`: no growth value, no
/// year with a common shock, or no payout value.
pub fn class_numbers(set: &[&[ReitYear]], max_year: i32) -> Option<ReitClass> {
    let mut by_year: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    let mut payouts = Vec::new();
    let mut companies = 0;
    for years in set {
        let mut any = false;
        for (i, y) in years.iter().enumerate().filter(|(_, y)| y.year <= max_year) {
            if let Some(g) = growth(years, i) {
                by_year.entry(y.year).or_default().push(g);
                any = true;
            }
            if let (Some(d), Some(f)) = (y.dps, y.ffo_ps.filter(|f| *f > 0.0)) {
                payouts.push(d / f);
            }
        }
        companies += usize::from(any);
    }
    let all: Vec<f64> = by_year.values().flatten().copied().collect();
    let mu = median(&all)?;
    let (mut c, mut e) = (Vec::new(), Vec::new());
    for (year, v) in by_year.iter().filter(|(_, v)| v.len() >= MIN_YEAR_VALUES) {
        let m = median(v)?;
        c.push((*year, m - mu));
        e.extend(v.iter().map(|g| g - m));
    }
    if c.is_empty() || payouts.is_empty() {
        return None;
    }
    let p = sorted_copy(&payouts);
    Some(ReitClass { mu, c, e, growth_values: all.len(), companies, payout_p10: percentile(&p, 10.0), payout_p90: percentile(&p, 90.0), payout_values: p.len() })
}

impl ReitClass {
    pub fn text(&self) -> String {
        format!(
            "{} companies, {} growth values; mu {:.2}%; common shocks c (year: %): {}; {} residuals; payout class P10 {:.3}, P90 {:.3} ({} values)",
            self.companies,
            self.growth_values,
            self.mu * 100.0,
            self.c.iter().map(|(y, c)| format!("{y}: {:+.2}", c * 100.0)).collect::<Vec<_>>().join(", "),
            self.e.len(),
            self.payout_p10,
            self.payout_p90,
            self.payout_values
        )
    }

    /// The growth of `years` years of one path: `c` of consecutive years from a random start (circular), and `e` from all
    /// residuals. `width` multiplies `c` and `e` together (1 in the model; the simulation uses others).
    pub fn draw(&self, rng: &mut Pcg64, years: usize, width: f64) -> Vec<f64> {
        let pick = |rng: &mut Pcg64, n: usize| rng.bounded(n as u64 - 1).expect("fewer than 2^32 values") as usize;
        let start = pick(rng, self.c.len());
        (0..years)
            .map(|t| {
                let c = self.c[(start + t) % self.c.len()].1;
                let e = if self.e.is_empty() { 0.0 } else { self.e[pick(rng, self.e.len())] };
                (self.mu + width * (c + e)).max(-1.0)
            })
            .collect()
    }

    /// `f(T+t) / f(T)`, t = 1 to `years`, for `paths` paths from `seed`.
    pub fn ratio_paths(&self, years: usize, paths: usize, seed: u64, width: f64) -> Vec<Vec<f64>> {
        let mut rng = Pcg64::new(seed);
        (0..paths)
            .map(|_| {
                let mut f = 1.0;
                self.draw(&mut rng, years, width)
                    .into_iter()
                    .map(|g| {
                        f *= 1.0 + g;
                        f
                    })
                    .collect()
            })
            .collect()
    }
}

/// The payout of a company: the own median of dividend / FFO of the last `PAYOUT_YEARS` fiscal years up to the end of
/// `years`, cut to the class P10 and P90 and not above 1. `None`: one of these years has no FFO above 0 or no dividend.
pub fn payout(years: &[ReitYear], class: &ReitClass) -> Option<f64> {
    if years.len() < PAYOUT_YEARS {
        return None;
    }
    let last = &years[years.len() - PAYOUT_YEARS..];
    if !last.windows(2).all(|w| follows(&w[0].end, &w[1].end)) {
        return None;
    }
    let own: Option<Vec<f64>> = last.iter().map(|y| Some(y.dps? / y.ffo_ps.filter(|f| *f > 0.0)?)).collect();
    Some(median(&own?)?.max(class.payout_p10).min(class.payout_p90).min(1.0))
}

// ---------------------------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------------------------

/// The inputs of the value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    pub f0: f64,
    pub payout: f64,
    pub k: f64,
    /// The growth after the last year.
    pub g_terminal: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Value {
    pub value: f64,
    pub pv_terminal: f64,
}

impl Form {
    /// `V = sum p f(t) / (1+k)^t + p f(N) (1+gT) / (k-gT) / (1+k)^N` for the growth values of the years 1 to N.
    pub fn value(&self, growth: &[f64]) -> Result<Value, String> {
        if self.k - self.g_terminal < MIN_K_MINUS_G {
            return Err(format!("k - g is {:.2} points (k {:.2}%, g {:.2}%): below 1 point", (self.k - self.g_terminal) * 100.0, self.k * 100.0, self.g_terminal * 100.0));
        }
        if self.f0 <= 0.0 {
            return Err("FFO a share of the last fiscal year is not above 0".into());
        }
        let (mut f, mut disc, mut sum) = (self.f0, 1.0, 0.0);
        for g in growth {
            f *= 1.0 + g;
            disc *= 1.0 + self.k;
            sum += self.payout * f / disc;
        }
        let pv_terminal = self.payout * f * (1.0 + self.g_terminal) / (self.k - self.g_terminal) / disc;
        Ok(Value { value: sum + pv_terminal, pv_terminal })
    }
}

/// The net asset value check (a table, design section 4).
#[derive(Debug, Clone, PartialEq)]
pub struct Nav {
    /// `(capitalization rate, value for each share)`.
    pub rows: Vec<(f64, f64)>,
    /// The capitalization rate that the price implies (a measurement).
    pub implied: Option<f64>,
}

pub fn nav(y: &ReitYear, price: Option<f64>) -> Option<Nav> {
    let (e, debt, shares) = (y.ebitda?, y.debt?, y.shares?);
    let claims = debt + y.preferred + y.noncontrolling - y.cash;
    let rows = CAP_RATES.iter().map(|&c| (c, (e / c - claims) / shares)).collect();
    let implied = price.filter(|p| *p > 0.0).map(|p| p * shares + claims).filter(|v| *v > 0.0).map(|v| e / v);
    Some(Nav { rows, implied })
}

// ---------------------------------------------------------------------------------------------
// The model of one company
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ReitModel {
    pub form: Form,
    /// The growth values of the years 1 to N with all shocks off: `mu`.
    pub years: usize,
    pub class: ReitClass,
    pub beta: f64,
    pub rf: f64,
    pub end: String,
    pub nav: Option<Nav>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Values {
    pub at_means: f64,
    pub terminal_share: f64,
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub mean: f64,
    pub k_minus: Result<f64, String>,
    pub k_plus: Result<f64, String>,
}

impl ReitModel {
    pub fn evaluate(&self, paths: usize, seed: u64) -> Result<Values, String> {
        let flat = vec![self.class.mu; self.years];
        let means = self.form.value(&flat)?;
        let mut rng = Pcg64::new(seed);
        let mut v = Vec::with_capacity(paths);
        for _ in 0..paths.max(1) {
            v.push(self.form.value(&self.class.draw(&mut rng, self.years, 1.0))?.value);
        }
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let s = sorted_copy(&v);
        let shifted = |dk: f64| Form { k: self.form.k + dk, ..self.form }.value(&flat).map(|x| x.value);
        Ok(Values {
            at_means: means.value,
            terminal_share: means.pv_terminal / means.value,
            p10: percentile(&s, 10.0),
            p50: percentile(&s, 50.0),
            p90: percentile(&s, 90.0),
            mean,
            k_minus: shifted(-0.01),
            k_plus: shifted(0.01),
        })
    }
}

/// The model of one company from its fiscal years and the class numbers. `Err`: why there is no value.
pub fn build_form(years: &[ReitYear], class: &ReitClass, market: &Market, rules: &Rules) -> Result<ReitModel, String> {
    let last = years.last().ok_or("no fiscal year")?;
    let f0 = last.ffo_ps.ok_or_else(|| format!("no FFO in the last fiscal year {}: {}", last.end, last.why.unwrap_or("")))?;
    if f0 <= 0.0 {
        return Err("FFO a share of the last fiscal year is not above 0".into());
    }
    let p = payout(years, class).ok_or_else(|| format!("fewer than {PAYOUT_YEARS} years in sequence of FFO above 0 and dividend"))?;
    let mut warnings = Vec::new();
    // the cost of equity and the long-run growth: the rule of the automatic model
    let rf_long = market.curve.as_ref().map_or(DEFAULT_RF, |c| c.zero10);
    if market.curve.is_none() {
        warnings.push(format!("no GSW yield curve: the risk-free rate is the default {:.2}%", DEFAULT_RF * 100.0));
    }
    let rf = rules.rf_fixed.unwrap_or(rf_long);
    let beta = market.beta.as_ref().map_or_else(
        || {
            warnings.push("no price history of the ticker and of the market index in the cache: beta is 1.0".into());
            1.0
        },
        |b| b.adjusted,
    );
    let k = rf + beta * rules.erp.0;
    let g_terminal = class.mu.min(terminal_mean_growth(rules, rf_long));
    // section 7, point 5: an abnormal base year
    let recent: Vec<f64> = years.iter().rev().take(3).filter_map(|y| y.ffo_ps).collect();
    if let Some(m) = median(&recent).filter(|m| *m > 0.0) {
        if (f0 / m - 1.0).abs() > BASE_WARNING {
            warnings.push(format!("ABNORMAL BASE YEAR: FFO a share {f0:.2} is more than {:.0}% from the median of the last 3 years ({m:.2}). The value starts from it.", BASE_WARNING * 100.0));
        }
    }
    let form = Form { f0, payout: p, k, g_terminal };
    let model = ReitModel { form, years: rules.years, class: class.clone(), beta, rf, end: last.end.clone(), nav: nav(last, market.price), warnings };
    form.value(&vec![class.mu; model.years])?;
    Ok(model)
}

/// The model of a ticker on a date: the class from the set of the lists on that date, then the company. A ticker outside
/// the lists that passes the two rules gets a value too.
pub fn build(cache: &Path, ticker: &str, date: &str, market: &Market, rules: &Rules) -> Result<ReitModel, String> {
    let registry = Registry::embedded()?;
    let splits = Splits::load(cache);
    let own = Candidate { ticker: ticker.to_string(), facts: candidate_facts(cache, ticker).ok_or("no company facts with a property tag of the template reit")? };
    let v = view(&registry, &own, cache, &splits, date).ok_or("no fiscal year on the date")?;
    set_rule(&v)?;
    let cands = load(cache, &universe_tickers());
    let set = members(&registry, &cands, cache, &splits, date);
    let slices: Vec<&[ReitYear]> = set.iter().map(|(_, y)| y.as_slice()).collect();
    let class = class_numbers(&slices, i32::MAX).ok_or("no class numbers of the REITs on this date")?;
    build_form(&v.years, &class, market, rules)
}

/// The text of `fa dcf auto` for a REIT with `reit_model` on.
pub fn render(m: &ReitModel, v: &Values, price: Option<f64>, paths: usize, seed: u64) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let pct = |x: f64| x * 100.0;
    let _ = writeln!(s, "\nREIT VALUE: dividend from funds from operations a share ({paths} paths, seed {seed}); there is no path model file for this template");
    let _ = writeln!(s, "  {BANNER_REIT}");
    for w in &m.warnings {
        let _ = writeln!(s, "  WARNING: {w}");
    }
    let _ = writeln!(s, "  FFO a share {:.2} (fiscal year to {}), payout {:.3}, k {:.2}% (risk-free {:.2}%, beta {:.3}), growth after year {} {:.2}%", m.form.f0, m.end, m.form.payout, pct(m.form.k), pct(m.rf), m.beta, m.years, pct(m.form.g_terminal));
    let _ = writeln!(s, "  class: {}", m.class.text());
    let _ = writeln!(s, "  value at the means ${:.2} for each share (terminal share {:.1}%)", v.at_means, pct(v.terminal_share));
    let show = |r: &Result<f64, String>| r.as_ref().map_or_else(|x| format!("no value ({x})"), |x| format!("${x:.2}"));
    let _ = writeln!(s, "  P10 ${:.2} | P50 ${:.2} | P90 ${:.2} | mean ${:.2} (FFO shocks); value at k + 1 point {} | at k - 1 point {}", v.p10, v.p50, v.p90, v.mean, show(&v.k_plus), show(&v.k_minus));
    match &m.nav {
        Some(n) => {
            let _ = writeln!(s, "  net asset value check (no rate is chosen): {}", n.rows.iter().map(|(c, x)| format!("at {:.0}% ${x:.2}", pct(*c))).collect::<Vec<_>>().join(" | "));
            if let Some(c) = n.implied {
                let _ = writeln!(s, "  the capitalization rate that the price implies: {:.2}% (a measurement)", pct(c));
            }
        }
        None => {
            let _ = writeln!(s, "  net asset value check: no table (no debt, income, depreciation or share count)");
        }
    }
    if let Some(p) = price {
        let _ = writeln!(s, "  for comparison only: the price ${p:.2}; value at the means over price {:.2}; the price is not an input", v.at_means / p);
    }
    s
}
