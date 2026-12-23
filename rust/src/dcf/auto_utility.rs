//! The value model of a regulated utility (template `utility`): the excess return on book equity of `excess_return.rs`,
//! filled from the company and from the class of the utilities (ticket `T-20261120-evaluator-utility`; design
//! `analysis/priors/utility_value_model_design_2026-11-30.md`; model document `docs/models/utility-excess-return.md`).
//!
//! The class numbers are computed here from the company-years of the utilities that were filed on or before the date of the
//! model (`class_numbers`). No number of the study is copied. The numbers:
//! - the class median ROE (the cell mean of `mu`),
//! - the P10 and P90 of the payout (dividends + buybacks; the cut of the own payout),
//! - `phi`, `sigma` and `tau`: `fit_ar1` of `calibrate.rs` on the pairs of consecutive ROE values (`phi` is the within estimate
//!   with the Nickell correction, `sigma` its residual, `tau` the spread of the company means less the noise),
//! - the weight of the own mean `w = tau^2 / (tau^2 + sigma^2 mvf(phi, n))` (the rule of `auto.rs`), with `n` the number of
//!   ROE values of the company.
//!
//! The price of the stock is never an input.

use super::auto::*;
use super::auto_cli::map_inputs_raw;
use super::calibrate::{fit_ar1, mean_variance_factor, Pair, MIN_OBS, MIN_UNITS};
use super::excess_return::{Excess, ExcessError, Parts, Sim};
use super::stats::{median, percentile, sorted_copy};
use std::path::Path;

/// The years of the own payout (the median of the last years).
pub const PAYOUT_YEARS: usize = 5;
/// A ROE outside this range is not used (a wrong tag or a near-zero equity; the study of the class, B4).
pub const ROE_LIMITS: (f64, f64) = (-0.30, 0.40);
/// Fiscal years (and quarters) that the mapping reads for the class numbers: all that the facts have.
pub const CLASS_PERIODS: usize = 40;
/// The two lists in which the class members are looked for (the study set; survivorship: today's index members).
pub const UNIVERSE: [&str; 2] = [include_str!("../../mapcheck/universe/sp500.txt"), include_str!("../../mapcheck/universe/next500.txt")];

/// The tickers of the two lists, no double.
pub fn universe_tickers() -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    UNIVERSE
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(|l| l.split('#').next().and_then(|l| l.split_whitespace().next()))
        .map(str::to_uppercase)
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// One company: the ROE and the payout of each fiscal year
// ---------------------------------------------------------------------------------------------

/// One fiscal year of a utility.
#[derive(Debug, Clone, PartialEq)]
pub struct RoeYear {
    pub end: String,
    /// The filing date of the year (`YearData::filed`).
    pub filed: String,
    /// The calendar year of the middle of the fiscal year (the label of the panel).
    pub year: i32,
    /// Net income to common over the common equity of the year before; `None`: no year before in sequence, a value missing,
    /// or the ROE is outside `ROE_LIMITS`.
    pub roe: Option<f64>,
    /// Payout: (dividends + buybacks) / net income to common. `None`: no dividends value or net income not above 0. It is
    /// the gross payout, not net of share issues: the value is a value for each share on the shares of today, and new shares sold
    /// near their value add no value to the old shares (correction of the head, 2026-11-30).
    pub payout: Option<f64>,
    /// The same net of the share issues (a check against the study; not used by the model).
    pub net_payout: Option<f64>,
    /// Common equity of the year end.
    pub equity: Option<f64>,
    /// The diluted share count of the year (the count of the model).
    pub shares: Option<f64>,
}

pub(super) fn gap_days(from: &str, to: &str) -> Option<i64> {
    Some(mapcheck::dates::parse(to.get(..10)?)? - mapcheck::dates::parse(from.get(..10)?)?)
}

/// The ROE and the payout of each fiscal year (oldest first, one row for each year of `years`).
pub fn roe_years(years: &[YearData]) -> Vec<RoeYear> {
    roe_years_in(years, ROE_LIMITS)
}

/// `roe_years` with the limits of a class: a ROE outside `limits` is not used.
pub fn roe_years_in(years: &[YearData], limits: (f64, f64)) -> Vec<RoeYear> {
    let mut out = Vec::with_capacity(years.len());
    for (i, y) in years.iter().enumerate() {
        let before = i.checked_sub(1).map(|j| &years[j]).filter(|p| gap_days(&p.end, &y.end).is_some_and(|g| (350..=380).contains(&g)));
        let roe = match (y.net_income_common, before.and_then(|p| p.equity_common)) {
            (Some(ni), Some(b)) if b > 0.0 => Some(ni / b).filter(|r| *r > limits.0 && *r < limits.1),
            _ => None,
        };
        let (payout, net_payout) = match (y.net_income_common, y.dividends) {
            (Some(ni), Some(d)) if ni > 0.0 => {
                let gross = d + y.buybacks.unwrap_or(0.0);
                (Some(gross / ni), Some((gross - y.stock_issuance.unwrap_or(0.0)) / ni))
            }
            _ => (None, None),
        };
        out.push(RoeYear { end: y.end.clone(), filed: y.filed.clone(), year: super::backtest::add_days(&y.end, -182).get(..4).and_then(|x| x.parse().ok()).unwrap_or(0), roe, payout, net_payout, equity: y.equity_common, shares: y.shares });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The class numbers
// ---------------------------------------------------------------------------------------------

/// The numbers of the class of the utilities on one date.
#[derive(Debug, Clone, PartialEq)]
pub struct UtilityClass {
    /// The date: only company-years filed on or before it are in (empty: no filter).
    pub as_of: String,
    pub companies: usize,
    /// ROE values (company-years).
    pub roe_obs: usize,
    /// Pairs of two ROE values in sequence (the AR(1) sample).
    pub pairs: usize,
    pub median_roe: f64,
    /// The payout (dividends + buybacks): median, P10, P90 over the company-years.
    pub payout_median: f64,
    pub payout_p10: f64,
    pub payout_p90: f64,
    /// The same net of share issues (a check; not used).
    pub net_p10: f64,
    pub net_p90: f64,
    pub phi: f64,
    pub phi_se: f64,
    pub sigma: f64,
    /// The spread of the true company means (the noise taken out).
    pub tau: f64,
}

/// The class numbers of a set of utilities `(ticker, fiscal years)`. Only the years that were filed on or before `as_of`
/// (a year with no filing date is not used) and have a label year from `min_year` to `max_year` enter; `None` for no filter.
/// `None` back: the sample is smaller than the least size of a cell of the table (`MIN_OBS` pairs, `MIN_UNITS` companies).
pub fn class_numbers(set: &[(String, Vec<RoeYear>)], as_of: Option<&str>, min_year: Option<i32>, max_year: Option<i32>) -> Option<UtilityClass> {
    class_numbers_from(set, as_of, min_year, max_year, MIN_OBS)
}

/// `class_numbers` with a different least number of pairs (the insurer class: `MIN_UNITS` companies is its only minimum).
pub fn class_numbers_from(set: &[(String, Vec<RoeYear>)], as_of: Option<&str>, min_year: Option<i32>, max_year: Option<i32>, min_pairs: usize) -> Option<UtilityClass> {
    let keep = |y: &RoeYear| as_of.is_none_or(|d| !y.filed.is_empty() && y.filed.as_str() <= d) && min_year.is_none_or(|m| y.year >= m) && max_year.is_none_or(|m| y.year <= m);
    let mut roes = Vec::new();
    let (mut payouts, mut nets) = (Vec::new(), Vec::new());
    let mut pairs: Vec<Pair> = Vec::new();
    let mut companies = 0usize;
    for (unit, (_, years)) in set.iter().enumerate() {
        let years: Vec<&RoeYear> = years.iter().filter(|y| keep(y)).collect();
        if years.iter().any(|y| y.roe.is_some() || y.payout.is_some()) {
            companies += 1;
        }
        for (k, y) in years.iter().enumerate() {
            roes.extend(y.roe);
            payouts.extend(y.payout);
            nets.extend(y.net_payout);
            let prev = k.checked_sub(1).map(|j| years[j]).filter(|p| gap_days(&p.end, &y.end).is_some_and(|g| (350..=380).contains(&g)));
            if let (Some(x), Some(yv)) = (prev.and_then(|p| p.roe), y.roe) {
                let w = k.checked_sub(2).map(|j| years[j]).filter(|p| prev.is_some_and(|q| gap_days(&p.end, &q.end).is_some_and(|g| (350..=380).contains(&g)))).and_then(|p| p.roe);
                pairs.push(Pair { unit: unit as u32, year: y.year, x, y: yv, w, size: 0, template: 0 });
            }
        }
    }
    let units = pairs.iter().map(|p| p.unit).collect::<std::collections::BTreeSet<_>>().len();
    if pairs.len() < min_pairs || units < MIN_UNITS || payouts.is_empty() {
        return None;
    }
    let fit = fit_ar1(&pairs)?;
    let (roes, payouts, nets) = (sorted_copy(&roes), sorted_copy(&payouts), sorted_copy(&nets));
    Some(UtilityClass {
        as_of: as_of.unwrap_or("").to_string(),
        companies,
        roe_obs: roes.len(),
        pairs: pairs.len(),
        median_roe: percentile(&roes, 50.0),
        payout_median: percentile(&payouts, 50.0),
        payout_p10: percentile(&payouts, 10.0),
        payout_p90: percentile(&payouts, 90.0),
        net_p10: percentile(&nets, 10.0),
        net_p90: percentile(&nets, 90.0),
        phi: fit.fe_corrected.phi,
        phi_se: fit.fe_corrected.phi_se,
        sigma: fit.fe_corrected.sigma,
        tau: fit.mean_sd_units,
    })
}

impl UtilityClass {
    /// The weight of the own mean of a company with `n` ROE values: `tau^2 / (tau^2 + sigma^2 mvf(phi, n))` (0 for no value).
    pub fn own_weight(&self, n: usize) -> f64 {
        let phi = self.phi.clamp(-0.9, 0.99);
        let tau2 = self.tau * self.tau;
        let noise = self.sigma * self.sigma * mean_variance_factor(phi, n as f64);
        if n == 0 || tau2 + noise <= 0.0 { 0.0 } else { tau2 / (tau2 + noise) }
    }

    /// One text line for a report.
    pub fn text(&self) -> String {
        format!(
            "{} companies, {} ROE values, {} pairs; median ROE {:.2}%; payout (dividends + buybacks) median {:.3}, P10 {:.3}, P90 {:.3} (net of share issues: P10 {:.3}, P90 {:.3}); phi {:.3} (se {:.3}), sigma {:.2} points, tau {:.2} points; weight of the own mean with 11 values {:.3}",
            self.companies, self.roe_obs, self.pairs, self.median_roe * 100.0, self.payout_median, self.payout_p10, self.payout_p90, self.net_p10, self.net_p90, self.phi, self.phi_se, self.sigma * 100.0, self.tau * 100.0, self.own_weight(11)
        )
    }
}

/// The ROE series of the utilities among `tickers` on a date: the facts filed on or before `as_of` (the template is judged on
/// the latest fiscal year of those facts), all fiscal years. Two stages: one fiscal year for the template of each ticker, then
/// all years of the utilities.
pub fn utility_series(cache: &Path, tickers: &[String], as_of_day: i64, jobs: Option<usize>) -> Result<Vec<(String, Vec<RoeYear>)>, super::DcfError> {
    let as_of = mapcheck::dates::format(as_of_day);
    let (first, _) = map_inputs_raw(cache, tickers, as_of_day, Some(&as_of), 1, jobs)?;
    let members: Vec<String> = first.iter().filter(|i| i.template == "utility").map(|i| i.ticker.clone()).collect();
    let (all, _) = map_inputs_raw(cache, &members, as_of_day, Some(&as_of), CLASS_PERIODS, jobs)?;
    Ok(all.iter().map(|i| (i.ticker.clone(), roe_years(&i.years))).collect())
}

/// The class numbers on a date from the two universe lists (`UNIVERSE`) in the cache.
pub fn class_at(cache: &Path, as_of_day: i64, jobs: Option<usize>) -> Result<Option<UtilityClass>, super::DcfError> {
    let as_of = mapcheck::dates::format(as_of_day);
    Ok(class_numbers(&utility_series(cache, &universe_tickers(), as_of_day, jobs)?, Some(&as_of), None, None))
}

/// Give each input of the template `utility` the class numbers on the date. Nothing is read when no input is a utility.
pub fn attach_class(inputs: &mut [AutoInputs], cache: &Path, as_of_day: i64, jobs: Option<usize>) {
    if !inputs.iter().any(|i| i.template == "utility") {
        return;
    }
    match class_at(cache, as_of_day, jobs) {
        Ok(Some(class)) => inputs.iter_mut().filter(|i| i.template == "utility").for_each(|i| i.utility_class = Some(class.clone())),
        Ok(None) => eprintln!("fa: the class numbers of the utilities are not available (fewer company-years than the least cell of the table): a utility has no value"),
        Err(x) => eprintln!("fa: the class numbers of the utilities: {x}"),
    }
}

// ---------------------------------------------------------------------------------------------
// One company: the model
// ---------------------------------------------------------------------------------------------

/// The excess-return model of one utility and the numbers behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct UtilityModel {
    /// The inputs of the form, in dollars (`b0` is the common equity).
    pub ex: Excess,
    /// The diluted share count of the value for each share.
    pub shares: f64,
    pub class: UtilityClass,
    /// The ROE values of the own history, their mean, and the weight of the mean in `mu`.
    pub roe_n: usize,
    pub roe_mean: f64,
    pub weight: f64,
    /// The own median payout (`None`: no value) before the cut.
    pub payout_own: Option<f64>,
    pub beta: f64,
    pub rf: f64,
    pub erp: f64,
    pub revenue: f64,
    pub end: String,
    pub balance_end: String,
    /// The pool of shock pairs of the yield form (`ex.payout_yield`); empty for a utility and a bank.
    pub pool: Vec<(f64, f64)>,
    /// The AOCI at the date of the balance sheet (insurer only).
    pub aoci: Option<f64>,
}

/// The parts of the value of a model for each share, with the paths and the two shifts of `k`.
#[derive(Debug, Clone, PartialEq)]
pub struct UtilityValue {
    /// Value for each share at the means, and the parts.
    pub at_means: f64,
    pub book: f64,
    pub pv_spreads: f64,
    pub pv_terminal: f64,
    pub terminal_share: f64,
    /// The paths (ROE shocks), for each share.
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub mean: f64,
    pub terminal_share_paths: f64,
    /// Value at the means with `k` one point lower and one point higher (`Err`: the refusal text).
    pub k_minus: Result<f64, String>,
    pub k_plus: Result<f64, String>,
    /// `k - g`.
    pub spread: f64,
    pub values: Vec<f64>,
}

impl UtilityValue {
    /// The flags of the report: a terminal share above 60% of the value, or `k - g` below 2 points.
    pub fn flags(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.terminal_share > 0.60 {
            v.push("terminal share above 60%");
        }
        if self.spread < 0.02 {
            v.push("k - g below 2 points");
        }
        v
    }
}

impl UtilityModel {
    /// The value for each share at the means.
    pub fn at_means(&self) -> Result<Parts, ExcessError> {
        self.ex.at_means()
    }

    /// The value for each share, the paths, and the shifts of `k` by one point.
    pub fn evaluate(&self, paths: usize, seed: u64) -> Result<UtilityValue, ExcessError> {
        let m = self.at_means()?;
        let sim: Sim = if self.ex.payout_yield.is_some() { self.ex.simulate_pool(&self.pool, paths, seed)? } else { self.ex.simulate(paths, seed)? };
        let s = self.shares;
        let shifted = |dk: f64| Excess { k: self.ex.k + dk, ..self.ex }.at_means().map(|p| p.value / s).map_err(|x| x.to_string());
        Ok(UtilityValue {
            at_means: m.value / s,
            book: m.book / s,
            pv_spreads: m.pv_spreads / s,
            pv_terminal: m.pv_terminal / s,
            terminal_share: m.terminal_share(),
            p10: sim.p10 / s,
            p50: sim.p50 / s,
            p90: sim.p90 / s,
            mean: sim.mean / s,
            terminal_share_paths: sim.terminal_share,
            k_minus: shifted(-0.01),
            k_plus: shifted(0.01),
            spread: self.ex.k - self.ex.growth(),
            values: sim.values.iter().map(|v| v / s).collect(),
        })
    }
}

/// The numbers of one company that the class does not give: the long-run ROE, the first ROE and the payout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnFit {
    pub roe_n: usize,
    pub roe_mean: f64,
    /// The weight of the own mean in `mu`.
    pub weight: f64,
    pub mu: f64,
    /// The ROE of the last fiscal year of the history.
    pub r0: Option<f64>,
    /// The own median payout of the last `PAYOUT_YEARS` years (`None`: no value).
    pub payout_own: Option<f64>,
    /// The payout of the model: the own median (else the class median), cut to the class P10 and P90.
    pub payout: f64,
}

/// The own numbers of a company from its fiscal years (oldest first; the caller has cut the years that are not known on the
/// date). `mu = w own mean + (1 - w) class median`; the payout is the own median of the last years cut to the class P10 and P90.
pub fn own_fit(series: &[RoeYear], class: &UtilityClass) -> OwnFit {
    own_fit_capped(series, class, None)
}

/// `own_fit` with a cap of the weight of the own mean (the bank model: the slope of the two halves; `None`: no cap).
pub fn own_fit_capped(series: &[RoeYear], class: &UtilityClass, cap: Option<f64>) -> OwnFit {
    let roes: Vec<f64> = series.iter().filter_map(|y| y.roe).collect();
    let weight = cap.map_or(class.own_weight(roes.len()), |c| class.own_weight(roes.len()).min(c));
    let roe_mean = if roes.is_empty() { class.median_roe } else { roes.iter().sum::<f64>() / roes.len() as f64 };
    let mu = weight * roe_mean + (1.0 - weight) * class.median_roe;
    let own: Vec<f64> = series.iter().rev().take(PAYOUT_YEARS).filter_map(|y| y.payout).collect();
    let payout_own = median(&own);
    OwnFit {
        roe_n: roes.len(),
        roe_mean,
        weight,
        mu,
        r0: series.last().and_then(|y| y.roe),
        payout_own,
        payout: payout_own.unwrap_or(class.payout_median).clamp(class.payout_p10, class.payout_p90),
    }
}

fn pct(x: f64) -> String {
    format!("{:.2}%", x * 100.0)
}

/// The texts and the numbers that a class of companies gives to the excess-return evaluator (`build_excess`).
pub struct ExcessSpec<'a> {
    /// `utility` or `bank`: the size of the summary.
    pub kind: &'static str,
    /// The class numbers (`None`: not available on the date; `no_class` is the text of the refusal).
    pub class: Option<&'a UtilityClass>,
    pub no_class: &'a str,
    /// A ROE outside these limits is not used.
    pub roe_limits: (f64, f64),
    /// The cap of the weight of the own mean (`own_fit_capped`).
    pub weight_cap: Option<f64>,
    /// The standard deviation of the shock `x` of the class (0: no shock).
    pub sigma_x: f64,
    /// The yield form of the insurer (`auto_insurer.rs`): the shrink target is the class mean, the payout is a yield on the
    /// equity, the shocks are pairs of a pool. `None`: utility and bank.
    pub yields: Option<&'a super::auto_insurer::InsurerClass>,
    pub model_text: &'a str,
    pub model_doc: &'a str,
    pub formula: &'a str,
    pub class_source: &'a str,
    pub payout_source: &'a str,
    /// The rule of the weight of the own mean.
    pub weight_rule: &'a str,
}

/// Make the model of a utility. `Err`: the same refusals as the path model (currency, data, FAIL), no class numbers, no common
/// equity above 0, no share count, a history shorter than `rules.min_years`, or `k - g` below 1 point (`Refusal::Excess`).
pub fn build_utility(inputs: &AutoInputs, market: &Market, rules: &Rules) -> Result<AutoModel, Refusal> {
    let spec = ExcessSpec {
        kind: "utility",
        class: inputs.utility_class.as_ref(),
        no_class: "no class numbers of the utilities on this date (fewer company-years than the least cell of the table)",
        roe_limits: ROE_LIMITS,
        weight_cap: None,
        sigma_x: 0.0,
        yields: None,
        model_text: "excess return on common equity (template utility)",
        model_doc: "docs/models/utility-excess-return.md",
        formula: "V = B0 + sum (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^N; TV = B(N) (mu - k) / (k - g)",
        class_source: "the utilities of the two universe lists, fiscal years filed on or before the date",
        payout_source: "(dividends_paid + repurchases_common_stock) / net income to common, the last 5 years (gross: share issues are not counted)",
        weight_rule: "w = tau^2 / (tau^2 + sigma^2 mvf)",
    };
    build_excess(inputs, market, rules, &spec)
}

/// The class-neutral evaluator: the excess-return model of a company from its fiscal years (`AutoInputs::years`), its balance
/// sheet and the numbers of its class (`ExcessSpec`).
pub fn build_excess(inputs: &AutoInputs, market: &Market, rules: &Rules, spec: &ExcessSpec) -> Result<AutoModel, Refusal> {
    if !is_usd(&inputs.currency) {
        return Err(Refusal::Currency(inputs.currency.clone()));
    }
    if inputs.status == "ERROR" {
        return Err(Refusal::NoData(inputs.error.clone().unwrap_or_else(|| "the data cannot be read".into())));
    }
    if inputs.status == "FAIL" {
        let fails: Vec<String> = inputs.findings.iter().filter(|x| x.severity == "FAIL").map(|x| format!("{} ({})", x.code, x.detail)).collect();
        return Err(Refusal::Fail(fails.join("; ")));
    }
    let class = spec.class.ok_or_else(|| Refusal::NoPriors(spec.no_class.into()))?;
    let balance = inputs.balance.as_ref().ok_or_else(|| Refusal::Missing(vec!["balance sheet".into()]))?;
    let mut warnings: Vec<String> = Vec::new();
    // the history: the years filed on or before the date of the model
    let series: Vec<RoeYear> = roe_years_in(&inputs.years, spec.roe_limits).into_iter().filter(|y| market.as_of.is_empty() || (!y.filed.is_empty() && y.filed.as_str() <= market.as_of.as_str())).collect();
    if series.len() < rules.min_years {
        return Err(Refusal::ShortHistory(format!("{} fiscal years filed on or before the date; {} are needed", series.len(), rules.min_years)));
    }
    let mut missing: Vec<String> = Vec::new();
    let b0 = balance.equity_common.filter(|b| *b > 0.0).unwrap_or_else(|| {
        missing.push("equity (common equity above 0)".into());
        0.0
    });
    if balance.shares.is_none() {
        missing.push("shares_diluted".into());
    }
    if !missing.is_empty() {
        return Err(Refusal::Missing(missing));
    }
    let shares = share_count(balance, rules.shares_latest, &mut warnings);

    // the ROE process: the own mean shrunk to the class median, the first step from the last ROE; the payout
    let OwnFit { mut roe_n, mut roe_mean, weight: mut w, mut mu, r0, payout_own, payout } = own_fit_capped(&series, class, spec.weight_cap);
    let yields = spec.yields.map(|c| (c, super::auto_insurer::own_numbers(&inputs.years, c)));
    if let Some((_, o)) = &yields {
        (roe_n, roe_mean, w, mu) = (o.roe_n, o.roe_mean, o.weight, o.mu);
    }
    let r0 = r0.unwrap_or(mu);
    if roe_n < 3 {
        warnings.push(format!("the ROE history has {roe_n} values: the long-run ROE is mostly the class median"));
    }
    if yields.as_ref().map_or(payout_own.is_none(), |(_, o)| o.d_own.is_none()) {
        warnings.push("no payout value in the last 5 years: the payout is the class median".into());
    }
    // the cost of equity (the rule of the path model: the 10-year zero yield + beta x the premium) and the growth cap L (A-001)
    let rf_long = market.curve.as_ref().map_or(DEFAULT_RF, |c| c.zero10);
    if market.curve.is_none() {
        warnings.push(format!("no GSW yield curve: the risk-free rate is the default {} (a fixed rate)", pct(DEFAULT_RF)));
    }
    let rf = rules.rf_fixed.unwrap_or(rf_long);
    let beta = match &market.beta {
        Some(b) => b.adjusted,
        None => {
            warnings.push("no price history of the ticker and of the market index in the cache: beta is 1.0".into());
            1.0
        }
    };
    let k = rf + beta * rules.erp.0;
    let g_cap = terminal_mean_growth(rules, rf_long);
    let ex = Excess { b0, r0, mu, phi: class.phi, sigma: class.sigma, sigma_x: spec.sigma_x, payout, payout_yield: yields.as_ref().map(|(_, o)| o.d), k, g_cap, years: rules.years };
    let last = series.last().expect("the history is not empty");
    let revenue = inputs.years.iter().rev().find(|y| y.end == last.end).and_then(|y| y.revenue).unwrap_or(0.0);
    let model = UtilityModel { ex, shares, class: class.clone(), roe_n, roe_mean, weight: w, payout_own, beta, rf, erp: rules.erp.0, revenue, end: last.end.clone(), balance_end: balance.end.clone(), pool: yields.as_ref().map_or_else(Vec::new, |(c, _)| c.pool.clone()), aoci: None };
    let means = model.at_means().map_err(|x| Refusal::Excess(x.to_string()))?;
    if means.value <= 0.0 {
        warnings.push("the value at the means is not above 0".into());
    }

    let g = ex.growth();
    let mut rows: Vec<ExplainRow> = Vec::new();
    let mut row = |input: &str, value: String, source: &str, rule: &str| rows.push(ExplainRow { input: input.into(), value, source: source.into(), rule: rule.into() });
    row("model", spec.model_text.into(), spec.model_doc, spec.formula);
    row("class numbers", yields.as_ref().map_or_else(|| class.text(), |(c, _)| c.text()), spec.class_source, "computed by the code on the date (no number of the study is copied)");
    row(
        "common equity B0",
        format!("${:.2}B at {}", b0 / 1e9, balance.end),
        if yields.is_some() { "equity less preferred_equity less AOCI of the latest 10-K or 10-Q" } else { "equity less preferred_equity of the latest 10-K or 10-Q" },
        "book value of common equity, without preferred stock; noncontrolling interests are not in `equity`",
    );
    row("shares", format!("{:.1}M", shares / 1e6), "shares_diluted (the rule of the path model)", "the same count rule as the path model");
    row(
        "ROE: history",
        format!("{} values, mean {}; last {}", roe_n, pct(roe_mean), series.last().and_then(|y| y.roe).map_or("none".into(), pct)),
        "net_income_to_common over the equity of the year before, fiscal years filed on or before the date",
        &format!("a value outside {:+.0}% to {:+.0}% is not used", spec.roe_limits.0 * 100.0, spec.roe_limits.1 * 100.0),
    );
    let target = if yields.is_some() { "class mean" } else { "class median" };
    row("ROE: long run mu", pct(mu), &format!("own mean and {target}"), &format!("{} = {w:.3}; mu = w own mean + (1 - w) {target}", spec.weight_rule));
    let shock = if yields.is_some() { "r(t) = mu + phi (r(t-1) - mu) + e; (e, u) is one past pair of the class" } else { "r(t) = mu + phi (r(t-1) - mu) + e, e ~ N(0, sigma^2)" };
    row("ROE: process", format!("phi {:.3}, sigma {}, first value {}", class.phi, pct(class.sigma), pct(phi_first(&ex))), "class numbers", shock);
    let (name, text) = match &yields {
        Some((c, o)) => ("payout yield d", format!("{} (own median {}; class P10 {}, P90 {})", pct(o.d), o.d_own.map_or("none".into(), pct), pct(c.d_p10), pct(c.d_p90))),
        None => ("payout", format!("{:.3} (own median {}; class P10 {:.3}, P90 {:.3})", payout, payout_own.map_or("none".into(), |x| format!("{x:.3}")), class.payout_p10, class.payout_p90)),
    };
    row(name, text, spec.payout_source, "the own median, cut to the class P10 and P90");
    row(
        "cost of equity k",
        format!("{} = {} + {:.3} x {}", pct(k), pct(rf), beta, pct(rules.erp.0)),
        if market.curve.is_some() { "GSW curve of the cache; beta 2/3 raw + 1/3 of 1 (weekly returns against SPY)" } else { "default rate" },
        "the rule of the path model (10-year zero yield + beta x ERP); no floor on the beta",
    );
    row("growth after year N", format!("{} (cap L {})", pct(g), pct(g_cap)), "record A-001 (L = the lower of the 10-year zero yield and the growth of the economy); retention", if yields.is_some() { "g = min(L, mu - d); a model with k - g below 1 point has no value" } else { "g = min(L, mu (1 - pi)); a model with k - g below 1 point has no value" });
    row("k - g", pct(k - g), "model", "refusal below 1 point; flag below 2 points");
    let summary = Summary {
        base_revenue: revenue,
        base_end: last.end.clone(),
        shares,
        beta,
        equity_weight: 1.0,
        size: spec.kind.into(),
        growth_obs: roe_n,
        rf,
        erp: rules.erp.0,
        kd_spread: rules.kd_spread,
        ..Default::default()
    };
    Ok(AutoModel { toml: String::new(), rows, warnings, summary, utility: Some(Box::new(model)) })
}

/// The first ROE of the path at the means: `mu + phi (r0 - mu)`.
fn phi_first(ex: &Excess) -> f64 {
    ex.mu + ex.phi * (ex.r0 - ex.mu)
}
