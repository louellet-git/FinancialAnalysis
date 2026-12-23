//! SEC companyfacts data, and the selection of facts by period length.
//!
//! Rules:
//! - an annual value covers a full fiscal year (350 to 380 days);
//! - a quarterly value covers one quarter (80 to 100 days), or is the year-to-date
//!   value less the prior year-to-date value;
//! - a balance (instant) is selected by its end date;
//! - a duration fact with no start date has an unknown length and is accepted;
//! - when two filings report the same period, the latest filing wins.

use crate::dates;
use crate::registry::{Period, Tag};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

pub const ANNUAL_DAYS: (i64, i64) = (350, 380);
pub const QUARTER_DAYS: (i64, i64) = (80, 100);
pub const SAME_PERIOD_DAYS: i64 = 14;
pub const YTD_NOTE: &str = "year-to-date difference";

/// The namespaces of IFRS statement facts: the IFRS taxonomy (SEC 20-F and 40-F filers) and the two EDINET namespaces
/// (`jpigp_cor`: IFRS statement lines; `jpcrp_cor`: the summary of business results). Their values are in the
/// reporting currency of the filer.
pub const IFRS_NAMESPACES: [&str; 3] = ["ifrs-full", "jpigp_cor", "jpcrp_cor"];

/// The tags whose currency unit gives the reporting currency, in sequence.
const TOTAL_ASSETS_TAGS: [(&str, &str); 3] =
    [("ifrs-full", "Assets"), ("jpigp_cor", "AssetsIFRS"), ("jpcrp_cor", "TotalAssetsIFRSSummaryOfBusinessResults")];

pub fn is_ifrs_namespace(namespace: &str) -> bool {
    IFRS_NAMESPACES.contains(&namespace)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forms {
    Annual,
    Quarterly,
    /// The 10-Q, with the flows from the start of the fiscal year (`start`: the day number of its first day) to the end of the quarter.
    /// The balances are those of the quarter end.
    Ytd { start: i64 },
}

impl Forms {
    pub fn primary(self) -> &'static str {
        match self {
            Forms::Annual => "10-K",
            Forms::Quarterly | Forms::Ytd { .. } => "10-Q",
        }
    }

    pub fn has(self, form: Option<&str>) -> bool {
        match (self, form) {
            // 40-F and 20-F: the annual reports of foreign filers (Canada: 40-F; others: 20-F). Their facts
            // are mostly ifrs-full facts.
            (Forms::Annual, Some("10-K" | "10-K/A" | "40-F" | "40-F/A" | "20-F" | "20-F/A")) => true,
            // EDINET document type 120: the annual securities report (有価証券報告書) of a Japanese filer.
            (Forms::Annual, Some(crate::edinet::FORM_ANNUAL)) => true,
            (Forms::Quarterly | Forms::Ytd { .. }, Some("10-Q" | "10-Q/A")) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fact {
    pub start: Option<String>,
    pub end: String,
    pub val: Option<f64>,
    pub form: Option<String>,
    pub filed: Option<String>,
    /// The accession number of the filing that holds the fact (SEC `accn`).
    #[serde(default)]
    pub accn: Option<String>,
    /// The fiscal year of the FILING that holds the fact (SEC `fy`, the filer's own `DocumentFiscalYearFocus`).
    #[serde(default)]
    pub fy: Option<i64>,
}

/// The newest fiscal years of a filer that decide its naming (`fiscal_year_offset`). Older `fy` values of the SEC are often
/// one year low (TJX, AZZ, Toyota), so the whole history is not used; one or a few years are not enough (CRWD has three
/// wrong years in a row).
pub const FISCAL_NAME_YEARS: usize = 9;

impl Fact {
    fn days(&self) -> Option<i64> {
        let start = dates::parse(self.start.as_deref()?)?;
        let end = dates::parse(&self.end)?;
        Some(end - start)
    }

    fn filed(&self) -> &str {
        self.filed.as_deref().unwrap_or("")
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Concept {
    #[serde(default)]
    pub units: HashMap<String, Vec<Fact>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct CompanyFacts {
    #[serde(default)]
    pub cik: serde_json::Value,
    #[serde(rename = "entityName", default)]
    pub entity_name: Option<String>,
    #[serde(default)]
    pub facts: HashMap<String, HashMap<String, Concept>>,
    /// The verdicts on scale errors (scale.rs), made at the first use. Do not change `facts` after that.
    #[serde(skip)]
    pub scale: std::sync::OnceLock<crate::scale::Guard>,
}

impl CompanyFacts {
    /// All facts for one tag in one unit (an empty list if the filer has none).
    /// A variable has the unit "USD" or "USD/shares". For an `ifrs-full` tag of a filer with no us-gaap facts,
    /// the unit is the reporting currency of the filer (for example CAD). No conversion: the value stays in
    /// that currency (`reporting_currency`).
    pub fn entries(&self, tag: &Tag, unit: &str) -> &[Fact] {
        let unit = if is_ifrs_namespace(&tag.namespace) {
            // An ifrs-full tag is read only for a filer with no us-gaap facts: a filer with both (CRH, NXPI) keeps its
            // us-gaap values (its older IFRS years do not replace the restated US GAAP years). With no known currency
            // there is no value (no silent fallback to USD).
            if self.has_us_gaap_statements() {
                return &[];
            }
            match self.currency_unit(unit) {
                Some(u) => u,
                None => return &[],
            }
        } else {
            unit.to_string()
        };
        let unit = unit.as_str();
        self.facts
            .get(&tag.namespace)
            .and_then(|ns| ns.get(&tag.name))
            .and_then(|c| c.units.get(unit))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// How the filer names its fiscal years, against `dates::fiscal_year_of_end`: 0 (the calendar year in which the year
    /// ends) or -1 (the year before: Home Depot calls the year to January 2024 "fiscal 2023"). One number for the whole
    /// filer, so two fiscal years never get one label because of a wrong `fy` of one filing. For each year end, the `fy` of
    /// the first annual filing that has this end as its latest year; then the most frequent offset of the newest
    /// `FISCAL_NAME_YEARS` years (a tie: the newest of the two). 0 when no filing has a `fy`.
    pub fn fiscal_year_offset(&self) -> i32 {
        // accession number -> (the latest year end of the filing, its `fy`, its filing date)
        let mut filings: BTreeMap<&str, (&str, i64, &str)> = BTreeMap::new();
        for f in self.facts.values().flat_map(|ns| ns.values()).flat_map(|c| c.units.values().flatten()) {
            let (Some(accn), Some(fy), Some(days)) = (f.accn.as_deref(), f.fy, f.days()) else { continue };
            if !Forms::Annual.has(f.form.as_deref()) || !within(Some(days), ANNUAL_DAYS) || f.end.as_str() > f.filed() {
                continue;
            }
            let e = filings.entry(accn).or_insert((&f.end, fy, f.filed()));
            if f.end.as_str() > e.0 {
                *e = (&f.end, fy, f.filed());
            }
        }
        // year end -> (filing date, offset) of the first filing
        let mut years: BTreeMap<&str, (&str, i64)> = BTreeMap::new();
        for (end, fy, filed) in filings.into_values() {
            let Some(base) = dates::fiscal_year_of_end(end) else { continue };
            let first = years.entry(end).or_insert((filed, fy - i64::from(base)));
            if filed < first.0 {
                *first = (filed, fy - i64::from(base));
            }
        }
        // only the two real namings count; other numbers are errors of the filing
        let offsets: Vec<i64> = years.values().map(|v| v.1).filter(|o| (-1..=0).contains(o)).collect();
        let newest = &offsets[offsets.len().saturating_sub(FISCAL_NAME_YEARS)..];
        let count = |o: i64| newest.iter().filter(|x| **x == o).count();
        match (count(-1), count(0)) {
            (before, same) if before > same => -1,
            (before, same) if before < same => 0,
            _ => newest.last().map_or(0, |o| *o as i32),
        }
    }

    pub fn has_us_gaap(&self) -> bool {
        self.facts.contains_key("us-gaap")
    }

    /// True if the filer has us-gaap statement facts: one of the main statement totals in the us-gaap namespace. An IFRS filer
    /// can have a few us-gaap facts of a note (BHP: oil and gas reserves); it has no us-gaap statements.
    pub fn has_us_gaap_statements(&self) -> bool {
        const TOTALS: [&str; 6] = [
            "Assets",
            "Revenues",
            "RevenueFromContractWithCustomerExcludingAssessedTax",
            "NetIncomeLoss",
            "StockholdersEquity",
            "NetCashProvidedByUsedInOperatingActivities",
        ];
        self.facts.get("us-gaap").is_some_and(|ns| TOTALS.iter().any(|t| ns.contains_key(*t)))
    }

    /// True if the filer has statement facts in a taxonomy that the registry reads (us-gaap or ifrs-full).
    pub fn has_statements(&self) -> bool {
        self.has_us_gaap() || IFRS_NAMESPACES.iter().any(|n| self.facts.contains_key(*n))
    }

    /// The currency units of the total assets of an IFRS filer: `ifrs-full/Assets` (SEC), else the EDINET total assets
    /// (`jpigp_cor/AssetsIFRS`, then the summary item). None: the filer has none of them.
    fn total_assets_units(&self) -> Option<&HashMap<String, Vec<Fact>>> {
        TOTAL_ASSETS_TAGS.iter().find_map(|(ns, name)| self.facts.get(*ns).and_then(|n| n.get(*name)).map(|c| &c.units))
    }

    /// The reporting currency of an IFRS filer: the currency unit of its latest total assets (None: no such unit).
    pub fn reporting_currency(&self) -> Option<&str> {
        let units = self.total_assets_units()?;
        // More than one currency (Denison: USD to 2017, CAD later): the currency of the latest total assets.
        // On equal latest dates the unit that is first in alphabetical order wins (the `ub.cmp(ua)` reverses the
        // order, and `max_by` takes the greatest).
        units
            .iter()
            .filter(|(u, _)| u.len() == 3 && u.chars().all(|c| c.is_ascii_uppercase()))
            .max_by(|(ua, a), (ub, b)| {
                let latest = |v: &&Vec<Fact>| v.iter().map(|f| f.end.as_str()).max().unwrap_or("").to_string();
                latest(a).cmp(&latest(b)).then_with(|| ub.cmp(ua))
            })
            .map(|(u, _)| u.as_str())
    }

    /// The count of total-assets facts in a currency other than the reporting currency (they are not used).
    pub fn other_currency_facts(&self) -> usize {
        let Some(currency) = self.reporting_currency() else { return 0 };
        self.total_assets_units().map_or(0, |units| units.iter().filter(|(u, _)| u.as_str() != currency).map(|(_, v)| v.len()).sum())
    }

    /// The currency of the standard variables: "USD" for a filer with us-gaap facts (or with no statements);
    /// for an ifrs-full filer with no us-gaap facts the currency of its total assets; None if that is not known.
    pub fn currency(&self) -> Option<String> {
        if self.has_us_gaap_statements() || !IFRS_NAMESPACES.iter().any(|n| self.facts.contains_key(*n)) {
            Some("USD".to_string())
        } else {
            self.reporting_currency().map(|c| c.to_string())
        }
    }

    /// "USD" -> the reporting currency, "USD/shares" -> "<currency>/shares"; other units stay. None: no known currency.
    fn currency_unit(&self, unit: &str) -> Option<String> {
        let currency = self.reporting_currency()?;
        Some(match unit {
            "USD" => currency.to_string(),
            "USD/shares" => format!("{currency}/shares"),
            other => other.to_string(),
        })
    }

    /// The filing dates (text, YYYY-MM-DD) of all facts that come from an annual form (10-K, 10-K/A), oldest first.
    pub fn annual_filing_dates(&self) -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for c in self.facts.values().flat_map(|ns| ns.values()) {
            for f in c.units.values().flatten() {
                if Forms::Annual.has(f.form.as_deref()) {
                    if let Some(d) = f.filed.as_deref().and_then(|d| d.get(..10)) {
                        set.insert(d.to_string());
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    /// The accession number of the annual filing of each filing day (YYYY-MM-DD). If a day has more than one annual
    /// filing, the smallest accession number is given.
    pub fn annual_accessions(&self) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = BTreeMap::new();
        for f in self.facts.values().flat_map(|ns| ns.values()).flat_map(|c| c.units.values().flatten()) {
            if !Forms::Annual.has(f.form.as_deref()) {
                continue;
            }
            if let (Some(d), Some(a)) = (f.filed.as_deref().and_then(|d| d.get(..10)), f.accn.as_deref()) {
                let e = out.entry(d.to_string()).or_insert_with(|| a.to_string());
                if a < e.as_str() {
                    *e = a.to_string();
                }
            }
        }
        out
    }

    /// The filing date (YYYY-MM-DD) of the filing with this accession number: the earliest `filed` of the facts that carry
    /// it (None: no fact has it, or it has no date).
    pub fn filing_date(&self, accn: &str) -> Option<String> {
        self.facts
            .values()
            .flat_map(|ns| ns.values())
            .flat_map(|c| c.units.values().flatten())
            .filter(|f| f.accn.as_deref() == Some(accn))
            .filter_map(|f| f.filed.as_deref().and_then(|d| d.get(..10)))
            .min()
            .map(|d| d.to_string())
    }

    /// The facts as they were on `cutoff` (YYYY-MM-DD): only the facts filed on that day or before. A fact with no filing
    /// date is dropped (it cannot be shown to be known). A later filing that restates a value is not in the copy.
    pub fn filed_up_to(&self, cutoff: &str) -> CompanyFacts {
        let keep = |f: &Fact| f.filed.as_deref().and_then(|d| d.get(..10)).is_some_and(|d| d <= cutoff);
        let facts = self
            .facts
            .iter()
            .map(|(ns, m)| {
                let m = m
                    .iter()
                    .map(|(name, c)| (name.clone(), Concept { units: c.units.iter().map(|(u, v)| (u.clone(), v.iter().filter(|f| keep(f)).cloned().collect())).collect() }))
                    .collect();
                (ns.clone(), m)
            })
            .collect();
        CompanyFacts { cik: self.cik.clone(), entity_name: self.entity_name.clone(), facts, scale: Default::default() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Selected {
    pub value: f64,
    pub filed: String,
    /// The accession number of the filing of the fact (empty: not known, or a value made of two facts).
    pub accn: String,
    pub note: &'static str,
}

fn within(days: Option<i64>, bounds: (i64, i64)) -> bool {
    match days {
        None => true,
        Some(d) => bounds.0 <= d && d <= bounds.1,
    }
}

/// The fact with the latest filing date (the first one wins when dates are equal).
fn latest<'a>(entries: impl Iterator<Item = &'a Fact>) -> Option<&'a Fact> {
    let mut best: Option<&Fact> = None;
    for e in entries {
        if e.val.is_none() {
            continue;
        }
        match best {
            None => best = Some(e),
            Some(b) if e.filed() > b.filed() => best = Some(e),
            _ => {}
        }
    }
    best
}

/// End dates of the periods that exist for these forms, oldest first.
pub fn period_ends(facts: &CompanyFacts, anchors: &[Tag], forms: Forms, n: Option<usize>) -> Vec<String> {
    let bounds = if forms == Forms::Annual { ANNUAL_DAYS } else { QUARTER_DAYS };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for anchor in anchors {
        for e in facts.entries(anchor, "USD") {
            if forms.has(e.form.as_deref()) && within(e.days(), bounds) {
                *counts.entry(e.end.clone()).or_default() += 1;
            }
        }
    }
    let ordered = merge_near_ends(&counts);
    match n {
        Some(n) if n > 0 && ordered.len() > n => ordered[ordered.len() - n..].to_vec(),
        _ => ordered,
    }
}

/// Two filings of one company can give the same period an end date that differs by
/// some days. End dates in a sequence with 14 days or less between neighbors are one
/// period: the date with the most anchor facts stays (if equal, the later date).
fn merge_near_ends(counts: &BTreeMap<String, usize>) -> Vec<String> {
    fn best(group: &[(&String, usize)]) -> String {
        // max by (count, date); the dates are in ascending sequence
        let mut winner = group[0];
        for &candidate in &group[1..] {
            if candidate.1 >= winner.1 {
                winner = candidate;
            }
        }
        winner.0.clone()
    }
    let mut kept = Vec::new();
    let mut group: Vec<(&String, usize)> = Vec::new();
    for (end, &count) in counts {
        if let Some((last, _)) = group.last() {
            let gap = match (dates::parse(end), dates::parse(last)) {
                (Some(a), Some(b)) => a - b,
                _ => i64::MAX,
            };
            if gap > SAME_PERIOD_DAYS {
                kept.push(best(&group));
                group.clear();
            }
        }
        group.push((end, count));
    }
    if !group.is_empty() {
        kept.push(best(&group));
    }
    kept
}

pub fn select_instant(entries: &[Fact], end: &str, forms: Forms) -> Option<Selected> {
    let best = latest(entries.iter().filter(|e| e.end == end && forms.has(e.form.as_deref())))?;
    Some(Selected { value: best.val?, filed: best.filed().to_string(), accn: best.accn.clone().unwrap_or_default(), note: "" })
}

pub fn select_annual(entries: &[Fact], end: &str) -> Option<Selected> {
    let best = latest(entries.iter().filter(|e| {
        e.end == end && Forms::Annual.has(e.form.as_deref()) && within(e.days(), ANNUAL_DAYS)
    }))?;
    Some(Selected { value: best.val?, filed: best.filed().to_string(), accn: best.accn.clone().unwrap_or_default(), note: "" })
}

pub fn select_quarter(entries: &[Fact], end: &str) -> Option<Selected> {
    let q = Forms::Quarterly;
    let here: Vec<&Fact> = entries.iter().filter(|e| e.end == end && q.has(e.form.as_deref())).collect();
    if let Some(best) = latest(here.iter().copied().filter(|e| within(e.days(), QUARTER_DAYS))) {
        return Some(Selected { value: best.val?, filed: best.filed().to_string(), accn: best.accn.clone().unwrap_or_default(), note: "" });
    }
    let longest = here
        .iter()
        .filter(|e| e.val.is_some())
        .filter_map(|e| e.days())
        .filter(|&d| d > QUARTER_DAYS.1)
        .max()?;
    let ytd = latest(here.iter().copied().filter(|e| e.days() == Some(longest)))?;
    let end_day = dates::parse(end)?;
    let prior = latest(entries.iter().filter(|e| {
        e.start == ytd.start
            && q.has(e.form.as_deref())
            && dates::parse(&e.end)
                .map(|d| QUARTER_DAYS.0 <= end_day - d && end_day - d <= QUARTER_DAYS.1)
                .unwrap_or(false)
    }))?;
    let filed = if ytd.filed() >= prior.filed() { ytd.filed() } else { prior.filed() };
    Some(Selected { value: ytd.val? - prior.val?, filed: filed.to_string(), accn: String::new(), note: YTD_NOTE })
}

/// A year-to-date fact may start this many days before or after the first day of the fiscal year (a filer gives the same
/// period with dates that differ by some days).
pub const YTD_START_DAYS: i64 = 10;

/// True for a 10-Q fact of the period from `start` to `end`.
fn is_ytd(e: &Fact, end: &str, start: i64) -> bool {
    e.end == end && Forms::Quarterly.has(e.form.as_deref()) && e.val.is_some() && e.start.as_deref().and_then(dates::parse).is_some_and(|s| (s - start).abs() <= YTD_START_DAYS)
}

/// The value from the first day of the fiscal year to `end` (the latest filing).
pub fn select_ytd(entries: &[Fact], end: &str, start: i64) -> Option<Selected> {
    let best = latest(entries.iter().filter(|e| is_ytd(e, end, start)))?;
    Some(Selected { value: best.val?, filed: best.filed().to_string(), accn: best.accn.clone().unwrap_or_default(), note: "" })
}

/// Each filed value of the year to date to `end`: (filing date, value).
pub fn filed_ytd(entries: &[Fact], end: &str, start: i64) -> Vec<(String, f64)> {
    entries.iter().filter(|e| is_ytd(e, end, start)).filter_map(|e| Some((e.filed().to_string(), e.val?))).collect()
}

/// Each filed value of the fiscal year that ends on `end`: (filing date, value).
pub fn filed_annual(entries: &[Fact], end: &str) -> Vec<(String, f64)> {
    entries.iter().filter(|e| e.end == end && Forms::Annual.has(e.form.as_deref()) && within(e.days(), ANNUAL_DAYS)).filter_map(|e| Some((e.filed().to_string(), e.val?))).collect()
}

pub fn select(entries: &[Fact], end: &str, forms: Forms, period: Period) -> Option<Selected> {
    match (period, forms) {
        (Period::Instant, _) => select_instant(entries, end, forms),
        (Period::Duration, Forms::Annual) => select_annual(entries, end),
        (Period::Duration, Forms::Quarterly) => select_quarter(entries, end),
        (Period::Duration, Forms::Ytd { start }) => select_ytd(entries, end, start),
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn fact(start: Option<&str>, end: &str, val: f64, form: &str, filed: &str) -> Fact {
        Fact {
            start: start.map(str::to_string),
            end: end.to_string(),
            val: Some(val),
            form: Some(form.to_string()),
            filed: Some(filed.to_string()),
            accn: None,
            fy: None,
        }
    }

    /// Company facts from (tag name, facts) pairs in us-gaap, unit USD.
    pub fn company(concepts: Vec<(&str, Vec<Fact>)>) -> CompanyFacts {
        let mut gaap = HashMap::new();
        for (name, facts) in concepts {
            let mut units = HashMap::new();
            units.insert("USD".to_string(), facts);
            gaap.insert(name.to_string(), Concept { units });
        }
        let mut all = HashMap::new();
        all.insert("us-gaap".to_string(), gaap);
        CompanyFacts { cik: serde_json::Value::Null, entity_name: Some("ACME".into()), facts: all, scale: Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn annual_ignores_a_quarter_value_in_a_10k() {
        let entries = vec![
            fact(Some("2024-01-01"), "2024-12-31", 100.0, "10-K", "2025-02-01"),
            fact(Some("2024-10-01"), "2024-12-31", 27.0, "10-K", "2025-02-02"),
        ];
        assert_eq!(select_annual(&entries, "2024-12-31").unwrap().value, 100.0);
    }

    #[test]
    fn annual_is_none_when_only_a_quarter_exists() {
        let entries = vec![fact(Some("2024-10-01"), "2024-12-31", 27.0, "10-K", "2025-02-01")];
        assert!(select_annual(&entries, "2024-12-31").is_none());
    }

    #[test]
    fn annual_uses_the_latest_filing() {
        let entries = vec![
            fact(Some("2023-01-01"), "2023-12-31", 90.0, "10-K", "2024-02-01"),
            fact(Some("2023-01-01"), "2023-12-31", 88.0, "10-K", "2025-02-01"),
        ];
        assert_eq!(select_annual(&entries, "2023-12-31").unwrap().value, 88.0);
    }

    #[test]
    fn fact_with_no_start_is_accepted() {
        let entries = vec![fact(None, "2024-12-31", 100.0, "10-K", "2025-02-01")];
        assert_eq!(select_annual(&entries, "2024-12-31").unwrap().value, 100.0);
    }

    #[test]
    fn quarter_prefers_the_three_month_fact() {
        let entries = vec![
            fact(Some("2024-01-01"), "2024-06-30", 50.0, "10-Q", "2024-08-01"),
            fact(Some("2024-04-01"), "2024-06-30", 26.0, "10-Q", "2024-08-01"),
        ];
        let sel = select_quarter(&entries, "2024-06-30").unwrap();
        assert_eq!((sel.value, sel.note), (26.0, ""));
    }

    #[test]
    fn quarter_from_year_to_date_difference() {
        let entries = vec![
            fact(Some("2024-01-01"), "2024-03-31", 10.0, "10-Q", "2024-05-01"),
            fact(Some("2024-01-01"), "2024-06-30", 25.0, "10-Q", "2024-08-01"),
            fact(Some("2024-01-01"), "2024-09-30", 45.0, "10-Q", "2024-11-01"),
        ];
        let q2 = select_quarter(&entries, "2024-06-30").unwrap();
        let q3 = select_quarter(&entries, "2024-09-30").unwrap();
        assert_eq!((q2.value, q2.note), (15.0, YTD_NOTE));
        assert_eq!((q3.value, q3.note), (20.0, YTD_NOTE));
        assert_eq!(select_quarter(&entries, "2024-03-31").unwrap().value, 10.0);
    }

    #[test]
    fn quarter_is_none_when_the_prior_year_to_date_is_absent() {
        let entries = vec![fact(Some("2024-01-01"), "2024-09-30", 45.0, "10-Q", "2024-11-01")];
        assert!(select_quarter(&entries, "2024-09-30").is_none());
    }

    #[test]
    fn instant_selects_by_end_date_and_form() {
        let entries = vec![
            fact(None, "2024-12-31", 500.0, "10-K", "2025-02-01"),
            fact(None, "2024-12-31", 501.0, "10-Q", "2025-05-01"),
            fact(None, "2024-09-30", 480.0, "10-Q", "2024-11-01"),
        ];
        assert_eq!(select_instant(&entries, "2024-12-31", Forms::Annual).unwrap().value, 500.0);
        assert_eq!(select_instant(&entries, "2024-09-30", Forms::Quarterly).unwrap().value, 480.0);
        assert!(select_instant(&entries, "2024-06-30", Forms::Quarterly).is_none());
    }

    #[test]
    fn end_dates_that_are_near_each_other_are_one_period() {
        let facts = company(vec![
            (
                "Revenues",
                vec![
                    fact(Some("2015-11-02"), "2016-10-30", 100.0, "10-K", "2016-12-01"),
                    fact(Some("2015-11-01"), "2016-10-31", 100.0, "10-K", "2017-12-01"),
                    fact(Some("2016-10-31"), "2017-10-29", 110.0, "10-K", "2017-12-01"),
                ],
            ),
            ("NetIncomeLoss", vec![fact(Some("2015-11-02"), "2016-10-30", 9.0, "10-K", "2016-12-01")]),
        ]);
        let tag = |n: &str| Tag { full: format!("us-gaap/{n}"), namespace: "us-gaap".into(), name: n.into() };
        let anchors = vec![tag("Revenues"), tag("NetIncomeLoss")];
        assert_eq!(period_ends(&facts, &anchors, Forms::Annual, None), vec!["2016-10-30", "2017-10-29"]);
    }

    #[test]
    fn period_ends_annual_has_no_quarter_rows_and_keeps_the_latest_n() {
        let facts = company(vec![(
            "Revenues",
            vec![
                fact(Some("2022-01-01"), "2022-12-31", 80.0, "10-K", "2023-02-01"),
                fact(Some("2023-01-01"), "2023-12-31", 90.0, "10-K", "2024-02-01"),
                fact(Some("2024-01-01"), "2024-12-31", 100.0, "10-K", "2025-02-01"),
                fact(Some("2024-10-01"), "2024-12-31", 27.0, "10-K", "2025-02-01"),
                fact(Some("2024-07-01"), "2024-09-30", 26.0, "10-K", "2025-02-01"),
            ],
        )]);
        let anchors = vec![Tag { full: "us-gaap/Revenues".into(), namespace: "us-gaap".into(), name: "Revenues".into() }];
        assert_eq!(period_ends(&facts, &anchors, Forms::Annual, None), vec!["2022-12-31", "2023-12-31", "2024-12-31"]);
        assert_eq!(period_ends(&facts, &anchors, Forms::Annual, Some(2)), vec!["2023-12-31", "2024-12-31"]);
    }

    #[test]
    fn filed_up_to_drops_the_later_filing_and_the_fact_with_no_date() {
        let mut undated = fact(Some("2022-01-01"), "2022-12-31", 7.0, "10-K", "");
        undated.filed = None;
        let facts = company(vec![(
            "Revenues",
            vec![
                fact(Some("2022-01-01"), "2022-12-31", 100.0, "10-K", "2023-02-20"),
                fact(Some("2022-01-01"), "2022-12-31", 900.0, "10-K/A", "2024-03-01"),
                fact(Some("2022-01-01"), "2022-12-31", 50.0, "10-Q", "2023-05-01"),
                undated,
            ],
        )]);
        assert_eq!(facts.annual_filing_dates(), vec!["2023-02-20", "2024-03-01"]);
        let tag = Tag { full: "us-gaap/Revenues".into(), namespace: "us-gaap".into(), name: "Revenues".into() };
        let cut = facts.filed_up_to("2023-12-31");
        let vals: Vec<f64> = cut.entries(&tag, "USD").iter().filter_map(|f| f.val).collect();
        assert_eq!(vals, vec![100.0, 50.0]);
        assert_eq!(select_annual(cut.entries(&tag, "USD"), "2022-12-31").unwrap().value, 100.0);
        assert_eq!(select_annual(facts.entries(&tag, "USD"), "2022-12-31").unwrap().value, 900.0);
    }

    #[test]
    fn filed_up_to_keeps_the_value_that_was_public_and_counts_the_day_of_the_filing() {
        let facts = company(vec![(
            "Revenues",
            vec![
                fact(Some("2023-01-01"), "2023-12-31", 90.0, "10-K", "2024-02-01"),
                fact(Some("2024-01-01"), "2024-12-31", 100.0, "10-K", "2025-02-01"),
                // a restatement of 2023 in the filing of 2025
                fact(Some("2023-01-01"), "2023-12-31", 91.0, "10-K", "2025-02-01"),
            ],
        )]);
        let tag = Tag { full: "us-gaap/Revenues".into(), namespace: "us-gaap".into(), name: "Revenues".into() };
        let left: Vec<f64> = facts.filed_up_to("2025-01-31").entries(&tag, "USD").iter().filter_map(|f| f.val).collect();
        assert_eq!(left, vec![90.0]);
        assert_eq!(facts.filed_up_to("2024-02-01").entries(&tag, "USD").len(), 1);
        assert!(facts.filed_up_to("2024-01-31").entries(&tag, "USD").is_empty());
    }

    /// One annual filing for each year end: (end, `fy` of the filing).
    fn filer(years: &[(&str, i64)]) -> CompanyFacts {
        let facts = years
            .iter()
            .enumerate()
            .map(|(i, (end, fy))| {
                let start = dates::format(dates::parse(end).unwrap() - 363);
                let filed = dates::format(dates::parse(end).unwrap() + 50);
                let mut f = fact(Some(&start), end, 1.0, "10-K", &filed);
                (f.accn, f.fy) = (Some(format!("a-{i}")), Some(*fy));
                f
            })
            .collect();
        company(vec![("Revenues", facts)])
    }

    #[test]
    fn the_fiscal_year_offset_is_the_naming_of_the_newest_filings_of_the_filer() {
        // Home Depot: the year to January 2024 is "fiscal 2023"
        assert_eq!(filer(&[("2022-01-30", 2021), ("2023-01-29", 2022), ("2024-01-28", 2023)]).fiscal_year_offset(), -1);
        // a 52/53-week year that ends in January is not an offset
        assert_eq!(filer(&[("2023-01-01", 2022), ("2023-12-31", 2023)]).fiscal_year_offset(), 0);
        // one wrong `fy` does not move the filer; a number that is no naming (2 years low) does not count
        assert_eq!(filer(&[("2021-12-31", 2021), ("2022-12-31", 2021), ("2023-12-31", 2023), ("2024-12-31", 2022)]).fiscal_year_offset(), 0);
        // only the newest 9 years count: 10 old years that are one low (the pattern of TJX) do not decide
        let ends: Vec<String> = (2006..2025).map(|y| format!("{y}-12-31")).collect();
        let years: Vec<(&str, i64)> = ends.iter().enumerate().map(|(i, e)| (e.as_str(), 2006 + i as i64 - i64::from(i < 10))).collect();
        assert_eq!(filer(&years).fiscal_year_offset(), 0);
        // no `fy`, no accession number: no offset
        assert_eq!(company(vec![("Revenues", vec![fact(Some("2023-01-30"), "2024-01-28", 1.0, "10-K", "2024-03-13")])]).fiscal_year_offset(), 0);
    }

    #[test]
    fn a_later_filing_with_a_year_as_a_comparative_does_not_name_it() {
        let mut facts = filer(&[("2023-01-29", 2022), ("2024-01-28", 2023)]);
        // the 10-K of the next year repeats 2024-01-28 with its own `fy`, and has no later year in this tag
        let mut again = fact(Some("2023-01-30"), "2024-01-28", 1.0, "10-K", "2025-03-19");
        (again.accn, again.fy) = (Some("later".into()), Some(2024));
        facts.facts.get_mut("us-gaap").unwrap().get_mut("Revenues").unwrap().units.get_mut("USD").unwrap().push(again);
        assert_eq!(facts.fiscal_year_offset(), -1);
    }
}
