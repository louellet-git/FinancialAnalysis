//! Rules that make the split table from the Alpaca rows and the SEC facts of the cache.
//!
//! Alpaca gives price factors of a spin-off or a merger as "splits" (HON, DELL, HLT, ...). Its history starts in 2016
//! and it misses real splits (BALL 2017, HWM 2016, EXE 2020). The SEC cover share count
//! (`dei:EntityCommonStockSharesOutstanding`) is the check and the second source:
//!
//! 1. A row with a ex date before the first SEC fact of the ticker is dropped (the ticker was used by another company).
//! 2. A row with `sec_check` = `match` stays.
//! 3. Another row stays if the cover count steps by its ratio (15%) within 120 days after the ex date. A flat cover
//!    count means a price factor of a spin-off or a merger: the row is dropped. If the cover count steps by a clear
//!    ratio that is not the factor and the factor is not a simple ratio (0.4873), the step ratio replaces the factor when
//!    it is a simple ratio to 1% (HLT 1:3). Where the cover count cannot decide (no cover fact, a new split, or a step
//!    that a merger can explain) the row stays if its factor is a simple ratio (2, 3, 1:10, 3:2, ...), and is dropped if
//!    it is not (a price factor is never round).
//! 4. A step of 1.8 times or more, or 0.55 times or less, between two cover facts, with no row of the table in the
//!    interval, is a split of its own when the weighted average share counts agree: a later filing gives the same
//!    period again, changed by the same ratio (a split changes the earlier periods; a merger does not). The row has
//!    `source` = "SEC cover-count step" and the cover date as an estimated ex date.
//! 5. `splits_corrections.csv` (in git) decides a case that no rule can decide: `keep`, `drop` or `set`.

use super::splits::*;
use std::collections::BTreeMap;

/// The data of one ticker from its company facts.
#[derive(Debug, Default, Clone)]
pub struct SecData {
    /// (cover date, shares) sorted by date.
    pub cover: Vec<(String, f64)>,
    /// The facts of the split ratio tag.
    pub tag: Vec<SecFact>,
    /// The first filing date of any fact.
    pub first_filed: Option<String>,
    /// (filing date, ratio): a later filing gives a period again with a share count that is 1.8 times or more, or
    /// 0.55 times or less, of the first filing (the earlier periods are changed by a split).
    pub recasts: Vec<(String, f64)>,
    /// (period end, weighted average basic shares) as first filed, sorted by end date.
    pub counts: Vec<(String, f64)>,
}

pub fn sec_data_from_json(v: &serde_json::Value) -> SecData {
    let mut by_date: BTreeMap<String, f64> = BTreeMap::new();
    for f in v["facts"]["dei"]["EntityCommonStockSharesOutstanding"]["units"]["shares"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        if let (Some(e), Some(x)) = (f["end"].as_str(), f["val"].as_f64()) {
            if x > 0.0 {
                let slot = by_date.entry(e.to_string()).or_insert(0.0);
                *slot = slot.max(x);
            }
        }
    }
    let mut first: Option<String> = None;
    // All groups of facts (a filer can have only `ffd`, as the current CORE has).
    for group in v["facts"].as_object().into_iter().flat_map(|m| m.values()) {
        for tag in group.as_object().into_iter().flat_map(|m| m.values()) {
            for unit in tag["units"].as_object().into_iter().flat_map(|m| m.values()) {
                for f in unit.as_array().map(Vec::as_slice).unwrap_or(&[]) {
                    if let Some(d) = f["filed"].as_str() {
                        if first.as_deref().is_none_or(|x| d < x) {
                            first = Some(d.to_string());
                        }
                    }
                }
            }
        }
    }
    SecData { cover: by_date.into_iter().collect(), tag: sec_facts_from_json(v), first_filed: first, recasts: recasts_from_json(v), counts: counts_from_json(v) }
}

const WEIGHTED_TAGS: [&str; 3] = ["WeightedAverageNumberOfSharesOutstandingBasic", "WeightedAverageNumberOfDilutedSharesOutstanding", "WeightedAverageNumberOfSharesOutstandingBasicAndDiluted"];

/// The weighted average share counts of a tag by period: (start, end) -> [(filed, value, form)]. A value of an
/// 8-K is left out (PNFP: a pro forma value of the merger, filed with the 10-K).
fn weighted_groups(v: &serde_json::Value, tag: &str) -> BTreeMap<(String, String), Vec<(String, f64)>> {
    let mut groups: BTreeMap<(String, String), Vec<(String, f64)>> = BTreeMap::new();
    for f in v["facts"]["us-gaap"][tag]["units"]["shares"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        if f["form"].as_str().is_some_and(|x| x.starts_with("8-K")) {
            continue;
        }
        if let (Some(s), Some(e), Some(x), Some(fl)) = (f["start"].as_str(), f["end"].as_str(), f["val"].as_f64(), f["filed"].as_str()) {
            if x > 0.0 {
                groups.entry((s.to_string(), e.to_string())).or_default().push((fl.to_string(), x));
            }
        }
    }
    for g in groups.values_mut() {
        g.sort_by(|a, b| a.0.cmp(&b.0));
    }
    groups
}

/// The recasts of the weighted average share counts (see `SecData::recasts`). A later filing counts only if its
/// filing date differs from the first one, and a ratio counts only if at least 2 periods show it (within 5%).
pub fn recasts_from_json(v: &serde_json::Value) -> Vec<(String, f64)> {
    // (filed, ratio, period)
    let mut cand: Vec<(String, f64, (String, String, String))> = Vec::new();
    for tag in WEIGHTED_TAGS {
        for ((s, e), g) in weighted_groups(v, tag) {
            let (first_filed, first) = g[0].clone();
            for (filed, x) in g.iter().filter(|(d, _)| *d != first_filed) {
                let r = x / first;
                if r >= 1.8 || r <= 0.55 {
                    cand.push((filed.clone(), r, (tag.to_string(), s.clone(), e.clone())));
                }
            }
        }
    }
    let mut out: Vec<(String, f64)> = Vec::new();
    for (filed, r, _) in &cand {
        let mut periods: Vec<&(String, String, String)> = cand.iter().filter(|(_, r2, _)| (r2 / r - 1.0).abs() <= 0.05).map(|(_, _, p)| p).collect();
        periods.sort();
        periods.dedup();
        if periods.len() >= 2 {
            out.push((filed.clone(), *r));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    out.dedup();
    out
}

/// The weighted average basic share counts as first filed: (period end, value), sorted by end date.
pub fn counts_from_json(v: &serde_json::Value) -> Vec<(String, f64)> {
    let mut by_end: BTreeMap<String, (String, f64)> = BTreeMap::new();
    for tag in &WEIGHTED_TAGS[..1] {
        for ((_, e), g) in weighted_groups(v, tag) {
            let (filed, x) = g[0].clone();
            let slot = by_end.entry(e).or_insert((filed.clone(), x));
            if filed < slot.0 {
                *slot = (filed, x);
            }
        }
    }
    by_end.into_iter().map(|(e, (_, x))| (e, x)).collect()
}

/// A reverse or forward row has a flat count series when the count of the period before the ex date and the counts
/// of the periods that end 95 to 300 days after it are within 10% of each other. No count after it: not flat.
pub fn flat_across(counts: &[(String, f64)], ex: &str) -> bool {
    let Some(exd) = days(ex) else { return false };
    let dd = |e: &str| days(e).unwrap_or(i32::MIN);
    let Some((_, before)) = counts.iter().rfind(|(e, _)| dd(e) < exd && exd - dd(e) <= 400) else { return false };
    let afters: Vec<f64> = counts.iter().filter(|(e, _)| dd(e) >= exd + 95 && dd(e) <= exd + 300).map(|(_, v)| *v).collect();
    !afters.is_empty() && afters.iter().all(|a| (0.9..=1.1).contains(&(a / before)))
}

/// A recast of the share counts that agrees with the factor (5%): a filing within 400 days after the ex date.
pub fn recast_confirms_row(recasts: &[(String, f64)], ex: &str, factor: f64) -> bool {
    let Some(exd) = days(ex) else { return false };
    recasts.iter().any(|(filed, x)| days(filed).is_some_and(|d| d > exd && d <= exd + 400) && (x / factor - 1.0).abs() <= 0.05)
}

/// The ratios that a company uses for a split: (new, old). 3 is 3:1 forward, (1, 3) is 1:3 reverse.
pub fn simple_ratios() -> Vec<(f64, f64)> {
    let ints = [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 15.0, 16.0, 20.0, 25.0, 30.0, 40.0, 50.0, 100.0, 200.0];
    let mut v: Vec<(f64, f64)> = Vec::new();
    for n in ints {
        v.push((n, 1.0));
        v.push((1.0, n));
    }
    for (a, b) in [(3.0, 2.0), (5.0, 2.0), (7.0, 2.0), (4.0, 3.0), (5.0, 4.0)] {
        v.push((a, b));
        v.push((b, a));
    }
    v
}

/// The simple ratio nearest to `r`, when it is within `tol` (relative).
pub fn simple_ratio(r: f64, tol: f64) -> Option<(f64, f64)> {
    simple_ratios().into_iter().map(|(n, o)| ((n / o / r - 1.0).abs(), (n, o))).filter(|(e, _)| *e <= tol).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, x)| x)
}

pub fn is_simple(factor: f64) -> bool {
    simple_ratio(factor, 1e-4).is_some()
}

#[derive(Debug, PartialEq)]
pub enum Evidence {
    /// The cover count steps by the factor (15%).
    Confirms,
    /// A clear step (1.8 times or more, 0.55 times or less) that is not the factor: the ratio.
    Step(f64),
    Flat,
    /// No cover fact after the ex date yet.
    TooNew,
    NoCover,
}

/// The cover count steps: the last fact before the ex date (at most 400 days before) against the facts up to 120 days after.
pub fn evidence(cover: &[(String, f64)], ex: &str, factor: f64) -> Evidence {
    let Some(exd) = days(ex) else { return Evidence::NoCover };
    let dd = |e: &str| days(e).unwrap_or(i32::MIN);
    let Some((_, before)) = cover.iter().rfind(|(e, _)| dd(e) < exd && exd - dd(e) <= 400) else { return Evidence::NoCover };
    let afters: Vec<f64> = cover.iter().filter(|(e, _)| dd(e) > exd && dd(e) <= exd + SEC_WINDOW_DAYS).map(|(_, v)| *v).collect();
    if afters.is_empty() {
        return if cover.iter().all(|(e, _)| dd(e) <= exd) { Evidence::TooNew } else { Evidence::NoCover };
    }
    // A factor near 1 (0.87 to 1.15) is not told from a flat count.
    let clear = factor >= 1.15 || factor <= 0.87;
    // The count must move: a count within 10% of the old one is flat, whatever the factor.
    if clear && afters.iter().any(|a| (a / before / factor - 1.0).abs() <= 0.15 && !(0.9..=1.1).contains(&(a / before))) {
        return Evidence::Confirms;
    }
    let r0 = afters[0] / before;
    if r0 >= 1.8 || r0 <= 0.55 {
        Evidence::Step(r0)
    } else {
        Evidence::Flat
    }
}

/// Does a recast of the share counts agree with a cover step `r` between `d1` and `d2` (days)? The filing is after
/// the earlier cover date and at most 120 days after the later one; the ratio agrees to 5%.
pub fn recast_confirms(recasts: &[(String, f64)], d1: i32, d2: i32, r: f64) -> bool {
    recasts.iter().any(|(filed, x)| days(filed).is_some_and(|d| d > d1 && d <= d2 + 120) && (x / r - 1.0).abs() <= 0.05)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub ticker: String,
    pub ex_date: String,
    pub factor: f64,
    /// `dropped`, `kept` (not confirmed), `added`, `corrected` or `file`.
    pub what: &'static str,
    pub why: String,
}

#[derive(Debug, Clone)]
pub struct Correction {
    pub ticker: String,
    pub ex_date: String,
    pub action: String,
    pub old_rate: f64,
    pub new_rate: f64,
}

pub fn parse_corrections(text: &str) -> Result<Vec<Correction>, String> {
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate().skip(1).filter(|(_, l)| !l.trim().is_empty()) {
        let f: Vec<&str> = l.split(',').collect();
        let num = |k: usize| f.get(k).and_then(|x| x.trim().parse::<f64>().ok());
        let action = f.get(2).map(|a| a.trim()).unwrap_or("");
        if f.len() < 6 || !matches!(action, "keep" | "drop" | "set") || days(f[1].trim()).is_none() {
            return Err(format!("splits_corrections.csv line {}: bad row", i + 1));
        }
        let (old_rate, new_rate) = (num(3).unwrap_or(1.0), num(4).unwrap_or(1.0));
        if !(old_rate > 0.0 && new_rate > 0.0) {
            return Err(format!("splits_corrections.csv line {}: bad rate", i + 1));
        }
        out.push(Correction { ticker: f[0].trim().to_uppercase(), ex_date: f[1].trim().into(), action: action.into(), old_rate, new_rate });
    }
    Ok(out)
}

pub fn builtin_corrections() -> Vec<Correction> {
    parse_corrections(include_str!("splits_corrections.csv")).expect("splits_corrections.csv is valid")
}

fn status_of(ex: &str, price_last: Option<&str>) -> &'static str {
    match price_last {
        Some(l) if ex > l => "pending",
        _ => "applied",
    }
}

fn make_split(ticker: &str, ex: &str, new: f64, old: f64, tag: &[SecFact]) -> Split {
    let factor = new / old;
    Split { ticker: ticker.into(), ex_date: ex.into(), old_rate: old, new_rate: new, factor, kind: if factor > 1.0 { "forward" } else { "reverse" }.into(), sec_check: sec_check(ex, factor, tag).into() }
}

/// The rows of one ticker. `alpaca` are its Alpaca rows. `start` is the first date of the table.
pub fn rules_for_ticker(ticker: &str, alpaca: &[Split], sec: &SecData, price_last: Option<&str>, start: &str, corrections: &[Correction]) -> (Vec<SplitRow>, Vec<Event>) {
    let mut rows: Vec<SplitRow> = Vec::new();
    let mut events = Vec::new();
    // Rows dropped because the cover count did not move after the ex date: the step can be before it (FFIN 2019).
    let mut flat: Vec<(Split, Event)> = Vec::new();
    let ev = |s: &Split, what: &'static str, why: String| Event { ticker: ticker.into(), ex_date: s.ex_date.clone(), factor: s.factor, what, why };
    for a in alpaca {
        let mut s = a.clone();
        s.sec_check = sec_check(&s.ex_date, s.factor, &sec.tag).into();
        let status = status_of(&s.ex_date, price_last);
        if let Some(c) = corrections.iter().find(|c| c.ticker == ticker && c.ex_date == s.ex_date) {
            match c.action.as_str() {
                "drop" => events.push(ev(&s, "dropped", "correction file: drop".into())),
                "keep" => {
                    rows.push(SplitRow::new(s.clone(), SRC_FILE, status, false));
                    events.push(ev(&s, "file", "correction file: keep".into()));
                }
                _ => {
                    let n = make_split(ticker, &s.ex_date, c.new_rate, c.old_rate, &sec.tag);
                    events.push(ev(&n, "file", format!("correction file: set {}:{} (Alpaca factor {})", c.old_rate, c.new_rate, s.factor)));
                    rows.push(SplitRow::new(n, SRC_FILE, status, false));
                }
            }
            continue;
        }
        if let Some(f) = sec.first_filed.as_deref().filter(|f| s.ex_date.as_str() < *f) {
            events.push(ev(&s, "dropped", format!("F5: ex date is before the first SEC fact of the ticker ({f}): ticker reuse")));
            continue;
        }
        if s.sec_check == "match" {
            rows.push(SplitRow::new(s, SRC_MATCH, status, false));
            continue;
        }
        let by_recast = recast_confirms_row(&sec.recasts, &s.ex_date, s.factor);
        let unconfirmed = |s: Split| SplitRow::new(s.clone(), if s.sec_check == "no_sec_fact" { SRC_NO_FACT } else { SRC_UNCONFIRMED }, status, false);
        match evidence(&sec.cover, &s.ex_date, s.factor) {
            Evidence::Confirms => rows.push(SplitRow::new(s, SRC_COVER, status, false)),
            Evidence::Flat => flat.push((s.clone(), ev(&s, "dropped", "F1: the cover count does not move: price factor of a spin-off or a merger".into()))),
            Evidence::Step(r) => match simple_ratio(r, 0.01) {
                Some((n, o)) if !is_simple(s.factor) => {
                    let c = make_split(ticker, &s.ex_date, n, o, &sec.tag);
                    events.push(ev(&c, "corrected", format!("cover count steps {r:.4} times; Alpaca factor {} replaced by {n}:{o}", s.factor)));
                    rows.push(SplitRow::new(c, SRC_CORRECTED, status, false));
                }
                _ if is_simple(s.factor) && by_recast => rows.push(SplitRow::new(s, SRC_RECAST, status, false)),
                _ if is_simple(s.factor) => {
                    events.push(ev(&s, "kept", format!("simple factor; the cover count steps {r:.4} times (a merger or an offering can explain it): not confirmed")));
                    rows.push(unconfirmed(s));
                }
                _ => events.push(ev(&s, "dropped", format!("cover count steps {r:.4} times: not the factor, and the factor is not a simple ratio"))),
            },
            Evidence::TooNew | Evidence::NoCover if is_simple(s.factor) && by_recast => rows.push(SplitRow::new(s, SRC_RECAST, status, false)),
            Evidence::TooNew | Evidence::NoCover if is_simple(s.factor) && s.factor < 1.0 && flat_across(&sec.counts, &s.ex_date) => {
                events.push(ev(&s, "dropped", "the share count series is flat across the reverse split: a spin-off or no split".into()));
            }
            Evidence::TooNew | Evidence::NoCover if is_simple(s.factor) => {
                events.push(ev(&s, "kept", "simple factor; no cover count to check it: not confirmed".into()));
                rows.push(unconfirmed(s));
            }
            Evidence::TooNew | Evidence::NoCover => events.push(ev(&s, "dropped", "F1: the factor is not a simple ratio and no cover count confirms it".into())),
        }
    }
    // The second source: steps of the cover count that no row explains.
    let c = &sec.cover;
    for i in 1..c.len() {
        let ((e1, v1), (e2, v2)) = (&c[i - 1], &c[i]);
        let (Some(d1), Some(d2)) = (days(e1), days(e2)) else { continue };
        if d2 - d1 > 250 || e2.as_str() <= start {
            continue;
        }
        let r = v2 / v1;
        if r < 1.8 && r > 0.55 {
            continue;
        }
        let Some((n, o)) = simple_ratio(r, 0.03) else { continue };
        // A step that goes back at the next fact, or that comes back from the step before, is a data fault.
        if c.get(i + 1).is_some_and(|(_, v3)| ((v3 / v2) * r - 1.0).abs() <= 0.15) || (i >= 2 && ((v1 / c[i - 2].1) * r - 1.0).abs() <= 0.15) {
            continue;
        }
        if !recast_confirms(&sec.recasts, d1, d2, r) {
            continue;
        }
        if corrections.iter().any(|c| c.ticker == ticker && c.ex_date == *e2 && c.action == "drop") {
            events.push(Event { ticker: ticker.into(), ex_date: e2.clone(), factor: n / o, what: "dropped", why: "correction file: drop (cover step)".into() });
            continue;
        }
        let explained = rows.iter().any(|x| days(&x.split.ex_date).is_some_and(|d| d > d1 && d <= d2 + 10));
        if explained {
            continue;
        }
        // The cover count was already at the new level when Alpaca's ex date came: use the Alpaca date.
        if let Some(k) = flat.iter().position(|(a, _)| days(&a.ex_date).is_some_and(|d| d > d2 && d <= d2 + 120) && (a.factor / (n / o) - 1.0).abs() <= 0.05) {
            let (a, _) = flat.remove(k);
            let split = make_split(ticker, &a.ex_date, n, o, &sec.tag);
            events.push(Event { ticker: ticker.into(), ex_date: a.ex_date.clone(), factor: split.factor, what: "corrected", why: format!("cover count {v1} on {e1} to {v2} on {e2} ({r:.4} times) is before the Alpaca ex date: Alpaca date, simple factor") });
            rows.push(SplitRow::new(split, SRC_CORRECTED, status_of(&a.ex_date, price_last), false));
            continue;
        }
        let split = make_split(ticker, e2, n, o, &sec.tag);
        events.push(Event { ticker: ticker.into(), ex_date: e2.clone(), factor: split.factor, what: "added", why: format!("cover count {v1} on {e1} to {v2} on {e2} ({r:.4} times)") });
        rows.push(SplitRow::new(split, SRC_STEP, status_of(e2, price_last), true));
    }
    events.extend(flat.into_iter().map(|(_, e)| e));
    (rows, events)
}

#[cfg(test)]
#[path = "splits_rules_tests.rs"]
mod tests;
