//! Outside units: the units of the outside owners that can become listed shares one for one (design
//! `analysis/priors/outside_units_design_2026-12-23.md`, section 3, with the corrections of section 10). One instance document of
//! a 10-K gives the listed shares A, the units B and the dilution d of one balance date. Facts and text of the filing only: no
//! list of names, no price.
//!
//! The values are standard variables (`outside_units`, `outside_units_mean`, `listed_shares_balance`, `unit_dilution_shares`)
//! in a period of their own (`period`). They are not in the periods of the company facts, so no other output changes.

use crate::dates;
use crate::facts::Forms;
use crate::mapper::PeriodData;
use crate::registry::Registry;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const OUTSIDE_UNITS: &str = "outside_units";
pub const OUTSIDE_UNITS_MEAN: &str = "outside_units_mean";
pub const LISTED_SHARES: &str = "listed_shares_balance";
pub const UNIT_DILUTION: &str = "unit_dilution_shares";
pub const UNITS_IN_DILUTION: &str = "units_in_diluted_count";

const CLASS_AXIS: &str = "StatementClassOfStockAxis";
const EQUITY_AXIS: &str = "StatementEquityComponentsAxis";
/// The tags of a count at a date, in the order of use.
const COUNT_TAGS: [&str; 4] = ["CommonStockSharesOutstanding", "SharesOutstanding", "CommonStockSharesIssued", "LimitedPartnersCapitalAccountUnitsOutstanding"];
/// A class with one of these for the year (not 0) has an economic right in the listed company.
const PER_SHARE_TAGS: [&str; 8] = [
    "EarningsPerShareBasic",
    "EarningsPerShareDiluted",
    "EarningsPerShareBasicAndDiluted",
    "IncomeLossFromContinuingOperationsPerBasicShare",
    "CommonStockDividendsPerShareDeclared",
    "CommonStockDividendsPerShareCashPaid",
    "NetIncomeLossPerOutstandingLimitedPartnershipUnitBasicNetOfTax",
    "DistributionMadeToLimitedPartnerDistributionsPaidPerUnit",
];
/// (basic, diluted) weighted counts of a year.
const WEIGHTED_TAGS: [(&str, &str); 2] = [
    ("WeightedAverageNumberOfSharesOutstandingBasic", "WeightedAverageNumberOfDilutedSharesOutstanding"),
    ("WeightedAverageLimitedPartnershipUnitsOutstanding", "WeightedAverageLimitedPartnershipUnitsOutstandingDiluted"),
];

/// A line of the earnings per share under the concept of share-based payment shows the units only at this share of B or more.
const HELD_LIMIT: f64 = 0.9;
/// Counts of units: a count within this of A is that of the parent.
const PARENT_NEAR: f64 = 0.01;
/// Counts within this are one value.
const SAME_VALUE: f64 = 0.005;
/// The two sources of B can differ by this much of B / (A + B).
const SOURCES_DIFFER: f64 = 0.01;
/// Words of a concept or a member that is not a count of units of an owner.
const NOT_OWNER_UNITS: [&str; 22] = [
    "ShareBased", "Award", "Option", "Restricted", "Grant", "Vest", "Performance", "Incentive", "Deferred", "Preferred", "Authorized", "Weighted", "Phantom",
    "Warrant", "Reserved", "Exchanged", "Redeemed", "Repurchase", "PerUnit", "Antidilutive", "Incremental", "RSU",
];

/// The numbers of one balance date.
#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    /// A: the shares of the classes with economic rights.
    pub listed: f64,
    /// B: the vote-only shares (or class B units) of the outside owners.
    pub units: f64,
    /// The mean of B at the start and at the end of the year (B when the start is not in the filing).
    pub units_mean: f64,
    /// d: the diluted less the basic weighted count of the year, 0 or more.
    pub dilution: f64,
    /// U: the units that a line of the earnings per share shows in the diluted count (0: no such line).
    pub in_dilution: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub end: String,
    pub listed_classes: Vec<(String, f64)>,
    pub unit_classes: Vec<(String, f64)>,
    /// `None`: no number; `reason` says why.
    pub counts: Option<Counts>,
    pub reason: String,
    pub source: String,
    /// The facts of units of the operating company that gave B (`None`: B is from vote-only shares, or no number).
    pub unit_fact: Option<String>,
    /// The line that shows units in the diluted count.
    pub dilution_line: Option<String>,
    /// The sentence that gives the change one for one.
    pub sentence: Option<String>,
}

struct Context {
    start: Option<String>,
    end: String,
    /// (axis, member), local names.
    members: Vec<(String, String)>,
}

impl Context {
    /// The class member when the context has the class axis only (and, for a count, the common-stock component).
    fn class(&self) -> Option<&str> {
        let mut class = None;
        for (axis, member) in &self.members {
            match axis.as_str() {
                CLASS_AXIS => class = Some(member.as_str()),
                EQUITY_AXIS if member == "CommonStockMember" => {}
                _ => return None,
            }
        }
        class
    }

    fn days(&self) -> Option<i64> {
        Some(dates::parse(&self.end)? - dates::parse(self.start.as_deref()?)?)
    }
}

struct Fact<'a> {
    name: &'a str,
    value: f64,
    /// The unit of the fact is shares or units.
    countable: bool,
    context: &'a Context,
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name).trim()
}

fn short(member: &str) -> &str {
    member.strip_suffix("Member").unwrap_or(member)
}

/// A member that names one class of shares or units (not a preferred class, not a group of two classes, not a holder).
fn is_class(member: &str) -> bool {
    let m = short(member);
    !is_group(member) && !m.contains("Preferred") && ["Class", "Stock", "Share", "Unit"].iter().any(|w| m.contains(w))
}

fn is_group(member: &str) -> bool {
    short(member).contains("And")
}

/// A longer "sentence" is a table without full stops.
const SENTENCE_MAX: usize = 1500;

/// A class or group name without the words that all of them have: "CommonClassA" is "classa".
fn class_key(member: &str) -> String {
    ["common", "stock", "shares", "share"].iter().fold(short(member).to_lowercase(), |name, word| name.replace(word, ""))
}

/// The class letter (and number) of a member as a pattern: "CommonClassV1" finds "Class V-1".
fn class_pattern(member: &str) -> Option<Regex> {
    let tail = short(member).split_once("Class").map(|x| x.1)?;
    let mut chars = tail.chars();
    let letter = chars.next().filter(char::is_ascii_uppercase)?;
    let number: String = chars.take_while(char::is_ascii_digit).collect();
    let number = if number.is_empty() { String::new() } else { format!("-?{number}") };
    Regex::new(&format!(r"(?i)\bclass {letter}{number}\b")).ok()
}

/// True if the sentence pairs the shares of the class with units: it names the class and units and says how many go together.
pub fn pairs_with_units(sentence: &str, class: &Regex) -> bool {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    let [unit, pair] = PATTERNS.get_or_init(|| {
        [Regex::new(r"(?i)\b(unit|interest)(s|holders?)?\b").unwrap(), Regex::new(r"(?i)\b(equal|equivalent|corresponding) number\b|\btogether with\b|\bfor each\b|\bone[- ]for[- ]one\b|\bone[- ]to[- ]one\b").unwrap()]
    });
    class.is_match(sentence) && unit.is_match(sentence) && pair.is_match(sentence)
}

/// The text of the text facts, one sentence each, without HTML.
fn sentences(text: &str) -> Vec<String> {
    static TAGS: OnceLock<[Regex; 4]> = OnceLock::new();
    let [tags, spaces, hyphens, short_words] = TAGS.get_or_init(|| {
        [
            Regex::new(r"<[^>]*>|&#160;|&nbsp;").unwrap(),
            Regex::new(r"\s+").unwrap(),
            Regex::new(r"\s*[-\x{2010}-\x{2013}]\s*").unwrap(),
            // the full stop of these words does not end a sentence
            Regex::new(r"\b(Inc|Corp|Co|Ltd|L\.P|L\.L\.C|No|U\.S)\. ").unwrap(),
        ]
    });
    let plain = tags.replace_all(text, " ");
    let plain = spaces.replace_all(&plain, " ");
    let plain = hyphens.replace_all(&plain, "-");
    let plain = short_words.replace_all(&plain, "$1 ");
    plain.split(". ").map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() <= SENTENCE_MAX).collect()
}

/// True if the sentence says that units (or interests) can be changed into shares one for one.
pub fn one_for_one(sentence: &str) -> bool {
    static PATTERNS: OnceLock<[Regex; 4]> = OnceLock::new();
    let [verb, unit, ratio, awards] = PATTERNS.get_or_init(|| {
        [
            Regex::new(r"(?i)\b(exchang|redeem|redemption|convert)").unwrap(),
            Regex::new(r"(?i)\b(unit|interest)(s|holders?)?\b").unwrap(),
            // "one -t o-one" is how one filing splits the words
            Regex::new(r"(?i)\bone[- ]?(for|t ?o)[- ]?(a[- ])?one\b|\bfor one share of\b|\binto an equal number of [^.]{0,30}class a\b|\bone class a share for each\b").unwrap(),
            // units of share awards are not units of the operating company
            Regex::new(r"(?i)\b(restricted( stock| share)?|performance( stock| share)?|deferred( stock| share)?) units?\b|\bRSUs?\b").unwrap(),
        ]
    });
    let rest = awards.replace_all(sentence, "award");
    verb.is_match(&rest) && unit.is_match(&rest) && ratio.is_match(&rest)
}

/// The count of the units of the outside owners and the fact that gave it.
struct UnitFact<'a> {
    value: f64,
    name: &'a str,
    members: Vec<(String, String)>,
    text: String,
}

fn fact_text(f: &Fact) -> String {
    let members: Vec<String> = f.context.members.iter().map(|(a, m)| format!("{}={}", a.strip_suffix("Axis").unwrap_or(a), short(m))).collect();
    format!("{}[{}] {:.0}", f.name, members.join(" "), f.value)
}

/// The count of the units of the outside owners at the balance date (design, section 12), with `listed` = A. The second part is the
/// reason when unit facts are there and no number comes from them.
fn unit_count<'a>(facts: &[Fact<'a>], end: &str, listed: f64) -> (Option<UnitFact<'a>>, &'static str) {
    let unit_word = |s: &str| (s.contains("Unit") && !s.contains("United")) || s.contains("Interest");
    let at_date: Vec<&Fact<'a>> = facts
        .iter()
        .filter(|f| f.countable && f.value > 0.0 && f.context.start.is_none() && f.context.end == end)
        .filter(|f| unit_word(f.name) || (COUNT_TAGS.contains(&f.name) && f.context.members.iter().any(|(_, m)| unit_word(m))))
        .filter(|f| !NOT_OWNER_UNITS.iter().any(|w| f.name.contains(w) || f.context.members.iter().any(|(_, m)| m.contains(w))))
        .collect();
    let owner_axis = |a: &str| ["ClassOfStock", "Ownership", "LegalEntity", "Partner", "CapitalAccountByClass", "RelatedParty"].iter().any(|w| a.contains(w));
    let owned: Vec<&Fact<'a>> = at_date.iter().copied().filter(|f| f.context.members.iter().any(|(a, _)| owner_axis(a))).collect();
    if owned.is_empty() {
        return (None, "");
    }
    let near = |a: f64, b: f64, share: f64| (a - b).abs() <= share * b.abs();
    let parent = |f: &Fact| near(f.value, listed, PARENT_NEAR) || f.context.members.iter().any(|(_, m)| m == "ParentCompanyMember");
    // a total is A plus another count
    let total = |v: f64| owned.iter().any(|w| !parent(w) && near(v, listed + w.value, PARENT_NEAR));
    let rest: Vec<&Fact<'a>> = owned.iter().copied().filter(|f| !parent(f) && !total(f.value)).collect();
    let Some(&first) = rest.first() else { return (None, "the unit counts are those of the parent or totals") };
    if rest.iter().any(|f| !near(f.value, first.value, SAME_VALUE)) {
        return (None, "more than one count of units can be that of the outside owners");
    }
    let shown = at_date.iter().any(|f| parent(f) || near(f.value, listed + first.value, PARENT_NEAR)) || rest.iter().any(|f| f.context.members.iter().any(|(_, m)| m.contains("Noncontrolling")));
    if !shown {
        return (None, "one count of units with no count of the parent and no total: it can be the total");
    }
    (Some(UnitFact { value: first.value, name: first.name, members: first.context.members.clone(), text: fact_text(first) }), "")
}

/// The units that a line of the earnings per share of the year shows in the diluted count, with the line. `vote` is the vote-only
/// classes, `units_mean` the mean of B.
fn units_line(facts: &[Fact], end: &str, vote: &[&str], units_mean: f64) -> Option<(f64, String)> {
    let line = |f: &&Fact| {
        let name = f.name;
        let is_line = name.starts_with("IncrementalCommonShares") || name.contains("DilutedSharesOutstandingAdjustment") || name.starts_with("DilutiveSecurities");
        let no_words = ["Restricted", "Performance", "Incentive", "Option", "RSU", "PSU", "Award", "Grant", "Warrant", "Preferred", "Deferred", "Purchase"];
        let units = |s: &str| s.contains("Unit") || s.contains("Exchang") || s.contains("Noncontrolling");
        let named = units(name) || f.context.members.iter().any(|(_, m)| units(m) || vote.contains(&short(m)));
        f.countable
            && f.value > 0.0
            && f.context.end == end
            && f.context.days().is_some_and(|d| (80..=380).contains(&d))
            && is_line
            && named
            && !name.contains("Antidilutive")
            && !no_words.iter().any(|w| name.contains(w) || f.context.members.iter().any(|(_, m)| m.contains(w)))
            && (!name.contains("ShareBased") || f.value >= HELD_LIMIT * units_mean)
    };
    // for each concept: the value with no member, else the sum of its members; the largest concept
    let mut by: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
    for f in facts.iter().filter(line) {
        by.entry(f.name).or_default().push(f);
    }
    by.values()
        .filter_map(|list| {
            let longest = list.iter().filter_map(|f| f.context.days()).max()?;
            let mut seen: Vec<&Fact> = Vec::new();
            for &f in list.iter().filter(|f| f.context.days() == Some(longest)) {
                if !seen.iter().any(|g| g.context.members == f.context.members) {
                    seen.push(f);
                }
            }
            if let Some(whole) = seen.iter().find(|f| f.context.members.is_empty()) {
                return Some((whole.value, fact_text(whole)));
            }
            Some((seen.iter().map(|f| f.value).sum(), seen.iter().map(|f| fact_text(f)).collect::<Vec<_>>().join(" + ")))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// Read one instance document.
pub fn read(xml: &str) -> Result<Reading, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, options).map_err(|e| format!("instance document: {e}"))?;
    let root = doc.root_element();
    let mut contexts: HashMap<&str, Context> = HashMap::new();
    for node in root.children().filter(|n| n.is_element() && n.tag_name().name() == "context") {
        let Some(id) = node.attribute("id") else { continue };
        let text = |name: &str| node.descendants().find(|n| n.tag_name().name() == name).and_then(|n| n.text()).map(|t| t.trim().to_string());
        let Some(end) = text("instant").or_else(|| text("endDate")) else { continue };
        let members = node
            .descendants()
            .filter(|n| matches!(n.tag_name().name(), "explicitMember" | "typedMember"))
            .map(|n| (local(n.attribute("dimension").unwrap_or("")).to_string(), local(n.text().unwrap_or("")).to_string()))
            .collect();
        contexts.insert(id, Context { start: text("startDate"), end, members });
    }

    // the units of measure that count shares or units (a ratio such as USD per share is not one)
    let countable: BTreeSet<&str> = root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "unit" && !n.children().any(|c| c.tag_name().name() == "divide"))
        .filter(|n| n.descendants().filter(|c| c.tag_name().name() == "measure").filter_map(|c| c.text()).any(|m| {
            let m = local(m).to_lowercase();
            m.contains("share") || m.contains("unit")
        }))
        .filter_map(|n| n.attribute("id"))
        .collect();
    let mut facts: Vec<Fact> = Vec::new();
    let mut symbols: BTreeSet<&str> = BTreeSet::new();
    let mut texts: Vec<&str> = Vec::new();
    // the titles of the listed securities with no class member name the class ("Class A Common Stock, ...")
    let mut titles: Vec<&str> = Vec::new();
    let mut period_end: Option<&str> = None;
    for node in root.children().filter(|n| n.is_element()) {
        let Some(context) = node.attribute("contextRef").and_then(|r| contexts.get(r)) else { continue };
        let name = node.tag_name().name();
        let Some(text) = node.text().map(str::trim).filter(|t| !t.is_empty()) else { continue };
        if let Some(unit) = node.attribute("unitRef") {
            if let Ok(value) = text.parse::<f64>() {
                facts.push(Fact { name, value, context, countable: countable.contains(unit) });
            }
        } else if name == "DocumentPeriodEndDate" && context.members.is_empty() {
            period_end = dates::parse(text).map(|_| text);
        } else if name == "TradingSymbol" {
            if let Some(class) = context.class() {
                symbols.insert(class);
            }
        } else if name == "Security12bTitle" {
            titles.push(text);
            if let Some(class) = context.class() {
                symbols.insert(class);
            }
        } else if text.len() > 40 {
            texts.push(text);
        }
    }
    let end = match period_end {
        Some(e) => e.to_string(),
        None => facts.iter().filter(|f| f.name == "Assets" && f.context.members.is_empty()).map(|f| f.context.end.clone()).max().ok_or("no balance date")?,
    };
    let end_day = dates::parse(&end).ok_or("the balance date is not a date")?;
    let mut out = Reading { end: end.clone(), ..Default::default() };

    // the counts of each class at a date: the first tag of the list that has one
    let counts_at = |accept: &dyn Fn(&str) -> bool| -> BTreeMap<&str, (f64, &str)> {
        let mut by: BTreeMap<&str, (f64, &str)> = BTreeMap::new();
        for tag in COUNT_TAGS {
            for f in facts.iter().filter(|f| f.name == tag && f.context.start.is_none() && accept(&f.context.end)) {
                if let Some(class) = f.context.class().filter(|c| is_class(c)) {
                    by.entry(class).or_insert((f.value, tag));
                }
            }
        }
        by
    };
    let now = counts_at(&|d| d == end);
    let year = |f: &Fact| f.context.end == end && f.context.days().is_some_and(|d| (80..=380).contains(&d));
    let paid: BTreeSet<&str> = facts
        .iter()
        .filter(|f| f.value != 0.0 && PER_SHARE_TAGS.contains(&f.name) && year(f))
        .flat_map(|f| f.context.members.iter().filter(|(a, _)| a == CLASS_AXIS).map(|(_, m)| m.as_str()))
        .collect();
    // a group member ("ClassACommonStockAndNonVotingCommonStock") gives the right to each class that it names
    let economic = |class: &str| {
        let name = class_key(class);
        symbols.contains(class)
            || paid.contains(class)
            || paid.iter().any(|g| is_group(g) && class_key(g).contains(&name))
            || class_pattern(class).is_some_and(|p| titles.iter().any(|t| p.is_match(t)))
    };
    for (&class, &(value, _)) in &now {
        if value > 0.0 {
            let list = if economic(class) { &mut out.listed_classes } else { &mut out.unit_classes };
            list.push((short(class).to_string(), value));
        }
    }
    let nci = facts.iter().any(|f| {
        f.value != 0.0
            && (f.context.end == end)
            && (f.name.contains("NoncontrollingInterest") || f.name.contains("MinorityInterest") || f.context.members.iter().any(|(_, m)| m == "NoncontrollingInterestMember"))
    });
    let all: Vec<String> = texts.iter().flat_map(|t| sentences(t)).collect();
    out.sentence = all.iter().find(|s| one_for_one(s)).cloned();

    let no = |out: Reading, reason: &str| Ok(Reading { reason: reason.to_string(), ..out });
    if !nci {
        return no(out, "no noncontrolling interest at the balance date");
    }
    // the second source: a vote-only class counts only when its shares go with units (one share of the class for one unit)
    let vote_only_any = !out.unit_classes.is_empty();
    out.unit_classes.retain(|(name, _)| class_pattern(name).is_some_and(|p| all.iter().any(|s| pairs_with_units(s, &p))));
    // A, the listed shares: the classes with an economic right, else the one count with no class member
    let mut listed: f64 = out.listed_classes.iter().map(|(_, v)| v).sum();
    let mut hidden = false;
    if out.listed_classes.is_empty() {
        let undimensioned = COUNT_TAGS.iter().find_map(|tag| facts.iter().find(|f| f.name == *tag && f.context.start.is_none() && f.context.end == end && f.context.members.is_empty()));
        if let Some(f) = undimensioned.filter(|f| f.value > 0.0) {
            // with no identified listed class, the listed class would look like units
            hidden = out.unit_classes.iter().any(|(c, x)| c == "CommonClassA" || c == "CommonUnits" || *x == f.value);
            listed = f.value;
            out.listed_classes.push(("(no class)".to_string(), f.value));
        }
    }
    let shares: Option<f64> = (!out.unit_classes.is_empty() && !hidden).then(|| out.unit_classes.iter().map(|(_, v)| v).sum());
    // the first source: the count of the units of the outside owners
    let (found, why) = if listed > 0.0 && !hidden { unit_count(&facts, &end, listed) } else { (None, "") };

    if shares.is_none() && found.is_none() {
        let reason = if listed <= 0.0 {
            "no count of the listed shares at the balance date"
        } else if hidden {
            "the listed class is not identified"
        } else if vote_only_any && out.sentence.is_none() {
            "no sentence gives the change of units into shares one for one"
        } else if !why.is_empty() {
            why
        } else if vote_only_any {
            "no sentence pairs the vote-only class with units"
        } else {
            "no class without an economic right has a count at the balance date"
        };
        return no(out, reason);
    }
    if out.sentence.is_none() {
        return no(out, "no sentence gives the change of units into shares one for one");
    }
    let part = |b: f64| b / (listed + b);
    if let (Some(v), Some(u)) = (shares, &found) {
        if (part(v) - part(u.value)).abs() > SOURCES_DIFFER {
            let reason = format!("the unit counts give {:.3} and the vote-only shares give {:.3}: the two differ", part(u.value), part(v));
            out.unit_fact = Some(u.text.clone());
            return no(out, &reason);
        }
    }

    // B at the start of the year
    let (units, units_mean) = match &found {
        Some(u) => {
            out.unit_fact = Some(u.text.clone());
            let prior = facts
                .iter()
                .find(|f| f.name == u.name && f.context.members == u.members && f.context.start.is_none() && dates::parse(&f.context.end).is_some_and(|d| (350..=380).contains(&(end_day - d))))
                .map(|f| f.value);
            (u.value, prior.map_or(u.value, |p| (p + u.value) / 2.0))
        }
        None => {
            let units: f64 = shares.unwrap_or_default();
            let before = counts_at(&|d| dates::parse(d).is_some_and(|d| (350..=380).contains(&(end_day - d))));
            let start: Vec<f64> = out.unit_classes.iter().filter_map(|(name, _)| before.iter().find(|(c, _)| short(c) == name).map(|(_, v)| v.0)).collect();
            (units, if start.len() == out.unit_classes.len() { (start.iter().sum::<f64>() + units) / 2.0 } else { units })
        }
    };

    // d: with no class member, else the sum of the listed classes
    let annual = |f: &Fact| f.context.end == end && f.context.days().is_some_and(|d| (80..=380).contains(&d));
    let longest = |tag: &str, member: Option<&str>| -> Option<f64> {
        facts
            .iter()
            .filter(|f| f.name == tag && annual(f) && match member {
                None => f.context.members.is_empty(),
                Some(m) => f.context.class().is_some_and(|c| short(c) == m || (is_group(c) && class_key(c).contains(&class_key(m)))),
            })
            .max_by_key(|f| f.context.days())
            .map(|f| f.value)
    };
    let dilution = WEIGHTED_TAGS.iter().find_map(|(basic, diluted)| {
        if let (Some(b), Some(d)) = (longest(basic, None), longest(diluted, None)) {
            return Some(d - b);
        }
        let parts: Vec<f64> = out.listed_classes.iter().filter_map(|(m, _)| Some(longest(diluted, Some(m))? - longest(basic, Some(m))?)).collect();
        (!parts.is_empty()).then(|| parts.iter().sum())
    });
    let Some(dilution) = dilution.map(|d| d.max(0.0)) else { return no(out, "no basic and diluted count of the year") };

    // U: only what a line of the earnings per share shows, never more than d
    let vote: Vec<&str> = out.unit_classes.iter().map(|(c, _)| c.as_str()).collect();
    let held = units_line(&facts, &end, &vote, units_mean);
    let in_dilution = held.as_ref().map_or(0.0, |(v, _)| v.min(dilution));
    out.dilution_line = held.map(|(_, t)| t);

    let classes = |list: &[(String, f64)]| list.iter().map(|(c, _)| format!("{c} ({})", now.iter().find(|(m, _)| short(m) == c).map_or("CommonStockSharesOutstanding", |x| x.1 .1))).collect::<Vec<_>>().join(" + ");
    let from = out.unit_fact.clone().unwrap_or_else(|| classes(&out.unit_classes));
    out.source = format!("balance {end}: listed = {}; units = {from}; in the diluted count = {}", classes(&out.listed_classes), out.dilution_line.as_deref().unwrap_or("no line shows units"));
    out.counts = Some(Counts { listed, units, units_mean, dilution, in_dilution });
    Ok(out)
}

/// The instance document of a filing folder.
fn instance_of(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.to_string_lossy().ends_with("_htm.xml")).max()
}

/// The filing folders of a ticker below `root`, latest first: `<root>/<TICKER>/filings/<accession>` (the layout of the cache) or
/// `<root>/<TICKER>/<accession>`.
pub fn filing_folders(root: &Path, ticker: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [root.join(ticker).join("filings"), root.join(ticker)]
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir() && instance_of(p).is_some())
        .collect();
    // accession "<filer>-<year>-<sequence>": the latest has the largest year and sequence
    out.sort_by_key(|p| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once('-')).map(|x| x.1.to_string()));
    out.reverse();
    out
}

pub fn read_folder(folder: &Path) -> Result<Reading, String> {
    let path = instance_of(folder).ok_or_else(|| format!("{}: no instance document", folder.display()))?;
    let xml = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    read(&xml)
}

/// The standard variables of a reading, as one period. `filed` is the filing date of the 10-K. `None`: no number.
pub fn to_period(registry: &Registry, reading: &Reading, accession: &str, filed: &str) -> Option<PeriodData> {
    let c = reading.counts.as_ref()?;
    let n = registry.variables.len();
    let mut p = PeriodData { end: reading.end.clone(), forms: Forms::Annual, filed: Some(filed.to_string()), filed_of: vec![None; n], values: vec![None; n], sources: vec![None; n], raw_extras: BTreeMap::new(), form: None };
    let sentence: String = reading.sentence.as_deref().unwrap_or("").chars().take(200).collect();
    let source = format!("filing 10-K {accession} units: {}; one for one: \"{sentence}\"", reading.source);
    for (name, value) in [(LISTED_SHARES, c.listed), (OUTSIDE_UNITS, c.units), (OUTSIDE_UNITS_MEAN, c.units_mean), (UNIT_DILUTION, c.dilution), (UNITS_IN_DILUTION, c.in_dilution)] {
        let i = registry.try_var(name)?;
        p.values[i] = Some(value);
        p.sources[i] = Some(source.clone());
        p.filed_of[i] = Some(filed.to_string());
    }
    Some(p)
}

/// The period of the unit variables of a ticker as it was known on `date` (YYYY-MM-DD): the latest 10-K of the cache that was
/// filed on `date` or before (the filing date comes from the company facts that carry its accession). A later 10-K is not read.
pub fn period(registry: &Registry, cache: &Path, ticker: &str, date: &str) -> Option<PeriodData> {
    let folders = filing_folders(cache, ticker);
    if folders.is_empty() {
        return None;
    }
    let facts = crate::run::read_facts(&crate::run::facts_path(cache, ticker)?).ok()?;
    let date = date.get(..10)?;
    let (folder, accession, filed) = folders.iter().find_map(|folder| {
        let accession = folder.file_name()?.to_str()?;
        let filed = facts.filing_date(accession)?;
        (filed.as_str() <= date).then_some((folder, accession, filed))
    })?;
    to_period(registry, &read_folder(folder).ok()?, accession, &filed)
}

/// The text of `mapcheck units`: one block for each ticker. No value for each share.
pub fn report(root: &Path, tickers: &[String]) -> String {
    let mut out = String::from("ticker,balance_date,listed_A,units_B,part_B_of_A_plus_B,units_mean,dilution_d,units_in_d,source_of_B,reason\n");
    let mut details = String::new();
    for t in tickers {
        let reading = match filing_folders(root, t).first() {
            Some(folder) => read_folder(folder),
            None => Err("no filing folder".to_string()),
        };
        let r = match reading {
            Ok(r) => r,
            Err(e) => {
                out.push_str(&format!("{t},,,,,,,,,{}\n", e.replace(',', ";")));
                continue;
            }
        };
        match &r.counts {
            Some(c) => {
                let from = if r.unit_fact.is_some() { "unit counts" } else { "vote-only shares" };
                let note = if c.in_dilution == 0.0 && c.dilution >= HELD_LIMIT * c.units_mean { "the diluted count can hold units" } else { "" };
                out.push_str(&format!("{t},{},{:.0},{:.0},{:.4},{:.0},{:.0},{:.0},{from},{note}\n", r.end, c.listed, c.units, c.units / (c.listed + c.units), c.units_mean, c.dilution, c.in_dilution));
            }
            None => out.push_str(&format!("{t},{},,,,,,,,{}\n", r.end, r.reason)),
        }
        let list = |l: &[(String, f64)]| l.iter().map(|(c, v)| format!("{c} {v:.0}")).collect::<Vec<_>>().join("; ");
        details.push_str(&format!("{t}\n  listed classes: {}\n  unit classes: {}\n  source: {}\n  unit fact: {}\n  one for one: {}\n", list(&r.listed_classes), list(&r.unit_classes), r.source, r.unit_fact.as_deref().unwrap_or("none"), r.sentence.as_deref().map(|s| s.chars().take(240).collect::<String>()).unwrap_or_else(|| "not found".into())));
    }
    out + "\n" + &details
}

#[cfg(test)]
#[path = "units_tests.rs"]
mod tests;
