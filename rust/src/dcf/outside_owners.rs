//! Outside owners of a part of the company (noncontrolling interests, partnership units): the part of the profit that belongs to
//! them, the cut for the units that the share count already holds, the labels and the data check (design
//! `analysis/priors/outside_owners_design_2026-12-23.md`, section 8 first; record A-053). Pure functions; no file, no price.
//!
//! Value for each share = equity value x (1 - h_eff) / S, with `h_eff = max(0, 1 - (1 - h) S / B)`: `h` is the outside part of
//! the profit, `S` the share count of the model and `B` is `S` less the dilution of the latest fiscal year.

use super::auto::{share_count, AutoInputs, BalanceData, Rules, YearData};
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;

// ---------------------------------------------------------------------------------------------
// The numbers of the design, in one place. Each one is a judgement; none was fitted on a value or a price.
// ---------------------------------------------------------------------------------------------

/// The cut of the outside part (0 is the low end).
pub const PART_MAX: f64 = 0.95;
/// A part below this is 0: the value does not change.
pub const PART_FLOOR: f64 = 0.02;
/// The bands of h (section 8): `[BAND_LOW, BAND_MID)`, `[BAND_MID, BAND_HIGH]`, above `BAND_HIGH`.
pub const BAND_LOW: f64 = 0.05;
pub const BAND_MID: f64 = 0.15;
pub const BAND_HIGH: f64 = 0.35;
pub const BAND_NAMES: [&str; 3] = ["0.05 to 0.15", "0.15 to 0.35", "above 0.35"];
/// The band switch: the rule is on only in the bands that pass test O1. The head sets it after the test.
pub const BANDS_ON: [bool; 3] = [true, true, true];
/// The part from `PART_FLOOR` to `BAND_LOW` is in no band of the design. The cut is made there (the design does not say).
pub const BELOW_BANDS_ON: bool = true;
/// `outside part not known` with a book part at or above this: the lists of names leave the company out.
pub const BOOK_PART_LIMIT: f64 = 0.10;
/// The data check warns when the outside part less the part that the value takes out is at or above this.
pub const CHECK_LIMIT: f64 = 0.10;

/// The rule text that the harness sets for each registered id that uses the value (section 8).
pub const FROZEN_RULES: &str = "outside_owners=0";

/// The label of a company with a noncontrolling interest and no outside profit to measure.
pub const NOT_KNOWN: &str = "outside part not known";
/// The label of a company whose band failed the test (the rule does not act there).
pub const TOO_HIGH: &str = "outside owners, value too high";
/// The label of a company with no basic share count: the units in the count are not seen.
pub const NO_BASIC: &str = "no basic share count: the units in the share count are not seen";

/// The candidates of test O1 (section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Candidate {
    /// (a) N / A of the last fiscal year.
    LastYear = 1,
    /// (b) sum of N / sum of A over 3 years.
    Sum3 = 2,
    /// (c) the same over 5 years.
    Sum5 = 3,
    /// (d) the median of N / A over 5 years (the years with A above 0).
    Median5 = 4,
}

/// The candidate until the head sets the result of the test. It has no test result.
pub const CANDIDATE_DEFAULT: Candidate = Candidate::Sum5;

impl Candidate {
    pub const ALL: [Candidate; 4] = [Candidate::LastYear, Candidate::Sum3, Candidate::Sum5, Candidate::Median5];

    pub fn from_number(x: f64) -> Option<Candidate> {
        Candidate::ALL.into_iter().find(|c| *c as u8 as f64 == x)
    }

    /// The number of fiscal years of the window.
    pub fn years(self) -> usize {
        match self {
            Candidate::LastYear => 1,
            Candidate::Sum3 => 3,
            Candidate::Sum5 | Candidate::Median5 => 5,
        }
    }

    /// The least number of years with values: one for (a), two for the others.
    pub fn least_years(self) -> usize {
        if self == Candidate::LastYear {
            1
        } else {
            2
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Candidate::LastYear => "last year",
            Candidate::Sum3 => "sum of 3 years",
            Candidate::Sum5 => "sum of 5 years",
            Candidate::Median5 => "median of 5 years",
        }
    }
}

/// The two profit numbers of one fiscal year.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Profit {
    /// N: the profit of the outside owners.
    pub outside: Option<f64>,
    /// The profit of the listed company (`net_income`). All profit A = `net_income + N`.
    pub listed: Option<f64>,
}

impl Profit {
    /// `(N, A)` when both have a value.
    pub fn pair(&self) -> Option<(f64, f64)> {
        Some((self.outside?, self.listed? + self.outside?))
    }
}

/// N of one period: `net_income_noncontrolling`; with no value, `net_income_incl_nci - net_income`, only when `net_income`
/// comes from its own tag (from a formula, N would be 0 or would hold the preferred dividends).
pub fn outside_profit(registry: &Registry, p: &PeriodData) -> Option<f64> {
    p.get(registry, "net_income_noncontrolling").or_else(|| {
        let own = registry.try_var("net_income").is_some_and(|i| p.from_tag(i));
        own.then(|| Some(p.get(registry, "net_income_incl_nci")? - p.get(registry, "net_income")?)).flatten()
    })
}

/// The outside part of a candidate from the fiscal years, oldest first, before the cut to 0..0.95 and the floor. `None`: not
/// known (too few years with values, or a sum of A of 0 or less).
pub fn raw_part(years: &[Profit], c: Candidate) -> Option<f64> {
    let window = &years[years.len().saturating_sub(c.years())..];
    let pairs: Vec<(f64, f64)> = window.iter().filter_map(Profit::pair).collect();
    if c == Candidate::Median5 {
        let ratios: Vec<f64> = pairs.iter().filter(|p| p.1 > 0.0).map(|p| p.0 / p.1).collect();
        return (ratios.len() >= c.least_years()).then(|| super::stats::median(&ratios)).flatten();
    }
    if pairs.len() < c.least_years() {
        return None;
    }
    let (n, a) = pairs.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    (a > 0.0).then(|| n / a)
}

/// The cut to 0..0.95 and the floor 0.02.
pub fn cut_part(raw: f64) -> f64 {
    let h = raw.clamp(0.0, PART_MAX);
    if h < PART_FLOOR {
        0.0
    } else {
        h
    }
}

/// `(h_eff, S / B)`: the part that is still to take out of the value when the share count `s` of the model holds `dilution` more
/// shares than the basic count. With no dilution number (no basic count): `(h, None)`.
pub fn share_cut(h: f64, s: f64, dilution: Option<f64>) -> (f64, Option<f64>) {
    let Some(b) = dilution.map(|d| s - d.max(0.0)).filter(|b| *b > 0.0 && s > 0.0) else { return (h, None) };
    let ratio = s / b;
    let h_eff = if ratio == 1.0 { h } else { (1.0 - (1.0 - h) * ratio).max(0.0) };
    (h_eff, Some(ratio))
}

/// The band of a part (`None`: below the bands).
pub fn band(h: f64) -> Option<usize> {
    if h < BAND_LOW {
        None
    } else if h < BAND_MID {
        Some(0)
    } else if h <= BAND_HIGH {
        Some(1)
    } else {
        Some(2)
    }
}

/// The band switch of a part.
pub fn band_allowed(h: f64, on: &[bool; 3]) -> bool {
    band(h).map_or(BELOW_BANDS_ON, |i| on[i])
}

/// The outside owners of one company at the date of its data.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Assessment {
    /// h: the outside part of the profit (0 when not known).
    pub part: f64,
    /// The part that is still not in the share count.
    pub h_eff: f64,
    pub s_over_b: Option<f64>,
    /// The candidate has a number.
    pub known: bool,
    /// The balance sheet has a noncontrolling interest above 0.
    pub has_nci: bool,
    /// `noncontrolling_interest / (equity + noncontrolling_interest)`: a label only.
    pub book_part: Option<f64>,
}

impl Assessment {
    /// The part that the value takes out: `h_eff` with the rule on and the band on, else 0.
    pub fn applied(&self, rules: &Rules) -> f64 {
        self.applied_with(rules.outside_owners, &BANDS_ON)
    }

    pub fn applied_with(&self, rule_on: bool, bands: &[bool; 3]) -> f64 {
        if rule_on && band_allowed(self.part, bands) {
            self.h_eff
        } else {
            0.0
        }
    }

    fn not_known(&self) -> bool {
        !self.known && self.has_nci
    }

    pub fn labels(&self, bands: &[bool; 3]) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.not_known() {
            out.push(NOT_KNOWN);
        }
        if self.part > 0.0 && self.s_over_b.is_none() {
            out.push(NO_BASIC);
        }
        if self.h_eff > 0.0 && !band_allowed(self.part, bands) {
            out.push(TOO_HIGH);
        }
        out
    }

    /// True when the lists of names leave the company out. Only with the rule on: the lists of the frozen rules do not change.
    pub fn lists_leave_out(&self, rule_on: bool, bands: &[bool; 3]) -> bool {
        let book = self.not_known() && self.book_part.is_some_and(|b| b >= BOOK_PART_LIMIT);
        rule_on && (book || (self.h_eff > 0.0 && !band_allowed(self.part, bands)))
    }

    /// The data check `outside owners`: the outside part that is not in the share count against the part that the value takes out.
    pub fn warning(&self, rules: &Rules) -> Option<String> {
        if self.not_known() {
            let book = self.book_part.filter(|b| *b >= BOOK_PART_LIMIT)?;
            return Some(format!("{NOT_KNOWN}: the noncontrolling interest is {book:.2} of the book equity (limit {BOOK_PART_LIMIT:.2}); the value can be too high"));
        }
        let taken = self.applied(rules);
        (self.h_eff - taken >= CHECK_LIMIT - 1e-12).then(|| {
            format!("the outside owners have {:.2} of the profit ({:.2} after the share count); the value takes out {taken:.2}: the value for each share is too high", self.part, self.h_eff)
        })
    }
}

/// The profit numbers of the fiscal years.
pub fn profits(years: &[YearData]) -> Vec<Profit> {
    years.iter().map(|y| Profit { outside: y.outside_profit, listed: y.net_income }).collect()
}

/// The assessment from the fiscal years, the balance sheet and the share count `s` of the model.
pub fn assess(years: &[YearData], balance: &BalanceData, s: f64, candidate: Candidate) -> Assessment {
    let raw = raw_part(&profits(years), candidate);
    let part = raw.map_or(0.0, cut_part);
    let dilution = years.last().and_then(|y| Some(y.shares_diluted.filter(|d| *d > 0.0)? - y.shares_basic.filter(|b| *b > 0.0)?));
    let (h_eff, s_over_b) = share_cut(part, s, dilution);
    let nci = balance.minority.filter(|m| *m > 0.0);
    let book_part = nci.zip(balance.equity).and_then(|(n, e)| (e + n > 0.0).then(|| n / (e + n)));
    Assessment { part, h_eff, s_over_b, known: raw.is_some(), has_nci: nci.is_some(), book_part }
}

/// The assessment of the inputs of the path model, with its share count. `None`: not the standard template (the utility and bank
/// models start from the equity of the listed owners), or no balance sheet or share count.
pub fn assess_inputs(inputs: &AutoInputs, rules: &Rules) -> Option<Assessment> {
    let balance = inputs.balance.as_ref().filter(|b| inputs.template == "standard" && b.shares.is_some_and(|s| s > 0.0))?;
    let s = share_count(balance, rules.shares_latest, &mut Vec::new());
    Some(assess(&inputs.years, balance, s, rules.outside_candidate))
}

/// The lines of the data check for a list of companies: ticker, text.
pub fn check_lines<'a>(inputs: impl IntoIterator<Item = &'a AutoInputs>, rules: &Rules) -> Vec<String> {
    inputs
        .into_iter()
        .filter_map(|i| {
            let a = assess_inputs(i, rules)?;
            let out = if a.lists_leave_out(rules.outside_owners, &BANDS_ON) { "; the lists leave the name out" } else { "" };
            Some(format!("data check outside owners: {}: {}{out}", i.ticker, a.warning(rules)?))
        })
        .collect()
}

#[cfg(test)]
#[path = "outside_owners_tests.rs"]
mod tests;
