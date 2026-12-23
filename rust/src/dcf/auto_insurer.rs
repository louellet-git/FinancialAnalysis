//! The value model of an insurer: the excess return on common equity WITHOUT accumulated other comprehensive income (AOCI),
//! in the yield form of `excess_return.rs` (ticket `T-20261119-evaluator-insurer`; design
//! `analysis/priors/insurer_value_model_design_2026-12-23.md`, sections 10 and 11 win; model document
//! `docs/models/insurer-value.md`; records A-049 and A-050). The evaluator is `auto_utility::build_excess`; this file gives it
//! the set, the fiscal years, the numbers of the class and the pool of shock pairs.
//!
//! The facts are cut at the date of the model: only a fact that was filed on or before the date is read. The price of the
//! stock is never an input.

use super::auto::*;
use super::auto_bank::{dividends_to_common, full_fade, sic_of};
use super::auto_cli::MAP_PERIODS;
use super::auto_utility::*;
use super::excess_return::Excess;
use super::stats::{median, percentile, sorted_copy};
use mapcheck::checks::filer_template;
use mapcheck::facts::{CompanyFacts, Forms};
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

/// The SIC codes of the set. A company with no SIC code in the store is not removed.
pub const SIC_RANGE: std::ops::RangeInclusive<u32> = 6300..=6499;
/// A ROE outside these limits is not used in an estimate. The real values of the point-in-time test have no limits.
pub const INSURER_ROE_LIMITS: (f64, f64) = (-1.0, 1.0);
/// The three lists of the class (survivorship: the names of today).
pub const INSURER_UNIVERSE: [&str; 3] = [include_str!("../../mapcheck/universe/sp500.txt"), include_str!("../../mapcheck/universe/next500.txt"), include_str!("../../mapcheck/universe/next1000.txt")];
/// The label of the output while the point-in-time test is not run.
pub const BANNER_INSURER: &str = "The point-in-time test of the insurer model has no result: a screen, not for a decision. The price is for comparison only.";

/// The tickers of the three lists, no double.
pub fn insurer_tickers() -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    INSURER_UNIVERSE
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(|l| l.split('#').next().and_then(|l| l.split_whitespace().next()))
        .map(str::to_uppercase)
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The fiscal years of one company
// ---------------------------------------------------------------------------------------------

/// One fiscal year of an insurer that has an equity without AOCI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InsurerYear {
    /// The year of the automatic model. `equity_common` is `B` = equity - preferred equity - AOCI; `dividends` holds the
    /// dividends to COMMON (0 when no line has a value); `buybacks` is 0 when no line has a value.
    pub y: YearData,
    pub aoci: f64,
}

/// The fiscal years with `B` (oldest first). The AOCI rule (design section 3): the parent tag (`accumulated_oci`); else the
/// AOCI of the year before + `comprehensive_income` - `net_income`; else the year has no row. Never zero.
pub fn insurer_years(registry: &Registry, periods: &[PeriodData]) -> Vec<InsurerYear> {
    let basis = super::share_basis::Basis { splits: &[], ticker: "", to: "" };
    let mut out = Vec::new();
    let mut before: Option<(String, f64)> = None;
    for p in periods {
        let previous = before.as_ref().filter(|(end, _)| gap_days(end, &p.end).is_some_and(|g| (350..=380).contains(&g))).map(|(_, a)| *a);
        let rolled = previous.zip(p.get(registry, "comprehensive_income").zip(p.get(registry, "net_income"))).map(|(a, (ci, ni))| a + ci - ni);
        let aoci = p.get(registry, "accumulated_oci").or(rolled);
        before = aoci.map(|a| (p.end.clone(), a));
        let Some(aoci) = aoci else { continue };
        let mut y = YearData::from_period(registry, p, &basis);
        let Some(common) = y.equity_common else { continue };
        y.equity_common = Some(common - aoci);
        y.dividends = Some(dividends_to_common(registry, p).unwrap_or(0.0));
        y.buybacks = Some(y.buybacks.unwrap_or(0.0));
        out.push(InsurerYear { y, aoci });
    }
    out
}

/// The fiscal years of a company from the facts filed on or before `as_of` (`None`: all facts), with the template of the
/// latest fiscal year of those facts.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub template: &'static str,
    /// The end of the latest fiscal year of the facts (it can have no row).
    pub last_end: String,
    pub years: Vec<InsurerYear>,
}

pub fn view(registry: &Registry, facts: &CompanyFacts, as_of: Option<&str>) -> Option<View> {
    let cut;
    let facts = match as_of {
        Some(date) => {
            cut = facts.filed_up_to(date);
            &cut
        }
        None => facts,
    };
    let periods: Vec<PeriodData> = mapcheck::facts::period_ends(facts, &registry.anchors, Forms::Annual, None).iter().map(|end| mapcheck::mapper::resolve_period_with(registry, facts, end, Forms::Annual, None)).collect();
    let last = periods.last()?;
    Some(View { template: filer_template(registry, last), last_end: last.end.clone(), years: insurer_years(registry, &periods) })
}

/// The tags that `filer_template` needs for `insurer`: a company with none of them can never be an insurer, on any date.
const INSURER_TAGS: [&str; 4] = ["PremiumsEarnedNet", "PolicyholderAccountBalance", "LiabilityForFuturePolicyBenefits", "SeparateAccountsLiability"];

/// The facts of a ticker that can be in the set: a us-gaap filer with a SIC code of the set (or none) and a tag of the
/// template.
pub fn candidate_facts(cache: &Path, ticker: &str) -> Option<CompanyFacts> {
    sic_rule(sic_of(cache, ticker)).ok()?;
    let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, ticker)?).ok()?;
    let gaap = facts.facts.get("us-gaap")?;
    INSURER_TAGS.iter().any(|t| gaap.contains_key(*t)).then_some(facts)
}

/// The second rule of the set: the SIC code of today, when the store has one.
pub fn sic_rule(sic: Option<u32>) -> Result<(), String> {
    match sic {
        Some(s) if !SIC_RANGE.contains(&s) => Err(format!("SIC {s}: the insurer model takes SIC 6300 to 6499 (or no code in the store)")),
        _ => Ok(()),
    }
}

/// The two rules of the set on the date: the template on the date and the SIC code of today.
pub fn set_rule(template: &str, sic: Option<u32>) -> Result<(), String> {
    if template != "insurer" {
        return Err(format!("the template on the date is '{template}', not insurer"));
    }
    sic_rule(sic)
}

// ---------------------------------------------------------------------------------------------
// The class numbers and the pool
// ---------------------------------------------------------------------------------------------

/// The payout yield of each row: (dividends to common + buybacks) / `B` of the year before. `None`: no year before in
/// sequence, or `B` not above 0.
pub fn yields(years: &[YearData]) -> Vec<Option<f64>> {
    years
        .iter()
        .enumerate()
        .map(|(i, y)| {
            let before = i.checked_sub(1).map(|j| &years[j]).filter(|p| gap_days(&p.end, &y.end).is_some_and(|g| (350..=380).contains(&g)));
            let b = before.and_then(|p| p.equity_common).filter(|b| *b > 0.0)?;
            Some((y.dividends.unwrap_or(0.0) + y.buybacks.unwrap_or(0.0)) / b)
        })
        .collect()
}

/// The class needs `MIN_UNITS` (25) companies with a pair. It has no least number of pairs: the least cell of the calibration
/// table (150 pairs) is above the data of the insurers at the first cut of the test (A-049).
const MIN_PAIRS: usize = 0;

/// The numbers of the class of the insurers on one date.
#[derive(Debug, Clone, PartialEq)]
pub struct InsurerClass {
    /// `phi`, `sigma`, `tau`, the median ROE (`auto_utility::class_numbers`).
    pub base: UtilityClass,
    /// The mean ROE of the company-years: the target of the shrink.
    pub mean_roe: f64,
    pub d_p10: f64,
    pub d_median: f64,
    pub d_p90: f64,
    /// The pairs `(e, u)` of the past company-years: the centred ROE residual and `d(t)` less the company mean.
    pub pool: Vec<(f64, f64)>,
    /// `(label year, e / standard deviation of e of the company)`: the input of the common part of the simulation.
    pub standardized: Vec<(i32, f64)>,
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// The class numbers of a set of insurers `(ticker, rows)`: every row is used (the caller cuts the facts at the date).
/// `None`: fewer than 25 companies with a pair, or no pair for the pool.
///
/// The residual of a pair: `e = (r - rbar_y) - phi (r_before - rbar_x)`, with the means over the pairs of the company and
/// `phi` of the class; a company with one pair gives no residual. `e` is centred over the pool. `u = d(t)` less the mean of
/// `d` of the company over all its years.
pub fn insurer_class(set: &[(String, Vec<InsurerYear>)]) -> Option<InsurerClass> {
    let plain: Vec<(String, Vec<YearData>)> = set.iter().map(|(t, rows)| (t.clone(), rows.iter().map(|r| r.y.clone()).collect())).collect();
    let roes: Vec<(String, Vec<RoeYear>)> = plain.iter().map(|(t, ys)| (t.clone(), roe_years_in(ys, INSURER_ROE_LIMITS))).collect();
    let base = class_numbers_from(&roes, None, None, None, MIN_PAIRS)?;
    let (mut all_roe, mut all_d) = (Vec::new(), Vec::new());
    let mut pool: Vec<(f64, f64)> = Vec::new();
    let mut standardized = Vec::new();
    for ((_, years), (_, series)) in plain.iter().zip(&roes) {
        let d = yields(years);
        all_roe.extend(series.iter().filter_map(|y| y.roe));
        let own_d: Vec<f64> = d.iter().flatten().copied().collect();
        all_d.extend(own_d.iter().copied());
        let pairs: Vec<(i32, f64, f64, f64)> = (1..series.len())
            .filter(|&k| gap_days(&series[k - 1].end, &series[k].end).is_some_and(|g| (350..=380).contains(&g)))
            .filter_map(|k| Some((series[k].year, series[k - 1].roe?, series[k].roe?, d[k]?)))
            .collect();
        if pairs.len() < 2 {
            continue;
        }
        let (mx, my) = (mean(&pairs.iter().map(|p| p.1).collect::<Vec<_>>()), mean(&pairs.iter().map(|p| p.2).collect::<Vec<_>>()));
        let e: Vec<f64> = pairs.iter().map(|p| (p.2 - my) - base.phi * (p.1 - mx)).collect();
        let me = mean(&e);
        let sd = (e.iter().map(|x| (x - me) * (x - me)).sum::<f64>() / (e.len() - 1) as f64).sqrt();
        for (p, e) in pairs.iter().zip(&e) {
            pool.push((*e, p.3 - mean(&own_d)));
            if sd > 0.0 {
                standardized.push((p.0, *e / sd));
            }
        }
    }
    if pool.is_empty() || all_d.is_empty() {
        return None;
    }
    let centre = mean(&pool.iter().map(|p| p.0).collect::<Vec<_>>());
    pool.iter_mut().for_each(|p| p.0 -= centre);
    let d = sorted_copy(&all_d);
    Some(InsurerClass { base, mean_roe: mean(&all_roe), d_p10: percentile(&d, 10.0), d_median: percentile(&d, 50.0), d_p90: percentile(&d, 90.0), pool, standardized })
}

impl InsurerClass {
    pub fn text(&self) -> String {
        format!(
            "{} companies, {} ROE values; mean ROE {:.2}% (median {:.2}%); payout yield median {:.2}%, P10 {:.2}%, P90 {:.2}%; phi {:.3}, sigma {:.2} points, tau {:.2} points; {} pairs (e, u) in the pool",
            self.base.companies, self.base.roe_obs, self.mean_roe * 100.0, self.base.median_roe * 100.0, self.d_median * 100.0, self.d_p10 * 100.0, self.d_p90 * 100.0, self.base.phi, self.base.sigma * 100.0, self.base.tau * 100.0, self.pool.len()
        )
    }
}

// ---------------------------------------------------------------------------------------------
// The numbers of one company
// ---------------------------------------------------------------------------------------------

/// The numbers of one company. `years` is the window of the model (the last `MAP_PERIODS` rows), oldest first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InsurerOwn {
    pub roe_n: usize,
    pub roe_mean: f64,
    /// The weight of the own mean: the variance rule of the utility model, no cap.
    pub weight: f64,
    /// `w` x own mean + `(1 - w)` x class mean.
    pub mu: f64,
    pub r0: Option<f64>,
    /// The own median of the payout yield of the last `PAYOUT_YEARS` years.
    pub d_own: Option<f64>,
    /// The yield of the model: the own median (else the class median), cut to the class P10 and P90.
    pub d: f64,
}

pub fn own_numbers(years: &[YearData], class: &InsurerClass) -> InsurerOwn {
    let series = roe_years_in(years, INSURER_ROE_LIMITS);
    let roes: Vec<f64> = series.iter().filter_map(|y| y.roe).collect();
    let weight = class.base.own_weight(roes.len());
    let roe_mean = if roes.is_empty() { class.mean_roe } else { mean(&roes) };
    let own: Vec<f64> = yields(years).iter().rev().take(PAYOUT_YEARS).filter_map(|x| *x).collect();
    let d_own = median(&own);
    InsurerOwn { roe_n: roes.len(), roe_mean, weight, mu: weight * roe_mean + (1.0 - weight) * class.mean_roe, r0: series.last().and_then(|y| y.roe), d_own, d: d_own.unwrap_or(class.d_median).clamp(class.d_p10, class.d_p90) }
}

// ---------------------------------------------------------------------------------------------
// The model
// ---------------------------------------------------------------------------------------------

/// The data of one insurer of the set on the date of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct InsurerData {
    /// The inputs from the facts filed on or before the date; `years` and `balance.equity_common` are on the base without AOCI.
    pub inputs: AutoInputs,
    /// The AOCI at the date of the balance sheet.
    pub aoci: f64,
    /// `None`: fewer than 25 companies with a pair.
    pub class: Option<InsurerClass>,
}

/// The insurer step of `AutoInputs`: the data of a member of the set, or the reason why the company is not in it.
pub type InsurerAttach = Result<InsurerData, String>;

/// The window of the model: the last `MAP_PERIODS` rows.
pub fn window(rows: &[InsurerYear]) -> Vec<YearData> {
    rows[rows.len().saturating_sub(MAP_PERIODS)..].iter().map(|r| r.y.clone()).collect()
}

/// The inputs of a member on the date, and the AOCI of its balance sheet. The AOCI of the balance sheet is the tag at that
/// date; without it the balance sheet of the last fiscal year with a row is used.
#[allow(clippy::too_many_arguments)]
fn member(registry: &Registry, cache: &Path, ticker: &str, facts: &CompanyFacts, rows: &[InsurerYear], splits: &[crate::market::splits::Split], as_of: &str, day: i64) -> (AutoInputs, f64) {
    let report = mapcheck::run::check_ticker_filed(registry, cache, ticker, CLASS_PERIODS, day, true, Some(as_of));
    let to = super::share_basis::to_for(cache, ticker, splits);
    let mut inputs = inputs_from_report(registry, &report, splits, &to);
    inputs.years = window(rows);
    let mut aoci = 0.0;
    if let Some(balance) = inputs.balance.as_mut() {
        let cut = facts.filed_up_to(as_of);
        let at = |forms: Forms| mapcheck::mapper::resolve_period_with(registry, &cut, &balance.end, forms, None).get(registry, "accumulated_oci");
        match at(Forms::Quarterly).or_else(|| at(Forms::Annual)) {
            Some(a) => {
                aoci = a;
                balance.equity_common = balance.equity_common.map(|e| e - a);
            }
            None => {
                if let Some(last) = rows.last() {
                    aoci = last.aoci;
                    balance.equity_common = last.y.equity_common;
                    balance.end.clone_from(&last.y.end);
                }
            }
        }
    }
    (inputs, aoci)
}

/// Give each input of the template `insurer` its insurer data on the date, or the reason why it is not in the set. The class
/// is the members of the set in the three lists. Nothing is read when no input is an insurer. The caller calls this only
/// with `insurer_model` on.
pub fn attach_insurer(inputs: &mut [AutoInputs], cache: &Path, as_of_day: i64, jobs: Option<usize>) {
    if !inputs.iter().any(|i| i.template == "insurer") {
        return;
    }
    let mut run = || {
        if let Err(x) = attach_all(inputs, cache, as_of_day) {
            eprintln!("fa: the data of the insurers: {x}");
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
    let gate = |ticker: &str| -> Result<(CompanyFacts, View), String> {
        let sic = sic_of(cache, ticker);
        sic_rule(sic)?;
        let none = || "no company facts with a tag of the template insurer".to_string();
        let facts = candidate_facts(cache, ticker).ok_or_else(none)?;
        let v = view(&registry, &facts, Some(&as_of)).ok_or_else(none)?;
        set_rule(v.template, sic)?;
        Ok((facts, v))
    };
    let set: BTreeMap<String, Vec<InsurerYear>> = insurer_tickers().par_iter().filter_map(|t| gate(t).ok().map(|(_, v)| (t.clone(), v.years))).collect();
    let set: Vec<(String, Vec<InsurerYear>)> = set.into_iter().collect();
    let class = insurer_class(&set);
    for i in inputs.iter_mut().filter(|i| i.template == "insurer") {
        let data = gate(&i.ticker).map(|(facts, v)| {
            let (inputs, aoci) = member(&registry, cache, &i.ticker, &facts, &v.years, &splits, &as_of, as_of_day);
            InsurerData { inputs, aoci, class: class.clone() }
        });
        i.insurer = Some(Box::new(data));
    }
    Ok(())
}

/// Make the model of a company of the template `insurer` with the insurer step (`AutoInputs::insurer`). A company outside
/// the set: `Refusal::InsurerSet`. A member: the refusals of `build_excess`.
pub fn build_insurer(inputs: &AutoInputs, market: &Market, rules: &Rules) -> Result<AutoModel, Refusal> {
    let data = match inputs.insurer.as_deref() {
        Some(Ok(d)) => d,
        other => {
            return Err(match other {
                Some(Err(why)) => Refusal::InsurerSet(why.clone()),
                _ => Refusal::Template("insurer".into()),
            })
        }
    };
    let class = data.class.as_ref();
    let spec = ExcessSpec {
        kind: "insurer",
        class: class.map(|c| &c.base),
        no_class: "no class numbers of the insurers on this date (fewer than 25 companies with a pair of ROE values)",
        roe_limits: INSURER_ROE_LIMITS,
        weight_cap: None,
        sigma_x: 0.0,
        yields: class,
        model_text: "excess return on common equity without AOCI (insurer)",
        model_doc: "docs/models/insurer-value.md",
        formula: "V = B0 + sum (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^N; B(t) = B(t-1) (1 + r(t) - d(t)); TV = B(N) (mu - k) / (k - g)",
        class_source: "the insurers of the set in sp500, next500 and next1000, facts filed on or before the date",
        payout_source: "(dividends to common + repurchases_common_stock) / B at the start of the year, the last 5 years",
        weight_rule: "w = tau^2 / (tau^2 + sigma^2 mvf)",
    };
    let mut model = build_excess(&data.inputs, market, rules, &spec)?;
    let u = model.utility.as_mut().expect("build_excess gives the model");
    u.aoci = Some(data.aoci);
    let ex: Excess = u.ex;
    let shares = u.shares;
    let with_aoci = Excess { b0: ex.b0 + data.aoci, ..ex }.at_means().map_or_else(|x| x.to_string(), |p| format!("${:.2}", p.value / shares));
    let mut row = |input: &str, value: String, source: &str, rule: &str| model.rows.push(ExplainRow { input: input.into(), value, source: source.into(), rule: rule.into() });
    row("the set", "in the set".into(), "template insurer on the date; SIC 6300 to 6499 (the code of today) or no code", "record A-050");
    row("insurer: AOCI", format!("${:.2}B", data.aoci / 1e9), "accumulated_oci; for a year without it: the year before + comprehensive_income - net_income", "B = equity - preferred equity - AOCI (record A-050)");
    row("insurer: value with AOCI in B(0)", format!("{with_aoci} for each share"), "model", "information only: the same ROE and payout yield");
    row("insurer: value with a full fade", format!("${:.2} for each share", full_fade(&ex) / shares), "model", "information only: the ROE goes to k, no terminal value");
    model.warnings.push("the class is the insurers of the lists of today (survivor bias), and the SIC code is the code of today".into());
    model.warnings.push("the base has no AOCI: it does not show the loss of a rise of the interest rates".into());
    Ok(model)
}
