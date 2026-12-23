//! From company facts to the standard variables of one period.
//!
//! This is the only implementation of the mapping. The valuation code (`fa`) reads
//! the result from the store file (rust/mapcheck/src/store.rs).

use crate::facts::{period_ends, select, CompanyFacts, Forms};
use crate::registry::{Period, Registry};
use crate::supplement::{Filled, FillMode, FILLED, FROM_LINES, TRIGGERS};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct PeriodData {
    pub end: String,
    pub forms: Forms,
    /// The filing date of the revenue fact, or the latest filing date of the facts in use.
    pub filed: Option<String>,
    /// The filing date of the fact that gave the value of each registry variable (a tag value only: `None` for a value
    /// that a formula or a 10-K line gave), in the registry sequence. Empty in a period that was not made by the mapper.
    pub filed_of: Vec<Option<String>>,
    /// One entry for each registry variable, in the registry sequence.
    pub values: Vec<Option<f64>>,
    pub sources: Vec<Option<String>>,
    /// us-gaap USD tags that have no standard variable: tag -> value.
    pub raw_extras: BTreeMap<String, f64>,
    /// The foreign annual form of the period (`40-F`, `20-F`), for the output; `None`: the primary form of `forms` (10-K, 10-Q).
    pub form: Option<String>,
}

impl PeriodData {
    /// The form name for the output: the real form of a 40-F or 20-F period, else 10-K or 10-Q.
    pub fn form_label(&self) -> &str {
        self.form.as_deref().unwrap_or_else(|| self.forms.primary())
    }

    pub fn get(&self, registry: &Registry, name: &str) -> Option<f64> {
        registry.try_var(name).and_then(|i| self.values[i])
    }

    /// The filing date of the tag fact that gave the value of a variable (`None`: no value, or a formula value).
    pub fn filed_of(&self, registry: &Registry, name: &str) -> Option<&str> {
        registry.try_var(name).and_then(|i| self.filed_of.get(i)).and_then(|d| d.as_deref())
    }

    pub fn source(&self, registry: &Registry, name: &str) -> &str {
        registry.try_var(name).and_then(|i| self.sources[i].as_deref()).unwrap_or("")
    }

    /// True if the value came from a tag (false: from a formula, or no value).
    pub fn from_tag(&self, i: usize) -> bool {
        matches!(&self.sources[i], Some(s) if !s.starts_with('='))
    }

    /// The variables whose value came from the 10-K, not from the company facts.
    pub fn from_filing<'a>(&'a self, registry: &'a Registry) -> Vec<(&'a str, &'a str)> {
        registry
            .variables
            .iter()
            .zip(&self.sources)
            .filter_map(|(v, s)| s.as_deref().filter(|s| crate::supplement::from_filing(s)).map(|s| (v.name.as_str(), s)))
            .collect()
    }
}

struct FormulaRun<'a> {
    registry: &'a Registry,
    values: &'a mut Vec<Option<f64>>,
    sources: &'a mut Vec<Option<String>>,
    in_work: Vec<bool>,
    /// Variables whose formula value is not used (it is larger than its total).
    blocked: &'a [bool],
}

impl FormulaRun<'_> {
    fn resolve(&mut self, i: usize) -> Option<f64> {
        if let Some(v) = self.values[i] {
            return Some(v);
        }
        let registry = self.registry;
        let variable = &registry.variables[i];
        if variable.formulas.is_empty() || self.in_work[i] || self.blocked[i] {
            return None;
        }
        self.in_work[i] = true;
        let mut result = None;
        for formula in &variable.formulas {
            let all_plus = formula.terms.iter().all(|t| t.sign > 0.0);
            let mut total = 0.0;
            let mut used: Vec<usize> = Vec::new();
            let mut seen: Vec<(f64, usize)> = Vec::new();
            let mut same: Vec<String> = Vec::new();
            let mut ok = true;
            for term in &formula.terms {
                let value = match self.resolve(term.var) {
                    Some(v) => v,
                    None if term.optional => continue,
                    None => {
                        ok = false;
                        break;
                    }
                };
                used.push(term.var);
                // Two terms of a sum with the same value are one item that the filer
                // gave two tags. Count the value one time.
                if term.sign > 0.0 && value != 0.0 && all_plus {
                    if let Some(&(_, first)) = seen.iter().find(|(v, _)| *v == value) {
                        same.push(format!("{} = {}", registry.variables[first].name, registry.variables[term.var].name));
                        continue;
                    }
                }
                if !seen.iter().any(|(v, _)| *v == value) {
                    seen.push((value, term.var));
                }
                total += term.sign * value;
            }
            if ok && !used.is_empty() {
                let missing: Vec<&str> = formula
                    .terms
                    .iter()
                    .filter(|t| t.optional && !used.contains(&t.var))
                    .map(|t| registry.variables[t.var].name.as_str())
                    .collect();
                let mut notes: Vec<String> = Vec::new();
                if !missing.is_empty() {
                    notes.push(format!("no value: {}", missing.join(", ")));
                }
                if !same.is_empty() {
                    notes.push(format!("same value, counted one time: {}", same.join("; ")));
                }
                let note = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join("; ")) };
                self.values[i] = Some(total);
                self.sources[i] = Some(format!("= {}{}", formula.text.replace('?', ""), note));
                result = Some(total);
                break;
            }
        }
        self.in_work[i] = false;
        result
    }
}

pub const SHARE_SCALE_FACTORS: [(f64, &str); 2] = [(1_000.0, "1,000"), (1_000_000.0, "1,000,000")];
pub const SHARE_SCALE_TOLERANCE: f64 = 0.10;
pub const MIN_EPS_FOR_SHARE_CHECK: f64 = 0.05;

/// Net income for the common shareholders divided by EPS (None if not available).
pub fn implied_share_count(registry: &Registry, values: &[Option<f64>], eps_name: &str) -> Option<f64> {
    let value = |name: &str| registry.try_var(name).and_then(|i| values[i]);
    let eps = value(eps_name)?;
    let income = value("net_income_to_common").or_else(|| value("net_income"))?;
    if eps.abs() < MIN_EPS_FOR_SHARE_CHECK {
        return None;
    }
    let implied = income / eps;
    if implied > 0.0 {
        Some(implied)
    } else {
        None
    }
}

/// Correct a share count that the filer reports in thousands or in millions (for
/// example 716.4 for 716.4 million shares). Net income divided by EPS gives the real
/// size.
fn correct_share_scale(registry: &Registry, values: &mut [Option<f64>], sources: &mut [Option<String>]) {
    let mut applied: Option<(f64, &str)> = None;
    for (shares_name, eps_name) in [("shares_diluted", "eps_diluted"), ("shares_basic", "eps_basic")] {
        let Some(i) = registry.try_var(shares_name) else { continue };
        let Some(shares) = values[i] else { continue };
        let Some(implied) = implied_share_count(registry, values, eps_name) else { continue };
        if shares <= 0.0 {
            continue;
        }
        for (factor, text) in SHARE_SCALE_FACTORS {
            if (implied / (shares * factor) - 1.0).abs() <= SHARE_SCALE_TOLERANCE {
                values[i] = Some(shares * factor);
                sources[i] = Some(format!("{} (x{}: scale from net income / EPS)", sources[i].as_deref().unwrap_or(""), text));
                applied = Some((factor, text));
                break;
            }
        }
    }
    // A filer with no share-count tag (for example VTRS): net income / EPS gives the count.
    if let Some(i) = registry.try_var("shares_diluted") {
        if values[i].is_none() {
            if let Some(implied) = implied_share_count(registry, values, "eps_diluted") {
                values[i] = Some(implied);
                sources[i] = Some("= net income / eps_diluted (the filer has no share-count tag)".to_string());
            }
        }
    }
    // The balance-sheet share count has the same scale if it is near the weighted count.
    let Some((factor, text)) = applied else { return };
    let value = |name: &str, values: &[Option<f64>]| registry.try_var(name).and_then(|i| values[i]);
    let weighted = value("shares_diluted", values).filter(|v| *v != 0.0).or_else(|| value("shares_basic", values).filter(|v| *v != 0.0));
    if let (Some(i), Some(weighted)) = (registry.try_var("shares_outstanding"), weighted) {
        if let Some(outstanding) = values[i].filter(|v| *v != 0.0) {
            let ratio = outstanding * factor / weighted;
            if (0.5..=2.0).contains(&ratio) {
                values[i] = Some(outstanding * factor);
                sources[i] = Some(format!(
                    "{} (x{}: same scale as the weighted share count)",
                    sources[i].as_deref().unwrap_or(""),
                    text
                ));
            }
        }
    }
}

/// A source of values from the 10-K: (period end, variable, mode) -> (value, source text).
/// `Gap`: a critical input that the company facts do not have. `Lines`: the capex lines of the
/// 10-K replace the company-facts value. See supplement.rs.
pub type Fill<'a> = &'a dyn Fn(&str, &str, FillMode) -> Option<Filled>;

/// A formula value can be larger than its total by this share (rounding).
pub const FORMULA_OVER_TOTAL: f64 = 0.02;
/// In the source text of a variable whose formula value is not used.
pub const NOT_USED: &str = ": not used,";

/// The values that come from formulas, and the share-count corrections.
///
/// A formula value that is larger than its total (the `[[within]]` rules of the
/// registry) counts an amount two times: the filer gave two tags to one amount, or one
/// term is a part of a different term. Such a value is not used: the variable has no
/// value, and the formulas run again without it.
fn finish(registry: &Registry, tag_values: Vec<Option<f64>>, tag_sources: Vec<Option<String>>, mixed_vintage: bool) -> (Vec<Option<f64>>, Vec<Option<String>>) {
    let n = registry.variables.len();
    let mut blocked = vec![false; n];
    let mut notes: Vec<Option<String>> = vec![None; n];
    // Gross profit from revenue and cost of revenue of two different filings (a restatement in
    // between) mixes two bases: no value.
    let gross_profit = registry.try_var("gross_profit");
    if let (true, Some(g)) = (mixed_vintage, gross_profit) {
        blocked[g] = true;
        notes[g] = Some(format!("{}{NOT_USED} revenue and cogs_total are from different filings", registry.variables[g].formulas.first().map_or("=".to_string(), |f| format!("= {}", f.text))));
    }
    loop {
        let (mut values, mut sources) = (tag_values.clone(), tag_sources.clone());
        let mut run = FormulaRun { registry, values: &mut values, sources: &mut sources, in_work: vec![false; n], blocked: &blocked };
        for i in 0..n {
            run.resolve(i);
        }
        correct_share_scale(registry, &mut values, &mut sources);
        let over: Vec<usize> = registry
            .within
            .iter()
            .filter_map(|&(part, total)| match (values[part], values[total]) {
                (Some(p), Some(t)) if t != 0.0 && p.abs() > t.abs() * (1.0 + FORMULA_OVER_TOTAL) => Some((part, total, p, t)),
                _ => None,
            })
            .filter(|&(part, ..)| !blocked[part] && matches!(&sources[part], Some(s) if s.starts_with('=')))
            .map(|(part, total, p, t)| {
                notes[part] = Some(format!(
                    "{}{NOT_USED} {} is more than {} {}",
                    sources[part].as_deref().unwrap_or("="),
                    p,
                    registry.variables[total].name,
                    t
                ));
                part
            })
            .collect();
        if over.is_empty() {
            // The source text of a variable with no value says why it has no value.
            for i in 0..n {
                if values[i].is_none() && notes[i].is_some() {
                    sources[i] = notes[i].take();
                }
            }
            return (values, sources);
        }
        for part in over {
            blocked[part] = true;
        }
    }
}

/// Add each note to the source of its variable (a variable with no source has no value: no note). A source that
/// already is from the filing (the gap fill) gets no note that the filing is not used.
fn add_notes(notes: &[(usize, String)], sources: &mut [Option<String>]) {
    for (i, note) in notes {
        if let Some(source) = sources[*i].as_mut().filter(|s| !crate::supplement::from_filing(s)) {
            source.push_str(&format!(" ({note})"));
        }
    }
}

/// A variable whose fact was removed for a scale error: its source says why. A formula from other lines (current +
/// non-current) stays. Net income / EPS gives no share count in place of a removed one (also not for the diluted count
/// when the basic count was removed).
fn explain_removed(registry: &Registry, removed: &[bool], notes: &[Vec<String>], values: &mut [Option<f64>], sources: &mut [Option<String>]) {
    let basic = registry.try_var("shares_basic").filter(|&i| removed[i]);
    if let (Some(basic), Some(diluted)) = (basic, registry.try_var("shares_diluted")) {
        if sources[diluted].as_deref().is_some_and(|s| s.starts_with("= net income /")) {
            values[diluted] = None;
            sources[diluted] = Some(format!("= no value ({})", notes[basic].join("; ")));
        }
    }
    for (i, _) in removed.iter().enumerate().filter(|(_, r)| **r) {
        if sources[i].as_deref().is_some_and(|s| s.starts_with("= net income /")) {
            values[i] = None;
        }
        let why = notes[i].join("; ");
        match &mut sources[i] {
            Some(s) if values[i].is_some() => {
                if !s.contains(crate::scale::NOTE) {
                    s.push_str(&format!(" ({why})"));
                }
            }
            _ => sources[i] = Some(format!("= no value ({why})")),
        }
    }
}

/// `40-F` or `20-F` if the latest annual filing of the anchor facts with this period end is a foreign form (an amendment
/// counts as its form); `None` for a 10-K (also when a 10-K/A is the latest).
fn foreign_form(registry: &Registry, facts: &CompanyFacts, end: &str) -> Option<String> {
    let latest = registry
        .anchors
        .iter()
        .flat_map(|a| facts.entries(a, "USD").iter())
        .filter(|f| f.end == end && Forms::Annual.has(f.form.as_deref()))
        .max_by(|a, b| a.filed.as_deref().unwrap_or("").cmp(b.filed.as_deref().unwrap_or("")))?;
    let form = latest.form.as_deref()?;
    ["40-F", "20-F", crate::edinet::FORM_ANNUAL].into_iter().find(|f| form.starts_with(f)).map(|f| f.to_string())
}

/// The two tags of the current debt are one item when the short-term line holds the current part of long-term debt
/// (IBM: "Short-term debt" 7.013B holds 7.009B). Then `debt_current` is the short-term line alone. The rule needs
/// all of these, because the values alone cannot show it (two separate lines can be 0.01% apart):
/// 1. The filer has no `DebtCurrent` value, and the period has `short_term_borrowings` (S) and `long_term_debt_current`
///    (C) from tags, with S >= C.
/// 2. Tie-out in one filing: `long_term_debt_total` (T) - `long_term_debt` (N) = C, with a rounding of 1M. This shows
///    that C is a current maturity of the filer. The four values are in one filing.
/// 3. Size: S - C is at most 1% of S. When S holds C, the rest is the other short-term items.
/// 4. The filer shows that S holds C: in one filing and one period, no more than 400 days from this period, the two tags
///    have the same value to the dollar. A proof of a far year does not count (the structure can change).
/// 5. In the period just before or just after this period (up to 130 days), S is not smaller than C: if it is, the two
///    are two lines.
/// Equal values in one period are already one item (the formula rule). Else the two amounts are added.
pub const TIE_ROUNDING: f64 = 1_000_000.0;
pub const SAME_ITEM_MAX_GAP: f64 = 0.01;
pub const PROOF_MAX_DAYS: i64 = 400;
pub const NEIGHBOUR_DAYS: i64 = 130;

fn current_debt_inside_short_line(
    registry: &Registry,
    facts: &CompanyFacts,
    end: &str,
    values: &mut [Option<f64>],
    sources: &mut [Option<String>],
) {
    let idx = |name: &str| registry.try_var(name);
    let (Some(d), Some(s), Some(c), Some(t), Some(n)) =
        (idx("debt_current"), idx("short_term_borrowings"), idx("long_term_debt_current"), idx("long_term_debt_total"), idx("long_term_debt"))
    else {
        return;
    };
    if values[d].is_some() {
        return;
    }
    let from_tag = |i: usize| matches!(&sources[i], Some(x) if !x.starts_with('='));
    let (Some(sv), Some(cv), Some(tv), Some(nv)) = (values[s], values[c], values[t], values[n]) else { return };
    if ![s, c, t, n].iter().all(|&i| from_tag(i)) || sv <= cv || cv <= 0.0 || (tv - nv - cv).abs() > TIE_ROUNDING || sv - cv > SAME_ITEM_MAX_GAP * sv {
        return;
    }
    let entries = |i: usize| -> Vec<&crate::facts::Fact> {
        registry.variables[i].tags.iter().flat_map(|tag| facts.entries(tag, "USD").iter()).collect()
    };
    let (se, ce, te, ne) = (entries(s), entries(c), entries(t), entries(n));
    // the four values of this period are in one filing
    let in_one_filing = se.iter().any(|a| {
        let ok = |list: &[&crate::facts::Fact], v: f64| list.iter().any(|b| b.accn == a.accn && b.end == end && b.val == Some(v));
        a.end == end && a.accn.is_some() && a.val == Some(sv) && ok(&ce, cv) && ok(&te, tv) && ok(&ne, nv)
    });
    if !in_one_filing {
        return;
    }
    let Some(day) = crate::dates::parse(end) else { return };
    let near = |e: &str, limit: i64| crate::dates::parse(e).map(|x| (x - day).abs()).is_some_and(|gap| gap <= limit);
    // the filer shows once that the short-term line holds the current part
    let shown = se.iter().any(|a| {
        a.val.is_some_and(|v| v != 0.0)
            && a.accn.is_some()
            && near(&a.end, PROOF_MAX_DAYS)
            && ce.iter().any(|b| b.accn == a.accn && b.end == a.end && b.val == a.val)
    });
    if !shown {
        return;
    }
    // the period just before or just after: S smaller than C shows two lines
    let latest = |list: &[&crate::facts::Fact], e: &str| -> Option<f64> {
        list.iter().filter(|f| f.end == e).max_by(|a, b| a.filed.cmp(&b.filed)).and_then(|f| f.val)
    };
    let mut ends: Vec<&str> = se.iter().map(|f| f.end.as_str()).filter(|e| *e != end && near(e, NEIGHBOUR_DAYS)).collect();
    ends.sort_unstable();
    ends.dedup();
    if ends.iter().any(|e| matches!((latest(&se, e), latest(&ce, e)), (Some(x), Some(y)) if x < y)) {
        return;
    }
    values[d] = Some(sv);
    sources[d] = sources[s].as_ref().map(|x| {
        format!("{x} (holds long_term_debt_current {cv}: long_term_debt_total {tv} - long_term_debt {nv} = {cv} in one filing, S - C is at most 1% of S, and the filer shows the same value in both tags within 400 days)")
    });
}

/// The standard variables for one period.
pub fn resolve_period(registry: &Registry, facts: &CompanyFacts, end: &str, forms: Forms) -> PeriodData {
    resolve_period_with(registry, facts, end, forms, None)
}

/// The standard variables for one period. `fill` gives a value for a critical input
/// of a fiscal year that has no value in the company facts.
pub fn resolve_period_with(registry: &Registry, facts: &CompanyFacts, end: &str, forms: Forms, fill: Option<Fill>) -> PeriodData {
    let n = registry.variables.len();
    let mut values: Vec<Option<f64>> = vec![None; n];
    let mut sources: Vec<Option<String>> = vec![None; n];
    let mut filed_dates: Vec<Option<String>> = vec![None; n];
    let mut accn_of: Vec<String> = vec![String::new(); n];
    let mut tag_of: Vec<Option<&crate::registry::Tag>> = vec![None; n];

    // A tag with the scope of a fund or a mortgage REIT (`unclassified_only`) gives no value to a
    // filer that has a current-assets total (in any period), or whose value is a very small share of total assets.
    let first_value = |name: &str| {
        let i = registry.try_var(name)?;
        let v = &registry.variables[i];
        v.tags.iter().find_map(|t| select(facts.entries(t, &v.unit), end, forms, v.period)).map(|s| s.value)
    };
    // The filer decides, not the period: a filer with a current-assets total in any period has a
    // classified balance sheet, also in a period that has only income-statement facts.
    let classified = registry.try_var("total_current_assets").is_some_and(|i| {
        let v = &registry.variables[i];
        v.tags.iter().any(|t| !facts.entries(t, &v.unit).is_empty())
    });
    let assets = first_value("total_assets").filter(|a| *a > 0.0);
    // Scale errors of the filer (scale.rs): a flagged fact is corrected or removed before the selection.
    let guard = facts.scale.get_or_init(|| crate::scale::guard(registry, facts));
    let mut scale_notes: Vec<Vec<String>> = vec![Vec::new(); n];
    // A removed fact and no other: no formula from net income / EPS and no 10-K value in its place.
    let mut removed = vec![false; n];
    for (i, variable) in registry.variables.iter().enumerate() {
        for tag in &variable.tags {
            let flags: Vec<&crate::scale::Flag> = guard.flags_of(&tag.full, end, forms).collect();
            if variable.unclassified_only.contains(&tag.full) {
                if classified {
                    continue;
                }
                // The share is for a year; a quarter has about a quarter of it.
                let year_share = match forms {
                    Forms::Annual => 1.0,
                    Forms::Quarterly => 0.25,
                    Forms::Ytd { start } => crate::dates::parse(end).map_or(0.25, |e| ((e - start) as f64 / 365.0).clamp(0.25, 1.0)),
                };
                let small = |v: f64| assets.is_some_and(|a| v.abs() < year_share * variable.scoped_min_assets_share * a);
                let Some(sel) = select(facts.entries(tag, &variable.unit), end, forms, variable.period) else { continue };
                if small(sel.value) {
                    continue;
                }
            }
            // A year-to-date difference is not a value in place of a removed quarter.
            let selected = select(guard.entries(facts, tag, &variable.unit), end, forms, variable.period)
                .filter(|sel| sel.note.is_empty() || flags.iter().all(|f| f.used.is_some()));
            for flag in &flags {
                let text = flag.text();
                if !scale_notes[i].contains(&text) {
                    scale_notes[i].push(text);
                }
                removed[i] |= flag.used.is_none();
            }
            let Some(sel) = selected else {
                continue;
            };
            removed[i] = false;
            values[i] = Some(if variable.sign_flip {
                -sel.value.abs()
            } else if variable.negate {
                -sel.value
            } else {
                sel.value
            });
            sources[i] = Some(if sel.note.is_empty() { tag.full.clone() } else { format!("{} ({})", tag.full, sel.note) });
            if !sel.filed.is_empty() {
                filed_dates[i] = Some(sel.filed);
            }
            accn_of[i] = sel.accn;
            tag_of[i] = Some(tag);
            break;
        }
        if let (Some(source), false) = (&mut sources[i], scale_notes[i].is_empty()) {
            source.push_str(&format!(" ({})", scale_notes[i].join("; ")));
        }
    }

    // A value and a book value of one scope (`[[pair]]`): the first pair with both in one filing, else the value alone.
    for pair in &registry.pairs {
        let of = |tag: &crate::registry::Tag| guard.entries(facts, tag, "USD");
        let value_of = |tag: &crate::registry::Tag| select(of(tag), end, forms, Period::Instant);
        let both = pair.tags.iter().find_map(|(value, book)| {
            let v = value_of(value)?;
            let own: Vec<_> = of(book).iter().filter(|e| e.accn.as_deref().unwrap_or_default() == v.accn && e.filed.as_deref().unwrap_or_default() == v.filed).cloned().collect();
            let b = select(&own, end, forms, Period::Instant)?;
            Some(((pair.value, value, v), Some((pair.book, book, b))))
        });
        let alone = || pair.tags.iter().find_map(|(value, _)| Some(((pair.value, value, value_of(value)?), None)));
        let Some((first, second)) = both.or_else(alone) else { continue };
        for (i, tag, sel) in std::iter::once(first).chain(second) {
            values[i] = Some(sel.value);
            sources[i] = Some(tag.full.clone());
            filed_dates[i] = Some(sel.filed).filter(|f| !f.is_empty());
        }
    }

    let (mut tag_values, mut tag_sources) = (values, sources);
    // Revenue and cost of revenue of one period from two filings, where the filing of the one has a
    // different value for the other (a restatement): two bases.
    let mixed_vintage = {
        let pick = |names: &[&str]| {
            names.iter().find_map(|name| {
                let i = registry.try_var(name)?;
                let tag = tag_of[i]?;
                let value = tag_values[i]?;
                (!accn_of[i].is_empty()).then(|| (i, tag, value, accn_of[i].clone()))
            })
        };
        // The value of a tag in one filing (the same period).
        let in_filing = |i: usize, tag: &crate::registry::Tag, accn: &str| {
            let variable = &registry.variables[i];
            let own: Vec<_> = facts.entries(tag, &variable.unit).iter().filter(|e| e.accn.as_deref() == Some(accn)).cloned().collect();
            select(&own, end, forms, variable.period).map(|sel| if variable.sign_flip { -sel.value.abs() } else if variable.negate { -sel.value } else { sel.value })
        };
        match (pick(&["revenue", "revenue_from_contracts", "revenue_total_pre2018"]), pick(&["cogs_total"])) {
            (Some((ri, rt, rv, ra)), Some((ci, ct, cv, ca))) if ra != ca => {
                in_filing(ri, rt, &ca).is_some_and(|v| v != rv) || in_filing(ci, ct, &ra).is_some_and(|v| v != cv)
            }
            _ => false,
        }
    };
    current_debt_inside_short_line(registry, facts, end, &mut tag_values, &mut tag_sources);
    // The company-facts value stays in its own variable when the 10-K lines replace it. A value
    // from a formula (da_total) is a company-facts value too: the formulas run first.
    let (base_values, base_sources) = finish(registry, tag_values.clone(), tag_sources.clone(), mixed_vintage);
    for (i, variable) in registry.variables.iter().enumerate() {
        if let Some(target) = variable.companyfacts_of.as_deref().and_then(|name| registry.try_var(name)) {
            tag_values[i] = base_values[target];
            tag_sources[i] = base_sources[target].clone();
        }
    }
    // Why the lines of the 10-K are not used for a variable. A formula value has its source after
    // the formulas run, thus the notes are added at the end.
    let mut kept: Vec<(usize, String)> = Vec::new();
    // Lines of the 10-K for each fiscal year that the 10-K holds: they replace the company-facts
    // value (calculation tree rules). A year that the 10-K does not have keeps the company facts.
    if let (Forms::Annual, Some(fill)) = (forms, fill) {
        for name in FROM_LINES {
            let Some(i) = registry.try_var(name) else { continue };
            match fill(end, name, FillMode::Lines) {
                Some(Filled::Value(value, source)) => {
                    tag_values[i] = Some(value);
                    tag_sources[i] = Some(source);
                }
                Some(Filled::Absent(source)) => {
                    tag_values[i] = None;
                    tag_sources[i] = Some(source);
                }
                Some(Filled::Keep(note)) => kept.push((i, note)),
                None => {}
            }
        }
    }
    let (mut values, mut sources) = finish(registry, tag_values.clone(), tag_sources.clone(), mixed_vintage);
    explain_removed(registry, &removed, &scale_notes, &mut values, &mut sources);
    add_notes(&kept, &mut sources);

    // The revenue fact (most companies have it as contract revenue).
    let revenue_filed = ["revenue", "revenue_from_contracts", "revenue_total_pre2018"].iter().find_map(|name| registry.try_var(name).and_then(|i| filed_dates[i].clone()));
    let dated = registry.variables.iter().zip(&filed_dates).filter(|(v, _)| !v.no_period_date);
    let filed = revenue_filed.or_else(|| dated.filter_map(|(_, d)| d.as_ref()).max().cloned());

    let mut raw_extras = BTreeMap::new();
    // (not for a year-to-date period: no reader uses them there)
    if let Some(gaap) = facts.facts.get("us-gaap").filter(|_| !matches!(forms, Forms::Ytd { .. })) {
        for (name, concept) in gaap {
            let full = format!("us-gaap/{name}");
            if registry.canonical.contains(&full) {
                continue;
            }
            let Some(entries) = concept.units.get("USD") else { continue };
            if entries.is_empty() {
                continue;
            }
            let period = if entries.iter().any(|e| e.start.is_some()) { Period::Duration } else { Period::Instant };
            if let Some(sel) = select(entries, end, forms, period) {
                raw_extras.insert(full, sel.value);
            }
        }
    }

    let mut period = PeriodData { end: end.to_string(), forms, filed, filed_of: filed_dates, values, sources, raw_extras, form: None };
    if forms == Forms::Annual {
        period.form = foreign_form(registry, facts, end);
    }
    if let (Forms::Annual, Some(fill)) = (forms, fill) {
        let critical = crate::checks::critical_for(crate::checks::filer_template(registry, &period));
        if TRIGGERS.iter().any(|name| critical.contains(name) && period.get(registry, name).is_none()) {
            let (mut values, mut sources, mut changed) = (tag_values, tag_sources, false);
            for name in FILLED {
                let Some(i) = registry.try_var(name) else { continue };
                if period.values[i].is_none() && !removed[i] {
                    if let Some(Filled::Value(value, source)) = fill(end, name, FillMode::Gap) {
                        values[i] = Some(value);
                        sources[i] = Some(source);
                        changed = true;
                    }
                }
            }
            if changed {
                // The formulas run again: a filled value is a term of other variables.
                (period.values, period.sources) = finish(registry, values, sources, mixed_vintage);
                explain_removed(registry, &removed, &scale_notes, &mut period.values, &mut period.sources);
                add_notes(&kept, &mut period.sources);
            }
        }
    }
    period
}

#[derive(Debug, Clone)]
pub struct Company {
    pub name: String,
    pub annual: Vec<PeriodData>,
    pub quarterly: Vec<PeriodData>,
    /// The year-to-date periods of the quarter of the latest 10-Q, when it is newer than the last fiscal year (`ytd_chain`; else empty).
    pub ytd: Vec<Option<YtdPeriod>>,
    /// The currency of the values ("USD"; for an ifrs-full filer its reporting currency; "unknown" if that is not known). No conversion.
    pub currency: String,
    /// The filer's naming of its fiscal years (`CompanyFacts::fiscal_year_offset`).
    pub fiscal_year_offset: i32,
}

/// The latest `n_periods` fiscal years and `n_periods` quarters.
pub fn map_company(registry: &Registry, facts: &CompanyFacts, n_periods: usize) -> Company {
    map_company_with(registry, facts, n_periods, None)
}

pub fn map_company_with(registry: &Registry, facts: &CompanyFacts, n_periods: usize, fill: Option<Fill>) -> Company {
    let mut out = Company {
        name: facts.entity_name.clone().unwrap_or_default(),
        annual: Vec::new(),
        quarterly: Vec::new(),
        ytd: Vec::new(),
        currency: facts.currency().unwrap_or_else(|| "unknown".to_string()),
        fiscal_year_offset: facts.fiscal_year_offset(),
    };
    for forms in [Forms::Annual, Forms::Quarterly] {
        for end in period_ends(facts, &registry.anchors, forms, Some(n_periods)) {
            let period = resolve_period_with(registry, facts, &end, forms, fill);
            match forms {
                Forms::Annual => out.annual.push(period),
                _ => out.quarterly.push(period),
            }
        }
    }
    if let (Some(y), Some(q)) = (out.annual.last(), out.quarterly.last()) {
        if q.end > y.end {
            let ends: Vec<String> = out.annual.iter().map(|p| p.end.clone()).collect();
            out.ytd = ytd_chain(registry, facts, &ends, &q.end);
        }
    }
    out
}

/// The flows from the first day of a fiscal year to the end of a quarter, and the balances of that quarter end.
#[derive(Debug, Clone)]
pub struct YtdPeriod {
    pub data: PeriodData,
    /// Days from the end of the fiscal year before to the end of the quarter.
    pub days: i64,
    /// The other filed values of the revenue; a reader sees with them if the fiscal year and this period have one scope.
    pub scope: ScopeRevenue,
}

/// A quarter is given two times: in its 10-Q, and in the 10-Q one year later. The value of `YtdPeriod::data` is the latest one, of the
/// filing date D. If it is equal to the first one, its scope is that of the last 10-K before D (`year_before`). If the filer gave it again
/// with a different scope, the first 10-K after D has that scope (`year_after`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScopeRevenue {
    /// The revenue of the year to date in its first filing.
    pub first: Option<f64>,
    /// The revenue of the whole fiscal year in the last 10-K filed on or before D (when there is none: in its first 10-K).
    pub year_before: Option<f64>,
    /// The revenue of the whole fiscal year in the first 10-K filed after D.
    pub year_after: Option<f64>,
}

/// The year-to-date periods of one quarter, back in time: item 0 is the period after the last of `annual_ends` up to `q_end`, item i
/// is the same quarter i fiscal years before (`annual_ends.len() + 1` items at most). The same quarter: the quarter end with the
/// nearest number of days after its fiscal year end, at most 45 days different (the caller sets its own smaller limit).
/// `None`: the filer has no such quarter.
pub fn ytd_chain(registry: &Registry, facts: &CompanyFacts, annual_ends: &[String], q_end: &str) -> Vec<Option<YtdPeriod>> {
    let day = |x: &str| crate::dates::parse(x);
    let mut fy: Vec<i64> = annual_ends.iter().filter_map(|e| day(e)).collect();
    let (Some(&last), Some(&first), Some(q)) = (fy.last(), fy.first(), day(q_end)) else { return Vec::new() };
    let length = q - last;
    if fy.len() != annual_ends.len() || length <= 0 {
        return Vec::new();
    }
    fy.insert(0, first - 365); // the fiscal year before the first one: only its length is assumed
    let quarters: Vec<(String, i64)> = period_ends(facts, &registry.anchors, Forms::Quarterly, None).into_iter().filter_map(|e| day(&e).map(|d| (e, d))).collect();
    fy.iter()
        .rev()
        .map(|&year_end| {
            let (end, d) = quarters.iter().filter(|(_, d)| *d > year_end).min_by_key(|(_, d)| (d - year_end - length).abs())?;
            let days = d - year_end;
            if (days - length).abs() > 45 {
                return None;
            }
            let start = year_end + 1;
            let data = resolve_period_with(registry, facts, end, Forms::Ytd { start }, None);
            let year = annual_ends.iter().find(|e| day(e).is_some_and(|x| x > *d));
            let scope = scope_revenue(
                &revenue_filings(registry, facts, |f| crate::facts::filed_ytd(f, end, start)),
                &year.map(|y| revenue_filings(registry, facts, |f| crate::facts::filed_annual(f, y))).unwrap_or_default(),
            );
            Some(YtdPeriod { data, days, scope })
        })
        .collect()
}

/// The filed values of the revenue by filing date. When one filing has more than one revenue variable, the first of `REVENUE_NAMES` counts.
fn revenue_filings(registry: &Registry, facts: &CompanyFacts, of: impl Fn(&[crate::facts::Fact]) -> Vec<(String, f64)>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for i in REVENUE_NAMES.iter().filter_map(|name| registry.try_var(name)) {
        let v = &registry.variables[i];
        for (filed, value) in v.tags.iter().flat_map(|t| of(facts.entries(t, &v.unit))) {
            out.entry(filed).or_insert(value);
        }
    }
    out
}

/// `ytd` and `year`: the filed values of the year to date and of its fiscal year, by filing date.
fn scope_revenue(ytd: &BTreeMap<String, f64>, year: &BTreeMap<String, f64>) -> ScopeRevenue {
    let date = ytd.last_key_value().map_or("", |x| x.0.as_str());
    ScopeRevenue {
        first: ytd.first_key_value().map(|x| *x.1),
        year_before: year.iter().rfind(|x| x.0.as_str() <= date).or_else(|| year.first_key_value()).map(|x| *x.1),
        year_after: year.iter().find(|x| x.0.as_str() > date).map(|x| *x.1),
    }
}

/// The date of the first 10-Q for the quarter that ends on `end` (from the anchor facts).
pub fn first_10q(registry: &Registry, facts: &CompanyFacts, end: &str) -> Option<String> {
    let of = |t| facts.entries(t, "USD").iter().filter(|e| e.end == end && Forms::Quarterly.has(e.form.as_deref())).filter_map(|e| e.filed.clone());
    registry.anchors.iter().flat_map(of).min()
}

/// The variables of the revenue, in the order in which a reader takes them.
const REVENUE_NAMES: [&str; 3] = ["revenue", "revenue_from_contracts", "revenue_total_pre2018"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::testing::{company, fact};

    const FY: (Option<&str>, &str) = (Some("2024-01-01"), "2024-12-31");

    fn flow(val: f64) -> Vec<crate::facts::Fact> {
        vec![fact(FY.0, FY.1, val, "10-K", "2025-02-01")]
    }

    fn flow_at(start: &str, end: &str, val: f64) -> Vec<crate::facts::Fact> {
        vec![fact(Some(start), end, val, "10-K", "2023-02-01")]
    }

    fn balance(val: f64) -> Vec<crate::facts::Fact> {
        vec![fact(None, FY.1, val, "10-K", "2025-02-01")]
    }

    fn resolve(concepts: Vec<(&str, Vec<crate::facts::Fact>)>) -> (Registry, PeriodData) {
        let registry = Registry::embedded().unwrap();
        let facts = company(concepts);
        let period = resolve_period(&registry, &facts, FY.1, Forms::Annual);
        (registry, period)
    }

    #[test]
    fn same_variable_from_different_tags() {
        let (r, a) = resolve(vec![("Revenues", flow(100.0)), ("InterestExpense", flow(5.0))]);
        let (_, b) = resolve(vec![("Revenues", flow(100.0)), ("InterestExpenseNonoperating", flow(7.0))]);
        assert_eq!(a.get(&r, "interest_expense"), Some(5.0));
        assert_eq!(b.get(&r, "interest_expense"), Some(7.0));
        assert_eq!(a.source(&r, "interest_expense"), "us-gaap/InterestExpense");
        assert_eq!(b.source(&r, "interest_expense"), "us-gaap/InterestExpenseNonoperating");
    }

    #[test]
    fn formula_fills_a_variable_with_no_tag_and_a_tag_wins_over_a_formula() {
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("CostOfRevenue", flow(60.0))]);
        assert_eq!(p.get(&r, "gross_profit"), Some(40.0));
        assert_eq!(p.source(&r, "gross_profit"), "= revenue - cogs_total");
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("CostOfRevenue", flow(60.0)), ("GrossProfit", flow(41.0))]);
        assert_eq!(p.get(&r, "gross_profit"), Some(41.0));
        assert_eq!(p.source(&r, "gross_profit"), "us-gaap/GrossProfit");
    }

    #[test]
    fn a_pair_gives_the_fair_value_and_the_book_value_of_one_scope() {
        let pair = |tags: Vec<(&'static str, Vec<crate::facts::Fact>)>| {
            let mut all = vec![("Revenues", flow(100.0))];
            all.extend(tags);
            let (r, p) = resolve(all);
            (p.get(&r, "debt_fair_value"), p.get(&r, "debt_fair_value_book"))
        };
        // the first pair with both values wins
        assert_eq!(pair(vec![("DebtInstrumentFairValue", balance(95.0)), ("DebtInstrumentCarryingAmount", balance(101.0)), ("LongTermDebtFairValue", balance(90.0)), ("LongTermDebt", balance(100.0))]), (Some(90.0), Some(100.0)));
        assert_eq!(pair(vec![("LongTermDebtFairValue", balance(90.0)), ("DebtInstrumentFairValue", balance(95.0)), ("DebtInstrumentCarryingAmount", balance(101.0))]), (Some(95.0), Some(101.0)));
        // a mixed pair: the fair value alone
        assert_eq!(pair(vec![("LongTermDebtFairValue", balance(90.0)), ("LongTermDebtNoncurrent", balance(100.0))]), (Some(90.0), None));
    }

    #[test]
    fn total_debt_from_parts() {
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("CommercialPaper", balance(2.0)),
            ("LongTermDebtCurrent", balance(10.0)),
            ("LongTermDebtNoncurrent", balance(68.0)),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(12.0));
        assert_eq!(p.get(&r, "long_term_debt_total"), Some(78.0));
        assert_eq!(p.get(&r, "total_debt"), Some(80.0));
    }

    #[test]
    fn two_tags_with_the_same_value_count_one_time() {
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", balance(6.4)),
            ("LongTermDebtAndCapitalLeaseObligationsCurrent", balance(6.4)),
            ("LongTermDebtNoncurrent", balance(54.8)),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(6.4));
        assert!(p.source(&r, "debt_current").contains("counted one time"));
        assert!((p.get(&r, "total_debt").unwrap() - 61.2).abs() < 1e-9);
    }

    /// A balance fact of the period end `end` in the filing `accn`.
    fn bal(end: &str, val: f64, accn: &str) -> Vec<crate::facts::Fact> {
        let mut f = fact(None, end, val, "10-K", "2025-02-01");
        f.accn = Some(accn.to_string());
        vec![f]
    }

    fn two(a: Vec<crate::facts::Fact>, b: Vec<crate::facts::Fact>) -> Vec<crate::facts::Fact> {
        a.into_iter().chain(b).collect()
    }

    /// IBM (company facts, 10-Q of 2026-09-30): "Short-term debt" 7.013B holds the current part of long-term debt 7.009B.
    /// The tie-out 63.813 - 56.804 = 7.009 is in one filing, and the filer shows once (10-K 2025: 6.424B in both tags) that
    /// the short-term line holds the current part. Then the debt is the short-term line + the non-current debt.
    #[test]
    fn tie_out_and_the_filer_showing_it_once_make_one_item_ibm() {
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", two(bal("2023-12-31", 6.424e9, "A1"), bal("2024-12-31", 7.013e9, "A2"))),
            ("LongTermDebtAndCapitalLeaseObligationsCurrent", two(bal("2023-12-31", 6.424e9, "A1"), bal("2024-12-31", 7.009e9, "A2"))),
            ("LongTermDebtNoncurrent", bal("2024-12-31", 56.804e9, "A2")),
            ("LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities", bal("2024-12-31", 63.813e9, "A2")),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(7.013e9));
        assert_eq!(p.get(&r, "total_debt"), Some(63.817e9));
        assert!(p.source(&r, "debt_current").contains("holds long_term_debt_current"), "{}", p.source(&r, "debt_current"));
    }

    /// Two separate lines 0.01% apart (ETR-like), the tie-out holds (it is an identity for any filer), the short-term line is
    /// the larger: with no showing by the filer, the two amounts are added.
    #[test]
    fn near_equal_separate_lines_are_added_without_the_filer_showing_it() {
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", bal("2024-12-31", 1330.112e6, "A2")),
            ("LongTermDebtCurrent", bal("2024-12-31", 1329.985e6, "A2")),
            ("LongTermDebtNoncurrent", bal("2024-12-31", 9000e6, "A2")),
            ("LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities", bal("2024-12-31", 10329.985e6, "A2")),
        ]);
        assert!((p.get(&r, "debt_current").unwrap() - 2660.097e6).abs() < 1.0);
        // and a filer that showed it once, but a period with no tie-out (no total tag): added
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", two(bal("2023-12-31", 6.0e9, "A1"), bal("2024-12-31", 7.013e9, "A2"))),
            ("LongTermDebtCurrent", two(bal("2023-12-31", 6.0e9, "A1"), bal("2024-12-31", 7.009e9, "A2"))),
            ("LongTermDebtNoncurrent", bal("2024-12-31", 56.804e9, "A2")),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(14.022e9));
    }

    /// The facts of the IBM-like case: proof at `proof_end`, the period 2024-12-31 with S, C, N, T in one filing.
    fn rule_case(proof_end: &str, s: f64, c: f64, extra: Vec<(&str, f64, f64)>) -> (Registry, PeriodData) {
        let t = 56.804e9 + c;
        let mut sf = two(bal(proof_end, 6.0e9, "A1"), bal("2024-12-31", s, "A2"));
        let mut cf = two(bal(proof_end, 6.0e9, "A1"), bal("2024-12-31", c, "A2"));
        for (end, sv, cv) in extra {
            sf = two(sf, bal(end, sv, "A3"));
            cf = two(cf, bal(end, cv, "A3"));
        }
        resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", sf),
            ("LongTermDebtAndCapitalLeaseObligationsCurrent", cf),
            ("LongTermDebtNoncurrent", bal("2024-12-31", 56.804e9, "A2")),
            ("LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities", bal("2024-12-31", t, "A2")),
        ])
    }

    #[test]
    fn the_rule_needs_a_near_proof_a_small_gap_and_no_neighbour_with_a_smaller_short_line() {
        // merged: proof in the year before, gap 4M of 7,013M (IBM) or 0.6M of 400M (DOV-like)
        let (r, p) = rule_case("2023-12-31", 7.013e9, 7.009e9, vec![]);
        assert_eq!(p.get(&r, "debt_current"), Some(7.013e9));
        // the proof is from a far year (7 years): added
        let (r, p) = rule_case("2017-12-31", 7.013e9, 7.009e9, vec![]);
        assert_eq!(p.get(&r, "debt_current"), Some(14.022e9));
        // a large gap (296M of 1,145M): added
        let (r, p) = rule_case("2023-12-31", 1.145e9, 0.849e9, vec![]);
        assert_eq!(p.get(&r, "debt_current"), Some(1.994e9));
        // the quarter just after has S < C: added
        let (r, p) = rule_case("2023-12-31", 7.013e9, 7.009e9, vec![("2025-03-31", 0.15e9, 1.099e9)]);
        assert_eq!(p.get(&r, "debt_current"), Some(14.022e9));
        // a neighbour with S >= C does not refuse
        let (r, p) = rule_case("2023-12-31", 7.013e9, 7.009e9, vec![("2025-03-31", 7.1e9, 7.0e9)]);
        assert_eq!(p.get(&r, "debt_current"), Some(7.013e9));
    }

    #[test]
    fn a_value_in_many_filings_is_one_filing_for_the_tie_out_dov() {
        // DOV 10-K 2024-12-31: S 400.056M, C 399.411M, N 2,529.346M, T 2,928.757M; the same values are in four later filings
        let mut sf = bal("2023-12-31", 6.0e8, "A1");
        let mut cf = bal("2023-12-31", 6.0e8, "A1");
        let (mut nf, mut tf) = (Vec::new(), Vec::new());
        for a in ["A2", "A3", "A4"] {
            sf = two(sf, bal("2024-12-31", 400.056e6, a));
            cf = two(cf, bal("2024-12-31", 399.411e6, a));
            nf = two(nf, bal("2024-12-31", 2529.346e6, a));
            tf = two(tf, bal("2024-12-31", 2928.757e6, a));
        }
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("ShortTermBorrowings", sf),
            ("LongTermDebtCurrent", cf),
            ("LongTermDebtNoncurrent", nf),
            ("LongTermDebt", tf),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(400.056e6));
    }

    /// Commercial paper and the current part of long-term debt are two lines: added (the tie-out holds, the filer never showed it).
    #[test]
    fn commercial_paper_and_current_long_term_debt_are_added() {
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("CommercialPaper", balance(5.893e9)),
            ("LongTermDebtCurrent", balance(1.546e9)),
            ("LongTermDebtNoncurrent", balance(25.595e9)),
            ("LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities", balance(27.141e9)),
        ]);
        assert_eq!(p.get(&r, "debt_current"), Some(7.439e9));
    }

    #[test]
    fn optional_term_with_no_value_is_recorded() {
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("Depreciation", flow(8.0))]);
        assert_eq!(p.get(&r, "da_total"), Some(8.0));
        assert!(p.source(&r, "da_total").contains("no value: opex_amortization"));
    }

    #[test]
    fn sign_flip_gives_a_negative_outflow() {
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("PaymentsToAcquirePropertyPlantAndEquipment", flow(9.0))]);
        assert_eq!(p.get(&r, "capex"), Some(-9.0));
    }

    fn shares_company(shares: f64, eps: f64, income: f64) -> (Registry, PeriodData) {
        let registry = Registry::embedded().unwrap();
        let mut facts = company(vec![("Revenues", flow(26_000_000_000.0)), ("NetIncomeLoss", flow(income))]);
        let gaap = facts.facts.get_mut("us-gaap").unwrap();
        for (name, unit, val) in [
            ("EarningsPerShareDiluted", "USD/shares", eps),
            ("WeightedAverageNumberOfDilutedSharesOutstanding", "shares", shares),
        ] {
            let mut units = std::collections::HashMap::new();
            units.insert(unit.to_string(), flow(val));
            gaap.insert(name.to_string(), crate::facts::Concept { units });
        }
        let period = resolve_period(&registry, &facts, FY.1, Forms::Annual);
        (registry, period)
    }

    #[test]
    fn share_count_in_millions_is_corrected() {
        let (r, p) = shares_company(716.4, 11.95, 8_563_000_000.0);
        assert!((p.get(&r, "shares_diluted").unwrap() - 716_400_000.0).abs() < 1.0);
        assert!(p.source(&r, "shares_diluted").contains("x1,000,000"));
    }

    #[test]
    fn share_count_from_net_income_and_eps_when_the_filer_has_no_tag() {
        let registry = Registry::embedded().unwrap();
        let mut facts = company(vec![("Revenues", flow(100.0)), ("NetIncomeLoss", flow(-3_510_000_000.0))]);
        let mut units = std::collections::HashMap::new();
        units.insert("USD/shares".to_string(), flow(-3.0));
        facts.facts.get_mut("us-gaap").unwrap().insert("EarningsPerShareDiluted".to_string(), crate::facts::Concept { units });
        let p = resolve_period(&registry, &facts, FY.1, Forms::Annual);
        assert!((p.get(&registry, "shares_diluted").unwrap() - 1_170_000_000.0).abs() < 1.0);
        assert!(p.source(&registry, "shares_diluted").contains("net income / eps_diluted"));
    }

    #[test]
    fn correct_share_count_and_a_stock_split_do_not_change() {
        let (r, p) = shares_company(716_400_000.0, 11.95, 8_563_000_000.0);
        assert_eq!(p.get(&r, "shares_diluted"), Some(716_400_000.0));
        assert_eq!(p.source(&r, "shares_diluted"), "us-gaap/WeightedAverageNumberOfDilutedSharesOutstanding");
        let (r, p) = shares_company(179_100_000.0, 11.95, 8_563_000_000.0);   // a factor of 4
        assert_eq!(p.get(&r, "shares_diluted"), Some(179_100_000.0));
    }

    #[test]
    fn alias_sequence_decides_when_a_filer_has_two_tags() {
        // Dividends: total cash paid > common only > declared.
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("PaymentsOfDividendsCommonStock", flow(6.0)), ("PaymentsOfDividends", flow(7.0)), ("DividendsCommonStockCash", flow(8.0))]);
        assert_eq!(p.get(&r, "dividends_paid"), Some(-7.0));
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("DividendsCommonStockCash", flow(8.0))]);
        assert_eq!(p.get(&r, "dividends_paid"), Some(-8.0));
        // Interest income: the specific tag before the catch-all tag.
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("InterestIncomeOther", flow(1.0)), ("InvestmentIncomeInterest", flow(2.0))]);
        assert_eq!(p.get(&r, "interest_income"), Some(2.0));
        assert_eq!(p.source(&r, "interest_income"), "us-gaap/InvestmentIncomeInterest");
    }

    #[test]
    fn negate_changes_the_sign_and_keeps_a_receipt_positive() {
        // The tag is positive for a payment; the variable is a cash flow.
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("PaymentsForProceedsFromOtherInvestingActivities", flow(7.0))]);
        assert_eq!(p.get(&r, "other_investing"), Some(-7.0));
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("PaymentsForProceedsFromOtherInvestingActivities", flow(-3.0))]);
        assert_eq!(p.get(&r, "other_investing"), Some(3.0));
    }

    #[test]
    fn capex_total_is_equipment_and_capitalized_software() {
        // PLANNING/RULES.md R2. Purchased intangibles are not in capex_total.
        let (r, p) = resolve(vec![
            ("Revenues", flow(1000.0)),
            ("PaymentsToAcquirePropertyPlantAndEquipment", flow(50.0)),
            ("PaymentsToDevelopSoftware", flow(30.0)),
            ("PaymentsToAcquireIntangibleAssets", flow(10.0)),
        ]);
        assert_eq!(p.get(&r, "capex"), Some(-50.0));
        assert_eq!(p.get(&r, "capex_total"), Some(-80.0));
        assert_eq!(p.get(&r, "purchases_of_intangibles"), Some(-10.0));
        assert_eq!(p.source(&r, "capex_total"), "= capex + capitalized_software");
    }

    #[test]
    fn revenue_of_a_bank_a_landlord_and_an_investment_company() {
        // A bank: the contract-revenue tag is a small part of its income.
        let (r, p) = resolve(vec![
            ("InterestIncomeExpenseNet", flow(600.0)),
            ("NoninterestIncome", flow(140.0)),
            ("RevenueFromContractWithCustomerExcludingAssessedTax", flow(90.0)),
        ]);
        assert_eq!(p.get(&r, "revenue"), Some(740.0));
        assert_eq!(p.source(&r, "revenue"), "= net_interest_income + noninterest_income");
        // A total tag wins.
        let (r, p) = resolve(vec![("Revenues", flow(750.0)), ("InterestIncomeExpenseNet", flow(600.0)), ("NoninterestIncome", flow(140.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(750.0));
        // Most companies: contract revenue. The sales tag (before 2018) comes after it.
        let (r, p) = resolve(vec![("RevenueFromContractWithCustomerExcludingAssessedTax", flow(90.0)), ("SalesRevenueNet", flow(95.0)), ("OperatingLeaseLeaseIncome", flow(4.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(90.0));
        assert_eq!(p.source(&r, "revenue"), "= revenue_from_contracts");
        // A landlord and an investment company.
        let (r, p) = resolve(vec![("OperatingLeaseLeaseIncome", flow(3094.0))]);
        assert_eq!(p.source(&r, "revenue"), "= lease_income");
        let (r, p) = resolve(vec![("GrossInvestmentIncomeOperating", flow(3052.0))]);
        assert_eq!((p.get(&r, "revenue"), p.source(&r, "revenue")), (Some(3052.0), "= investment_income_operating"));
        // A mortgage REIT (DX, NLY, AGNC): the interest income on its loans and securities.
        let (r, p) = resolve(vec![("InterestIncomeOperating", flow(533.0))]);
        assert_eq!((p.get(&r, "revenue"), p.source(&r, "revenue")), (Some(533.0), "= investment_income_operating"));
        // A company with no revenue and only a small interest income on debt securities (BHVN): no revenue.
        let (r, p) = resolve(vec![("InterestIncomeDebtSecuritiesOperating", flow(5.0))]);
        assert_eq!(p.get(&r, "revenue"), None);
    }

    #[test]
    fn revenue_before_2018_uses_the_goods_and_services_sales_tags() {
        // A filer with only SalesRevenueGoodsNet in 2015 (KO, MRK, SYY): the value is the revenue.
        let (r, p) = resolve(vec![("SalesRevenueGoodsNet", flow(44294.0)), ("SalesAllowancesGoods", flow(6800.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(44294.0));
        assert_eq!(p.source(&r, "revenue"), "= revenue_total_pre2018");
        assert_eq!(p.get(&r, "revenue_from_contracts"), None);
        assert_eq!(p.source(&r, "revenue_total_pre2018"), "us-gaap/SalesRevenueGoodsNet");
        // A seller of services (FIS, VRSK).
        let (r, p) = resolve(vec![("SalesRevenueServicesNet", flow(6596.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(6596.0));
        // The total tags come first: a later tag never replaces them.
        let (r, p) = resolve(vec![("SalesRevenueNet", flow(100.0)), ("SalesRevenueGoodsNet", flow(60.0)), ("SalesRevenueServicesNet", flow(40.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(100.0));
        let (r, p) = resolve(vec![("RevenueFromContractWithCustomerExcludingAssessedTax", flow(90.0)), ("SalesRevenueGoodsNet", flow(95.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(90.0));
        // A refiner (VLO).
        let (r, p) = resolve(vec![("RefiningAndMarketingRevenue", flow(87804.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(87804.0));
        // A part tag never stands in the contract-revenue variable: it holds a total only.
        let (r, p) = resolve(vec![("SalesRevenueGoodsNet", flow(29970.0))]);
        assert_eq!(p.get(&r, "revenue_from_contracts"), None);
        assert_eq!(p.get(&r, "revenue_total_pre2018"), Some(29970.0));
    }

    #[test]
    fn revenue_total_tags_of_a_utility_a_hospital_operator_and_a_lessor() {
        // Each tag alone gives the revenue; a mutant that drops one tag fails here.
        for (tag, value) in [("UtilityRevenue", 17_000.0), ("HealthCareOrganizationRevenue", 51_336.0), ("RealEstateRevenueNet", 2_817.0)] {
            let (r, p) = resolve(vec![(tag, flow(value))]);
            assert_eq!(p.get(&r, "revenue"), Some(value), "{tag}");
            assert_eq!(p.source(&r, "revenue"), "= revenue_total_pre2018", "{tag}");
            assert_eq!(p.source(&r, "revenue_total_pre2018"), format!("us-gaap/{tag}"), "{tag}");
        }
        // A total tag of the period wins over the pre-2018 total.
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("UtilityRevenue", flow(60.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(100.0));
    }

    #[test]
    fn gross_profit_needs_one_basis() {
        // One fact of the year in one filing.
        let one = |val: f64, filed: &str, accn: &str| {
            let mut f = fact(FY.0, FY.1, val, "10-K", filed);
            f.accn = Some(accn.to_string());
            f
        };
        let (old, new) = ("2015-02-19", "2017-02-28");
        // HWM 2014: revenue restated in the filing of 2017, cost of revenue only in the filing of 2015
        // (the filing of 2015 gives the old revenue 13000, a different value): no value.
        let (r, p) = resolve(vec![
            ("Revenues", vec![one(13000.0, old, "A-15"), one(12542.0, new, "A-17")]),
            ("CostOfRevenue", vec![one(19137.0, old, "A-15")]),
        ]);
        assert_eq!(p.get(&r, "revenue"), Some(12542.0));
        assert_eq!(p.get(&r, "gross_profit"), None);
        assert!(p.source(&r, "gross_profit").contains("different filings"), "{}", p.source(&r, "gross_profit"));
        // Restated cost of revenue and old revenue: no value either.
        let (r, p) = resolve(vec![
            ("Revenues", vec![one(100.0, old, "A-15")]),
            ("CostOfRevenue", vec![one(60.0, old, "A-15"), one(58.0, new, "A-17")]),
        ]);
        assert_eq!(p.get(&r, "gross_profit"), None);
        // Two filings, but the other filing gives the same value: a value. (Revenue tag with the contract tag.)
        let (r, p) = resolve(vec![
            ("RevenueFromContractWithCustomerExcludingAssessedTax", vec![one(100.0, old, "A-15"), one(100.0, new, "A-17")]),
            ("CostOfRevenue", vec![one(60.0, old, "A-15")]),
        ]);
        assert_eq!(p.get(&r, "gross_profit"), Some(40.0));
        // Two filings and a tag that the other filing does not have (a tag change): a value.
        let (r, p) = resolve(vec![("Revenues", vec![one(100.0, new, "A-17")]), ("CostOfRevenue", vec![one(60.0, old, "A-15")])]);
        assert_eq!(p.get(&r, "gross_profit"), Some(40.0));
        // No accession number: no guard.
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("CostOfRevenue", vec![one(60.0, old, "A-15")])]);
        assert_eq!(p.get(&r, "gross_profit"), Some(40.0));
        // One basis and a negative result (a cruise line in 2020): the value stays.
        let (r, p) = resolve(vec![("Revenues", vec![one(12542.0, new, "A-17")]), ("CostOfRevenue", vec![one(19137.0, new, "A-17")])]);
        assert_eq!(p.get(&r, "gross_profit"), Some(-6595.0));
        // The operating income formula does not use a value that was removed for a mixed basis.
        let (r, p) = resolve(vec![
            ("Revenues", vec![one(13000.0, old, "A-15"), one(12542.0, new, "A-17")]),
            ("CostOfRevenue", vec![one(19137.0, old, "A-15")]),
            ("OperatingExpenses", vec![one(100.0, new, "A-17")]),
        ]);
        assert_eq!(p.get(&r, "operating_income"), None);
        // A reported gross-profit tag is never changed.
        let (r, p) = resolve(vec![
            ("Revenues", vec![one(13000.0, old, "A-15"), one(12542.0, new, "A-17")]),
            ("CostOfRevenue", vec![one(19137.0, old, "A-15")]),
            ("GrossProfit", flow(41.0)),
        ]);
        assert_eq!(p.get(&r, "gross_profit"), Some(41.0));
    }

    #[test]
    fn interest_income_is_revenue_only_for_an_unclassified_balance_sheet_and_a_large_share_of_assets() {
        // APTV, a biotech: a current-assets total, thus the interest income is not revenue.
        let (r, p) = resolve(vec![("InterestIncomeOperating", flow(5.0)), ("AssetsCurrent", balance(900.0)), ("Assets", balance(1000.0))]);
        assert_eq!(p.get(&r, "revenue"), None);
        // ARE, UMH: no current-assets total, but the interest income is 0.05% of total assets.
        let (r, p) = resolve(vec![("InterestIncomeOperating", flow(5.0)), ("Assets", balance(10000.0))]);
        assert_eq!(p.get(&r, "revenue"), None);
        // A mortgage REIT: 5% of total assets.
        let (r, p) = resolve(vec![("InterestAndDividendIncomeOperating", flow(50.0)), ("Assets", balance(1000.0))]);
        assert_eq!((p.get(&r, "revenue"), p.source(&r, "revenue")), (Some(50.0), "= investment_income_operating"));
        // The total of investment income of a fund has no scope.
        let (r, p) = resolve(vec![("GrossInvestmentIncomeOperating", flow(5.0)), ("AssetsCurrent", balance(900.0)), ("Assets", balance(100000.0))]);
        assert_eq!(p.get(&r, "revenue"), Some(5.0));
    }

    #[test]
    fn scope_of_the_interest_income_tags_edge_cases() {
        let revenue = |concepts: Vec<(&str, Vec<crate::facts::Fact>)>| {
            let (r, p) = resolve(concepts);
            p.get(&r, "revenue")
        };
        // A large share of total assets, but the filer has a current-assets total.
        assert_eq!(revenue(vec![("InterestIncomeOperating", flow(500.0)), ("AssetsCurrent", balance(900.0)), ("Assets", balance(1000.0))]), None);
        // Exactly 1% of total assets: a value.
        assert_eq!(revenue(vec![("InterestIncomeOperating", flow(10.0)), ("Assets", balance(1000.0))]), Some(10.0));
        // Just below 1%: no value.
        assert_eq!(revenue(vec![("InterestIncomeOperating", flow(9.99)), ("Assets", balance(1000.0))]), None);
        // Total assets of zero count as unknown: no share test.
        assert_eq!(revenue(vec![("InterestIncomeOperating", flow(1.0)), ("Assets", balance(0.0))]), Some(1.0));
        // Total assets unknown, no current-assets total (a fund or a mortgage REIT): a value.
        assert_eq!(revenue(vec![("InterestIncomeOperating", flow(1.0))]), Some(1.0));
    }

    #[test]
    fn scope_of_the_interest_income_tags_in_a_quarter() {
        let q = |val: f64| {
            let registry = Registry::embedded().unwrap();
            let facts = company(vec![
                ("InterestIncomeOperating", vec![fact(Some("2024-07-01"), "2024-09-30", val, "10-Q", "2024-11-01")]),
                ("Assets", vec![fact(None, "2024-09-30", 1000.0, "10-Q", "2024-11-01")]),
            ]);
            let p = resolve_period(&registry, &facts, "2024-09-30", Forms::Quarterly);
            p.get(&registry, "revenue")
        };
        // A quarter needs 0.25% of total assets (2.5), not 1% (10).
        assert_eq!(q(5.0), Some(5.0));
        assert_eq!(q(2.0), None);
    }

    #[test]
    fn a_period_with_no_balance_sheet_of_a_classified_filer_has_no_interest_revenue() {
        // The current-assets total is in the next year; the earlier year has income facts only (APTV FY2010).
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![
            ("InterestIncomeOperating", vec![fact(Some("2023-01-01"), "2023-12-31", 29.0, "10-K", "2025-02-01")]),
            ("AssetsCurrent", balance(900.0)),
            ("Assets", balance(1000.0)),
        ]);
        let p = resolve_period(&registry, &facts, "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), None);
        // An unclassified filer with no balance sheet in the period (ARCC, DX): a value.
        let facts = company(vec![("InterestIncomeOperating", vec![fact(Some("2023-01-01"), "2023-12-31", 29.0, "10-K", "2025-02-01")])]);
        let p = resolve_period(&registry, &facts, "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), Some(29.0));
    }

    #[test]
    fn total_assets_from_liabilities_and_equity_when_the_filer_has_no_assets_tag() {
        let (r, p) = resolve(vec![("Revenues", flow(100.0)), ("LiabilitiesAndStockholdersEquity", balance(3260.0))]);
        assert_eq!(p.get(&r, "total_assets"), Some(3260.0));
        assert_eq!(p.source(&r, "total_assets"), "= total_liabilities_and_equity");
    }

    #[test]
    fn formula_value_larger_than_its_total_is_not_used() {
        // The short-term investments are inside the cash line of this filer: the sum
        // counts them two times and is larger than the current assets.
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("CashAndCashEquivalentsAtCarryingValue", balance(2336.0)),
            ("ShortTermInvestments", balance(2000.0)),
            ("AssetsCurrent", balance(2459.0)),
        ]);
        assert_eq!(p.get(&r, "cash_and_short_term_investments"), None);
        assert!(p.source(&r, "cash_and_short_term_investments").contains(NOT_USED));
        assert_eq!(p.get(&r, "cash_and_equivalents"), Some(2336.0));
        // The usual case: the sum is smaller than the total, and it is used.
        let (r, p) = resolve(vec![
            ("Revenues", flow(100.0)),
            ("CashAndCashEquivalentsAtCarryingValue", balance(300.0)),
            ("ShortTermInvestments", balance(200.0)),
            ("AssetsCurrent", balance(2459.0)),
        ]);
        assert_eq!(p.get(&r, "cash_and_short_term_investments"), Some(500.0));
    }

    #[test]
    fn filing_value_fills_a_critical_input_and_the_formulas_use_it() {
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![("Revenues", flow(1000.0)), ("PaymentsToDevelopSoftware", flow(30.0))]);
        let fill = |end: &str, name: &str, mode: FillMode| {
            assert_eq!(end, FY.1);
            if name == "capex" && mode == FillMode::Gap { Some(Filled::Value(-50.0, "filing 0000000001-25-000001: acme_Capex".to_string())) } else { None }
        };
        let p = resolve_period_with(&registry, &facts, FY.1, Forms::Annual, Some(&fill));
        assert_eq!(p.get(&registry, "capex"), Some(-50.0));
        assert_eq!(p.get(&registry, "capex_total"), Some(-80.0));
        assert_eq!(p.from_filing(&registry), vec![("capex", "filing 0000000001-25-000001: acme_Capex")]);
        // A quarter, and a year with all critical inputs: the filing is not used.
        let never = |_: &str, _: &str, mode: FillMode| -> Option<Filled> {
            assert_eq!(mode, FillMode::Lines, "a year with all critical inputs needs no gap fill");
            None
        };
        let never_quarter = |_: &str, _: &str, _: FillMode| -> Option<Filled> { panic!("the filing must not be read") };
        let mut full = company(vec![("Revenues", flow(1000.0)), ("PaymentsToAcquirePropertyPlantAndEquipment", flow(50.0))]);
        let mut units = std::collections::HashMap::new();
        units.insert("shares".to_string(), flow(10.0));
        full.facts.get_mut("us-gaap").unwrap().insert("WeightedAverageNumberOfDilutedSharesOutstanding".to_string(), crate::facts::Concept { units });
        resolve_period_with(&registry, &full, FY.1, Forms::Annual, Some(&never));
        resolve_period_with(&registry, &facts, FY.1, Forms::Quarterly, Some(&never_quarter));
    }

    #[test]
    fn a_value_from_the_filing_has_no_note_that_the_filing_is_not_used() {
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![("Revenues", flow(1000.0)), ("PaymentsToDevelopSoftware", flow(30.0))]);
        let zero = "= 0 (filing a: the investing activities have no capital expenditure line)";
        // The lines give no capex, and the gap fill takes a value from the same 10-K.
        let fill = |_: &str, name: &str, mode: FillMode| match (mode, name) {
            (FillMode::Lines, "capex") => Some(Filled::Keep("10-K a not used: no capex line".to_string())),
            (FillMode::Gap, "capex") => Some(Filled::Value(0.0, zero.to_string())),
            _ => None,
        };
        let p = resolve_period_with(&registry, &facts, FY.1, Forms::Annual, Some(&fill));
        assert_eq!(p.source(&registry, "capex"), zero);
    }

    #[test]
    fn filing_lines_replace_capex_for_the_fiscal_years_of_the_filing_only() {
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![("Revenues", flow(1000.0)), ("PaymentsToAcquirePropertyPlantAndEquipment", flow(50.0)), ("PaymentsToDevelopSoftware", flow(5.0))]);
        // The 10-K holds the year FY.1 only: capex is 70 (equipment) and 20 (software) there.
        let fill = |end: &str, name: &str, mode: FillMode| {
            if mode != FillMode::Lines || end != FY.1 {
                return None;
            }
            match name {
                "capex" => Some(Filled::Value(-70.0, "10-K lines 0000000001-25-000001: us-gaap_A + acme_B".to_string())),
                "capitalized_software" => Some(Filled::Value(-20.0, "10-K lines 0000000001-25-000001: acme_S".to_string())),
                _ => None,
            }
        };
        let p = resolve_period_with(&registry, &facts, FY.1, Forms::Annual, Some(&fill));
        assert_eq!(p.get(&registry, "capex"), Some(-70.0));
        assert_eq!(p.source(&registry, "capex"), "10-K lines 0000000001-25-000001: us-gaap_A + acme_B");
        assert_eq!(p.get(&registry, "capex_total"), Some(-90.0));
        assert!(p.from_filing(&registry).is_empty(), "a replaced value is not a gap fill");
        // The company-facts value stays in its own variable.
        assert_eq!(p.get(&registry, "capex_companyfacts"), Some(-50.0));
        assert_eq!(p.get(&registry, "capitalized_software_companyfacts"), Some(-5.0));
        assert_eq!(p.source(&registry, "capex_companyfacts"), "us-gaap/PaymentsToAcquirePropertyPlantAndEquipment");
        // An older year: the filing does not hold it, the company facts stay.
        let old = company(vec![("Revenues", flow_at("2022-01-01", "2022-12-31", 900.0)), ("PaymentsToAcquirePropertyPlantAndEquipment", flow_at("2022-01-01", "2022-12-31", 40.0))]);
        let q = resolve_period_with(&registry, &old, "2022-12-31", Forms::Annual, Some(&fill));
        assert_eq!(q.get(&registry, "capex"), Some(-40.0));
        assert_eq!(q.source(&registry, "capex"), "us-gaap/PaymentsToAcquirePropertyPlantAndEquipment");
        assert_eq!(q.get(&registry, "capex_companyfacts"), Some(-40.0));
    }

    #[test]
    fn tag_with_no_variable_stays_in_raw_extras() {
        let (_, p) = resolve(vec![("Revenues", flow(100.0)), ("SomeCompanyDetail", flow(3.0))]);
        assert_eq!(p.raw_extras.get("us-gaap/SomeCompanyDetail"), Some(&3.0));
        assert!(!p.raw_extras.contains_key("us-gaap/Revenues"));
    }

    #[test]
    fn filed_date_comes_from_the_revenue_fact() {
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![
            ("Revenues", vec![fact(FY.0, FY.1, 100.0, "10-K", "2025-02-01")]),
            ("NetIncomeLoss", vec![fact(FY.0, FY.1, 9.0, "10-K", "2026-02-01")]),
        ]);
        let p = resolve_period(&registry, &facts, FY.1, Forms::Annual);
        assert_eq!(p.filed.as_deref(), Some("2025-02-01"));
        let facts = company(vec![("NetIncomeLoss", vec![fact(FY.0, FY.1, 9.0, "10-K", "2025-02-20")])]);
        let p = resolve_period(&registry, &facts, FY.1, Forms::Annual);
        assert_eq!(p.filed.as_deref(), Some("2025-02-20"));
    }

    /// Cameco FY2025 (40-F, accession 0001193125-26-116229): values from the SEC company facts, in CAD.
    fn ifrs_fixture() -> CompanyFacts {
        let f = |start: Option<&str>, val: f64| {
            let s = start.map(|s| format!(r#""start":"{s}","#)).unwrap_or_default();
            format!(r#"{{{s}"end":"2025-12-31","val":{val},"form":"40-F","filed":"2026-02-20","accn":"0001193125-26-116229"}}"#)
        };
        let flow = |unit: &str, val: f64| format!(r#"{{"units":{{"{unit}":[{}]}}}}"#, f(Some("2025-01-01"), val));
        let bal = |val: f64| format!(r#"{{"units":{{"CAD":[{}]}}}}"#, f(None, val));
        let json = format!(
            r#"{{"cik":1009001,"entityName":"CAMECO CORP","facts":{{"ifrs-full":{{"Revenue":{},"CostOfSales":{},"ProfitLossFromOperatingActivities":{},"ProfitLoss":{},"ProfitLossAttributableToOwnersOfParent":{},"CashFlowsFromUsedInOperatingActivities":{},"PurchaseOfPropertyPlantAndEquipmentClassifiedAsInvestingActivities":{},"DepreciationAndAmortisationExpense":{},"WeightedAverageShares":{},"DilutedEarningsLossPerShare":{},"Borrowings":{},"CashAndCashEquivalents":{},"EquityAttributableToOwnersOfParent":{},"Assets":{}}}}}}}"#,
            flow("CAD", 3481933000.0),
            flow("CAD", 2511660000.0),
            flow("CAD", 618142000.0),
            flow("CAD", 589542000.0),
            flow("CAD", 589577000.0),
            flow("CAD", 1408432000.0),
            flow("CAD", 333025000.0),
            flow("CAD", 293094000.0),
            flow("shares", 435361956.0),
            flow("CAD/shares", 1.35),
            bal(996348000.0),
            bal(1114860000.0),
            bal(6903363000.0),
            bal(10301282000.0),
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn ifrs_full_filer_gives_the_variables_in_its_own_currency() {
        let registry = Registry::embedded().unwrap();
        let p = resolve_period(&registry, &ifrs_fixture(), "2025-12-31", Forms::Annual);
        for (name, value) in [
            ("revenue", 3481933000.0),
            ("cogs_total", 2511660000.0),
            ("operating_income", 618142000.0),
            ("net_income", 589577000.0),
            ("net_income_incl_nci", 589542000.0),
            ("operating_cash_flow", 1408432000.0),
            ("capex", -333025000.0),
            ("da_total", 293094000.0),
            ("shares_basic", 435361956.0),
            ("eps_diluted", 1.35),
            ("total_debt", 996348000.0),
            ("cash_and_equivalents", 1114860000.0),
            ("equity", 6903363000.0),
            ("total_assets", 10301282000.0),
        ] {
            assert_eq!(p.get(&registry, name), Some(value), "{name}");
        }
        assert_eq!(p.source(&registry, "revenue"), "ifrs-full/Revenue");
    }

    #[test]
    fn annual_forms_include_40f_and_20f() {
        for form in ["10-K", "10-K/A", "40-F", "40-F/A", "20-F", "20-F/A"] {
            assert!(Forms::Annual.has(Some(form)), "{form}");
        }
        assert!(!Forms::Annual.has(Some("10-Q")) && !Forms::Quarterly.has(Some("40-F")));
    }

    fn parse(json: &str) -> CompanyFacts {
        serde_json::from_str(json).unwrap()
    }

    const REV: &str = r#""Revenue":{"units":{"USD":[{"start":"2025-01-01","end":"2025-12-31","val":7,"form":"20-F","filed":"2026-02-20"}]}}"#;

    #[test]
    fn the_reporting_currency_is_the_unit_of_the_latest_total_assets() {
        // Two units (Denison): USD to 2017, CAD later. CAD wins; the 2 USD facts are counted, not used.
        let facts = parse(
            r#"{"facts":{"ifrs-full":{"Assets":{"units":{
              "USD":[{"end":"2016-12-31","val":1,"form":"40-F"},{"end":"2017-12-31","val":2,"form":"40-F"}],
              "CAD":[{"end":"2024-12-31","val":3,"form":"40-F"},{"end":"2025-12-31","val":4,"form":"40-F"}]}}}}}"#,
        );
        assert_eq!(facts.reporting_currency(), Some("CAD"));
        assert_eq!(facts.currency().as_deref(), Some("CAD"));
        assert_eq!(facts.other_currency_facts(), 2);
        // Equal latest dates: the first unit in alphabetical order wins.
        let tie = parse(r#"{"facts":{"ifrs-full":{"Assets":{"units":{"ZAR":[{"end":"2025-12-31","val":1}],"CAD":[{"end":"2025-12-31","val":1}]}}}}}"#);
        assert_eq!(tie.reporting_currency(), Some("CAD"));
    }

    #[test]
    fn an_ifrs_full_filer_with_no_total_assets_has_no_currency_and_no_values() {
        let registry = Registry::embedded().unwrap();
        let facts = parse(&format!(r#"{{"facts":{{"ifrs-full":{{{REV}}}}}}}"#));
        assert_eq!(facts.currency(), None);
        let p = resolve_period(&registry, &facts, "2025-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), None, "no silent fallback to USD");
        // The company says "unknown", not "USD".
        assert_eq!(map_company(&registry, &facts, 3).currency, "unknown");
    }

    #[test]
    fn a_filer_with_us_gaap_and_ifrs_full_facts_keeps_its_us_gaap_values() {
        let registry = Registry::embedded().unwrap();
        let facts = parse(&format!(
            r#"{{"facts":{{"us-gaap":{{"Revenues":{{"units":{{"USD":[{{"start":"2025-01-01","end":"2025-12-31","val":9,"form":"10-K","filed":"2026-02-20"}}]}}}}}},
              "ifrs-full":{{{REV},"Assets":{{"units":{{"USD":[{{"end":"2025-12-31","val":1,"form":"20-F"}}]}}}}}}}}}}"#
        ));
        let p = resolve_period(&registry, &facts, "2025-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), Some(9.0));
        assert_eq!(map_company(&registry, &facts, 3).currency, "USD");
        // An ifrs-full year that has no us-gaap fact does not enter either.
        let p = resolve_period(&registry, &facts, "2024-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), None);
    }

    #[test]
    fn the_form_of_a_foreign_period_is_its_own_form() {
        let registry = Registry::embedded().unwrap();
        let p = resolve_period(&registry, &ifrs_fixture(), "2025-12-31", Forms::Annual);
        assert_eq!(p.form_label(), "40-F");
        let tenk = company(vec![("Revenues", flow(1.0))]);
        assert_eq!(resolve_period(&registry, &tenk, FY.1, Forms::Annual).form_label(), "10-K");
    }

    #[test]
    fn total_debt_is_the_sum_of_current_and_non_current_borrowings_where_borrowings_is_absent() {
        let registry = Registry::embedded().unwrap();
        let inst = |name: &str, v: f64| format!(r#""{name}":{{"units":{{"CAD":[{{"end":"2025-12-31","val":{v},"form":"40-F","filed":"2026-02-20"}}]}}}}"#);
        let facts = parse(&format!(r#"{{"facts":{{"ifrs-full":{{{},{},{}}}}}}}"#, inst("Assets", 100.0), inst("LongtermBorrowings", 70.0), inst("CurrentPortionOfLongtermBorrowings", 30.0)));
        let p = resolve_period(&registry, &facts, "2025-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "total_debt"), Some(100.0));
    }

    #[test]
    fn an_ifrs_filer_with_a_few_us_gaap_note_facts_is_still_an_ifrs_filer() {
        // BHP: 56 us-gaap facts of the oil and gas notes, no us-gaap statement total.
        let registry = Registry::embedded().unwrap();
        let facts = parse(&format!(
            r#"{{"facts":{{"us-gaap":{{"CapitalizedCostsProvedProperties":{{"units":{{"USD":[{{"end":"2025-12-31","val":5,"form":"20-F"}}]}}}}}},
              "ifrs-full":{{{REV},"Assets":{{"units":{{"USD":[{{"end":"2025-12-31","val":1,"form":"20-F"}}]}}}}}}}}}}"#
        ));
        assert!(!facts.has_us_gaap_statements());
        let p = resolve_period(&registry, &facts, "2025-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "revenue"), Some(7.0));
    }

    /// Three fiscal years and the nine months of each: the chain takes the year-to-date fact, not the quarter or the last twelve months,
    /// the latest filing for the value, and the other filed values in `scope`.
    fn ytd_company() -> crate::facts::CompanyFacts {
        let mut rev = Vec::new();
        for (k, (fy, nine, q3)) in [(100.0, 74.0, 26.0), (120.0, 88.0, 30.0), (150.0, 110.0, 38.0)].iter().enumerate() {
            let y = 2022 + k;
            rev.push(fact(Some(&format!("{y}-01-01")), &format!("{y}-12-31"), *fy, "10-K", &format!("{}-02-01", y + 1)));
            rev.push(fact(Some(&format!("{y}-01-01")), &format!("{y}-09-30"), *nine, "10-Q", &format!("{y}-10-25")));
            rev.push(fact(Some(&format!("{y}-07-01")), &format!("{y}-09-30"), *q3, "10-Q", &format!("{y}-10-25")));
        }
        rev.push(fact(Some("2025-01-01"), "2025-09-30", 160.0, "10-Q", "2025-10-24"));
        rev.push(fact(Some("2025-07-01"), "2025-09-30", 55.0, "10-Q", "2025-10-24"));
        rev.push(fact(Some("2024-10-01"), "2025-09-30", 201.0, "10-Q", "2025-10-24"));
        // the 10-Q of 2025 gives the nine months of 2024 again, 10% lower (a sold business)
        rev.push(fact(Some("2024-01-01"), "2024-09-30", 99.0, "10-Q", "2025-10-24"));
        company(vec![("Revenues", rev)])
    }

    #[test]
    fn the_chain_of_the_year_to_date() {
        let registry = Registry::embedded().unwrap();
        let c = map_company(&registry, &ytd_company(), 10);
        let got: Vec<_> = c.ytd.iter().map(|p| p.as_ref().map(|p| (p.data.end.clone(), p.days, p.data.get(&registry, "revenue"), p.scope.clone()))).collect();
        let row = |end: &str, days: i64, v: f64, first: f64, year: [Option<f64>; 2]| Some((end.to_string(), days, Some(v), ScopeRevenue { first: Some(first), year_before: year[0], year_after: year[1] }));
        assert_eq!(
            got,
            vec![
                row("2025-09-30", 273, 160.0, 160.0, [None, None]),
                row("2024-09-30", 274, 99.0, 110.0, [Some(150.0), None]),
                row("2023-09-30", 273, 88.0, 88.0, [Some(120.0); 2]),
                row("2022-09-30", 273, 74.0, 74.0, [Some(100.0); 2]),
            ]
        );
    }

    /// The 10-K of 2025 gives 2024 and 2023 again without the sold business. The nine months of 2024 have the new scope, so their year is the
    /// value after them (135); the nine months of 2023 have the old scope, so their year is the value before them (120), not the last (108).
    #[test]
    fn the_scope_values_of_a_year_that_a_later_10k_gives_again() {
        let registry = Registry::embedded().unwrap();
        let mut c = ytd_company();
        let rev = c.facts.get_mut("us-gaap").unwrap().get_mut("Revenues").unwrap().units.get_mut("USD").unwrap();
        for (y, v) in [(2025, 215.0), (2024, 135.0), (2023, 108.0)] {
            rev.push(fact(Some(&format!("{y}-01-01")), &format!("{y}-12-31"), v, "10-K", "2026-02-01"));
        }
        for (y, v) in [(2026, 170.0), (2025, 160.0)] {
            rev.push(fact(Some(&format!("{y}-01-01")), &format!("{y}-09-30"), v, "10-Q", "2026-10-24"));
        }
        rev.push(fact(Some("2023-01-01"), "2023-09-30", 88.0, "10-Q", "2024-10-25"));
        rev.push(fact(Some("2026-07-01"), "2026-09-30", 58.0, "10-Q", "2026-10-24"));
        let got = map_company(&registry, &c, 10).ytd;
        let scope = |i: usize| got[i].as_ref().unwrap().scope.clone();
        assert_eq!(scope(1), ScopeRevenue { first: Some(160.0), year_before: Some(215.0), year_after: None });
        assert_eq!(scope(2), ScopeRevenue { first: Some(110.0), year_before: Some(150.0), year_after: Some(135.0) });
        assert_eq!(scope(3), ScopeRevenue { first: Some(88.0), year_before: Some(120.0), year_after: Some(108.0) });
    }

    /// No look-ahead: on the day before the 10-Q the chain is empty (the last filing is the 10-K); on the day it is not.
    #[test]
    fn the_chain_uses_only_the_filings_up_to_the_date() {
        let registry = Registry::embedded().unwrap();
        let on = |d: &str| map_company(&registry, &ytd_company().filed_up_to(d), 10).ytd;
        assert!(on("2025-10-23").is_empty());
        assert_eq!(on("2025-10-24").len(), 4);
        // one year before, the nine months of 2024 have their first value
        let old = on("2024-10-25");
        assert_eq!(old[0].as_ref().unwrap().data.get(&registry, "revenue"), Some(110.0));
    }

    #[test]
    fn filing_lines_replace_depreciation_and_keep_the_formula_value_of_the_company_facts() {
        let registry = Registry::embedded().unwrap();
        let facts = company(vec![("Depreciation", flow(7.0)), ("AmortizationOfIntangibleAssets", flow(3.0))]);
        let fill = |_: &str, name: &str, mode: FillMode| match (mode, name) {
            (FillMode::Lines, "da_total") => Some(Filled::Value(12.0, "10-K lines a: x".to_string())),
            _ => None,
        };
        let p = resolve_period_with(&registry, &facts, FY.1, Forms::Annual, Some(&fill));
        assert_eq!((p.get(&registry, "da_total"), p.get(&registry, "da_total_companyfacts")), (Some(12.0), Some(10.0)));
        // No lines that can be used: the value stays, and its source says why.
        let keep = |_: &str, name: &str, mode: FillMode| (mode == FillMode::Lines && name == "da_total").then(|| Filled::Keep("10-K a not used: no line".to_string()));
        let q = resolve_period_with(&registry, &facts, FY.1, Forms::Annual, Some(&keep));
        assert_eq!(q.get(&registry, "da_total"), Some(10.0));
        assert!(q.source(&registry, "da_total").ends_with("(10-K a not used: no line)"), "{}", q.source(&registry, "da_total"));
    }
}
