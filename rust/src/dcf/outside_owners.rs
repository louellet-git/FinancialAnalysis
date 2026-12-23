//! Outside owners of a part of the company (noncontrolling interests, partnership units): the part of the profit that belongs to
//! them, the units that the share count already holds, the labels and the data check (design
//! `analysis/priors/outside_owners_design_2026-12-23.md`, section 8 first; record A-053). Pure functions; no file, no price.
//!
//! No value changes: test O1 failed in each band (2026-12-23), so the claim is not taken out of the value. A person gets a warning and
//! a row of `--explain`. `h_eff = max(0, 1 - (1 - h) S / B)`: `h` is the outside part of the profit, `S` the share count of the model
//! and `B` is `S` less the dilution of the latest fiscal year.

use super::auto::{share_count, AutoInputs, BalanceData, Rules, YearData};
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;

// ---------------------------------------------------------------------------------------------
// The numbers of the design, in one place. Each one is a judgement; none was fitted on a value or a price.
// ---------------------------------------------------------------------------------------------

/// The cut of the outside part (0 is the low end).
pub const PART_MAX: f64 = 0.95;
/// A part below this is 0: no label.
pub const PART_FLOOR: f64 = 0.02;
/// The bands of h (section 8): `[BAND_LOW, BAND_MID)`, `[BAND_MID, BAND_HIGH]`, above `BAND_HIGH`.
pub const BAND_LOW: f64 = 0.05;
pub const BAND_MID: f64 = 0.15;
pub const BAND_HIGH: f64 = 0.35;
pub const BAND_NAMES: [&str; 3] = ["0.05 to 0.15", "0.15 to 0.35", "above 0.35"];
/// `outside part not known` with a book part at or above this gives a warning.
pub const BOOK_PART_LIMIT: f64 = 0.10;
/// The data check warns when the outside part after the share count is at or above this.
pub const CHECK_LIMIT: f64 = 0.10;

/// The label of a company with a noncontrolling interest and no outside profit to measure.
pub const NOT_KNOWN: &str = "outside part not known";
/// The label of a company with an outside part that is not in the share count.
pub const TOO_HIGH: &str = "outside owners, value too high";
/// The label of a company with no basic share count: the units in the count are not seen.
pub const NO_BASIC: &str = "no basic share count: the units in the share count are not seen";

/// The method and its comparison (design, section 9). The method is fixed by reason: no data selects it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Candidate {
    /// (a) N / A of the last fiscal year: only the comparison of pass rule 3 of the proof.
    LastYear,
    /// (b) sum of N / sum of A over 3 years: the method.
    Sum3,
}

/// The method of the rule: the sum of N over the sum of A of the last 3 fiscal years filed at the date.
pub const METHOD: Candidate = Candidate::Sum3;

impl Candidate {
    pub const ALL: [Candidate; 2] = [Candidate::LastYear, Candidate::Sum3];

    /// The number of fiscal years of the window.
    pub fn years(self) -> usize {
        match self {
            Candidate::LastYear => 1,
            Candidate::Sum3 => 3,
        }
    }

    /// The least number of years with values.
    pub fn least_years(self) -> usize {
        match self {
            Candidate::LastYear => 1,
            Candidate::Sum3 => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Candidate::LastYear => "last year",
            Candidate::Sum3 => "sum of 3 years",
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
    fn not_known(&self) -> bool {
        !self.known && self.has_nci
    }

    pub fn labels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.not_known() {
            out.push(NOT_KNOWN);
        }
        if self.part > 0.0 && self.s_over_b.is_none() {
            out.push(NO_BASIC);
        }
        if self.h_eff > 0.0 {
            out.push(TOO_HIGH);
        }
        out
    }

    /// The data check `outside owners`: the outside part that is not in the share count.
    pub fn warning(&self) -> Option<String> {
        if self.not_known() {
            let book = self.book_part.filter(|b| *b >= BOOK_PART_LIMIT)?;
            return Some(format!("{NOT_KNOWN}: the noncontrolling interest is {book:.2} of the book equity (limit {BOOK_PART_LIMIT:.2}); the value can be too high"));
        }
        (self.h_eff >= CHECK_LIMIT - 1e-12).then(|| {
            format!("the outside owners have {:.2} of the profit ({:.2} after the share count) and the value does not take it out: the value for each share is too high", self.part, self.h_eff)
        })
    }
}

/// ONE-TIME VARIANT (not in the repo): true when a list leaves the company out, with OUTSIDE_VARIANT=1.
pub fn variant_leaves_out(inputs: &AutoInputs, rules: &Rules) -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("OUTSIDE_VARIANT").is_ok_and(|v| v == "1"));
    *ON && assess_inputs(inputs, rules).is_some_and(|a| a.h_eff > 0.0 || (a.not_known() && a.book_part.is_some_and(|b| b >= BOOK_PART_LIMIT)))
}

/// The profit numbers of the fiscal years.
pub fn profits(years: &[YearData]) -> Vec<Profit> {
    years.iter().map(|y| Profit { outside: y.outside_profit, listed: y.net_income }).collect()
}

/// The assessment from the fiscal years, the balance sheet and the share count `s` of the model.
pub fn assess(years: &[YearData], balance: &BalanceData, s: f64) -> Assessment {
    let raw = raw_part(&profits(years), METHOD);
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
    Some(assess(&inputs.years, balance, s))
}

/// The lines of the data check for a list of companies: ticker, text.
pub fn check_lines<'a>(inputs: impl IntoIterator<Item = &'a AutoInputs>, rules: &Rules) -> Vec<String> {
    inputs
        .into_iter()
        .filter_map(|i| Some(format!("data check outside owners: {}: {}", i.ticker, assess_inputs(i, rules)?.warning()?)))
        .collect()
}

#[cfg(test)]
#[path = "outside_owners_tests.rs"]
pub(crate) mod tests;
