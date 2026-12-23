//! The base of the automatic model at the last quarter (`Rules::base_roll`, design
//! `analysis/priors/base_four_quarters_design_2026-12-22.md`).
//!
//! `rolled(k) = fiscal year(k) + year to date(k + 1) - year to date(k)`: the four quarters that end on the date of the last 10-Q,
//! and the same four quarters one, two, ... years before. The builder reads the rolled years in place of the fiscal years;
//! nothing else of the model changes. When the roll is not possible, the fiscal years stay, with the reason.

use super::auto::YearData;
use mapcheck::mapper::ScopeRevenue;

/// The limits of the roll. Fixed by judgment in the design, before the data (record A-047).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollLimits {
    /// The two year-to-date periods differ by this many days at most.
    pub days: i64,
    /// The fiscal-year revenue may differ from the fiscal-year revenue in the scope of the year to date by this share at most.
    pub scope: f64,
    /// The rolled history may be this many years shorter than the fiscal history.
    pub shorter: usize,
}

impl Default for RollLimits {
    fn default() -> Self {
        RollLimits { days: 10, scope: 0.01, shorter: 2 }
    }
}

/// The year-to-date values of one quarter (`mapcheck::mapper::YtdPeriod` in the variables of the model).
#[derive(Debug, Clone, PartialEq)]
pub struct YtdYear {
    /// Flows from the start of the fiscal year; balances and counts of the quarter end.
    pub y: YearData,
    pub days: i64,
    /// The other filed values of the revenue of this period and of its fiscal year.
    pub scope: ScopeRevenue,
}

/// Why the model keeps the fiscal years.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NoRoll {
    NoLater10Q,
    MissingFlow,
    Length,
    Scope,
    ShortHistory,
}

impl NoRoll {
    pub fn text(self) -> &'static str {
        match self {
            NoRoll::NoLater10Q => "no 10-Q after the last fiscal year",
            NoRoll::MissingFlow => "a year-to-date value of the revenue, the operating cash flow or the capex is missing",
            NoRoll::Length => "the two year-to-date periods do not have the same length",
            NoRoll::Scope => "the fiscal year and its year to date do not have the same scope (the filer gave one of them again with a different revenue)",
            NoRoll::ShortHistory => "the rolled history is too short",
        }
    }
}

impl YtdYear {
    /// The factor that brings the revenue of this period to the scope of `fy_revenue`, the revenue of its fiscal year that the model reads:
    /// that revenue over the fiscal-year revenue in the scope of this period. 1 when the two are equal inside the limit. `None`: no 10-K has it.
    pub fn to_scope_of(&self, fy_revenue: Option<f64>, l: &RollLimits) -> Option<f64> {
        let same = |a: f64, b: f64| (a - b).abs() <= l.scope * b.abs();
        let restated = !same(self.y.revenue?, self.scope.first?);
        let year = if restated { self.scope.year_after } else { self.scope.year_before }.filter(|y| *y > 0.0)?;
        let fy = fy_revenue.filter(|r| *r > 0.0)?;
        Some(if same(year, fy) { 1.0 } else { fy / year })
    }
}

/// One rolled year from the fiscal year `fy`, the year to date after it (`now`) and the same period one year before (`old`).
/// `latest`: this is the base year, which needs the operating cash flow and the capex; a year of the history needs the revenue only.
pub fn roll_one(fy: &YearData, now: Option<&YtdYear>, old: Option<&YtdYear>, latest: bool, l: &RollLimits) -> Result<YearData, NoRoll> {
    let (Some(now), Some(old)) = (now, old) else { return Err(if latest && now.is_none() { NoRoll::NoLater10Q } else { NoRoll::MissingFlow }) };
    let sum = |f: &dyn Fn(&YearData) -> Option<f64>| -> Option<f64> { Some(f(fy)? + f(&now.y)? - f(&old.y)?) };
    let revenue = sum(&|y| y.revenue).filter(|r| *r > 0.0).ok_or(NoRoll::MissingFlow)?;
    let fy_revenue = fy.revenue.filter(|r| *r > 0.0).ok_or(NoRoll::MissingFlow)?;
    let (operating_cash_flow, capex) = (sum(&|y| y.operating_cash_flow), sum(&|y| y.capex));
    if latest && (operating_cash_flow.is_none() || capex.is_none()) {
        return Err(NoRoll::MissingFlow);
    }
    if (now.days - old.days).abs() > l.days {
        return Err(NoRoll::Length);
    }
    // a flow with no year-to-date value keeps its share of the revenue of the fiscal year
    let or_share = |f: &dyn Fn(&YearData) -> Option<f64>| sum(f).or_else(|| f(fy).map(|v| v * revenue / fy_revenue));
    // the purchases of businesses: no value is 0 (`YearData::acq_spend`)
    let spend = |second: bool| (fy.acq_spend(second) + now.y.acq_spend(second) - old.y.acq_spend(second)).max(0.0);
    let (first, both) = (spend(false), spend(true));
    let any_first = [fy, &now.y, &old.y].iter().any(|y| y.acquisitions.is_some());
    Ok(YearData {
        end: now.y.end.clone(),
        filed: now.y.filed.clone(),
        revenue: Some(revenue),
        operating_cash_flow,
        capex,
        sbc: or_share(&|y| y.sbc),
        interest: or_share(&|y| y.interest),
        income_tax: or_share(&|y| y.income_tax),
        pretax_income: or_share(&|y| y.pretax_income),
        acquisitions: any_first.then_some(first),
        acquisitions_second: (both - first > 1e-9 * both.max(1.0)).then_some(both - first),
        interest_income: or_share(&|y| y.interest_income),
        dividends: or_share(&|y| y.dividends),
        net_income_common: or_share(&|y| y.net_income_common),
        buybacks: or_share(&|y| y.buybacks),
        stock_issuance: or_share(&|y| y.stock_issuance),
        // the balances and the counts are those of the quarter end
        ..now.y.clone()
    })
}

/// The factors on the year-to-date revenue of the older years of the rolled history (`rolled`: its number of years), newest first.
pub fn factors(years: &[YearData], ytd: &[Option<YtdYear>], rolled: usize, l: &RollLimits) -> Vec<f64> {
    years.iter().rev().zip(ytd.iter().skip(1)).take(rolled).skip(1).filter_map(|(fy, p)| p.as_ref()?.to_scope_of(fy.revenue, l)).collect()
}

/// The rolled years, oldest first. `ytd[i]` is the year to date after the fiscal year `years[n - 1 - i]` (`mapcheck::mapper::ytd_chain`).
/// The history stops at the first year that cannot roll. `chain_len` gives the number of years in sequence that the model can use.
pub fn roll(years: &[YearData], ytd: &[Option<YtdYear>], min_years: usize, l: &RollLimits, chain_len: &dyn Fn(&[YearData]) -> usize) -> Result<Vec<YearData>, NoRoll> {
    // each year to date has the scope of its fiscal year: the base year as filed, an older year with the factor on its revenue
    let mut ytd = ytd.to_vec();
    for (i, fy) in years.iter().rev().enumerate() {
        let Some(p) = ytd.get_mut(i + 1) else { break };
        match p.as_ref().and_then(|p| p.to_scope_of(fy.revenue, l)) {
            Some(f) if i > 0 => p.iter_mut().for_each(|p| p.y.revenue = p.y.revenue.map(|r| r * f)),
            Some(1.0) => {}
            _ if i == 0 && p.as_ref().is_some_and(|p| p.y.revenue.is_some()) => return Err(NoRoll::Scope),
            _ => *p = None,
        }
    }
    let at = |i: usize| ytd.get(i).and_then(Option::as_ref);
    let mut out = Vec::new();
    for (i, fy) in years.iter().rev().enumerate() {
        match roll_one(fy, at(i), at(i + 1), i == 0, l) {
            Ok(y) => out.push(y),
            Err(why) if i == 0 => return Err(why),
            Err(_) => break,
        }
    }
    out.reverse();
    let n = chain_len(&out);
    if out.is_empty() || n < min_years || n + l.shorter < chain_len(years) {
        return Err(NoRoll::ShortHistory);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "auto_roll_tests.rs"]
mod tests;
