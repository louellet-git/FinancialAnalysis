//! The share count of a company with outside units (design `analysis/priors/outside_units_design_2026-12-23.md`):
//! value for each share = equity value / (A + B + d - U). The counts are the standard variables of `mapcheck::units`, all of one
//! balance date. Off by default (rule `outside_units`): the test of the design did not run. No price is an input.

use super::auto::{AutoInputs, Rules, YearData};
use super::outside_owners::{cut_part, profits, raw_part, Candidate, CHECK_LIMIT};
use super::share_basis::Basis;
use crate::market::splits::Split;
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use mapcheck::units::{LISTED_SHARES, OUTSIDE_UNITS, OUTSIDE_UNITS_MEAN, UNITS_IN_DILUTION, UNIT_DILUTION};
use std::path::Path;

/// With no line that shows units in the diluted count, a dilution of this share of the mean units or more can hold them (a
/// judgement). It changes no value.
pub const HELD_LIMIT: f64 = 0.9;
/// A balance date and a fiscal year end this near are one year.
const NEAR_DAYS: i64 = 14;

/// The counts of one balance date, on the share basis of the price file.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitCounts {
    pub end: String,
    /// The filing date of the 10-K.
    pub filed: String,
    /// A.
    pub listed: f64,
    /// B.
    pub units: f64,
    pub units_mean: f64,
    /// d.
    pub dilution: f64,
    /// U: the units that a line of the earnings per share shows in the diluted count.
    pub in_dilution: f64,
    pub source: String,
}

impl UnitCounts {
    /// U: the units that the dilution already holds, never more than d.
    pub fn held(&self) -> f64 {
        self.in_dilution.min(self.dilution).max(0.0)
    }

    /// No line shows units in the diluted count, but the dilution is large enough to hold them.
    pub fn can_hold_units(&self) -> bool {
        self.held() == 0.0 && self.units_mean > 0.0 && self.dilution >= HELD_LIMIT * self.units_mean
    }

    /// A + B + d - U.
    pub fn count(&self) -> f64 {
        self.listed + self.units + self.dilution - self.held()
    }

    /// B / (A + B).
    pub fn part(&self) -> f64 {
        self.units / (self.listed + self.units)
    }

    /// The counts from the variables of a period (`None`: a variable has no value).
    pub fn from_period(registry: &Registry, p: &PeriodData, basis: &Basis) -> Option<UnitCounts> {
        let filed = p.filed.clone()?;
        let factor = basis.factor(&filed);
        let get = |name: &str| p.get(registry, name).map(|v| v * factor);
        let out = UnitCounts {
            end: p.end.clone(),
            listed: get(LISTED_SHARES)?,
            units: get(OUTSIDE_UNITS)?,
            units_mean: get(OUTSIDE_UNITS_MEAN)?,
            dilution: get(UNIT_DILUTION)?,
            in_dilution: get(UNITS_IN_DILUTION)?,
            source: p.source(registry, OUTSIDE_UNITS).to_string(),
            filed,
        };
        (out.listed > 0.0 && out.units > 0.0 && out.count().is_finite()).then_some(out)
    }
}

/// Put the counts of the 10-K into the inputs, as they were known on `date`. Call it only with the rule on.
pub fn attach(inputs: &mut [AutoInputs], cache: &Path, date: &str, splits: &[Split]) -> Result<(), String> {
    let registry = Registry::embedded()?;
    for i in inputs {
        let to = super::share_basis::to_for(cache, &i.ticker, splits);
        let basis = Basis { splits, ticker: &i.ticker, to: &to };
        i.outside_units = mapcheck::units::period(&registry, cache, &i.ticker, date).and_then(|p| UnitCounts::from_period(&registry, &p, &basis));
    }
    Ok(())
}

/// The counts that the model uses: the rule is on, the template is `standard` and the 10-K is that of the latest fiscal year.
pub fn applied<'a>(inputs: &'a AutoInputs, rules: &Rules) -> Option<&'a UnitCounts> {
    let u = inputs.outside_units.as_ref().filter(|_| rules.outside_units && inputs.template == "standard")?;
    let days = |d: &str| mapcheck::dates::parse(d.get(..10)?);
    let last = days(&inputs.years.last()?.end)?;
    ((days(&u.end)? - last).abs() <= NEAR_DAYS).then_some(u)
}

/// Other outside owners beside the units: the outside part of the profit of the last year less B / (A + B), when it is at or
/// above the limit of A-053. It changes no value.
pub fn other_owners(years: &[YearData], u: &UnitCounts) -> Option<String> {
    let last = cut_part(raw_part(&profits(years), Candidate::LastYear)?);
    let rest = last - u.part();
    (rest >= CHECK_LIMIT - 1e-12).then(|| format!("the outside owners had {last:.2} of the profit of the last year and the units are {:.2} of the shares and units: other outside owners have a claim that the value does not take out", u.part()))
}

/// The warning of a company whose counts the model uses. `old`: the warning of A-053, which stays when the diluted count can hold
/// units.
pub fn warning(years: &[YearData], u: &UnitCounts, old: Option<String>) -> Option<String> {
    if u.can_hold_units() {
        let text = "the diluted count can hold units (no line of the earnings per share shows it): the value for each share can be too low";
        return Some(match old {
            Some(old) => format!("{text}; {old}"),
            None => text.to_string(),
        });
    }
    other_owners(years, u)
}

/// The row of `--explain`.
pub fn explain(u: &UnitCounts) -> String {
    let m = |x: f64| format!("{:.1}M", x / 1e6);
    format!("listed shares A {} + outside units B {} + dilution d {} - units in d {} = {}; B / (A + B) {:.3}", m(u.listed), m(u.units), m(u.dilution), m(u.held()), m(u.count()), u.part())
}

#[cfg(test)]
#[path = "outside_units_tests.rs"]
mod tests;
