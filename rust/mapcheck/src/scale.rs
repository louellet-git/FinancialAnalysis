//! The guard against a scale error of the filer: a fact that is about 1,000 times (or 1,000,000 times, or the
//! inverse) its true size. WAT: diluted shares 98,204,000,000 for 98,204,000. BWXT: operating lease liabilities
//! 44.221B for 44.221M. The fact is what the filer tagged: the tag and the period of the mapper are correct.
//!
//! No look-ahead. The verdict of a fact uses only (1) the facts of its own filing and (2) the facts of filings with
//! an EARLIER filing date. Thus the verdict is the same in all the facts and in each point-in-time copy that holds
//! the fact (`CompanyFacts::filed_up_to`), and a later filing can never change it.
//!
//! Share counts (each variable with the unit `shares`). The references are:
//! - the cover count of the same filing (`dei:EntityCommonStockSharesOutstanding`);
//! - net income / EPS of the same filing and period (weighted counts);
//! - the same quantity (tag and period) of an earlier filing;
//! - the history: the median of the same tag in the latest earlier filing;
//! - the other values of the same filing that are confirmed or flagged.
//!
//! A fact is flagged when NO reference agrees with it (within a factor of 2), two or more SOURCES agree that it is
//! 1,000^k times too large or too small (the same k), and one of them is of the same filing. Earlier filings alone do
//! not flag: the older value can be the wrong one (LAMR, ELPC). The cover count and the other values of the filing
//! are one source: both give the size at the date of the filing (QXO: a balance of 664,448 shares after a reverse
//! split is correct, although the cover of that filing has 409 million after a large issue). A real split of 1,000 to 1
//! is not flagged: its cover count agrees. A change of the unit of the filer (LOAR: 204 units, then 89 million shares) is not flagged: its EPS
//! agrees. A flagged fact is divided by 1,000^k only when the cover count of the same filing agrees with the result;
//! else it is removed (an earlier good fact of the same period is then used, if one exists).
//!
//! Not flagged as too small: a count of exactly 1, 10, 100, 1,000, 10,000 or 100,000 (a company with one owner).
//! The cover count is a reference for partnership units only if the name of the filer says that it is a partnership.
//!
//! A count that net income / EPS of the same filing shows to be in thousands or millions is not touched here: the
//! older rule of the mapper (`mapper::correct_share_scale`) corrects it.
//!
//! Money values: only the parts of a `[[within]]` rule of the registry. A part is removed (never rescaled: no cover
//! fact confirms a money value) when it is larger than its total (or, with no total tag, than total assets) of the
//! same filing, AND its size in earlier filings shows the factor 1,000 or 1,000,000.

use crate::dates;
use crate::facts::{CompanyFacts, Fact, Forms, ANNUAL_DAYS, QUARTER_DAYS};
use crate::registry::{Registry, Tag};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The factors of a scale error: 1,000 and 1,000,000, and their inverses (powers of 1,000).
const POWERS: [i32; 4] = [1, 2, -1, -2];
/// A share count agrees with a reference when their ratio is between 1/2 and 2.
pub const SHARE_BAND: f64 = 2.0;
/// A money value changes more from one filing to the next: between 1/5 and 5.
pub const MONEY_BAND: f64 = 5.0;
/// A part can exceed its total by this share (rounding), as in `mapper::FORMULA_OVER_TOTAL`.
const OVER_TOTAL: f64 = 1.02;
/// The share count of a company with one owner (RAL and MBLY before the spin-off: 100 shares; BHF: 100,000). Such a
/// value is never taken as too small.
const NOMINAL: [f64; 6] = [1.0, 10.0, 100.0, 1000.0, 10_000.0, 100_000.0];
const COVER: (&str, &str) = ("dei", "EntityCommonStockSharesOutstanding");
/// In the source text of a variable for which a fact was corrected or removed.
pub const NOTE: &str = "scale error of the filer";

/// One fact that the guard does not give to the mapper as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Flag {
    /// The full tag name (`us-gaap/...`).
    pub tag: String,
    pub start: Option<String>,
    pub end: String,
    pub form: String,
    pub filed: String,
    pub value: f64,
    /// The corrected value; `None`: the fact is removed.
    pub used: Option<f64>,
    /// The value is this many times the true size (1000, 1000000, 0.001 or 0.000001).
    pub factor: f64,
    pub evidence: String,
}

impl Flag {
    /// The text for a source field and for the check.
    pub fn text(&self) -> String {
        let action = match self.used {
            Some(v) => format!("used {v}"),
            None => "not used".to_string(),
        };
        format!(
            "{NOTE}: {} in the {} filed {} is {} times {}, {action}",
            self.value,
            self.form,
            self.filed,
            self.factor,
            self.evidence
        )
    }
}

/// The verdicts for one company.
#[derive(Debug, Default)]
pub struct Guard {
    /// (tag, unit) -> the facts with each flagged fact corrected or removed. Only tags that have a flagged fact.
    replaced: HashMap<(String, String), Vec<Fact>>,
    pub flags: Vec<Flag>,
}

impl Guard {
    /// The facts of a tag, with the verdicts.
    pub fn entries<'a>(&'a self, facts: &'a CompanyFacts, tag: &Tag, unit: &str) -> &'a [Fact] {
        if !self.replaced.is_empty() {
            if let Some(list) = self.replaced.get(&(tag.full.clone(), unit.to_string())) {
                return list;
            }
        }
        facts.entries(tag, unit)
    }

    /// The flags of a tag for one period end and these forms. For a fiscal year: only a balance or a value of a full
    /// year (a quarter value in a 10-K gives nothing to the year). For a quarter: all (a year-to-date value can).
    pub fn flags_of<'a>(&'a self, tag: &'a str, end: &'a str, forms: Forms) -> impl Iterator<Item = &'a Flag> + 'a {
        self.flags.iter().filter(move |f| {
            let full_year = || match (f.start.as_deref().and_then(dates::parse), dates::parse(&f.end)) {
                (Some(a), Some(b)) => (ANNUAL_DAYS.0..=ANNUAL_DAYS.1).contains(&(b - a)),
                _ => true,
            };
            f.tag == tag && f.end == end && forms.has(Some(&f.form)) && (forms == Forms::Quarterly || full_year())
        })
    }
}

/// `v` is 1,000^k times `r`, within the band (k = 0: the two agree).
fn times(v: f64, r: f64, k: i32, band: f64) -> bool {
    let q = v / r / 1000f64.powi(k);
    q >= 1.0 / band && q <= band
}

/// The value of each (accession, start, end).
type ByPeriod<'a> = HashMap<(&'a str, Option<&'a str>, &'a str), f64>;

/// Net income / EPS of one filing and period.
#[derive(Default)]
struct PerShare<'a> {
    /// (accession, start, end) -> value, for each EPS tag name (diluted, basic).
    eps: HashMap<&'a str, ByPeriod<'a>>,
    /// The same for net income: the common shareholders first, then the net income.
    income: Vec<ByPeriod<'a>>,
}

impl<'a> PerShare<'a> {
    fn index(facts: &'a CompanyFacts, tags: &[Tag], unit: &str) -> ByPeriod<'a> {
        let mut out = HashMap::new();
        for tag in tags {
            for f in facts.entries(tag, unit) {
                if let (Some(a), Some(v)) = (f.accn.as_deref(), f.val) {
                    out.entry((a, f.start.as_deref(), f.end.as_str())).or_insert(v);
                }
            }
        }
        out
    }

    fn new(registry: &'a Registry, facts: &'a CompanyFacts) -> PerShare<'a> {
        let tags = |name: &str| registry.try_var(name).map(|i| registry.variables[i].tags.as_slice()).unwrap_or(&[]);
        PerShare {
            eps: [("shares_diluted", "eps_diluted"), ("shares_basic", "eps_basic")]
                .into_iter()
                .map(|(shares, eps)| (shares, Self::index(facts, tags(eps), "USD/shares")))
                .collect(),
            income: ["net_income_to_common", "net_income"].iter().map(|n| Self::index(facts, tags(n), "USD")).collect(),
        }
    }

    /// The share counts that net income / EPS of the filing give (empty: not available).
    fn implied(&self, variable: &str, f: &Fact) -> Vec<f64> {
        let Some(a) = f.accn.as_deref() else { return Vec::new() };
        let key = (a, f.start.as_deref(), f.end.as_str());
        let Some(&eps) = self.eps.get(variable).and_then(|m| m.get(&key)) else { return Vec::new() };
        if eps.abs() < crate::mapper::MIN_EPS_FOR_SHARE_CHECK {
            return Vec::new();
        }
        self.income.iter().filter_map(|m| m.get(&key)).map(|i| i / eps).filter(|v| *v > 0.0).collect()
    }
}

/// Where a reference for a share count comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Filing,
    PerShare,
    SamePeriod,
    History,
}

/// What the earlier filings show for one tag.
#[derive(Default)]
struct Seen {
    /// (start, end) -> the value of the latest earlier filing.
    same: HashMap<(Option<String>, String), f64>,
    /// The median of the values of the latest earlier filing.
    last: Option<f64>,
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// The verdict on one fact.
enum Verdict {
    /// A reference agrees with the value; the size is the true size (corrected by the older rule of the mapper).
    Confirmed(f64),
    /// No reference agrees and none shows a factor of 1,000.
    Plain(f64),
    /// A reference shows a factor of 1,000, but not enough to flag the value. It is no part of the history; it stays
    /// as the value of its period (a later filing that repeats it is not flagged).
    Disputed(f64),
    Flagged(Flag),
}

/// The verdicts for the facts of one tag, filing date by filing date. `judge` gets one fact, what the earlier filings
/// show, and the size that the other values of the same filing show (`None` in the first pass).
fn walk(facts: &[Fact], judge: impl Fn(&Fact, f64, &Seen, Option<f64>) -> Verdict) -> Option<(Vec<Fact>, Vec<Flag>)> {
    let mut days: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, f) in facts.iter().enumerate() {
        let eligible = Forms::Annual.has(f.form.as_deref()) || Forms::Quarterly.has(f.form.as_deref());
        // A duration of less than a quarter is no period of the mapper (TEVA: a value of one day).
        let short = match (f.start.as_deref().and_then(dates::parse), dates::parse(&f.end)) {
            (Some(a), Some(b)) => b - a < QUARTER_DAYS.0,
            _ => false,
        };
        if eligible && !short && f.val.is_some_and(|v| v > 0.0) && f.accn.is_some() {
            if let Some(day) = f.filed.as_deref() {
                days.entry(day).or_default().push(i);
            }
        }
    }
    let mut seen = Seen::default();
    let mut verdicts: BTreeMap<usize, Flag> = BTreeMap::new();
    for indexes in days.values() {
        let value = |i: usize| facts[i].val.unwrap_or_default();
        let first: Vec<Verdict> = indexes.iter().map(|&i| judge(&facts[i], value(i), &seen, None)).collect();
        // The second pass: a value that the first pass did not confirm, against the confirmed and the flagged values
        // of the same filing (for example the good current quarter beside a comparative in thousands).
        let sizes: Vec<Option<f64>> = first
            .iter()
            .map(|v| match v {
                Verdict::Confirmed(size) => Some(*size),
                Verdict::Flagged(flag) => Some(flag.value / flag.factor),
                _ => None,
            })
            .collect();
        let second: Vec<Verdict> = indexes
            .iter()
            .zip(first)
            .enumerate()
            .map(|(n, (&i, verdict))| {
                if !matches!(verdict, Verdict::Plain(_) | Verdict::Disputed(_)) {
                    return verdict;
                }
                let others = indexes
                    .iter()
                    .enumerate()
                    .filter(|&(m, &j)| m != n && facts[j].accn == facts[i].accn)
                    .filter_map(|(m, _)| sizes[m])
                    .collect();
                judge(&facts[i], value(i), &seen, median(others))
            })
            .collect();
        let mut accepted = Vec::new();
        let mut same = Vec::new();
        for (&i, verdict) in indexes.iter().zip(second) {
            let f = &facts[i];
            let (size, history) = match verdict {
                Verdict::Confirmed(size) | Verdict::Plain(size) => (Some(size), true),
                Verdict::Disputed(size) => (Some(size), false),
                Verdict::Flagged(flag) => {
                    let size = flag.used;
                    verdicts.insert(i, flag);
                    (size, true)
                }
            };
            if let Some(size) = size {
                if history {
                    accepted.push(size);
                }
                same.push(((f.start.clone(), f.end.clone()), size));
            }
        }
        // The state changes only after the whole day: two filings of one day do not judge each other.
        seen.same.extend(same);
        seen.last = median(accepted).or(seen.last);
    }
    if verdicts.is_empty() {
        return None;
    }
    let list = facts
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match verdicts.get(&i) {
            None => Some(f.clone()),
            Some(flag) => flag.used.map(|v| Fact { val: Some(v), ..f.clone() }),
        })
        .collect();
    Some((list, verdicts.into_values().collect()))
}

/// `v` without the factor 1,000^k (a multiplication for a value that is too small: no rounding noise).
fn unscaled(v: f64, k: i32) -> f64 {
    if k < 0 {
        v * 1000f64.powi(-k)
    } else {
        v / 1000f64.powi(k)
    }
}

fn flag(tag: &Tag, f: &Fact, value: f64, used: Option<f64>, k: i32, evidence: String) -> Flag {
    Flag {
        tag: tag.full.clone(),
        start: f.start.clone(),
        end: f.end.clone(),
        form: f.form.clone().unwrap_or_default(),
        filed: f.filed.clone().unwrap_or_default(),
        value,
        used,
        factor: 1000f64.powi(k),
        evidence,
    }
}

/// The verdicts for one company.
pub fn guard(registry: &Registry, facts: &CompanyFacts) -> Guard {
    let mut out = Guard::default();
    let mut done: BTreeSet<(&str, &str)> = BTreeSet::new();
    let cover_tag = Tag { full: format!("{}/{}", COVER.0, COVER.1), namespace: COVER.0.into(), name: COVER.1.into() };
    // accession -> the cover count with the latest date
    let mut cover: HashMap<&str, (&str, f64)> = HashMap::new();
    for f in facts.entries(&cover_tag, "shares") {
        if let (Some(a), Some(v)) = (f.accn.as_deref(), f.val.filter(|v| *v > 0.0)) {
            let e = cover.entry(a).or_insert((f.end.as_str(), v));
            if f.end.as_str() > e.0 {
                *e = (f.end.as_str(), v);
            }
        }
    }
    let per_share = PerShare::new(registry, facts);
    // Partnership units are the count of a partnership only (AB). For a corporation they are the minority units of a
    // subsidiary (REG: 177,164 units beside 90 million shares), and the cover count says nothing about them. The name
    // decides: it is the same in each point-in-time copy of the facts.
    let name = facts.entity_name.as_deref().unwrap_or("").to_uppercase();
    let partnership = name.contains("L.P") || name.ends_with(" LP") || name.contains("PARTNERS");
    for variable in registry.variables.iter().filter(|v| v.unit == "shares") {
        for tag in &variable.tags {
            if !done.insert((tag.full.as_str(), "shares")) {
                continue;
            }
            let minority = !partnership && tag.name.contains("LimitedPartnership");
            let found = walk(facts.entries(tag, "shares"), |f, v, seen, filing| {
                let implied = per_share.implied(&variable.name, f);
                // A count in thousands or millions that net income / EPS shows: the mapper corrects it. The test is the
                // one of the mapper (the net income for the common shareholders if there is one).
                let tolerance = crate::mapper::SHARE_SCALE_TOLERANCE;
                if let Some(&(factor, _)) = crate::mapper::SHARE_SCALE_FACTORS.iter().find(|(x, _)| implied.first().is_some_and(|i| (i / (v * x) - 1.0).abs() <= tolerance)) {
                    return Verdict::Confirmed(v * factor);
                }
                let cover = f.accn.as_deref().and_then(|a| cover.get(a)).map(|c| c.1).filter(|_| !minority);
                // (name, value, source): the cover count and the other values of the filing are one source (both give
                // the size at the date of the filing, which can be far from the period of a comparative).
                let references: [(&str, Option<f64>, Source); 5] = [
                    ("the cover count", cover, Source::Filing),
                    ("the other values of the filing", filing, Source::Filing),
                    ("net income / EPS", implied.first().copied(), Source::PerShare),
                    ("the same period in an earlier filing", seen.same.get(&(f.start.clone(), f.end.clone())).copied(), Source::SamePeriod),
                    ("the earlier filings", seen.last, Source::History),
                ];
                let agree = |k: i32| references.iter().filter_map(|&(n, r, source)| r.filter(|r| times(v, *r, k, SHARE_BAND)).map(|r| (format!("{n} {r:.0}"), source))).collect::<Vec<_>>();
                if !agree(0).is_empty() {
                    return Verdict::Confirmed(v);
                }
                // Two sources, and one of them of the same filing: with only earlier filings, the older value can be
                // the wrong one.
                let enough = |shown: &[(String, Source)]| {
                    let sources: BTreeSet<Source> = shown.iter().map(|s| s.1).collect();
                    sources.len() >= 2 && (sources.contains(&Source::Filing) || sources.contains(&Source::PerShare))
                };
                let nominal = NOMINAL.contains(&v);
                let Some((k, shown)) = POWERS.iter().filter(|&&k| !(nominal && k < 0)).map(|&k| (k, agree(k))).find(|(_, shown)| enough(shown)) else {
                    return if POWERS.iter().any(|&k| !agree(k).is_empty()) { Verdict::Disputed(v) } else { Verdict::Plain(v) };
                };
                let used = cover.filter(|c| times(unscaled(v, k), *c, 0, SHARE_BAND)).map(|_| unscaled(v, k));
                let shown: Vec<String> = shown.into_iter().map(|s| s.0).collect();
                Verdict::Flagged(flag(tag, f, v, used, k, shown.join(" and ")))
            });
            if let Some((list, flags)) = found {
                out.replaced.insert((tag.full.clone(), "shares".to_string()), list);
                out.flags.extend(flags);
            }
        }
    }

    let assets = registry.try_var("total_assets").map(|i| registry.variables[i].tags.as_slice()).unwrap_or(&[]);
    for &(part, total) in &registry.within {
        let (part, total) = (&registry.variables[part], &registry.variables[total]);
        if part.unit != "USD" {
            continue;
        }
        // (accession, end) -> the total of the filing; total assets where the filing has no total tag.
        let mut bounds: HashMap<(&str, &str), f64> = HashMap::new();
        for tag in total.tags.iter().chain(assets) {
            for f in facts.entries(tag, "USD") {
                if let (Some(a), Some(v)) = (f.accn.as_deref(), f.val.filter(|v| *v > 0.0)) {
                    bounds.entry((a, f.end.as_str())).or_insert(v);
                }
            }
        }
        for tag in &part.tags {
            if !done.insert((tag.full.as_str(), "USD")) {
                continue;
            }
            let found = walk(facts.entries(tag, "USD"), |f, v, seen, _| {
                let Some(&bound) = f.accn.as_deref().and_then(|a| bounds.get(&(a, f.end.as_str()))) else { return Verdict::Plain(v) };
                if v <= bound * OVER_TOTAL {
                    return Verdict::Plain(v);
                }
                let references = [seen.same.get(&(f.start.clone(), f.end.clone())).copied(), seen.last];
                let shows = |k: i32| references.iter().flatten().find(|r| times(v, **r, k, MONEY_BAND)).copied();
                if shows(0).is_some() {
                    return Verdict::Confirmed(v);
                }
                let fits = |k: i32| unscaled(v, k) <= bound * OVER_TOTAL;
                let Some((k, earlier)) = [1, 2].into_iter().filter(|&k| fits(k)).find_map(|k| shows(k).map(|r| (k, r))) else {
                    return Verdict::Plain(v);
                };
                let evidence = format!("the earlier filings {earlier} and larger than the total {bound} of the filing");
                Verdict::Flagged(flag(tag, f, v, None, k, evidence))
            });
            if let Some((list, flags)) = found {
                out.replaced.insert((tag.full.clone(), "USD".to_string()), list);
                out.flags.extend(flags);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::Concept;
    use crate::mapper::{resolve_period, PeriodData};

    /// A fact of the filing `accn` that was filed on `filed`.
    fn f(start: Option<&str>, end: &str, val: f64, accn: &str, filed: &str) -> Fact {
        let form = if accn.starts_with('K') { "10-K" } else { "10-Q" };
        let mut fact = crate::facts::testing::fact(start, end, val, form, filed);
        fact.accn = Some(accn.to_string());
        fact
    }

    /// Company facts from (namespace, tag, unit, facts).
    fn facts(concepts: Vec<(&str, &str, &str, Vec<Fact>)>) -> CompanyFacts {
        let mut out = CompanyFacts::default();
        for (ns, name, unit, list) in concepts {
            let concept = out.facts.entry(ns.to_string()).or_default().entry(name.to_string()).or_insert_with(Concept::default);
            concept.units.entry(unit.to_string()).or_default().extend(list);
        }
        out
    }

    const DIL: &str = "WeightedAverageNumberOfDilutedSharesOutstanding";
    const BAS: &str = "WeightedAverageNumberOfSharesOutstandingBasic";
    const OUT: &str = "CommonStockSharesOutstanding";

    /// One quarter of one filing: weighted diluted count, cover count, net income and EPS.
    struct Quarter {
        start: &'static str,
        end: &'static str,
        accn: &'static str,
        filed: &'static str,
        shares: f64,
        cover: Option<f64>,
        income: f64,
        eps: f64,
    }

    fn company(quarters: &[Quarter]) -> CompanyFacts {
        let mut concepts = Vec::new();
        for q in quarters {
            let flow = |v: f64| vec![f(Some(q.start), q.end, v, q.accn, q.filed)];
            concepts.push(("us-gaap", DIL, "shares", flow(q.shares)));
            concepts.push(("us-gaap", "NetIncomeLoss", "USD", flow(q.income)));
            concepts.push(("us-gaap", "Revenues", "USD", flow(1.0e9)));
            concepts.push(("us-gaap", "EarningsPerShareDiluted", "USD/shares", flow(q.eps)));
            if let Some(cover) = q.cover {
                concepts.push(("dei", COVER.1, "shares", vec![f(None, q.filed, cover, q.accn, q.filed)]));
            }
        }
        facts(concepts)
    }

    fn map(facts: &CompanyFacts, end: &str) -> (Registry, PeriodData) {
        let registry = Registry::embedded().unwrap();
        let period = resolve_period(&registry, facts, end, Forms::Quarterly);
        (registry, period)
    }

    /// The WAT facts (SEC company facts): 59.6M in 2025; 98,204,000,000 in the 10-Q filed 2026-08-11 for the quarter
    /// and for the restated quarter of 2025; the cover count of that 10-Q is 98,248,111.
    fn wat() -> CompanyFacts {
        company(&[
            Quarter { start: "2025-03-30", end: "2025-06-28", accn: "Q1", filed: "2025-08-04", shares: 59_656_000.0, cover: Some(59_524_130.0), income: 147_111_000.0, eps: 2.47 },
            Quarter { start: "2025-03-30", end: "2025-06-28", accn: "Q2", filed: "2026-08-11", shares: 59_656_000_000.0, cover: Some(98_248_111.0), income: 147_000_000.0, eps: 2.47 },
            Quarter { start: "2026-04-05", end: "2026-07-04", accn: "Q2", filed: "2026-08-11", shares: 98_204_000_000.0, cover: None, income: -136_000_000.0, eps: -1.39 },
        ])
    }

    #[test]
    fn a_share_count_1000_times_too_large_is_divided_when_the_cover_count_agrees_wat() {
        let facts = wat();
        let (r, p) = map(&facts, "2026-07-04");
        assert_eq!(p.get(&r, "shares_diluted"), Some(98_204_000.0));
        let source = p.source(&r, "shares_diluted");
        assert!(source.contains(NOTE) && source.contains("10-Q filed 2026-08-11") && source.contains("98204000000"), "{source}");
        // The restated year-ago quarter: the value of the later filing is wrong too.
        let (r, p) = map(&facts, "2025-06-28");
        assert_eq!(p.get(&r, "shares_diluted"), Some(59_656_000.0));
        assert!(p.source(&r, "shares_diluted").contains(NOTE));
        // The check of the company names the filing.
        let mapped = crate::mapper::map_company(&Registry::embedded().unwrap(), &facts, 12);
        let findings = crate::checks::check_company(&Registry::embedded().unwrap(), &mapped, crate::dates::parse("2026-12-22").unwrap());
        let found = findings.iter().find(|x| x.code == "scale_error").expect("a scale_error finding");
        assert_eq!(found.severity, crate::checks::Severity::Warn);
        assert!(found.detail.contains("2026-08-11"), "{}", found.detail);
    }

    #[test]
    fn with_no_cover_count_that_agrees_the_value_is_dropped_and_net_income_and_eps_do_not_fill_it() {
        // No cover count in the filing (a filer with share classes): the history and net income / EPS show the error.
        let facts = company(&[
            Quarter { start: "2025-01-01", end: "2025-03-31", accn: "Q1", filed: "2025-05-01", shares: 50.0e6, cover: None, income: 100.0e6, eps: 2.0 },
            Quarter { start: "2025-04-01", end: "2025-06-30", accn: "Q2", filed: "2025-08-01", shares: 50.0e9, cover: None, income: 100.0e6, eps: 2.0 },
        ]);
        let (r, p) = map(&facts, "2025-06-30");
        assert_eq!(p.get(&r, "shares_diluted"), None, "{}", p.source(&r, "shares_diluted"));
        assert!(p.source(&r, "shares_diluted").contains("not used"), "{}", p.source(&r, "shares_diluted"));
    }

    #[test]
    fn a_later_filing_never_changes_the_verdict_on_an_earlier_fact() {
        let registry = Registry::embedded().unwrap();
        let facts = wat();
        let full = guard(&registry, &facts);
        assert!(!full.flags.is_empty());
        for day in ["2025-08-04", "2026-08-10", "2026-08-11", "2027-01-01"] {
            let cut = guard(&registry, &facts.filed_up_to(day));
            let expected: Vec<&Flag> = full.flags.iter().filter(|x| x.filed.as_str() <= day).collect();
            assert_eq!(cut.flags.iter().collect::<Vec<_>>(), expected, "{day}");
        }
        // The first filing of a filer is wrong and only later filings show it: at that date there is only the cover
        // count, and one reference is not enough. The later filings do not change the verdict.
        let first_wrong = company(&[
            Quarter { start: "2025-01-01", end: "2025-03-31", accn: "Q1", filed: "2025-05-01", shares: 50.0e9, cover: Some(50.0e6), income: 100.0e6, eps: 0.01 },
            Quarter { start: "2025-04-01", end: "2025-06-30", accn: "Q2", filed: "2025-08-01", shares: 50.0e6, cover: Some(50.0e6), income: 100.0e6, eps: 2.0 },
            Quarter { start: "2025-01-01", end: "2025-03-31", accn: "Q3", filed: "2025-11-01", shares: 50.0e6, cover: Some(50.0e6), income: 100.0e6, eps: 2.0 },
        ]);
        assert!(guard(&registry, &first_wrong).flags.is_empty());
    }

    /// LAMR (10-Q filed 2013-05-07) and ELPC: the EARLIER filing has the value 1,000 times too large and the later one
    /// is correct. Earlier filings alone do not flag the later value.
    #[test]
    fn a_later_correct_value_is_not_dropped_for_an_earlier_wrong_one() {
        let w = |start: &str, end: &str, v: f64, accn: &str, filed: &str| f(Some(start), end, v, accn, filed);
        let facts = facts(vec![(
            "us-gaap",
            DIL,
            "shares",
            vec![
                w("2012-01-01", "2012-03-31", 93.0e6, "Q1", "2012-05-01"),
                w("2013-01-01", "2013-03-31", 93.97e9, "Q2", "2013-05-07"),
                w("2013-01-01", "2013-03-31", 93.97e6, "Q3", "2014-05-07"),
                w("2014-01-01", "2014-03-31", 94.9e6, "Q3", "2014-05-07"),
            ],
        )]);
        let flags = guard(&Registry::embedded().unwrap(), &facts).flags;
        assert_eq!(flags, Vec::new());
        let (r, p) = map(&facts, "2013-03-31");
        assert_eq!(p.get(&r, "shares_diluted"), Some(93.97e6));
    }

    /// INOD (10-Q filed 2018-05-15): the comparative is in thousands and the current quarter is correct. No cover
    /// count (share classes), no EPS. The good value of the same filing and the earlier filing show the error.
    #[test]
    fn a_comparative_in_thousands_beside_a_good_current_value_gives_the_earlier_value() {
        let w = |start: &str, end: &str, v: f64, accn: &str, filed: &str| f(Some(start), end, v, accn, filed);
        let facts = facts(vec![(
            "us-gaap",
            DIL,
            "shares",
            vec![
                w("2017-01-01", "2017-03-31", 25_627_000.0, "Q1", "2017-05-10"),
                w("2017-01-01", "2017-03-31", 25_627.0, "Q2", "2018-05-15"),
                w("2018-01-01", "2018-03-31", 25_700_000.0, "Q2", "2018-05-15"),
            ],
        )]);
        let flags = guard(&Registry::embedded().unwrap(), &facts).flags;
        assert_eq!(flags.iter().map(|x| (x.value, x.used, x.factor)).collect::<Vec<_>>(), vec![(25_627.0, None, 0.001)]);
        let (r, p) = map(&facts, "2017-03-31");
        assert_eq!(p.get(&r, "shares_diluted"), Some(25_627_000.0));
        assert!(p.source(&r, "shares_diluted").contains(NOTE));
    }

    /// QXO: a reverse split of 1 to 8, then a large issue of new shares. The comparative balance (664,448) is correct;
    /// the cover count and the current balance of the filing (409 million) are one source, not two.
    #[test]
    fn a_small_comparative_after_a_split_and_a_large_issue_is_not_flagged_qxo() {
        let inst = |end: &str, v: f64, accn: &str, filed: &str| f(None, end, v, accn, filed);
        let facts = facts(vec![
            (
                "us-gaap",
                OUT,
                "shares",
                vec![
                    inst("2023-12-31", 5_315_581.0, "K1", "2024-03-14"),
                    inst("2023-12-31", 664_448.0, "Q2", "2024-08-14"),
                    inst("2024-06-30", 664_284.0, "Q2", "2024-08-14"),
                    inst("2023-12-31", 664_448.0, "Q3", "2024-11-13"),
                    inst("2024-06-30", 664_284.0, "Q3", "2024-11-13"),
                    inst("2024-09-30", 409_430_195.0, "Q3", "2024-11-13"),
                ],
            ),
            ("dei", COVER.1, "shares", vec![inst("2024-08-07", 409_430_195.0, "Q2", "2024-08-14"), inst("2024-11-06", 409_430_195.0, "Q3", "2024-11-13")]),
        ]);
        assert_eq!(guard(&Registry::embedded().unwrap(), &facts).flags, Vec::new());
    }

    /// RAL: 100 shares before the spin-off (BHF: 100,000). REG: 177,164 partnership units beside 90 million common shares.
    #[test]
    fn a_nominal_count_and_the_units_of_a_minority_are_not_flagged() {
        let inst = |end: &str, v: f64, accn: &str, filed: &str| f(None, end, v, accn, filed);
        let ral = facts(vec![
            ("us-gaap", OUT, "shares", vec![inst("2025-06-30", 112.7e6, "Q1", "2025-08-05"), inst("2024-12-31", 100.0, "Q2", "2025-11-06")]),
            ("dei", COVER.1, "shares", vec![inst("2025-11-01", 112.8e6, "Q2", "2025-11-06")]),
        ]);
        assert_eq!(guard(&Registry::embedded().unwrap(), &ral).flags, Vec::new());
        let units = "WeightedAverageLimitedPartnershipUnitsOutstanding";
        let w = |v: f64, accn: &str, filed: &str| f(Some("2012-01-01"), "2012-06-30", v, accn, filed);
        let reg = facts(vec![
            ("us-gaap", units, "shares", vec![w(177_164_000.0, "Q1", "2012-05-08"), w(177_164.0, "Q2", "2012-08-09")]),
            ("dei", COVER.1, "shares", vec![inst("2012-08-01", 89_940_026.0, "Q2", "2012-08-09")]),
        ]);
        assert_eq!(guard(&Registry::embedded().unwrap(), &reg).flags, Vec::new());
    }

    /// AB: a partnership. Its units are its count, and the cover count is a reference for them.
    #[test]
    fn the_units_of_a_partnership_are_judged_against_the_cover_count_ab() {
        let units = "WeightedAverageLimitedPartnershipUnitsOutstanding";
        let w = |v: f64, accn: &str, filed: &str| f(Some("2012-01-01"), "2012-03-31", v, accn, filed);
        let mut facts = facts(vec![
            ("us-gaap", units, "shares", vec![w(104_000_000.0, "Q1", "2012-05-02"), w(104_710.0, "Q2", "2013-05-02")]),
            ("dei", COVER.1, "shares", vec![f(None, "2013-04-30", 105_173_342.0, "Q2", "2013-05-02")]),
        ]);
        facts.entity_name = Some("ACME HOLDING L.P.".into());
        let flags = guard(&Registry::embedded().unwrap(), &facts).flags;
        assert_eq!(flags.iter().map(|x| x.used).collect::<Vec<_>>(), vec![Some(104_710_000.0)]);
    }

    #[test]
    fn a_reverse_split_of_1_to_1000_or_1_to_100_is_not_flagged() {
        for ratio in [1000.0, 100.0] {
            let facts = company(&[
                Quarter { start: "2025-01-01", end: "2025-03-31", accn: "Q1", filed: "2025-05-01", shares: 500.0e6, cover: Some(500.0e6), income: -50.0e6, eps: -0.1 },
                // after the split: the comparative is restated, the cover count and EPS are on the new basis
                Quarter { start: "2025-01-01", end: "2025-03-31", accn: "Q2", filed: "2026-05-01", shares: 500.0e6 / ratio, cover: Some(510.0e6 / ratio), income: -50.0e6, eps: -0.1 * ratio },
                Quarter { start: "2026-01-01", end: "2026-03-31", accn: "Q2", filed: "2026-05-01", shares: 510.0e6 / ratio, cover: None, income: -51.0e6, eps: -0.1 * ratio },
            ]);
            let registry = Registry::embedded().unwrap();
            assert_eq!(guard(&registry, &facts).flags, Vec::new(), "{ratio}");
            let (r, p) = map(&facts, "2026-03-31");
            assert_eq!(p.get(&r, "shares_diluted"), Some(510.0e6 / ratio));
        }
    }

    /// LOAR: 204 units of the LLC, then about 89.7 million shares. The EPS of the units agrees with 204.
    #[test]
    fn a_change_of_the_unit_of_the_filer_is_not_flagged_loar() {
        let facts = company(&[
            Quarter { start: "2024-01-01", end: "2024-03-31", accn: "Q1", filed: "2024-05-14", shares: 204.0, cover: Some(204_000.0), income: 2_248_802.0, eps: 11_023.54 },
            Quarter { start: "2024-04-01", end: "2024-06-30", accn: "Q2", filed: "2024-08-13", shares: 89_704_000.0, cover: Some(89_703_571.0), income: 8_000_000.0, eps: 0.09 },
        ]);
        assert_eq!(guard(&Registry::embedded().unwrap(), &facts).flags, Vec::new());
        let (r, p) = map(&facts, "2024-03-31");
        assert_eq!(p.get(&r, "shares_diluted"), Some(204.0));
    }

    /// NTNX (10-Q of 2025-03-06): the restated basic count is in thousands, and the net income for the common
    /// shareholders is the diluted one, so the older rule does not correct it. WAT (10-K of 2025-02-25): the
    /// balance-sheet count 59,176 for 59,176,000.
    #[test]
    fn a_count_1000_times_too_small_is_multiplied_when_the_cover_count_agrees() {
        let inst = |v: f64, accn: &str, filed: &str| f(None, "2023-12-31", v, accn, filed);
        let facts = facts(vec![
            ("us-gaap", OUT, "shares", vec![inst(59_176_000.0, "K1", "2024-02-27"), inst(59_176.0, "K2", "2025-02-25")]),
            ("us-gaap", BAS, "shares", vec![f(Some("2023-01-01"), "2023-12-31", 59_076_000.0, "K1", "2024-02-27"), f(Some("2023-01-01"), "2023-12-31", 59_076.0, "K2", "2025-02-25")]),
            ("dei", COVER.1, "shares", vec![f(None, "2025-02-21", 59_410_941.0, "K2", "2025-02-25")]),
        ]);
        let registry = Registry::embedded().unwrap();
        let p = resolve_period(&registry, &facts, "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "shares_outstanding"), Some(59_176_000.0));
        assert_eq!(p.get(&registry, "shares_basic"), Some(59_076_000.0));
    }

    /// WMG was wholly owned: 1,055 shares on the cover and on the balance sheet. One filing tagged 1,055,000,000.
    #[test]
    fn a_small_real_count_stays_and_its_million_times_copy_is_divided_wmg() {
        let inst = |end: &str, v: f64, accn: &str, filed: &str| f(None, end, v, accn, filed);
        let facts = facts(vec![
            ("us-gaap", OUT, "shares", vec![inst("2012-09-30", 1000.0, "K1", "2012-12-13"), inst("2012-12-31", 1.055e9, "Q1", "2013-02-14")]),
            ("dei", COVER.1, "shares", vec![inst("2012-12-13", 1000.0, "K1", "2012-12-13"), inst("2013-02-14", 1055.0, "Q1", "2013-02-14")]),
        ]);
        let registry = Registry::embedded().unwrap();
        let flags = guard(&registry, &facts).flags;
        assert_eq!(flags.len(), 1, "{flags:?}");
        assert_eq!((flags[0].value, flags[0].used, flags[0].factor), (1.055e9, Some(1055.0), 1.0e6));
    }

    /// The BWXT facts: the operating lease liability is 22.405M in the 10-K for 2022 and 20,234,000,000 in the 10-K for
    /// 2023 (the current part is 4.0M).
    fn bwxt(later: f64) -> CompanyFacts {
        let at = |end: &str, v: f64, accn: &str, filed: &str| vec![f(None, end, v, accn, filed)];
        facts(vec![
            ("us-gaap", "OperatingLeaseLiability", "USD", at("2022-12-31", 22_405_000.0, "K1", "2023-02-23")),
            ("us-gaap", "OperatingLeaseLiability", "USD", at("2023-12-31", later, "K2", "2024-02-27")),
            ("us-gaap", "Assets", "USD", at("2023-12-31", 2.5e9, "K2", "2024-02-27")),
            ("us-gaap", "Liabilities", "USD", at("2023-12-31", 1.7e9, "K2", "2024-02-27")),
        ])
    }

    #[test]
    fn a_money_value_above_its_total_and_1000_times_its_history_is_dropped_bwxt() {
        let registry = Registry::embedded().unwrap();
        let p = resolve_period(&registry, &bwxt(20_234_000_000.0), "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "operating_lease_liabilities"), None);
        assert!(p.source(&registry, "operating_lease_liabilities").contains(NOTE));
        assert!(crate::checks::check_period(&registry, &p).findings.iter().all(|x| x.code != "exceeds_total"));
        // Above the total but not 1,000 times the history: it stays (a double count or a different fault).
        let p = resolve_period(&registry, &bwxt(1.9e9), "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "operating_lease_liabilities"), Some(1.9e9));
        // 1,000 times the history but below the total (a real change): it stays.
        let p = resolve_period(&registry, &bwxt(1.5e9), "2023-12-31", Forms::Annual);
        assert_eq!(p.get(&registry, "operating_lease_liabilities"), Some(1.5e9));
    }
}
