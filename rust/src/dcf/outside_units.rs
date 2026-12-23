//! The share count of a company with outside units (design `analysis/priors/outside_units_design_2026-12-23.md`):
//! value for each share = equity value / (A + B + d - U). The counts are the standard variables of `mapcheck::units`, all of one
//! balance date. Off by default (rule `outside_units`): the test of the design did not run. No price is an input.

use super::auto::{AutoInputs, Rules, YearData};
use super::outside_owners::{cut_part, profits, raw_part, Candidate, CHECK_LIMIT};
use super::share_basis::Basis;
use crate::market::splits::Split;
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use mapcheck::units::{LISTED_SHARES, OUTSIDE_UNITS, OUTSIDE_UNITS_MEAN, UNIT_DILUTION};
use std::path::Path;

/// The dilution of the year holds the units when it is this share of the mean units or more (a judgement: a mean over the time
/// of the year against a mean of two dates).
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
    pub source: String,
}

impl UnitCounts {
    /// U: the units that the dilution already holds.
    pub fn held(&self) -> f64 {
        if self.units_mean > 0.0 && self.dilution >= HELD_LIMIT * self.units_mean {
            self.units_mean
        } else {
            0.0
        }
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

/// The row of `--explain`.
pub fn explain(u: &UnitCounts) -> String {
    let m = |x: f64| format!("{:.1}M", x / 1e6);
    format!("listed shares A {} + outside units B {} + dilution d {} - units in d {} = {}; B / (A + B) {:.3}", m(u.listed), m(u.units), m(u.dilution), m(u.held()), m(u.count()), u.part())
}

#[cfg(test)]
#[path = "outside_units_tests.rs"]
mod tests;
