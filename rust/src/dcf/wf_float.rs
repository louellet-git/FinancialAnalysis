//! The float table of design version 6, part H2a: the universe rule and the COUNTS (ticket `T-20261202-v6-harness`; design
//! `analysis/priors/walk_forward_design_v6_2026-12-02.md`, sections 3 and 3b).
//!
//! `fa dcf walkforward --version6 --counts-only --cache STORE --cuts-file FILE` reads the candidate list (one point for each CIK and
//! start year: the first decision date f), applies the universe rule and prints the counts of each start year. It computes no price
//! move, no signal statistic and no rank statistic: the start years 2011 to 2015 are blind. A model must run to know "with a model", but
//! its value is not kept or printed. Without `--counts-only` the version 6 path is refused: the harness is not built past the counts.
//!
//! The universe rule (one point leaves at the first rule that it fails):
//! * (a) a listing sign: a ticker folder in the store (a survivor: a ticker now), an exchange in the filing list now, or a Form 8-A12B,
//!   25, 25-NSE or 15-12B in the filing list (`universe_cli::listed_sign`, the M1 rule);
//! * the facts: a facts file with a us-gaap part, and a 10-K observation at f (`walkforward::observations_of`);
//! * (b) the standard template (the frozen class rules: a bank, an insurer, a utility, a real estate company, a fund or another class leaves);
//! * (c) a model at f: the facts filed by f, the table of the year before f (the frozen `tables_of`), the frozen `model_dist`;
//! * (d) a proxy at t0 that passes the scale filter of A-205 (`float_proxy::rows_from_facts` with `apply_flags`).
//!
//! The price of the model is the proxy of t0 (public at f). A point with no clean proxy runs the model with the equity weight 1: the
//! count of (c) does not depend on a price.

use super::auto::Rules;
use super::auto_returns::RetParams;
use super::float_proxy::{self, FloatRow};
use super::walkforward::{class_of, company_of_facts, git, opt, tables_of, CompanyInput, CutTable, SEED, VALUE_PATHS};
use crate::portfolio::strategies::ratios;
use super::DcfError;
use crate::market::universe_cli::{listed_sign, parse_submissions, Filings, LISTED};
use crate::market::universe_facts::{facts_path, needed_pages, page_path, store_cik_map, subs_path};
use mapcheck::facts::CompanyFacts;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

type R<T> = Result<T, DcfError>;

/// The design file of version 6.
pub const DESIGN_V6: &str = "analysis/priors/walk_forward_design_v6_2026-12-02.md";
/// The size floor: this many names in the two upper float thirds of EACH of the blind cuts. Where it comes from (design file, in this order):
/// 3b item 6 set 1,000 names for 5 cuts; amendment 1 (2026-12-03) cut the table to the 4 start years 2012 to 2015 (cut 2011 has 463
/// names, under the floor, and is not read) and kept 1,000; its 1,000-simulation cells moved the floor to the counted minimum 1,283 (the
/// frozen rule text says 1,288, written before the fixes); finding F7 (the scale filter) removed one point in each blind cut, so the
/// smallest count is 1,282; amendment 2 (2026-12-03) reads the power of record as the mean over 10 panels at the counts after F7
/// (smallest 1,282).
pub const FLOOR_NAMES: usize = 1282;
/// The n of V1 of a blind cut that the power claim needs: power n of amendment 4: 1,282 x the lowest seen-year share of floor points with a
/// usable 1-year return; value set when the text is merged. (For now the floor itself.)
pub const POWER_N: usize = FLOOR_NAMES;
/// The cuts of the blind table (start years; amendment 1).
pub const BLIND_CUTS: [i32; 4] = [2012, 2013, 2014, 2015];
/// The number of cuts of the blind table.
pub const FLOOR_CUTS: usize = BLIND_CUTS.len();
pub const UNDER_FLOOR: &str = "under the size floor; it does not decide";
pub const REFUSAL: &str = "the version 6 path needs --counts-only, or --blind-read-of-record with --placebo-runs N";

// ---------------------------------------------------------------------------------------------
// The candidate list
// ---------------------------------------------------------------------------------------------

/// One row of the candidate list: a CIK, its decision date f (the 10-K filing date), the float date t0 printed in that 10-K, the start t1.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub start_year: i32,
    pub cik: u64,
    pub f: String,
    pub t0: String,
    pub t1: String,
    pub t1_rule: String,
    pub float_t0: f64,
}

/// The rows of the candidate list (`#` lines and the header are skipped).
pub fn parse_candidates(text: &str) -> R<Vec<Point>> {
    let mut out = Vec::new();
    let mut header = false;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            header = true;
            if !line.starts_with("start_year,") {
                return Err(DcfError(format!("line {}: the candidate list needs the header start_year,cik,f,t0,t1,t1_rule,float_t0", n + 1)));
            }
            continue;
        }
        let c: Vec<&str> = line.split(',').collect();
        let bad = || DcfError(format!("line {}: bad row '{line}'", n + 1));
        if c.len() < 7 {
            return Err(bad());
        }
        out.push(Point {
            start_year: c[0].parse().map_err(|_| bad())?,
            cik: c[1].parse().map_err(|_| bad())?,
            f: c[2].to_string(),
            t0: c[3].to_string(),
            t1: c[4].to_string(),
            t1_rule: c[5].to_string(),
            float_t0: c[6].parse().map_err(|_| bad())?,
        });
    }
    Ok(out)
}

/// One point for each CIK and start year: the first f (the earliest filing date; the first row when two are equal). The result is sorted by
/// (start year, CIK).
pub fn first_f_per_cik(points: &[Point]) -> Vec<Point> {
    let mut by: BTreeMap<(i32, u64), &Point> = BTreeMap::new();
    for p in points {
        match by.get(&(p.start_year, p.cik)) {
            Some(old) if old.f <= p.f => {}
            _ => {
                by.insert((p.start_year, p.cik), p);
            }
        }
    }
    by.into_values().cloned().collect()
}

// ---------------------------------------------------------------------------------------------
// The selection and the floor
// ---------------------------------------------------------------------------------------------

/// The number of names in the two upper thirds of `n` names: the first `n / 3` (integer division) are dropped.
pub fn upper_two_thirds_count(n: usize) -> usize {
    n - n / 3
}

/// The two upper thirds by the float: sort by the float (a stable sort), drop the first `n / 3`.
pub fn upper_two_thirds<T: Clone>(items: &[(f64, T)]) -> Vec<(f64, T)> {
    let mut v: Vec<(f64, T)> = items.to_vec();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.split_off(items.len() / 3)
}

/// The size floor line: for each cut given, "at or above" (`true`) or "under" (`false`). The table decides only when each of the blind
/// cuts (`BLIND_CUTS`) is there and is at or above the floor. A cut that is not a blind cut (2011) is printed against the floor and never
/// makes the table decide.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorLine {
    pub at_or_above: Vec<bool>,
    pub decides: bool,
}

/// `counts`: (start year, names in the two upper float thirds).
pub fn floor_line(counts: &[(i32, usize)]) -> FloorLine {
    let at_or_above: Vec<bool> = counts.iter().map(|(_, n)| *n >= FLOOR_NAMES).collect();
    let decides = BLIND_CUTS.iter().all(|y| counts.iter().any(|(cy, n)| cy == y && *n >= FLOOR_NAMES));
    FloorLine { at_or_above, decides }
}

// ---------------------------------------------------------------------------------------------
// The universe rule
// ---------------------------------------------------------------------------------------------

/// Why a point leaves. The order is the order of the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Left {
    /// (a) no listing sign.
    NotListed,
    NoFacts,
    NoGaap,
    NoObservation,
    /// (b) a class that is not standard.
    Class(&'static str),
    /// (c) the model refuses the company, or its value is not above 0.
    ModelRefused,
    ModelNotPositive,
    /// (d) the proxy.
    NoCount,
    ScaleFlag,
    PriceJump,
}

/// The classes of (b), in the order of the page.
pub const CLASSES_B: [&str; 6] = ["bank", "insurer", "utility", "real estate", "fund", "other"];

impl Left {
    pub fn label(self) -> String {
        match self {
            Left::NotListed => "(a) no listing sign".into(),
            Left::NoFacts => "no facts file in the store".into(),
            Left::NoGaap => "facts with no us-gaap part".into(),
            Left::NoObservation => "no 10-K observation at f (amendment, or filing lag outside 0 to 400 days)".into(),
            Left::Class(c) => format!("(b) class {c}"),
            Left::ModelRefused => "(c) the model refuses the company".into(),
            Left::ModelNotPositive => "(c) the model value is not above 0".into(),
            Left::NoCount => "(d) no share count for the float date".into(),
            Left::ScaleFlag => "(d) scale flag (float_huge, float_units or price_range)".into(),
            Left::PriceJump => "(d) scale flag price_jump only".into(),
        }
    }
    /// The stage: `a` (listing, facts), `b`, `c`, `d`.
    pub fn stage(self) -> char {
        match self {
            Left::NotListed | Left::NoFacts | Left::NoGaap | Left::NoObservation => 'a',
            Left::Class(_) => 'b',
            Left::ModelRefused | Left::ModelNotPositive => 'c',
            Left::NoCount | Left::ScaleFlag | Left::PriceJump => 'd',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Facts {
    Missing,
    NoGaap,
    Present,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelResult {
    /// The model refuses; the reason (the key of the refusal, or the step that failed).
    Refused(String),
    NotPositive,
    Value,
}

/// The proxy of the float date t0, as public at f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProxyState {
    /// A count with no flag: the price of the proxy.
    Clean(f64),
    NoCount,
    Scale,
    Jump,
}

/// The proxy of t0 from the rows of one company (`float_proxy::rows_from_facts`, flags set by `apply_flags`): the row with the float date
/// t0 that was filed on or before f. The first count of the order (i), (ii-a), (ii-b) with no flag gives the price. With no clean count, the
/// reason of the first count that exists: `Jump` when `price_jump` is its only flag, else `Scale`; with no count at all: `NoCount`.
pub fn proxy_at(rows: &[FloatRow], t0: &str, f: &str) -> ProxyState {
    // The decision side reads nothing filed after f (A-205 amendment, Quality and Risk, 2026-12-03): the flags are set again on the
    // rows filed on or before f only, so the neighbour rule price_jump sees the earlier neighbour only (its one-neighbour form, 30x).
    let mut known: Vec<FloatRow> = rows.iter().filter(|r| r.filed.as_str() <= f).cloned().collect();
    float_proxy::apply_flags(&mut known);
    let Some(row) = known.iter().find(|r| r.end == t0) else { return ProxyState::NoCount };
    for k in 0..3 {
        if let Some(p) = &row.proxy[k] {
            if !row.flagged(k) {
                return ProxyState::Clean(p.price);
            }
        }
    }
    match (0..3).find(|k| row.proxy[*k].is_some()) {
        None => ProxyState::NoCount,
        Some(k) => {
            let only_jump = row.float_flags.is_empty() && row.proxy[k].as_ref().is_some_and(|p| p.flags.iter().all(|f| *f == "price_jump"));
            if only_jump {
                ProxyState::Jump
            } else {
                ProxyState::Scale
            }
        }
    }
}

/// The universe rule on the pieces of one point. `None`: the point stays. The model runs only when the rules before it pass.
pub fn decide(listed: bool, facts: Facts, template: Option<&str>, model: impl FnOnce() -> ModelResult, proxy: &ProxyState) -> Option<Left> {
    if !listed {
        return Some(Left::NotListed);
    }
    match facts {
        Facts::Missing => return Some(Left::NoFacts),
        Facts::NoGaap => return Some(Left::NoGaap),
        Facts::Present => {}
    }
    let Some(template) = template else { return Some(Left::NoObservation) };
    let class = class_of(template);
    if class != "standard" {
        return Some(Left::Class(class));
    }
    match model() {
        ModelResult::Refused(_) => return Some(Left::ModelRefused),
        ModelResult::NotPositive => return Some(Left::ModelNotPositive),
        ModelResult::Value => {}
    }
    match proxy {
        ProxyState::Clean(_) => None,
        ProxyState::NoCount => Some(Left::NoCount),
        ProxyState::Scale => Some(Left::ScaleFlag),
        ProxyState::Jump => Some(Left::PriceJump),
    }
}

// ---------------------------------------------------------------------------------------------
// The listing sign
// ---------------------------------------------------------------------------------------------

/// The forms of an older page of a filing list (columns at the top level of the file).
fn page_list(text: &str) -> Vec<(String, String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let col = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let (forms, dates, items) = (col("form"), col("filingDate"), col("items"));
    forms
        .iter()
        .enumerate()
        .map(|(i, f)| (f.as_str().unwrap_or("").to_string(), dates.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string(), items.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string()))
        .collect()
}

/// The filing list of a CIK: `filings.recent` and the older pages that the store holds (`None`: no list in the store).
pub fn read_filings(store: &Path, cik: u64) -> Option<Filings> {
    let text = String::from_utf8(mapcheck::run::read_bytes(&subs_path(store, cik)).ok()?).ok()?;
    let mut f = parse_submissions(&text).ok()?;
    for n in 1..=needed_pages(&text).len() {
        if let Some(t) = mapcheck::run::read_bytes(&page_path(store, cik, n)).ok().and_then(|b| String::from_utf8(b).ok()) {
            f.list.extend(page_list(&t));
        }
    }
    Some(f)
}

/// A listing sign of a filing list: an exchange now, or a Form 8-A12B, 25, 25-NSE or 15-12B (the M1 rule).
pub fn has_listing_sign(f: &Filings) -> bool {
    f.exchanges.iter().any(|e| LISTED.contains(&e.as_str())) || listed_sign(f)
}

// ---------------------------------------------------------------------------------------------
// The counts
// ---------------------------------------------------------------------------------------------

/// The result of one point: why it left (`None`: it stays) and its float at t0.
#[derive(Debug, Clone, PartialEq)]
pub struct PointResult {
    pub left: Option<Left>,
    pub float: f64,
    /// The reason of a model refusal (rule c).
    pub why: Option<String>,
    /// For a refusal of the equity weight: the model gives a value when the price is one third higher (`PRICE_UP`); a count only.
    pub cured_by_price: bool,
    /// For a refusal of the equity weight in a start year of the check: the same model with the reference table (a count only).
    pub table_check: Option<TableCheck>,
}

/// The result of the check "the 2012 table": the same point, the same model, the parameter table of another cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableCheck {
    /// The model gives a value, or a value not above 0.
    Value,
    /// Refused again for the equity weight.
    RefusedEw,
    /// Refused for another reason.
    Other,
}

/// The reason text of the refusal of the equity weight.
pub fn is_ew_reason(why: &str) -> bool {
    why.starts_with("no fixed point")
}

/// The class of a model result for the check of the table.
pub fn classify_table_check(r: &ModelResult) -> TableCheck {
    match r {
        ModelResult::Value | ModelResult::NotPositive => TableCheck::Value,
        ModelResult::Refused(w) if is_ew_reason(w) => TableCheck::RefusedEw,
        ModelResult::Refused(_) => TableCheck::Other,
    }
}

/// The check on the pieces: run the model with the table of `ref_cut`.
pub fn table_check_with(ref_cut: i32, run: impl Fn(i32) -> ModelResult) -> TableCheck {
    classify_table_check(&run(ref_cut))
}

/// The price factor of the check of the equity-weight refusals: the proxy is low for small floats (affiliate shares), by about a
/// quarter at the 10th percentile (A-205: proxy / close 0.69); one third higher undoes that.
pub const PRICE_UP: f64 = 4.0 / 3.0;

/// The counts of one start year.
#[derive(Debug, Clone, PartialEq)]
pub struct CutCounts {
    pub year: i32,
    pub candidates: usize,
    pub left: BTreeMap<Left, usize>,
    /// Points that pass the rules (a) to (c).
    pub with_model: usize,
    /// Points that pass all four rules.
    pub with_proxy: usize,
    /// The names in the two upper float thirds of the points with a proxy.
    pub upper: usize,
    /// The model refusals of rule (c) by reason.
    pub refusals: BTreeMap<String, usize>,
    /// The equity-weight refusals by float third of the cut (lower, middle, upper; thirds of all candidates of the cut by the float
    /// at t0), and how many give a value with the price one third higher.
    pub ew_by_third: [usize; 3],
    pub ew_cured: usize,
    /// The check "the 2012 table": run for this start year, and the classes of the equity-weight refusals (value, refused again, other).
    pub tab_run: bool,
    pub tab: [usize; 3],
}

pub fn tally(year: i32, results: &[PointResult]) -> CutCounts {
    let mut left: BTreeMap<Left, usize> = BTreeMap::new();
    for r in results {
        if let Some(l) = r.left {
            *left.entry(l).or_insert(0) += 1;
        }
    }
    let with_model = results.iter().filter(|r| r.left.is_none_or(|l| l.stage() == 'd')).count();
    let with_proxy = results.iter().filter(|r| r.left.is_none()).count();
    let mut refusals: BTreeMap<String, usize> = BTreeMap::new();
    for r in results.iter().filter(|r| r.left == Some(Left::ModelRefused)) {
        *refusals.entry(r.why.clone().unwrap_or_else(|| "no reason recorded".into())).or_insert(0) += 1;
    }
    let mut floats: Vec<f64> = results.iter().map(|r| r.float).collect();
    floats.sort_by(|a, b| a.total_cmp(b));
    let n = floats.len();
    let (c1, c2) = (floats.get(n / 3).copied().unwrap_or(f64::INFINITY), floats.get(2 * n / 3).copied().unwrap_or(f64::INFINITY));
    let mut ew_by_third = [0usize; 3];
    let mut ew_cured = 0;
    let mut tab = [0usize; 3];
    for r in results.iter().filter_map(|r| r.table_check) {
        tab[match r { TableCheck::Value => 0, TableCheck::RefusedEw => 1, TableCheck::Other => 2 }] += 1;
    }
    for r in results.iter().filter(|r| r.why.as_deref().is_some_and(is_ew_reason)) {
        ew_by_third[if r.float < c1 { 0 } else if r.float < c2 { 1 } else { 2 }] += 1;
        ew_cured += usize::from(r.cured_by_price);
    }
    CutCounts { year, candidates: results.len(), left, with_model, with_proxy, upper: upper_two_thirds_count(with_proxy), refusals, ew_by_third, ew_cured, tab_run: results.iter().any(|r| r.table_check.is_some()), tab }
}

/// The lines of the table that give a count of a reason, in the order of the rules.
fn reason_lines() -> Vec<Left> {
    let mut v = vec![Left::NotListed, Left::NoFacts, Left::NoGaap, Left::NoObservation];
    v.extend(CLASSES_B.iter().map(|c| Left::Class(c)));
    v.extend([Left::ModelRefused, Left::ModelNotPositive, Left::NoCount, Left::ScaleFlag, Left::PriceJump]);
    v
}

/// The page of the counts. No line of it names a price move or a statistic of the signal.
pub fn render_counts(counts: &[CutCounts], head: &str) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# Version 6 float table: counts only");
    let seen = super::wf_seen::is_seen(counts);
    if seen {
        let _ = writeln!(o, "Design: `{DESIGN_V6}` (version 6, the fourth change after a seen result). {}", super::wf_seen::SEEN_INTRO);
    } else {
        let _ = writeln!(o, "Design: `{DESIGN_V6}` (version 6, the fourth change after a seen result). The start years are blind: this page has counts only. The code computes no price move, no signal statistic and no rank statistic.");
    }
    o.push_str(head);
    let _ = writeln!(o, "\nThe universe rule. A point leaves at the first rule that it fails, in this order:");
    let _ = writeln!(o, "- (a) a listing sign: a ticker folder in the store (a ticker now), an exchange in the filing list now, or a Form 8-A12B, 25, 25-NSE or 15-12B in the filing list. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.");
    let _ = writeln!(o, "- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.");
    let _ = writeln!(o, "- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.");
    let _ = writeln!(o, "- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.");
    let _ = writeln!(o, "- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).\n");
    let mut years = String::new();
    let mut rule = String::new();
    for c in counts {
        let _ = write!(years, " {} |", c.year);
        rule.push_str("---|");
    }
    let _ = writeln!(o, "| line |{years}");
    let _ = writeln!(o, "|---|{rule}");
    let row = |o: &mut String, name: &str, f: &dyn Fn(&CutCounts) -> String| {
        let _ = write!(o, "| {name} |");
        for c in counts {
            let _ = write!(o, " {} |", f(c));
        }
        let _ = writeln!(o);
    };
    row(&mut o, "candidates (one point for each CIK)", &|c| c.candidates.to_string());
    // the two causes of the refusal of the equity weight are always two rows (a cause with no point shows 0): their sum is the old row
    let mut reasons: BTreeSet<String> = counts.iter().flat_map(|c| c.refusals.keys().cloned()).collect();
    reasons.insert(super::auto_returns::EW_NOT_POSITIVE.to_string());
    reasons.insert(super::auto_returns::EW_NO_CONVERGENCE.to_string());
    for l in reason_lines() {
        row(&mut o, &format!("left: {}", l.label()), &|c| c.left.get(&l).copied().unwrap_or(0).to_string());
        if l == Left::ModelRefused {
            for w in &reasons {
                row(&mut o, &format!("&nbsp;&nbsp;of which: {w}"), &|c| c.refusals.get(w).copied().unwrap_or(0).to_string());
            }
        }
    }
    row(&mut o, "equity-weight refusals in the lower / middle / upper float third of the cut", &|c| format!("{} / {} / {}", c.ew_by_third[0], c.ew_by_third[1], c.ew_by_third[2]));
    row(&mut o, "equity-weight refusals that give a value with the price one third higher (a check, it decides nothing)", &|c| c.ew_cured.to_string());
    row(&mut o, "equity-weight refusals as a share of the candidates", &|c| format!("{:.1} % ({} of {})", 100.0 * c.ew_by_third.iter().sum::<usize>() as f64 / c.candidates.max(1) as f64, c.ew_by_third.iter().sum::<usize>(), c.candidates));
    let tab = |c: &CutCounts, k: usize| if c.tab_run { c.tab[k].to_string() } else { "-".to_string() };
    row(&mut o, "check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0", &|c| tab(c, 0));
    row(&mut o, "check: the 2012 table: refused for the equity weight again", &|c| tab(c, 1));
    row(&mut o, "check: the 2012 table: refused for another reason", &|c| tab(c, 2));
    row(&mut o, "with a model (rules a to c)", &|c| c.with_model.to_string());
    row(&mut o, "with a proxy (all four rules)", &|c| c.with_proxy.to_string());
    row(&mut o, "in the two upper float thirds", &|c| c.upper.to_string());
    let fl = floor_line(&counts.iter().map(|c| (c.year, c.upper)).collect::<Vec<_>>());
    if !seen {
        row(&mut o, &format!("size floor ({FLOOR_NAMES} names in each cut)"), &|c| {
            let i = counts.iter().position(|x| x.year == c.year).unwrap_or(0);
            if fl.at_or_above[i] { "at or above the floor".into() } else { "under the floor".into() }
        });
    }
    let _ = writeln!(o);
    if seen {
        let _ = writeln!(o, "{}", super::wf_seen::SEEN_FLOOR_LINE);
    } else if fl.decides {
        let _ = writeln!(o, "Floor line: each of the {FLOOR_CUTS} blind cuts (start years 2012 to 2015) has {FLOOR_NAMES} names or more in the two upper float thirds.");
    } else {
        let _ = writeln!(o, "Floor line: {UNDER_FLOOR}.");
    }
    let _ = writeln!(o, "\nLimits:");
    let _ = writeln!(o, "- A ticker folder of the store counts as a listing now; the exchange file of the SEC is not in the store, so a company that is on an exchange now and has no ticker folder is known by the exchange field of its filing list only.");
    let _ = writeln!(o, "- The filing lists hold the recent filings and the older pages of 2009 to 2020. A listing form before 2009 may be missing.");
    let _ = writeln!(o, "- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines \"of which\" say which companies the model removes, by the reason of its refusal.");
    let _ = writeln!(o, "- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.");
    o
}

// ---------------------------------------------------------------------------------------------
// The load of the companies and the model
// ---------------------------------------------------------------------------------------------

/// How a CIK is loaded: the poison factor of the facts filed after each date (part P), and whether the closes of a survivor are kept.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoadHow<'a> {
    pub poison: Option<f64>,
    pub keep_prices: bool,
    /// Part P, truncation: drop every fact (company facts) and every float row filed after this date BEFORE the inputs are made, and set the
    /// scale flags again on the rows that stay (so no flag carries a later neighbour).
    pub truncate_at: Option<&'a str>,
}

/// What the store gives for one CIK.
pub struct Loaded {
    pub listed: bool,
    pub rows: Vec<FloatRow>,
    pub company: Option<CompanyInput>,
    /// The closes of a survivor (the control row of the logged blind read only; empty when `keep_prices` is false).
    pub prices: Vec<(i64, f64)>,
}

/// The name of a company that has no ticker.
pub fn name_of(cik: u64) -> String {
    format!("CIK{cik:010}")
}

/// Load one CIK. A survivor (a ticker folder) loads through the frozen `load_company` and `float_proxy::load_rows`; a company that left loads
/// from `_cik/<CIK10>/company_facts.json.gz`. A CIK with no listing sign is not loaded. `poison`: the facts filed after each date are
/// multiplied (part P). `keep_prices`: keep the closes of a survivor (the control row); the counts path keeps none.
pub fn load(registry: &Registry, store: &Path, cik: u64, survivors: &BTreeMap<u64, PathBuf>, cuts: &[i32], splits: &[crate::market::splits::Split], how: LoadHow) -> Loaded {
    let LoadHow { poison, keep_prices, truncate_at } = how;
    let input_of = |name: &str, f: CompanyFacts| {
        let f = match truncate_at {
            Some(d) => f.filed_up_to(d),
            None => f,
        };
        company_of_facts(registry, store, name, &f, cuts, splits, poison)
    };
    let cut_rows = |mut rows: Vec<FloatRow>| {
        if let Some(d) = truncate_at {
            rows = super::wf_v6::truncate_rows_at(&rows, d);
            float_proxy::apply_flags(&mut rows);
        }
        rows
    };
    let survivor = survivors.get(&cik).and_then(|p| p.parent()?.file_name().map(|n| n.to_string_lossy().to_string()));
    let listed = survivor.is_some() || read_filings(store, cik).is_some_and(|f| has_listing_sign(&f));
    if !listed {
        return Loaded { listed, rows: Vec::new(), company: None, prices: Vec::new() };
    }
    if let Some(ticker) = survivor {
        let (rows, prices) = float_proxy::load_rows(store, &ticker, splits).unwrap_or_default();
        let company = mapcheck::run::facts_path(store, &ticker).and_then(|p| mapcheck::run::read_facts(&p).ok()).map(|f| input_of(&ticker, f));
        return Loaded { listed, rows: cut_rows(rows), company, prices: if keep_prices { prices } else { Vec::new() } };
    }
    let file = facts_path(store, cik);
    let name = name_of(cik);
    let Ok(bytes) = mapcheck::run::read_bytes(&file) else { return Loaded { listed, rows: Vec::new(), company: None, prices: Vec::new() } };
    let rows = cut_rows(serde_json::from_slice::<serde_json::Value>(&bytes).map(|v| float_proxy::rows_from_facts(&name, &v, &[], "9999-12-31")).unwrap_or_default());
    let company = serde_json::from_slice::<mapcheck::facts::CompanyFacts>(&bytes).ok().map(|f| input_of(&name, f));
    Loaded { listed, rows, company, prices: Vec::new() }
}

/// What the model of a point needs.
pub struct ModelEnv<'a> {
    pub tables: &'a BTreeMap<i32, CutTable>,
    pub rules: &'a Rules,
    /// The rules with the equity weight 1 (a point with no clean proxy has no price).
    pub rules_no_price: &'a Rules,
    pub curves: Option<&'a crate::forwards::Dataset>,
}

/// The P50 of the model of one 10-K observation, or the reason of the refusal.
fn model_p50(env: &ModelEnv, c: &CompanyInput, cut: i32, filed: &str, years: &[super::auto::YearData], price: Option<f64>) -> Result<f64, String> {
    let Some(tab) = env.tables.get(&cut) else { return Err("no table for the cut".into()) };
    let rules = if price.is_some() { env.rules } else { env.rules_no_price };
    let p = RetParams { table: &tab.table, fade: &tab.fade, rules, curves: env.curves, index: None, lag: 0, paths: VALUE_PATHS, seed: SEED };
    super::auto_returns::model_dist_why(&c.ticker, years, filed, price.unwrap_or(1.0), &[], &p).map(|d| d.p50)
}

/// The class of a model result for the universe rule (the counts need to know that a model exists; the value is not kept).
fn classify_p50(r: Result<f64, String>) -> ModelResult {
    match r {
        Err(why) => ModelResult::Refused(why),
        Ok(p50) if p50.is_finite() && p50 > 0.0 => ModelResult::Value,
        Ok(_) => ModelResult::NotPositive,
    }
}

fn run_model(env: &ModelEnv, c: &CompanyInput, cut: i32, filed: &str, years: &[super::auto::YearData], price: Option<f64>) -> ModelResult {
    classify_p50(model_p50(env, c, cut, filed, years, price))
}

/// What the run keeps of a CIK: the listing, the float rows and the index of its company in the list of inputs.
pub struct Meta {
    pub listed: bool,
    pub rows: Vec<FloatRow>,
    pub company: Option<usize>,
    /// The closes of a survivor (the control row only).
    pub prices: Vec<(i64, f64)>,
}

/// The signal of a point that stays: P50 over the proxy price (public at f), and the three rival ratios on the same price.
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub ratio: f64,
    /// Free cash flow yield, earnings yield, book to price on the proxy price at t0.
    pub rivals: [Option<f64>; 3],
}

/// The universe rule for one point (`None`: the point stays).
pub fn outcome(p: &Point, m: Option<&Meta>, inputs: &[CompanyInput], env: &ModelEnv) -> (Option<Left>, Option<String>) {
    let (left, why, _) = outcome_full(p, m, inputs, env, &p.f);
    (left, why)
}

/// The universe rule, and for a point that stays its signal. `cut_f` is the date up to which the proxy rows are read (the decision date f;
/// part P runs it with another date to show that the check can fail).
pub fn outcome_full(p: &Point, m: Option<&Meta>, inputs: &[CompanyInput], env: &ModelEnv, cut_f: &str) -> (Option<Left>, Option<String>, Option<Signal>) {
    let Some(m) = m else { return (Some(Left::NotListed), None, None) };
    let why = std::cell::RefCell::new(None::<String>);
    let p50 = std::cell::Cell::new(None::<f64>);
    let c = m.company.map(|i| &inputs[i]);
    let facts = match c {
        None => Facts::Missing,
        Some(c) if c.no_gaap => Facts::NoGaap,
        Some(_) => Facts::Present,
    };
    let cut = p.f.get(..4).and_then(|y| y.parse::<i32>().ok()).unwrap_or(0) - 1;
    let obs = c.and_then(|c| c.obs.iter().find(|o| o.cut == cut && o.filed == p.f));
    let proxy = proxy_at(&m.rows, &p.t0, cut_f);
    let price = match proxy {
        ProxyState::Clean(x) => Some(x),
        _ => None,
    };
    let left = decide(m.listed, facts, obs.map(|o| o.template.as_str()), || {
        let r = match (c, obs) {
            (Some(c), Some(o)) => {
                let v = model_p50(env, c, cut, &o.filed, &o.years, price);
                if let Ok(x) = &v {
                    p50.set(Some(*x));
                }
                classify_p50(v)
            }
            _ => ModelResult::Refused("no 10-K observation".into()),
        };
        if let ModelResult::Refused(w) = &r {
            *why.borrow_mut() = Some(w.clone());
        }
        r
    }, &proxy);
    let signal = match (left, price, p50.get(), obs) {
        (None, Some(price), Some(p50), Some(o)) => {
            let r = o.years.last().map(|y| ratios(y, price, env.rules.shares_latest)).unwrap_or_default();
            Some(Signal { ratio: p50 / price, rivals: [r.fcf_yield, r.earnings_yield, r.book_to_price] })
        }
        _ => None,
    };
    let why = if left == Some(Left::ModelRefused) { why.into_inner() } else { None };
    (left, why, signal)
}

/// The check of an equity-weight refusal: the same model with the price one third higher. A count only; it decides nothing.
pub fn cured_by_price(p: &Point, m: Option<&Meta>, inputs: &[CompanyInput], env: &ModelEnv) -> bool {
    let Some(m) = m else { return false };
    let Some(c) = m.company.map(|i| &inputs[i]) else { return false };
    let cut = p.f.get(..4).and_then(|y| y.parse::<i32>().ok()).unwrap_or(0) - 1;
    let Some(o) = c.obs.iter().find(|o| o.cut == cut && o.filed == p.f) else { return false };
    let ProxyState::Clean(price) = proxy_at(&m.rows, &p.t0, &p.f) else { return false };
    matches!(run_model(env, c, cut, &o.filed, &o.years, Some(price * PRICE_UP)), ModelResult::Value | ModelResult::NotPositive)
}

/// The inputs of the equity-weight fixed point of a refused point (the model equity is not positive), with the template and the proxy
/// price at t0 (an input of the fixed point). No value of the model and no later price is read. `None`: the point is not such a refusal.
pub fn refused_diag(p: &Point, m: Option<&Meta>, inputs: &[CompanyInput], env: &ModelEnv) -> Option<(String, f64, super::auto::EwDiag)> {
    let c = m?.company.map(|i| &inputs[i])?;
    let cut = p.f.get(..4).and_then(|y| y.parse::<i32>().ok()).unwrap_or(0) - 1;
    let o = c.obs.iter().find(|o| o.cut == cut && o.filed == p.f)?;
    let ProxyState::Clean(price) = proxy_at(&m?.rows, &p.t0, &p.f) else { return None };
    let tab = env.tables.get(&cut)?;
    let rp = RetParams { table: &tab.table, fade: &tab.fade, rules: env.rules, curves: env.curves, index: None, lag: 0, paths: VALUE_PATHS, seed: SEED };
    let d = super::auto_returns::ew_diag_of(&c.ticker, &o.years, &o.filed, price, &rp)?;
    Some((o.template.clone(), price, d))
}

/// One row of the sample of refused points.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusedRow {
    pub cik: u64,
    pub start_year: i32,
    pub f: String,
    pub t0: String,
    pub template: String,
    /// The proxy price at t0 (US$ per share).
    pub proxy_price: f64,
    pub diag: super::auto::EwDiag,
}

/// The first `n` equity-weight refusals of each of the `years` by CIK (the points are sorted by start year and CIK). `diag` gives the row
/// for a point, `None` for a point that is not such a refusal (a point that gets a value gives no row).
pub fn refused_sample(points: &[Point], years: &[i32], n: usize, diag: impl Fn(&Point) -> Option<(String, f64, super::auto::EwDiag)>) -> Vec<RefusedRow> {
    let mut out = Vec::new();
    for y in years {
        let mut k = 0;
        let mut pts: Vec<&Point> = points.iter().filter(|p| p.start_year == *y).collect();
        pts.sort_by_key(|p| p.cik);
        for p in pts {
            if k >= n {
                break;
            }
            // only a point that the universe rule counts as an equity-weight refusal: the standard template (rule b comes before rule c)
            if let Some((template, proxy_price, diag)) = diag(p).filter(|d| class_of(&d.0) == "standard") {
                out.push(RefusedRow { cik: p.cik, start_year: p.start_year, f: p.f.clone(), t0: p.t0.clone(), template, proxy_price, diag });
                k += 1;
            }
        }
    }
    out
}

/// The section of the sample. Refused points only; no price after f, no later move, no close, no model value (none is computed).
pub fn render_refused_sample(rows: &[RefusedRow]) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "\n## Sample of equity-weight refusals (inputs of the fixed point)");
    let _ = writeln!(o, "Refused points only. Amounts in US$ million, shares in million, prices in US$ at t0 (the float date of the 10-K of f). Net claims = debt + leases - cash and investments (the claims that the model subtracts). Margin = the free cash flow margin of the model (free cash flow before stock compensation and before interest, over revenue): start and target. Model EV = model equity + net claims. The start is the weight 1; the end is the end point of the iteration, where the model equity is not positive. The page has no market data after f and no model value.\n");
    let _ = writeln!(o, "| CIK | start year | f | t0 | template | revenue | margin start | margin target | debt | cash | net claims | shares | proxy price at t0 | market equity at t0 (proxy) | model EV at start | model equity at start | model EV at end | model equity at end | steps |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let m = |x: f64| format!("{:.1}", x / 1e6);
    for r in rows {
        let d = &r.diag;
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} | {} | {:.3} | {:.3} | {} | {} | {} | {} | {:.2} | {} | {} | {} | {} | {} | {} |",
            r.cik,
            r.start_year,
            r.f,
            r.t0,
            r.template,
            m(d.base_revenue),
            d.margin_start,
            d.margin_target,
            m(d.debt),
            d.cash.map(m).unwrap_or_else(|| "-".into()),
            m(d.net_debt),
            m(d.shares),
            r.proxy_price,
            m(r.proxy_price * d.shares),
            d.equity_start.map(|e| m(e + d.net_debt)).unwrap_or_else(|| "-".into()),
            d.equity_start.map(m).unwrap_or_else(|| "-".into()),
            m(d.equity_end + d.net_debt),
            m(d.equity_end),
            d.steps
        );
    }
    o
}

/// The check of an equity-weight refusal: the same model, years, filing date and proxy price at f, with the table of `ref_cut`.
pub fn table_check(p: &Point, m: Option<&Meta>, inputs: &[CompanyInput], env: &ModelEnv, ref_cut: i32) -> Option<TableCheck> {
    let m = m?;
    let c = m.company.map(|i| &inputs[i])?;
    let cut = p.f.get(..4).and_then(|y| y.parse::<i32>().ok()).unwrap_or(0) - 1;
    let o = c.obs.iter().find(|o| o.cut == cut && o.filed == p.f)?;
    let price = match proxy_at(&m.rows, &p.t0, &p.f) {
        ProxyState::Clean(x) => Some(x),
        _ => None,
    };
    Some(table_check_with(ref_cut, |rc| run_model(env, c, rc, &o.filed, &o.years, price)))
}

/// The cut that most points of a start year use (cut = year of f - 1); ties go to the earlier cut. With the distribution.
pub fn reference_cut(points: &[Point], start_year: i32) -> Option<(i32, BTreeMap<i32, usize>)> {
    let mut dist: BTreeMap<i32, usize> = BTreeMap::new();
    for p in points.iter().filter(|p| p.start_year == start_year) {
        if let Some(y) = p.f.get(..4).and_then(|y| y.parse::<i32>().ok()) {
            *dist.entry(y - 1).or_insert(0) += 1;
        }
    }
    let best = dist.iter().fold(None::<(i32, usize)>, |b, (k, n)| match b { Some((_, bn)) if bn >= *n => b, _ => Some((*k, *n)) })?;
    Some((best.0, dist))
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

/// `fa dcf walkforward --version6 ...`: the counts (`--counts-only`), or the logged blind read of record (`--blind-read-of-record
/// --placebo-runs N`). Every other use is refused before any read.
pub fn run_v6(repo: &Path, args: &[String]) -> R<()> {
    let known = ["--cuts-file", "--cache", "--out", "--refused-sample", "--refused-years", "--placebo-runs"];
    let counts_only = args.iter().any(|a| a == "--counts-only");
    let of_record = args.iter().any(|a| a == "--blind-read-of-record");
    let mut i = 0;
    while i < args.len() {
        if ["--version6", "--counts-only", "--blind-read-of-record", "--seen-persistence"].contains(&args[i].as_str()) {
            i += 1;
            continue;
        }
        if !known.contains(&args[i].as_str()) {
            return Err(DcfError(format!("--version6: unknown option '{}'", args[i])));
        }
        i += 2;
    }
    if of_record && counts_only {
        return Err(DcfError("--blind-read-of-record and --counts-only exclude each other".into()));
    }
    if counts_only && opt(args, "--placebo-runs").is_some() {
        return Err(DcfError("--counts-only computes no placebo: --placebo-runs is refused with it".into()));
    }
    // The refused sample: checked before any read.
    let refused: Option<(usize, Vec<i32>)> = match opt(args, "--refused-sample") {
        None => None,
        Some(n) => {
            let n: usize = n.parse().map_err(|_| DcfError("--refused-sample needs a number".into()))?;
            let ys = opt(args, "--refused-years").ok_or_else(|| DcfError("--refused-sample needs --refused-years Y[,Y] (the start years that the page may print)".into()))?;
            let ys: Vec<i32> = ys.split(',').map(|y| y.trim().parse().map_err(|_| DcfError(format!("--refused-years: bad year '{y}'")))).collect::<R<_>>()?;
            Some((n, ys))
        }
    };
    if !counts_only && !of_record {
        return Err(DcfError(format!("--version6 needs --counts-only or --blind-read-of-record: {REFUSAL}")));
    }
    // N, the number of placebo runs: required for any V1 evaluation, with no default (amendment 2: N is fixed by the N run).
    let runs: Option<usize> = if of_record {
        let n = opt(args, "--placebo-runs").ok_or_else(|| DcfError(format!("--blind-read-of-record needs --placebo-runs N: the critical values of V1 come from N runs, and N has no default ({})", super::wf_v6::N_NOTE)))?;
        let n: usize = n.parse().map_err(|_| DcfError(format!("--placebo-runs needs a whole number, got '{n}'")))?;
        if n < 2 {
            return Err(DcfError("--placebo-runs needs N of 2 or more".into()));
        }
        if refused.is_some() || args.iter().any(|a| a == "--seen-persistence") {
            return Err(DcfError("--refused-sample and --seen-persistence are options of the counts path; they are refused in the blind read".into()));
        }
        Some(n)
    } else {
        None
    };
    let file = opt(args, "--cuts-file").ok_or_else(|| DcfError("--version6 needs --cuts-file FILE (the candidate list)".into()))?;
    let path = if Path::new(file).is_file() { PathBuf::from(file) } else { repo.join(file) };
    let text = std::fs::read_to_string(&path).map_err(|e| DcfError(format!("{}: {e}", path.display())))?;
    let rows = parse_candidates(&text)?;
    let points = first_f_per_cik(&rows);
    let seen_persistence = args.iter().any(|a| a == "--seen-persistence");
    if seen_persistence {
        super::wf_seen::check_seen_list(&points)?; // a blind start year is refused before any store read
    }
    // The blind read of record: the blind list only (version 6 never judges the seen years), logged before any store read; a second read
    // under the same version 6 design file is refused.
    let mut key = None;
    if of_record {
        let years: Vec<i32> = points.iter().map(|p| p.start_year).collect::<BTreeSet<_>>().into_iter().collect();
        if years.is_empty() || years.iter().any(|y| *y >= super::float_persist::SEEN_FROM) {
            return Err(DcfError(format!("--blind-read-of-record takes the blind start years only (before {}); the seen years are never judged under version 6", super::float_persist::SEEN_FROM)));
        }
        key = Some(super::walkforward::record_blind_read_for(repo, DESIGN_V6, &years)?);
    }
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let t_start = std::time::Instant::now();

    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = crate::market::splits::load_splits(&cache).map_err(DcfError)?;
    let curves = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let survivors = store_cik_map(&cache);
    // The table of the year before f: the 10-K of f is filed in the year Y, the table uses the facts filed by 31 December of Y - 1.
    let cuts: Vec<i32> = points.iter().filter_map(|p| p.f.get(..4)?.parse::<i32>().ok()).map(|y| y - 1).collect::<BTreeSet<_>>().into_iter().collect();
    let ciks: Vec<u64> = points.iter().map(|p| p.cik).collect::<BTreeSet<_>>().into_iter().collect();

    let loaded: Vec<(u64, Loaded)> = ciks.par_iter().map(|c| (*c, load(&registry, &cache, *c, &survivors, &cuts, &splits, LoadHow { poison: None, keep_prices: of_record, truncate_at: None }))).collect();
    let mut inputs: Vec<CompanyInput> = Vec::new();
    let mut meta: BTreeMap<u64, Meta> = BTreeMap::new();
    for (cik, l) in loaded {
        let company = l.company.map(|c| {
            inputs.push(c);
            inputs.len() - 1
        });
        meta.insert(cik, Meta { listed: l.listed, rows: l.rows, company, prices: l.prices });
    }
    let tables = tables_of(&inputs, &cuts);
    let rules = Rules::default();
    let rules_no_price = Rules { equity_weight_one: true, ..Rules::default() };
    let env = ModelEnv { tables: &tables, rules: &rules, rules_no_price: &rules_no_price, curves: curves.as_ref() };
    let reference = reference_cut(&points, 2012);
    let done: Vec<(i32, PointResult, Option<Signal>)> = points.par_iter().map(|p| {
        let (left, why, sig) = outcome_full(p, meta.get(&p.cik), &inputs, &env, &p.f);
        let is_ew = why.as_deref().is_some_and(is_ew_reason);
        let tc = match reference {
            Some((rc, _)) if is_ew && (2013..=2015).contains(&p.start_year) => table_check(p, meta.get(&p.cik), &inputs, &env, rc),
            _ => None,
        };
        let cured = is_ew && cured_by_price(p, meta.get(&p.cik), &inputs, &env);
        (p.start_year, PointResult { left, float: p.float_t0, why, cured_by_price: cured, table_check: tc }, sig)
    }).collect();
    // the counts path keeps no signal
    let (results, sigs): (Vec<(i32, PointResult)>, Vec<Option<Signal>>) = done.into_iter().map(|(y, r, s)| ((y, r), if of_record { s } else { None })).unzip();
    let years: BTreeSet<i32> = points.iter().map(|p| p.start_year).collect();
    let counts: Vec<CutCounts> = years.iter().map(|y| tally(*y, &results.iter().filter(|(s, _)| s == y).map(|(_, r)| r.clone()).collect::<Vec<_>>())).collect();

    let ref_line = match &reference {
        Some((rc, dist)) => format!("The check \"the 2012 table\": the cut of the points of start year 2012 (year of f minus 1) is {}. The 2012 table is the table of cut {rc}. The check runs for the start years 2013 to 2015 only.\n", dist.iter().map(|(k, n)| format!("cut {k}: {n} points")).collect::<Vec<_>>().join(", ")),
        None => "The check \"the 2012 table\" did not run: no point of start year 2012.\n".to_string(),
    };
    let mut head = format!(
        "{ref_line}Candidate list: `{file}`, {} rows, {} points after the first-f rule, {} CIKs, {} survivors in the store.\nStore commit: {}. Code commit: {}.\nRun time: {:.0} s.\n",
        rows.len(),
        points.len(),
        ciks.len(),
        ciks.iter().filter(|c| survivors.contains_key(c)).count(),
        git(&cache, &["rev-parse", "HEAD"]).unwrap_or_else(|| "not a git repository".into()),
        git(repo, &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into()),
        t_start.elapsed().as_secs_f64()
    );
    let page = if let (Some(runs), Some(key)) = (runs, key) {
        head = head.replace("Run time:", "Run time to the counts:");
        let ctx = super::wf_v6::Ctx {
            repo,
            cache: &cache,
            args_text: format!("fa dcf walkforward {}", args.iter().map(|a| if a.contains('/') { Path::new(a).file_name().map_or(a.clone(), |n| n.to_string_lossy().to_string()) } else { a.clone() }).collect::<Vec<_>>().join(" ")),
            runs,
            key,
            registry: &registry,
            splits: &splits,
            survivors: &survivors,
            cuts: &cuts,
            points: &points,
            results: &results,
            sigs: &sigs,
            meta: &meta,
            inputs: &inputs,
            tables: &tables,
            env: &env,
            counts: &counts,
            head: &head,
            list_committed: super::wf_v6::list_is_committed(&path),
        };
        super::wf_v6::finish(&ctx)?
    } else {
        let mut page = render_counts(&counts, &head);
        if super::wf_seen::is_seen(&counts) {
            let pers = if seen_persistence { Some(super::wf_seen::persistence(&points, &results, |c| meta.get(&c).map(|m| &m.rows[..]))?) } else { None };
            page.push_str(&super::wf_seen::render_section(&counts, pers.as_ref()));
        }
        if let Some((n, ys)) = &refused {
            let sample = refused_sample(&points, ys, *n, |p| refused_diag(p, meta.get(&p.cik), &inputs, &env));
            page.push_str(&render_refused_sample(&sample));
        }
        page
    };
    print!("{page}");
    if let Some(out) = opt(args, "--out") {
        std::fs::write(out, &page).map_err(|e| DcfError(format!("{out}: {e}")))?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::dcf::float_proxy::Proxy;
    use std::io::Write as _;

    pub(crate) fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    pub(crate) fn gz(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(text.as_bytes()).unwrap();
        std::fs::write(path, e.finish().unwrap()).unwrap();
    }

    pub(crate) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fa-wf-float-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_candidate_list_skips_comments_and_keeps_the_first_f_of_a_cik_in_a_year() {
        let text = "# comment\n# more\nstart_year,cik,f,t0,t1,t1_rule,float_t0\n\
            2011,5,2011-03-01,2010-06-30,2011-06-30,next_float,100\n\
            2011,5,2010-12-15,2010-06-30,2011-06-30,next_float,200\n\
            2011,5,2011-09-01,2010-12-31,2011-12-31,next_float,300\n\
            2012,5,2012-03-01,2011-06-30,2012-06-30,next_float,400\n\
            2011,3,2011-02-01,2010-06-30,2011-06-30,t0_plus_1y,50\n";
        let rows = parse_candidates(text).unwrap();
        assert_eq!(rows.len(), 5);
        let p = first_f_per_cik(&rows);
        // the two CIKs of 2011 and the CIK of 2012; CIK 5 in 2011 keeps the first f (2010-12-15, float 200)
        assert_eq!(p.iter().map(|x| (x.start_year, x.cik, x.f.as_str(), x.float_t0)).collect::<Vec<_>>(), [(2011, 3, "2011-02-01", 50.0), (2011, 5, "2010-12-15", 200.0), (2012, 5, "2012-03-01", 400.0)]);
        assert!(parse_candidates("2011,5,x\n").is_err());
        assert!(parse_candidates("start_year,cik,f,t0,t1,t1_rule,float_t0\n2011,5,2011-03-01\n").is_err());
    }

    #[test]
    fn the_two_upper_thirds_drop_the_first_third_by_integer_division() {
        let nine: Vec<(f64, usize)> = (1..=9).map(|i| (i as f64, i)).rev().collect();
        let kept = upper_two_thirds(&nine);
        assert_eq!(kept.iter().map(|x| x.0).collect::<Vec<_>>(), [4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        let ten: Vec<(f64, usize)> = (1..=10).map(|i| (i as f64, i)).collect();
        assert_eq!(upper_two_thirds(&ten).len(), 7);
        assert_eq!(upper_two_thirds(&ten)[0].0, 4.0);
        assert_eq!((upper_two_thirds_count(9), upper_two_thirds_count(10), upper_two_thirds_count(11), upper_two_thirds_count(0)), (6, 7, 8, 0));
    }

    #[test]
    fn the_floor_line_reads_each_cut() {
        // 4 blind cuts 2012 to 2015, the floor 1,282 for EACH: one cut at 1,281 and the table does not decide
        let f = floor_line(&[(2012, 1411), (2013, 1433), (2014, 1281), (2015, 1500)]);
        assert_eq!(f.at_or_above, [true, true, false, true]);
        assert!(!f.decides);
        // the mean of the cuts (1,406) is above the floor; a cut at exactly 1,282 is at the floor
        assert!(floor_line(&[(2012, 1282), (2013, 1282), (2014, 1282), (2015, 1282)]).decides);
        assert!(!floor_line(&[(2012, 1282), (2013, 1282), (2014, 1282), (2015, 1281)]).decides);
        // a blind cut that is missing does not decide; cut 2011 (463 names) is printed under the floor and is not a cut of the table
        assert!(!floor_line(&[(2012, 2000), (2013, 2000), (2014, 2000)]).decides);
        let with_2011 = floor_line(&[(2011, 463), (2012, 1411), (2013, 1433), (2014, 1337), (2015, 1282)]);
        assert_eq!(with_2011.at_or_above, [false, true, true, true, true]);
        assert!(with_2011.decides, "cut 2011 is not a cut of the table (amendment 1)");
        // the page
        let counts = |u: &[usize]| u.iter().enumerate().map(|(i, n)| CutCounts { year: 2011 + i as i32, candidates: *n, left: BTreeMap::new(), with_model: *n, with_proxy: *n, upper: *n, refusals: BTreeMap::new(), ew_by_third: [0; 3], ew_cured: 0, tab_run: false, tab: [0; 3] }).collect::<Vec<_>>();
        let page = render_counts(&counts(&[463, 1411, 1433, 1281, 1500]), "");
        assert!(page.contains(UNDER_FLOOR), "{page}");
        assert!(page.contains("| size floor (1282 names in each cut) | under the floor | at or above the floor | at or above the floor | under the floor | at or above the floor |"), "{page}");
        let page = render_counts(&counts(&[463, 1411, 1433, 1337, 1282]), "");
        assert!(!page.contains(UNDER_FLOOR), "{page}");
        assert!(page.contains("Floor line: each of the 4 blind cuts"), "{page}");
    }

    #[test]
    fn the_universe_rule_on_a_tiny_fixture() {
        let proxy = ProxyState::Clean(10.0);
        let value = || ModelResult::Value;
        let never = || -> ModelResult { panic!("the model must not run for this point") };
        // a listed standard company stays
        assert_eq!(decide(true, Facts::Present, Some("standard"), value, &proxy), None);
        // a fund and a bank leave by the class rule, and the model does not run
        assert_eq!(decide(true, Facts::Present, Some("fund"), never, &proxy), Some(Left::Class("fund")));
        assert_eq!(decide(true, Facts::Present, Some("bank"), never, &proxy), Some(Left::Class("bank")));
        assert_eq!(decide(true, Facts::Present, Some("insurer"), never, &proxy), Some(Left::Class("insurer")));
        assert_eq!(decide(true, Facts::Present, Some("utility"), never, &proxy), Some(Left::Class("utility")));
        assert_eq!(decide(true, Facts::Present, Some("reit"), never, &proxy), Some(Left::Class("real estate")));
        // not listed: before everything else
        assert_eq!(decide(false, Facts::Missing, None, never, &proxy), Some(Left::NotListed));
        assert_eq!(decide(true, Facts::Missing, None, never, &proxy), Some(Left::NoFacts));
        assert_eq!(decide(true, Facts::NoGaap, None, never, &proxy), Some(Left::NoGaap));
        assert_eq!(decide(true, Facts::Present, None, never, &proxy), Some(Left::NoObservation));
        // the model, then the proxy
        assert_eq!(decide(true, Facts::Present, Some("standard"), || ModelResult::Refused("x".into()), &proxy), Some(Left::ModelRefused));
        assert_eq!(decide(true, Facts::Present, Some("standard"), || ModelResult::NotPositive, &proxy), Some(Left::ModelNotPositive));
        assert_eq!(decide(true, Facts::Present, Some("standard"), value, &ProxyState::NoCount), Some(Left::NoCount));
        assert_eq!(decide(true, Facts::Present, Some("standard"), value, &ProxyState::Scale), Some(Left::ScaleFlag));
        assert_eq!(decide(true, Facts::Present, Some("standard"), value, &ProxyState::Jump), Some(Left::PriceJump));
        // the counts of a cut of 8 points: a fund, a bank, a company with no listing, a model refusal, a missing proxy, three that stay
        let r = |left: Option<Left>, float: f64| PointResult { left, float, why: None, cured_by_price: false, table_check: None };
        let results = [r(Some(Left::Class("fund")), 1.0), r(Some(Left::Class("bank")), 2.0), r(Some(Left::NotListed), 3.0), r(Some(Left::ModelRefused), 4.0), r(Some(Left::NoCount), 5.0), r(None, 6.0), r(None, 7.0), r(None, 8.0)];
        let c = tally(2012, &results);
        assert_eq!((c.candidates, c.with_model, c.with_proxy, c.upper), (8, 4, 3, 2));
        assert_eq!(c.left[&Left::Class("fund")], 1);
        assert_eq!(c.left[&Left::NoCount], 1);
        assert!(!c.left.contains_key(&Left::PriceJump));
        let page = render_counts(&[c], "");
        assert!(page.contains("| left: (b) class fund | 1 |") && page.contains("| left: (b) class bank | 1 |") && page.contains("| left: (a) no listing sign | 1 |"), "{page}");
        assert!(page.contains("| with a model (rules a to c) | 4 |") && page.contains("| with a proxy (all four rules) | 3 |") && page.contains("| in the two upper float thirds | 2 |"), "{page}");
    }

    pub(crate) fn row(end: &str, filed: &str, price: Option<f64>, flags: &[&'static str]) -> FloatRow {
        let proxy = price.map(|p| Proxy { shares: 1e6, date: end.into(), raw: p, price: p, flags: flags.to_vec() });
        FloatRow { ticker: "T".into(), end: end.into(), filed: filed.into(), form: "10-K".into(), float: 1e8, float_flags: vec![], proxy: [proxy, None, None] }
    }

    #[test]
    fn the_proxy_is_the_row_of_t0_filed_by_f() {
        // rows filed on f - 1, f and f + 1: the row of t0 is used when it was filed on or before f; a row filed on f + 1 never
        let rows = [row("2009-06-30", "2010-02-14", Some(5.0), &[]), row("2010-06-30", "2011-02-15", Some(10.0), &[]), row("2011-06-30", "2011-02-16", Some(99.0), &[])];
        assert_eq!(proxy_at(&rows, "2010-06-30", "2011-02-15"), ProxyState::Clean(10.0));
        assert_eq!(proxy_at(&rows, "2010-06-30", "2011-02-16"), ProxyState::Clean(10.0));
        assert_eq!(proxy_at(&rows, "2010-06-30", "2011-02-14"), ProxyState::NoCount);
        assert_eq!(proxy_at(&rows, "2012-06-30", "2012-03-01"), ProxyState::NoCount);
        // a flag reaches the reason. The flags are set again from the rows filed by f (A-205 amendment, 2026-12-03), so a hand-set
        // flag is not kept: each case makes its flag from values. price_jump alone: the earlier neighbour is 50 times lower.
        let r = [row("2009-06-30", "2010-02-15", Some(0.2), &[]), row("2010-06-30", "2011-02-15", Some(10.0), &[])];
        assert_eq!(proxy_at(&r, "2010-06-30", "2011-02-15"), ProxyState::Jump);
        // another scale flag (price_range: a raw price above 25,000)
        let r = [row("2010-06-30", "2011-02-15", Some(30_000.0), &[])];
        assert_eq!(proxy_at(&r, "2010-06-30", "2011-02-15"), ProxyState::Scale);
        // a hand-set flag is dropped: the flags come from the rows
        let r = [row("2010-06-30", "2011-02-15", Some(10.0), &["price_jump"])];
        assert_eq!(proxy_at(&r, "2010-06-30", "2011-02-15"), ProxyState::Clean(10.0));
        let r = [row("2010-06-30", "2011-02-15", None, &[])];
        assert_eq!(proxy_at(&r, "2010-06-30", "2011-02-15"), ProxyState::NoCount);
        // the second count rescues a flagged first count (price_range on the first)
        let mut r = row("2010-06-30", "2011-02-15", Some(30_000.0), &[]);
        r.proxy[1] = Some(Proxy { shares: 2e6, date: "2010-06-30".into(), raw: 50.0, price: 50.0, flags: vec![] });
        assert_eq!(proxy_at(&[r], "2010-06-30", "2011-02-15"), ProxyState::Clean(50.0));
    }

    #[test]
    fn the_listing_sign_reads_the_filing_list_and_its_pages() {
        let store = temp("listing");
        let subs = |recent_forms: &str, exchanges: &str, files: &str| format!(r#"{{"exchanges":[{exchanges}],"filings":{{"recent":{{"form":[{recent_forms}],"filingDate":["2012-01-01","2012-02-01"],"items":["",""]}},"files":[{files}]}}}}"#);
        // 5: a Form 8-A12B in the recent list; 6: nothing; 7: an exchange now; 8: a Form 25 on an older page
        gz(&subs_path(&store, 5), &subs(r#""10-K","8-A12B""#, "", ""));
        gz(&subs_path(&store, 6), &subs(r#""10-K","10-Q""#, "", ""));
        gz(&subs_path(&store, 7), &subs(r#""10-K","10-Q""#, r#""Nasdaq""#, ""));
        gz(&subs_path(&store, 8), &subs(r#""10-K","10-Q""#, "", r#"{"name":"CIK0000000008-submissions-001.json","filingFrom":"2009-01-01","filingTo":"2011-01-01"}"#));
        gz(&page_path(&store, 8, 1), r#"{"form":["8-K","25"],"filingDate":["2010-01-01","2010-03-01"],"items":["2.01",""]}"#);
        let sign = |c: u64| has_listing_sign(&read_filings(&store, c).unwrap());
        assert!(sign(5));
        assert!(!sign(6));
        assert!(sign(7));
        assert!(sign(8));
        assert!(read_filings(&store, 9).is_none());
        let _ = std::fs::remove_dir_all(&store);
    }

    fn revenue_facts() -> String {
        let items = [(2015, 100.0, "2016-02-20"), (2016, 110.0, "2017-02-20"), (2017, 120.0, "2018-02-20"), (2018, 130.0, "2019-02-20"), (2019, 140.0, "2020-02-20")];
        let list: Vec<String> = items.iter().map(|(y, v, filed)| format!(r#"{{"start":"{y}-01-01","end":"{y}-12-31","val":{v},"form":"10-K","filed":"{filed}","accn":"a-{y}"}}"#)).collect();
        format!(r#"{{"cik":1,"entityName":"X","facts":{{"us-gaap":{{"Revenues":{{"units":{{"USD":[{}]}}}}}}}}}}"#, list.join(","))
    }

    #[test]
    fn a_ticker_company_loads_as_before_and_a_cik_file_loads_the_same() {
        let store = temp("load");
        gz(&store.join("X").join("company_facts.json.gz"), &revenue_facts());
        gz(&facts_path(&store, 1), &revenue_facts());
        let reg = Registry::embedded().unwrap();
        let cuts = [2017, 2018];
        let old = crate::dcf::walkforward::load_company(&reg, &store, "X", &cuts, &[], None).unwrap();
        // the recorded behaviour of the frozen loader: the first annual filing, no us-gaap flag, the 10-K filings of the year after each cut
        assert_eq!(old.first_filing.as_deref(), Some("2016-02-20"));
        assert!(!old.no_gaap);
        assert_eq!(old.obs.iter().map(|o| (o.cut, o.filed.as_str())).collect::<Vec<_>>(), [(2017, "2018-02-20"), (2018, "2019-02-20")]);
        assert_eq!(old.panels.keys().copied().collect::<Vec<_>>(), [2017, 2018]);
        // the same facts from a file with no ticker give the same company under the same name
        let by_file = crate::dcf::walkforward::load_company_file(&reg, &store, "X", &facts_path(&store, 1), &cuts, &[], None).unwrap();
        assert_eq!(format!("{old:?}"), format!("{by_file:?}"));
        // the loader of the version 6 path: a company that left is named by its CIK
        let m: BTreeMap<u64, PathBuf> = BTreeMap::new();
        gz(&subs_path(&store, 1), r#"{"exchanges":[],"filings":{"recent":{"form":["25"],"filingDate":["2020-01-01"],"items":[""]},"files":[]}}"#);
        let l = load(&reg, &store, 1, &m, &cuts, &[], LoadHow::default());
        assert!(l.listed);
        assert_eq!(l.company.unwrap().ticker, "CIK0000000001");
        let _ = std::fs::remove_dir_all(&store);
    }

    /// The words that the page must not hold: a price move, the statistics of the signal.
    fn diag_fixture(equity_end: f64) -> crate::dcf::auto::EwDiag {
        crate::dcf::auto::EwDiag { base_revenue: 2.0e9, margin_start: -0.05, margin_target: 0.08, debt: 1.5e9, net_debt: 1.2e9, cash: Some(3.0e8), shares: 1.0e8, equity_start: Some(-1.0e8), equity_end, steps: 7 }
    }

    fn pt(y: i32, cik: u64) -> Point {
        Point { start_year: y, cik, f: format!("{y}-03-01"), t0: format!("{}-06-30", y - 1), t1: "x".into(), t1_rule: "next_float".into(), float_t0: 1.0 }
    }

    /// A fixed answer: the first 2 refusals by numeric CIK of each year; a point with a value (None) gives no row.
    #[test]
    fn the_refused_sample_takes_the_first_refusals_by_cik_and_no_point_with_a_value() {
        // CIK 9 and 10: by number 9 < 10 (by text "10" < "9"); CIK 5 gets a value; CIK 20 is a third refusal
        let pts = vec![pt(2015, 10), pt(2015, 9), pt(2015, 5), pt(2015, 20), pt(2016, 1)];
        let refused = |p: &Point| if p.cik == 5 || p.start_year == 2016 { None } else { Some(("standard".to_string(), 12.5, diag_fixture(-4.0e8))) };
        let rows = refused_sample(&pts, &[2015], 2, refused);
        assert_eq!(rows.iter().map(|r| (r.cik, r.start_year)).collect::<Vec<_>>(), [(9, 2015), (10, 2015)]);
        let page = render_refused_sample(&rows);
        assert!(!page.contains("| 5 | 2015"), "{page}");
        assert!(!page.contains("| 2016 |"), "{page}");
        // the row of CIK 9: revenue 2000.0, debt 1500.0, cash 300.0, net claims 1200.0, shares 100.0, market equity 12.5 * 100 = 1250.0,
        // EV at start = -100 + 1200 = 1100.0, EV at end = -400 + 1200 = 800.0
        assert!(page.contains("| 9 | 2015 | 2015-03-01 | 2014-06-30 | standard | 2000.0 | -0.050 | 0.080 | 1500.0 | 300.0 | 1200.0 | 100.0 | 12.50 | 1250.0 | 1100.0 | -100.0 | 800.0 | -400.0 | 7 |"), "{page}");
        assert!(refused_sample(&pts, &[2016], 2, |_| None).is_empty());
        // a point of another template leaves at rule (b), before the model: no row
        assert!(refused_sample(&pts, &[2015], 2, |_| Some(("insurer".to_string(), 1.0, diag_fixture(-1.0)))).is_empty());
    }

    #[test]
    fn the_refused_sample_page_has_no_price_after_f_return_close_or_p50_column() {
        let rows = refused_sample(&[pt(2015, 1)], &[2015], 1, |_| Some(("standard".to_string(), 3.0, diag_fixture(-1.0))));
        let page = render_refused_sample(&rows).to_lowercase();
        for w in ["return", "close", "p50", "price after f", "p10", "p90", "rank"] {
            assert!(!page.contains(w), "the sample has '{w}':\n{page}");
        }
    }

    #[test]
    fn the_refused_sample_option_needs_the_years() {
        let dir = temp("rs");
        let e = run_v6(&dir, &a(&["--version6", "--counts-only", "--refused-sample", "3", "--cache", "/nonexistent", "--cuts-file", "/nonexistent/x.csv"])).unwrap_err().to_string();
        assert!(e.contains("--refused-sample needs --refused-years"), "{e}");
    }

    const FORBIDDEN: [&str; 10] = ["return", "V1", "V2", "V3", "placebo", "Spearman", "poison", "TOTAL", "| B ", "rank correlation"];

    #[test]
    fn the_version_6_path_is_refused_without_counts_only_before_any_read() {
        let repo = Path::new("/nonexistent");
        let args = a(&["--version6", "--cache", "/nonexistent", "--cuts-file", "/nonexistent/x.csv"]);
        let e = run_v6(repo, &args).unwrap_err().to_string();
        assert!(e.contains(REFUSAL), "{e}");
        assert_eq!(crate::dcf::walkforward::command(repo, &args), 2);
        // the blind read needs N: no default
        let e = run_v6(repo, &a(&["--version6", "--blind-read-of-record", "--cache", "/nonexistent", "--cuts-file", "/nonexistent/x.csv"])).unwrap_err().to_string();
        assert!(e.contains("--placebo-runs N") && e.contains("no default"), "{e}");
        let e = run_v6(repo, &a(&["--version6", "--counts-only", "--blind-read-of-record"])).unwrap_err().to_string();
        assert!(e.contains("exclude each other"), "{e}");
        let e = run_v6(repo, &a(&["--version6", "--counts-only", "--cuts", "2011"])).unwrap_err().to_string();
        assert!(e.contains("unknown option"), "{e}");
        // the candidate list is needed, and it is read before the store (a missing file fails first)
        let e = run_v6(repo, &a(&["--version6", "--counts-only", "--cache", "/nonexistent"])).unwrap_err().to_string();
        assert!(e.contains("--cuts-file"), "{e}");
    }

    #[test]
    fn counts_only_on_a_tiny_store_prints_counts_and_computes_no_statistic() {
        let dir = temp("run");
        std::fs::create_dir_all(dir.join("_corporate")).unwrap();
        std::fs::write(dir.join("_corporate").join("splits.csv"), "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check,source,status,ex_date_estimated\n").unwrap();
        // CIK 1: facts and a listing sign; CIK 2: facts and no listing sign; CIK 3: not in the store
        gz(&facts_path(&dir, 1), &revenue_facts());
        gz(&subs_path(&dir, 1), r#"{"exchanges":[],"filings":{"recent":{"form":["8-A12B"],"filingDate":["2010-01-01"],"items":[""]},"files":[]}}"#);
        gz(&facts_path(&dir, 2), &revenue_facts());
        gz(&subs_path(&dir, 2), r#"{"exchanges":[],"filings":{"recent":{"form":["10-K"],"filingDate":["2010-01-01"],"items":[""]},"files":[]}}"#);
        let list = dir.join("cuts.csv");
        std::fs::write(
            &list,
            "# test\nstart_year,cik,f,t0,t1,t1_rule,float_t0\n2018,1,2019-02-20,2018-06-30,2019-06-30,next_float,100\n2018,2,2019-02-20,2018-06-30,2019-06-30,next_float,200\n2018,3,2019-02-20,2018-06-30,2019-06-30,next_float,300\n2018,1,2019-05-01,2018-06-30,2019-06-30,next_float,100\n",
        )
        .unwrap();
        let out = dir.join("page.md");
        let before = crate::dcf::walkforward::EVAL_CALLS.with(|c| c.get());
        let args = a(&["--version6", "--counts-only", "--cache", &dir.to_string_lossy(), "--cuts-file", &list.to_string_lossy(), "--out", &out.to_string_lossy()]);
        assert_eq!(crate::dcf::walkforward::command(&dir, &args), 0);
        assert_eq!(crate::dcf::walkforward::EVAL_CALLS.with(|c| c.get()), before, "the counts path called evaluate");
        let page = std::fs::read_to_string(&out).unwrap();
        assert!(page.contains("4 rows, 3 points after the first-f rule, 3 CIKs"), "{page}");
        assert!(page.contains("| candidates (one point for each CIK) | 3 |"), "{page}");
        // CIK 2 has no listing sign and CIK 3 has no filing list: two points leave by (a)
        assert!(page.contains("| left: (a) no listing sign | 2 |"), "{page}");
        // CIK 1 has the sign and the facts; it reaches a later rule (the revenue fixture is not a full company)
        assert!(page.contains("| left: no facts file in the store | 0 |"), "{page}");
        // the fixture list has the start year 2018: a seen page, with no size floor line
        assert!(page.contains(super::super::wf_seen::SEEN_FLOOR_LINE), "{page}");
        for w in FORBIDDEN {
            assert!(!page.contains(w), "the page has '{w}':\n{page}");
        }
        // a fixed run gives the same bytes except the run time line
        let out2 = dir.join("page2.md");
        let args2 = a(&["--version6", "--counts-only", "--cache", &dir.to_string_lossy(), "--cuts-file", &list.to_string_lossy(), "--out", &out2.to_string_lossy()]);
        assert_eq!(crate::dcf::walkforward::command(&dir, &args2), 0);
        let strip = |t: String| t.lines().filter(|l| !l.starts_with("Run time")).collect::<Vec<_>>().join("\n");
        assert_eq!(strip(page), strip(std::fs::read_to_string(&out2).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_page_of_the_counts_has_no_forbidden_word() {
        let counts: Vec<CutCounts> = (2011..=2015).map(|y| tally(y, &[PointResult { left: None, float: 1.0, why: None, cured_by_price: false, table_check: None }, PointResult { left: Some(Left::PriceJump), float: 2.0, why: None, cured_by_price: false, table_check: None }])).collect();
        let page = render_counts(&counts, "Run time: 1 s.\n");
        for w in FORBIDDEN {
            assert!(!page.contains(w), "the page has '{w}':\n{page}");
        }
        assert!(page.contains("Version 6") || page.contains("version 6"));
    }

    /// A-205 amendment (2026-12-03): the decision side reads no row filed after f. A poison row of the next float date, filed at f + 1,
    /// with a price 100 times higher, would make t0 a jump against both neighbours in the old form; here it changes nothing.
    #[test]
    fn the_decision_side_filter_reads_no_row_filed_after_f() {
        let mk = |end: &str, filed: &str, price: f64| {
            let p = float_proxy::Proxy { shares: 1e8, date: end.into(), raw: price, price, flags: vec![] };
            FloatRow { ticker: "T".into(), end: end.into(), filed: filed.into(), form: "10-K".into(), float: price * 1e8, float_flags: vec![], proxy: [Some(p), None, None] }
        };
        // t0 = 2013-06-30 at 50; the earlier row at 40; a later row (filed 2014-03-02, after f = 2014-03-01) at 5000
        let base = vec![mk("2012-06-30", "2013-03-01", 40.0), mk("2013-06-30", "2014-03-01", 50.0)];
        let mut with_poison = base.clone();
        with_poison.push(mk("2014-06-30", "2014-03-02", 5000.0));
        let a = proxy_at(&base, "2013-06-30", "2014-03-01");
        let b = proxy_at(&with_poison, "2013-06-30", "2014-03-01");
        assert_eq!(a, ProxyState::Clean(50.0));
        assert_eq!(a, b, "a row filed after f changed the decision side");
        // the earlier neighbour still flags a jump of more than 30 times
        let jump = vec![mk("2012-06-30", "2013-03-01", 1.0), mk("2013-06-30", "2014-03-01", 50.0)];
        assert_eq!(proxy_at(&jump, "2013-06-30", "2014-03-01"), ProxyState::Jump);
    }

    /// The model refusals are counted by reason (rule c), and only for the points that left at rule c.
    #[test]
    fn refusals_are_counted_by_reason() {
        let r = |left: Option<Left>, why: Option<&str>| PointResult { left, float: 1.0, why: why.map(str::to_string), cured_by_price: false, table_check: None };
        let c = tally(2013, &[r(Some(Left::ModelRefused), Some("short history")), r(Some(Left::ModelRefused), Some("short history")), r(Some(Left::ModelRefused), Some("missing")), r(None, None)]);
        assert_eq!(c.refusals.get("short history"), Some(&2));
        assert_eq!(c.refusals.get("missing"), Some(&1));
        assert_eq!(c.refusals.values().sum::<usize>(), 3);
        let page = render_counts(&[c], "");
        assert!(page.contains("of which: short history"), "{page}");
    }

    /// The equity-weight refusals are split by float third of the cut, with the count of the price check.
    #[test]
    fn equity_weight_refusals_by_float_third() {
        let r = |f: f64, why: Option<&str>, cured: bool| PointResult { left: why.map(|_| Left::ModelRefused), float: f, why: why.map(str::to_string), cured_by_price: cured, table_check: None };
        let ew = Some("no fixed point of the equity weight: the model equity is not positive");
        // floats 1..9: thirds {1,2,3} {4,5,6} {7,8,9}; refusals at floats 1, 2 and 8; one is cured by the price
        let v = vec![r(1.0, ew, true), r(2.0, ew, false), r(3.0, None, false), r(4.0, None, false), r(5.0, None, false), r(6.0, None, false), r(7.0, None, false), r(8.0, ew, false), r(9.0, Some("history too short"), false)];
        let c = tally(2013, &v);
        assert_eq!(c.ew_by_third, [2, 0, 1]);
        assert_eq!(c.ew_cured, 1);
    }
    /// Decision item 5: the page has the two rows of the causes, the sum of the two is the number of equity-weight refusals, and a cause with
    /// no point shows 0.
    #[test]
    fn the_counts_page_has_one_row_for_each_cause_of_the_equity_weight_refusal() {
        use crate::dcf::auto_returns::{EW_NOT_POSITIVE, EW_NO_CONVERGENCE};
        let r = |why: &str| PointResult { left: Some(Left::ModelRefused), float: 1.0, why: Some(why.to_string()), cured_by_price: false, table_check: None };
        let c = tally(2013, &[r(EW_NOT_POSITIVE), r(EW_NOT_POSITIVE), r(EW_NO_CONVERGENCE), r("history too short")]);
        assert_eq!(c.ew_by_third.iter().sum::<usize>(), 3);
        let page = render_counts(&[c], "");
        assert!(page.contains(&format!("of which: {EW_NOT_POSITIVE} | 2 |")), "{page}");
        assert!(page.contains(&format!("of which: {EW_NO_CONVERGENCE} | 1 |")), "{page}");
        // no point of the second cause: the row stays, with 0
        let none = tally(2013, &[r(EW_NOT_POSITIVE)]);
        assert!(render_counts(&[none], "").contains(&format!("of which: {EW_NO_CONVERGENCE} | 0 |")));
    }
    /// The check "the 2012 table": a point refused for the equity weight under its own table, valued under the other table.
    #[test]
    fn the_table_check_runs_the_point_with_the_reference_table() {
        let ew = "no fixed point of the equity weight: the model equity is not positive";
        // two tables: cut 2013 (own) refuses, cut 2011 (reference) values
        let run = |cut: i32| if cut == 2011 { ModelResult::Value } else { ModelResult::Refused(ew.into()) };
        assert_eq!(run(2013), ModelResult::Refused(ew.into()));
        assert_eq!(table_check_with(2011, run), TableCheck::Value);
        assert_eq!(table_check_with(2013, run), TableCheck::RefusedEw);
        assert_eq!(table_check_with(2012, |_| ModelResult::Refused("history too short".into())), TableCheck::Other);
        assert_eq!(table_check_with(2012, |_| ModelResult::NotPositive), TableCheck::Value);
        // the reference cut: the most used cut of start year 2012, ties to the earlier cut
        let pt = |sy: i32, f: &str| Point { start_year: sy, cik: 1, f: f.into(), t0: String::new(), t1: String::new(), t1_rule: String::new(), float_t0: 1.0 };
        let pts = [pt(2012, "2012-02-01"), pt(2012, "2012-03-01"), pt(2012, "2013-01-15"), pt(2013, "2014-02-01"), pt(2013, "2014-02-02")];
        let (c, d) = reference_cut(&pts, 2012).unwrap();
        assert_eq!(c, 2011);
        assert_eq!(d.into_iter().collect::<Vec<_>>(), [(2011, 2), (2012, 1)]);
        assert!(reference_cut(&pts, 2010).is_none());
        // the counts and the page: 2013 has 4 candidates, 2 equity-weight refusals; the check values one and refuses one again
        let r = |why: Option<&str>, tc: Option<TableCheck>| PointResult { left: why.map(|_| Left::ModelRefused), float: 1.0, why: why.map(str::to_string), cured_by_price: false, table_check: tc };
        let c13 = tally(2013, &[r(Some(ew), Some(TableCheck::Value)), r(Some(ew), Some(TableCheck::RefusedEw)), r(None, None), r(None, None)]);
        let c12 = tally(2012, &[r(Some(ew), None), r(None, None), r(None, None), r(None, None)]);
        assert_eq!((c13.tab_run, c13.tab), (true, [1, 1, 0]));
        assert!(!c12.tab_run);
        let page = render_counts(&[c12, c13], "");
        assert!(page.contains("| equity-weight refusals as a share of the candidates | 25.0 % (1 of 4) | 50.0 % (2 of 4) |"), "{page}");
        assert!(page.contains("refused for the equity weight again | - | 1 |"), "{page}");
        assert!(page.contains("give a value, or a value not above 0 | - | 1 |"), "{page}");
        for w in FORBIDDEN {
            assert!(!page.contains(w), "the page has '{w}':\n{page}");
        }
    }
    /// The company facts of one synthetic filer (revenue from a fixed generator; each 10-K for the year y is filed on 20 February of y + 1).
    /// `debt_ratio`: debt over revenue. `later`: facts filed after f = 2017-02-20 with values far from the others, `(revenue factor,
    /// debt factor)`: the 10-K of FY2017 (filed 2018-02-20) and a 10-K/A of FY2016 filed 2017-06-01.
    pub(crate) fn synthetic_facts(k: usize, debt_ratio: f64, later: Option<(f64, f64)>) -> String {
        let mut rev = 1.5e9 * (1.0 + 0.05 * k as f64);
        let mut state = 12345u64 + k as u64 * 7919;
        let mut next = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
        };
        let mut rows: Vec<(&str, &str, bool, i32, f64, &str, String, String)> = Vec::new();
        let mut emit = |y: i32, rev: f64, ocf: f64, debt: f64, form: &'static str, filed: String, accn: String| {
            let all = [
                ("Revenues", "USD", true, rev),
                ("NetCashProvidedByUsedInOperatingActivities", "USD", true, ocf),
                ("PaymentsToAcquirePropertyPlantAndEquipment", "USD", true, 0.04 * rev),
                ("ShareBasedCompensation", "USD", true, 0.01 * rev),
                ("IncomeTaxExpenseBenefit", "USD", true, 0.03 * rev),
                ("IncomeLossFromContinuingOperationsBeforeIncomeTaxesExtraordinaryItemsNoncontrollingInterest", "USD", true, 0.12 * rev),
                ("NetIncomeLoss", "USD", true, 0.09 * rev),
                ("DebtAndCapitalLeaseObligations", "USD", false, debt),
                ("CashAndCashEquivalentsAtCarryingValue", "USD", false, 0.1 * rev),
                ("StockholdersEquity", "USD", false, 0.5 * rev),
                ("CommonStockSharesOutstanding", "shares", false, 100e6),
                ("WeightedAverageNumberOfDilutedSharesOutstanding", "shares", true, 100e6),
            ];
            for (t, u, flow, v) in all {
                rows.push((t, u, flow, y, v, form, filed.clone(), accn.clone()));
            }
        };
        for y in 2008..=2017 {
            rev *= 1.0 + 0.06 + 0.2 * next();
            let ocf = (0.14 + 0.02 * next()) * rev;
            let filed = format!("{}-02-20", y + 1);
            if y <= 2016 {
                emit(y, rev, ocf, debt_ratio * rev, "10-K", filed, format!("a-{k}-{y}"));
            } else if let Some((rx, dx)) = later {
                emit(y, rev * rx, ocf * rx, debt_ratio * rev * dx, "10-K", filed, format!("a-{k}-{y}"));
            }
            if y == 2016 {
                if let Some((rx, dx)) = later {
                    emit(y, rev * rx, ocf * rx, debt_ratio * rev * dx, "10-K/A", "2017-06-01".into(), format!("b-{k}-{y}"));
                }
            }
        }
        let mut by_tag: BTreeMap<&str, (&str, Vec<String>)> = BTreeMap::new();
        for (t, u, flow, y, v, form, filed, accn) in rows {
            let start = if flow { format!(r#""start":"{y}-01-01","#) } else { String::new() };
            by_tag.entry(t).or_insert((u, Vec::new())).1.push(format!(r#"{{{start}"end":"{y}-12-31","val":{v},"form":"{form}","filed":"{filed}","accn":"{accn}"}}"#));
        }
        let body: Vec<String> = by_tag.iter().map(|(t, (u, v))| format!(r#""{t}":{{"units":{{"{u}":[{}]}}}}"#, v.join(","))).collect();
        format!(r#"{{"cik":{k},"entityName":"T{k}","facts":{{"us-gaap":{{{}}}}}}}"#, body.join(","))
    }

    /// The path of the harness for the point (f = 2017-02-20, t0 = 2016-06-30) of the subject company, built from facts. The facts of
    /// the 44 other companies make the table of the cut 2016. Returns the decision, the refusal reason and the P50 of the model at f.
    fn run_point(debt_ratio: f64, later: Option<(f64, f64)>, rows: &[FloatRow]) -> (Option<Left>, Option<String>, Option<f64>) {
        let dir = temp("fixed-point");
        let reg = Registry::embedded().unwrap();
        let cuts = [2016];
        let mut inputs: Vec<CompanyInput> = (1..45)
            .map(|k| {
                let f: mapcheck::facts::CompanyFacts = serde_json::from_str(&synthetic_facts(k, 0.3, None)).unwrap();
                company_of_facts(&reg, &dir, &format!("T{k}"), &f, &cuts, &[], None)
            })
            .collect();
        let subject: mapcheck::facts::CompanyFacts = serde_json::from_str(&synthetic_facts(0, debt_ratio, later)).unwrap();
        inputs.push(company_of_facts(&reg, &dir, "T0", &subject, &cuts, &[], None));
        let tables = tables_of(&inputs, &cuts);
        let rules = Rules::default();
        let rules_no_price = Rules { equity_weight_one: true, ..Rules::default() };
        let env = ModelEnv { tables: &tables, rules: &rules, rules_no_price: &rules_no_price, curves: None };
        let meta = Meta { listed: true, rows: rows.to_vec(), company: Some(inputs.len() - 1), prices: Vec::new() };
        let p = Point { start_year: 2017, cik: 1, f: "2017-02-20".into(), t0: "2016-06-30".into(), t1: "2017-06-30".into(), t1_rule: "next_float".into(), float_t0: 1.0 };
        let (left, why) = outcome(&p, Some(&meta), &inputs, &env);
        // the model value at f, through the same run_model and proxy
        let c = &inputs[inputs.len() - 1];
        let o = c.obs.iter().find(|o| o.cut == 2016 && o.filed == p.f).expect("the observation at f");
        let price = match proxy_at(&meta.rows, &p.t0, &p.f) {
            ProxyState::Clean(x) => Some(x),
            _ => None,
        };
        let tab = &tables[&2016];
        let rp = RetParams { table: &tab.table, fade: &tab.fade, rules: if price.is_some() { &rules } else { &rules_no_price }, curves: None, index: None, lag: 0, paths: VALUE_PATHS, seed: SEED };
        let p50 = super::super::auto_returns::model_dist_why(&c.ticker, &o.years, &o.filed, price.unwrap_or(1.0), &[], &rp).ok().map(|d| d.p50);
        let _ = std::fs::remove_dir_all(&dir);
        (left, why, p50)
    }

    /// Condition 3 of the version 6 gate (finding F6): the fixed point of the equity weight reads no price and no fact filed after f.
    /// A 10-K of FY2017 and a 10-K/A of FY2016 (filed after f, revenue x 1000, debt x 1000) and two float rows filed after f (a price
    /// of 5000 for t0 first in the list, and the next float date at 1e-3) change neither the refusal decision nor the P50 at f.
    #[test]
    fn the_fixed_point_reads_no_price_or_fact_filed_after_f() {
        let at_f = row("2016-06-30", "2017-02-20", Some(30.0), &[]);
        let poison_rows = [row("2016-06-30", "2017-06-01", Some(5000.0), &[]), at_f.clone(), row("2017-06-30", "2018-02-20", Some(0.001), &[])];
        let clean_rows = [at_f];
        // a valued point (debt 0.3 of the revenue), and a point refused for the equity weight (debt 40 times the revenue)
        for (debt_ratio, refused) in [(0.3, false), (40.0, true)] {
            let (left, why, p50) = run_point(debt_ratio, None, &clean_rows);
            // the later facts: far above for the valued point; for the refused point the debt vanishes (a leak would cure the refusal)
            let later = if refused { (1000.0, 0.0) } else { (1000.0, 1000.0) };
            let (left2, why2, p502) = run_point(debt_ratio, Some(later), &poison_rows);
            assert_eq!(left, left2, "the decision changed (debt ratio {debt_ratio})");
            assert_eq!(why, why2, "the refusal reason changed (debt ratio {debt_ratio})");
            assert_eq!(p50.map(f64::to_bits), p502.map(f64::to_bits), "the P50 at f changed (debt ratio {debt_ratio}): {p50:?} against {p502:?}");
            if refused {
                assert_eq!(left, Some(Left::ModelRefused), "{left:?} {why:?}");
                assert!(why.as_deref().is_some_and(|w| w.ends_with("the model equity is not positive")), "{why:?}");
                assert!(p50.is_none());
            } else {
                assert_eq!(left, None, "{left:?} {why:?}");
                assert!(p50.is_some_and(|v| v.is_finite() && v > 0.0), "{p50:?}");
            }
        }
    }
}
