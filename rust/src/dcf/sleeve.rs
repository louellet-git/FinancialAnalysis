//! `fa dcf sleeve --rule FILE --date D`: the target list of the paper sleeve `dcf-sleeve-paper-v1` for one rebalance
//! date (the rule: `trading/hypotheses/dcf-sleeve-paper-v1.toml`). The order task of Quant Research reads the CSV.
//!
//! The numbers of the rule are constants here; the command refuses a rule file with another id (a change of the rule is a
//! new id and new code; a test checks that the numbers here are the numbers of the rule text). The data cut is the trading
//! day before the date (the last SPY close before it). The rebalance dates belong to the order task (rule 4), and
//! `cost_bp` is a parameter of a backtest: this command reads neither.

//!
//! The share count check (`share_check`) is a data check that the command always runs; it is not a rule of the selection and it
//! has no option. It is a second, independent control beside the scale guard of the mapper (`mapcheck::scale`).

use super::auto::*;
use super::auto_cli::{load_table, map_inputs_pit, screen_rows, ScreenConfig};
use super::DcfError;
use std::collections::HashMap;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

pub const RULE_ID: &str = "dcf-sleeve-paper-v1";

/// The rule files whose engine is the engine of an older commit (rule 2 of the rule file: a later engine is a new id).
/// A build of a later commit refuses them, because its list is not the list of the rule: since PR 333 (b23fadc) the
/// regulated utilities have the template `utility` and are not eligible here (docs/traps/2026-12-01-sleeve-v1-list-only-from-the-pinned-engine.md).
pub const PINNED: &[(&str, &str)] = &[("dcf-sleeve-paper-v1", "b6109ad")];

/// The refusal text for a rule id that is pinned to an older engine, or `None`.
pub fn pinned_refusal(id: &str) -> Option<String> {
    PINNED.iter().find(|p| p.0 == id).map(|(id, commit)| {
        format!(
            "the rule {id} is pinned to the engine of commit {commit} (rule 2: a later engine is a new id). This build is a later engine: \
             since PR 333 the regulated utilities have the template utility and are not eligible, so its list is not the list of {id}. \
             Build commit {commit} for the targets; the eligible list of rule 6 comes from commit 515ad21 (branch claude/sleeve-v1-eligible-out)"
        )
    })
}
pub const NAMES: usize = 20;
pub const MAX_REVENUE: f64 = 30e9;
pub const MIN_CLOSE: f64 = 5.0;
pub const MIN_DOLLAR_VOLUME: f64 = 10e6;
pub const VOLUME_DAYS: usize = 20;

/// One name of the universe at the data cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub ticker: String,
    /// The P50 a share, `None` when the model refuses or the template is not standard.
    pub p50: Option<f64>,
    pub base_revenue: f64,
    /// The close of the data-cut day (`None`: no close on that day).
    pub close: Option<f64>,
    /// The median dollar volume of the last `VOLUME_DAYS` trading days up to the cut (`None`: fewer days).
    pub dollar_volume: Option<f64>,
}

/// One name of the target list.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub ticker: String,
    pub rank: usize,
    pub p50: f64,
    pub close: f64,
    pub ratio: f64,
    pub base_revenue: f64,
    pub weight: f64,
}

/// Rule 1, (a) to (e): the P50 and the close of a name that is eligible, else `None`. The data check (rule 7) is not here.
pub fn eligible_values(x: &Candidate) -> Option<(f64, f64)> {
    let (p50, close) = (x.p50?, x.close?);
    let liquid = x.dollar_volume.is_some_and(|v| v >= MIN_DOLLAR_VOLUME);
    (p50 > 0.0 && x.base_revenue < MAX_REVENUE && close >= MIN_CLOSE && liquid).then_some((p50, close))
}

/// Rules 1 to 3: the eligible names, ranked by P50 / close (highest first, a tie by ticker), the first `NAMES`. No data
/// check (see `select_checked`).
pub fn select(c: &[Candidate]) -> Vec<Pick> {
    select_checked(c, &|_| Vec::new(), &|_| true).picks
}

/// The most flagged names of the checked part of the rank before the date refuses (rule 7).
pub const MAX_FLAGS: usize = 3;

/// The most picks with the price basis not checked before the date refuses (rule 7): the check must see enough.
pub const MAX_UNCHECKED: usize = 10;

/// A 10-K cover share count older than this (days before the last cover count) is not "the last 10-K" (15 months).
pub const STALE_10K_DAYS: i64 = 456;

/// The result of rules 1 to 3 and 7 for one date.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub picks: Vec<Pick>,
    /// The names skipped by the data check: ticker, rank in the eligible list, the reasons.
    pub skipped: Vec<(String, usize, Vec<String>)>,
    /// The picks with the price basis not checked (no float, close or share count near the float date).
    pub unchecked: usize,
    /// A reason not to trade this date: more than `MAX_FLAGS` flags, more than `MAX_UNCHECKED` picks with the price
    /// basis not checked, or fewer than `NAMES` names.
    pub refuse: Option<String>,
}

/// Rules 1 to 3 and 7: the eligible names in the order of the rank; a name with a data flag (`check` gives its reasons)
/// is skipped and the next name takes its place, until `NAMES` names. The ranks of the picks are 1 to `NAMES`.
pub fn select_checked(c: &[Candidate], check: &dyn Fn(&str) -> Vec<String>, price_checked: &dyn Fn(&str) -> bool) -> Selection {
    let mut ok: Vec<(&Candidate, f64, f64)> = c
        .iter()
        .filter_map(|x| eligible_values(x).map(|(p50, close)| (x, p50, close)))
        .collect();
    ok.sort_by(|a, b| (b.1 / b.2).total_cmp(&(a.1 / a.2)).then_with(|| a.0.ticker.cmp(&b.0.ticker)));
    let (mut picks, mut skipped, mut unchecked) = (Vec::new(), Vec::new(), 0usize);
    for (i, (x, p50, close)) in ok.into_iter().enumerate() {
        if picks.len() == NAMES {
            break;
        }
        let flags = check(&x.ticker);
        if !flags.is_empty() {
            skipped.push((x.ticker.clone(), i + 1, flags));
            continue;
        }
        if !price_checked(&x.ticker) {
            unchecked += 1;
        }
        picks.push(Pick { ticker: x.ticker.clone(), rank: picks.len() + 1, p50, close, ratio: p50 / close, base_revenue: x.base_revenue, weight: 1.0 / NAMES as f64 });
    }
    let refuse = if skipped.len() > MAX_FLAGS {
        Some(format!("{} names flagged by the data check (more than {MAX_FLAGS}): no trade on this date", skipped.len()))
    } else if unchecked > MAX_UNCHECKED {
        Some(format!("{unchecked} of the picks with the price basis not checked (more than {MAX_UNCHECKED}): no trade on this date"))
    } else if picks.len() < NAMES {
        Some(format!("{} names after the data check (fewer than {NAMES}): no trade on this date", picks.len()))
    } else {
        None
    };
    Selection { picks, skipped, unchecked, refuse }
}

/// The limits of the data check of rule 7.
pub const FLOAT_RATIO: (f64, f64) = (0.1, 1.25);
pub const SHARE_CHANGE: (f64, f64) = (0.8, 1.25);

/// The values of a `dei` fact (unit `unit`) filed on or before `cut`: (end, value, form).
fn dei_values(facts: &serde_json::Value, name: &str, unit: &str, cut: &str) -> Vec<(String, f64, String)> {
    facts["facts"]["dei"][name]["units"][unit]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|f| f["filed"].as_str().is_some_and(|d| d <= cut))
        .filter_map(|f| Some((f["end"].as_str()?.to_string(), f["val"].as_f64()?, f["form"].as_str().unwrap_or("").to_string())))
        .collect()
}

/// Rule 7, the data check of one name from its SEC facts and its price points, with the data up to `cut` only.
/// 1. Price basis: the public float of the last 10-K cover (`dei:EntityPublicFloat`, at least 1 million US$) over the
///    close on or before its date (at most 10 days older) times the cover share count nearest to that date (at most 120
///    days away); a ratio outside `FLOAT_RATIO` is a flag (the float is at most the market value; a controlled company
///    can have a float of 18% of it, for example PPC).
/// 2. A split, a merger or a large issue since the last 10-K: the last cover share count over the cover share count of
///    the last 10-K, outside `SHARE_CHANGE`, is a flag.
///
/// No data for a part: that part gives no flag (the log says "not checked").
pub fn check_facts(facts: &serde_json::Value, points: &[crate::market::prices::PricePoint], cut: &str) -> (Vec<String>, Vec<String>) {
    let (mut flags, mut notes) = (Vec::new(), Vec::new());
    let shares = dei_values(facts, "EntityCommonStockSharesOutstanding", "shares", cut);
    let days = |d: &str| crate::curve::parse_iso(d.get(..10).unwrap_or(d));
    let float = dei_values(facts, "EntityPublicFloat", "USD", cut).into_iter().filter(|f| f.1 >= 1e6).max_by(|a, b| a.0.cmp(&b.0));
    match float {
        Some((end, fv, _)) => {
            let e = days(&end);
            let close = points.iter().filter(|p| p.date.get(..10).is_some_and(|d| d <= end.as_str()) && p.close > 0.0).max_by(|a, b| a.date.cmp(&b.date)).filter(|p| matches!((days(&p.date), e), (Some(a), Some(b)) if b - a <= 10));
            let sh = shares.iter().filter_map(|s| Some((((days(&s.0)?) - e?).abs(), s.1))).filter(|(gap, v)| *gap <= 120 && *v > 0.0).min_by_key(|(gap, _)| *gap);
            match (close, sh) {
                (Some(c), Some((_, n))) => {
                    let r = fv / (c.close * n);
                    if !(FLOAT_RATIO.0..=FLOAT_RATIO.1).contains(&r) {
                        flags.push(format!("price basis: public float / (close x shares) = {r:.2} on {end} (limit {} to {})", FLOAT_RATIO.0, FLOAT_RATIO.1));
                    }
                }
                _ => notes.push(format!("price basis not checked: no close or no share count near {end}")),
            }
        }
        None => notes.push("price basis not checked: no public float on or before the cut".to_string()),
    }
    let last = shares.iter().max_by(|a, b| a.0.cmp(&b.0));
    let at_10k = shares.iter().filter(|s| s.2.starts_with("10-K")).max_by(|a, b| a.0.cmp(&b.0));
    // a 10-K count much older than the last count is not the last 10-K (a company with more than one class of shares
    // has no plain count on its newer 10-K covers): not checked
    let stale = |l: &(String, f64, String), k: &(String, f64, String)| matches!((days(&l.0), days(&k.0)), (Some(a), Some(b)) if a - b > STALE_10K_DAYS);
    match (last, at_10k) {
        (Some(l), Some(k)) if stale(l, k) => notes.push(format!("share change not checked: the last 10-K cover count ({}) is more than 15 months before the last count ({})", k.0, l.0)),
        (Some(l), Some(k)) if k.1 > 0.0 => {
            let r = l.1 / k.1;
            if !(SHARE_CHANGE.0..=SHARE_CHANGE.1).contains(&r) {
                flags.push(format!("share count since the last 10-K: {r:.2} times ({} to {}; limit {} to {})", k.0, l.0, SHARE_CHANGE.0, SHARE_CHANGE.1));
            }
        }
        _ => notes.push("share change not checked: no cover share count".to_string()),
    }
    (flags, notes)
}

/// The share count check: the band of (the diluted count that the model uses) / (the cover count of the same filing). Both
/// ends are inside. It is fixed (condition of Quality and Risk, 2026-12-22): no option and no rule file changes it.
pub const SHARE_COUNT_BAND: (f64, f64) = (0.5, 2.0);

/// The cover date of a filing is at most this many days after the end of its balance sheet period.
pub const COVER_DAYS: i64 = 120;

/// The two share counts of one name, on one share basis (that of the price file).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShareCounts {
    /// The diluted count that the model uses (`ScreenValue::shares`).
    pub model: Option<f64>,
    /// The different cover counts of the filing of the balance sheet period. One value is necessary: none, or one value for
    /// each of several share classes, cannot be compared.
    pub cover: Vec<f64>,
}

/// The different values of `dei:EntityCommonStockSharesOutstanding` in the filing of the balance sheet period that ends on
/// `balance_end`: the first 10-K or 10-Q filed on or before `cut` with a cover date from `balance_end` to `COVER_DAYS` after
/// it. An older or a later filing gives nothing (no fill). Each value is put on the share basis of `basis`.
pub fn cover_counts(facts: &serde_json::Value, balance_end: &str, cut: &str, basis: &super::share_basis::Basis) -> Vec<f64> {
    let day = |d: &str| crate::curve::parse_iso(d.get(..10).unwrap_or(d));
    let Some(end) = day(balance_end) else { return Vec::new() };
    let rows: Vec<(&str, &str, f64)> = facts["facts"]["dei"]["EntityCommonStockSharesOutstanding"]["units"]["shares"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|f| f["form"].as_str().is_some_and(|x| x.starts_with("10-K") || x.starts_with("10-Q")))
        .filter(|f| f["end"].as_str().and_then(day).is_some_and(|d| (0..=COVER_DAYS).contains(&(d - end))))
        .filter_map(|f| Some((f["filed"].as_str().filter(|d| *d <= cut)?, f["accn"].as_str()?, f["val"].as_f64().filter(|v| *v > 0.0)?)))
        .collect();
    let Some(&(filed, accn, _)) = rows.iter().min_by_key(|r| (r.0, r.1)) else { return Vec::new() };
    let mut values: Vec<f64> = Vec::new();
    for r in rows.iter().filter(|r| r.1 == accn) {
        let v = r.2 * basis.factor(filed);
        if !values.contains(&v) {
            values.push(v);
        }
    }
    values.sort_by(f64::total_cmp);
    values
}

/// The check of one name: `Ok(ratio)` inside `SHARE_COUNT_BAND`, else `Err((ratio, reason))`. A count that is missing or not
/// single refuses the name too (no ratio): the check cannot pass a name that it did not check.
pub fn share_check(c: &ShareCounts) -> Result<f64, (Option<f64>, &'static str)> {
    let model = c.model.filter(|v| v.is_finite() && *v > 0.0).ok_or((None, "no model share count"))?;
    let cover = match c.cover.as_slice() {
        [v] if v.is_finite() && *v > 0.0 => *v,
        [] | [_] => return Err((None, "no cover share count in the filing")),
        _ => return Err((None, "several cover share counts in the filing")),
    };
    let ratio = model / cover;
    if (SHARE_COUNT_BAND.0..=SHARE_COUNT_BAND.1).contains(&ratio) {
        Ok(ratio)
    } else {
        Err((Some(ratio), "ratio outside the band"))
    }
}

/// An eligible name that the share count check refuses.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareRefusal {
    pub ticker: String,
    /// The rank in the eligible list (rules 1 to 3), from 1.
    pub rank: usize,
    pub counts: ShareCounts,
    pub ratio: Option<f64>,
    pub reason: &'static str,
}

impl ShareRefusal {
    /// The two counts, the ratio and the reason.
    pub fn text(&self) -> String {
        let n = |v: &f64| format!("{v:.0}");
        let model = self.counts.model.as_ref().map_or("none".to_string(), n);
        let cover = if self.counts.cover.is_empty() { "none".to_string() } else { self.counts.cover.iter().map(n).collect::<Vec<_>>().join(" and ") };
        let ratio = self.ratio.map_or("none".to_string(), |r| format!("{r:.4}"));
        format!("model {model}, cover {cover}, ratio {ratio} ({}; band {} to {})", self.reason, SHARE_COUNT_BAND.0, SHARE_COUNT_BAND.1)
    }
}

/// The selection with the share count check, and the selection without it.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub selection: Selection,
    pub notes: Notes,
    /// Rules 1 to 3 and 7 only: what the list is without the share count check.
    pub without: Selection,
    /// Each eligible name that the check refuses, in the order of the rank (also a name below the last pick).
    pub refused: Vec<ShareRefusal>,
    /// The eligible names that the check read.
    pub eligible: usize,
}

/// The share count check on the eligible names, then rules 1 to 3 and 7 (`select_with_notes`) on the names that pass. A
/// refused name is not a flag of rule 7: it does not count to `MAX_FLAGS`, and the next name takes its place.
pub fn select_share_checked(c: &[Candidate], counts: &dyn Fn(&str) -> ShareCounts, check_one: &dyn Fn(&str) -> CheckResult) -> Checked {
    let mut ok: Vec<(&str, f64)> = c.iter().filter_map(|x| eligible_values(x).map(|(p50, close)| (x.ticker.as_str(), p50 / close))).collect();
    ok.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let eligible = ok.len();
    let refused: Vec<ShareRefusal> = ok
        .iter()
        .enumerate()
        .filter_map(|(i, (t, _))| {
            let counts = counts(t);
            let (ratio, reason) = share_check(&counts).err()?;
            Some(ShareRefusal { ticker: t.to_string(), rank: i + 1, counts, ratio, reason })
        })
        .collect();
    let passed: Vec<Candidate> = c.iter().filter(|x| !refused.iter().any(|r| r.ticker == x.ticker)).cloned().collect();
    let (selection, notes) = select_with_notes(&passed, check_one);
    let (without, _) = select_with_notes(c, check_one);
    Checked { selection, notes, without, refused, eligible }
}

/// The lines of the output of the check: each refused name, the list without the check and what the check changed.
pub fn share_report(x: &Checked) -> Vec<String> {
    fn names(s: &Selection) -> Vec<&str> {
        s.picks.iter().map(|p| p.ticker.as_str()).collect()
    }
    let (with, without) = (names(&x.selection), names(&x.without));
    let only = |a: &[&str], b: &[&str]| {
        let v: Vec<&str> = a.iter().filter(|t| !b.contains(t)).copied().collect();
        if v.is_empty() { "none".to_string() } else { v.join(",") }
    };
    let mut out = vec![format!("share count check: {} of {} eligible names refused", x.refused.len(), x.eligible)];
    out.extend(x.refused.iter().map(|r| format!("  refused {} (rank {}): {}", r.ticker, r.rank, r.text())));
    out.push(format!("without the share count check ({} names): {}", without.len(), without.join(",")));
    out.push(format!("the check removed: {}; added: {}", only(&without, &with), only(&with, &without)));
    if let Some(why) = &x.without.refuse {
        out.push(format!("without the share count check the date is refused: {why}"));
    }
    out
}

/// The data cut: the last date of `index` before `date` (the trading day before the rebalance).
pub fn data_cut(index: &[(String, f64)], date: &str) -> Option<String> {
    index.iter().map(|(d, _)| d.get(..10).unwrap_or(d)).filter(|d| *d < date).max().map(|d| d.to_string())
}

/// The flags and the notes of the data check of one name.
pub type CheckResult = (Vec<String>, Vec<String>);

/// The notes of the data check: ticker, text.
pub type Notes = Vec<(String, String)>;

/// The flag of a name with no SEC facts file (the name is skipped).
pub const NO_FACTS: &str = "no SEC facts file for the check";

/// Rule 7 for one name: the flags and the notes ("not checked" parts) from its SEC facts (`None`: no facts file) and its
/// price points, with the data up to `cut` only. The one function under `fa dcf sleeve` and the backtest of the sleeve.
pub fn check_ticker(facts: Option<&serde_json::Value>, points: &[crate::market::prices::PricePoint], cut: &str) -> CheckResult {
    match facts {
        None => (vec![NO_FACTS.to_string()], Vec::new()),
        Some(f) => check_facts(f, points, cut),
    }
}

/// Rules 1 to 3 and 7 with the notes of the check: `check_one` gives the flags and the notes of a name (see `check_ticker`).
/// Returns the selection and the notes (ticker, text) of the names that the check asked about. A pick has its price basis
/// "not checked" when a note of that name starts with "price basis not checked".
pub fn select_with_notes(c: &[Candidate], check_one: &dyn Fn(&str) -> CheckResult) -> (Selection, Notes) {
    let notes = std::cell::RefCell::new(Notes::new());
    let check = |t: &str| -> Vec<String> {
        let (flags, n) = check_one(t);
        notes.borrow_mut().extend(n.into_iter().map(|x| (t.to_string(), x)));
        flags
    };
    let price_checked = |t: &str| !notes.borrow().iter().any(|(x, n)| x == t && n.starts_with("price basis not checked"));
    let sel = select_checked(c, &check, &price_checked);
    (sel, notes.take())
}

/// The rows of the log of the data check for one date (`LOG_HEADER`): each skip, each pick with a part not checked, and the
/// refusal. The same rows in `fa dcf sleeve` and in the backtest.
pub fn log_rows(date: &str, cut: &str, sel: &Selection, notes: &[(String, String)]) -> Vec<String> {
    let row = |t: &str, rank: String, check: &str, detail: &str, action: &str| format!("{date},{cut},{t},{rank},{check},{},{action}", csv_field(detail));
    let mut rows = Vec::new();
    for (t, rank, reasons) in &sel.skipped {
        rows.push(row(t, rank.to_string(), "data check", &reasons.join("; "), "skipped"));
    }
    for (t, n) in notes {
        if sel.picks.iter().any(|p| &p.ticker == t) {
            rows.push(row(t, String::new(), "data check", n, "kept (part not checked)"));
        }
    }
    if let Some(why) = &sel.refuse {
        rows.push(row("", String::new(), "refuse", why, "no trade"));
    }
    rows
}

/// The close of the cut day and the median dollar volume of the last `VOLUME_DAYS` days up to the cut, from the price
/// points of a ticker. Points after the cut are not read.
pub fn close_and_volume(points: &[crate::market::prices::PricePoint], cut: &str) -> (Option<f64>, Option<f64>) {
    let mut upto: Vec<&crate::market::prices::PricePoint> = points.iter().filter(|p| p.date.get(..10).is_some_and(|d| d <= cut)).collect();
    upto.sort_by(|a, b| a.date.cmp(&b.date));
    let close = upto.last().filter(|p| p.date.get(..10) == Some(cut) && p.close > 0.0).map(|p| p.close);
    if upto.len() < VOLUME_DAYS {
        return (close, None);
    }
    let mut dv: Vec<f64> = upto[upto.len() - VOLUME_DAYS..].iter().map(|p| p.close * p.volume as f64).collect();
    dv.sort_by(|a, b| a.total_cmp(b));
    (close, Some(0.5 * (dv[VOLUME_DAYS / 2 - 1] + dv[VOLUME_DAYS / 2])))
}

pub const CSV_HEADER: &str = "rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight";

pub fn csv(date: &str, picks: &[Pick]) -> String {
    let mut s = String::from(CSV_HEADER);
    s.push('\n');
    for p in picks {
        s.push_str(&format!("{date},{},{},{:.4},{:.4},{:.6},{:.0},{:.4}\n", p.ticker, p.rank, p.p50, p.close, p.ratio, p.base_revenue, p.weight));
    }
    s
}

#[derive(serde::Deserialize)]
struct RuleFile {
    id: String,
    universe: String,
    params: RuleParams,
}

#[derive(serde::Deserialize)]
struct RuleParams {
    paths: usize,
    seed: u64,
    table: String,
}

const USAGE: &str = "usage: fa dcf sleeve --rule trading/hypotheses/dcf-sleeve-paper-v1.toml --date YYYY-MM-DD [--cache DIR] [--out FILE] [--log FILE] [--exclude T1,T2]\n\
Always: the share count check. A name with (diluted shares of the model) / (cover shares of the filing) outside 0.5 to 2.0, or\n\
with no single cover count, is refused. stderr and the log show each refused name and the list without the check. No option.\n\
exit 0: the list; exit 3: REFUSE (no trade on this date; the reason is on stderr and in the log); exit 2: an error";

/// The fixed place of the log of the data check (rule 7), from the repository root.
pub const LOG: &str = "trading/runs/dcf-sleeve-paper-v1/data_checks.csv";
pub const LOG_HEADER: &str = "rebalance_date,data_cut,ticker,rank,check,detail,action";

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(true) => 0,
        Ok(false) => 3,
        Err(x) => {
            eprintln!("fa: {x}\n{USAGE}");
            2
        }
    }
}

pub(crate) fn read_facts(cache: &Path, ticker: &str) -> Option<serde_json::Value> {
    let f = std::fs::File::open(cache.join(ticker).join("company_facts.json.gz")).ok()?;
    serde_json::from_reader(flate2::read::GzDecoder::new(f)).ok()
}

pub(crate) fn csv_field(s: &str) -> String {
    if s.contains([',', '"']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `Ok(true)`: the list; `Ok(false)`: REFUSE.
pub(crate) fn run(repo: &Path, args: &[String]) -> R<bool> {
    let (mut rule, mut date, mut cache, mut out, mut log, mut exclude) = (None, None, repo.join("data").join("raw"), None, repo.join(LOG), Vec::<String>::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| DcfError(format!("{a} needs a value")));
        match a.as_str() {
            "--rule" => rule = Some(val()?),
            "--date" => date = Some(val()?),
            "--cache" => cache = val()?.into(),
            "--out" => out = Some(val()?),
            "--log" => log = val()?.into(),
            "--exclude" => exclude = val()?.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
            other => return e(format!("unknown option {other}")),
        }
    }
    let (Some(rule), Some(date)) = (rule, date) else { return e("--rule and --date are necessary") };
    if crate::curve::parse_iso(&date).is_none() {
        return e(format!("bad date '{date}'"));
    }
    let text = std::fs::read_to_string(&rule).map_err(|x| DcfError(format!("{rule}: {x}")))?;
    let r: RuleFile = toml::from_str(&text).map_err(|x| DcfError(format!("{rule}: {x}")))?;
    if r.id != RULE_ID {
        return e(format!("{rule}: id {} is not {RULE_ID} (this command has the numbers of {RULE_ID} only)", r.id));
    }
    if let Some(why) = pinned_refusal(&r.id) {
        return e(format!("{rule}: {why}"));
    }
    let tickers: Vec<String> = std::fs::read_to_string(repo.join(&r.universe)).map_err(|x| DcfError(format!("{}: {x}", r.universe)))?.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect();
    let index = index_from_cache(&cache).ok_or_else(|| DcfError("no SPY series in the cache".into()))?;
    let cut = data_cut(&index, &date).ok_or_else(|| DcfError(format!("no trading day before {date} in the SPY series")))?;
    let cut_day = mapcheck::dates::parse(&cut).ok_or_else(|| DcfError(format!("bad cut {cut}")))?;
    let (table, fade) = load_table(&repo.join(&r.params.table))?;
    let (inputs, _) = map_inputs_pit(&cache, &tickers, &cut, cut_day, None)?;
    let mut rows_log: Vec<String> = Vec::new();
    let mut logrow = |t: &str, rank: String, check: &str, detail: &str, action: &str| rows_log.push(format!("{date},{cut},{t},{rank},{check},{},{action}", csv_field(detail)));
    let mut points: HashMap<String, Vec<crate::market::prices::PricePoint>> = HashMap::new();
    let mut closes: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    for t in &tickers {
        let pts = match crate::market::prices::read_cache(&crate::market::prices::cache_path(&cache, t)) {
            Ok(p) => p,
            Err(x) => {
                // a data fault, not a silent "no close": the name is not eligible and the log says why
                logrow(t, String::new(), "price file", &x, "not eligible");
                Vec::new()
            }
        };
        closes.insert(t.clone(), close_and_volume(&pts, &cut));
        points.insert(t.clone(), pts);
    }
    let prices: HashMap<String, f64> = closes.iter().filter_map(|(t, (c, _))| c.map(|c| (t.clone(), c))).collect();
    // the forward test keeps the base of its start, the last fiscal year, until a new version of the rule names base_roll=1 (A-047)
    let cfg = ScreenConfig { table: &table, fade: &fade, rules: Rules { base_roll: false, ..Rules::default() }, sims: r.params.paths, seed: r.params.seed, implied_rate: false };
    let (rows, _) = screen_rows(&inputs, &cache, &cut, &prices, &cfg, None)?;
    let cands: Vec<Candidate> = rows
        .iter()
        .map(|row| {
            let (close, dollar_volume) = closes.get(&row.ticker).copied().unwrap_or((None, None));
            let v = row.outcome.as_ref().ok().filter(|_| row.template == "standard");
            Candidate { ticker: row.ticker.clone(), p50: v.map(|v| v.p50), base_revenue: v.map_or(f64::INFINITY, |v| v.base_revenue), close, dollar_volume }
        })
        .collect();
    // rule 7: the manual list is only for a fault that the check cannot see; it is logged
    for t in &exclude {
        logrow(t, String::new(), "manual", "a data fault that the automatic check cannot see (--exclude)", "skipped");
    }
    let cands: Vec<Candidate> = cands.into_iter().filter(|c| !exclude.contains(&c.ticker)).collect();
    let check_one = |t: &str| check_ticker(read_facts(&cache, t).as_ref(), points.get(t).map(Vec::as_slice).unwrap_or(&[]), &cut);
    let splits = super::share_basis::load_or_warn(&cache);
    let balance_end: HashMap<&str, &str> = inputs.iter().filter_map(|i| Some((i.ticker.as_str(), i.balance.as_ref()?.end.as_str()))).collect();
    let model: HashMap<&str, f64> = rows.iter().filter_map(|r| Some((r.ticker.as_str(), r.outcome.as_ref().ok()?.shares))).collect();
    let counts = |t: &str| {
        let to = super::share_basis::to_for(&cache, t, &splits);
        let basis = super::share_basis::Basis { splits: &splits, ticker: t, to: &to };
        let cover = match (read_facts(&cache, t), balance_end.get(t)) {
            (Some(f), Some(end)) => cover_counts(&f, end, &cut, &basis),
            _ => Vec::new(),
        };
        ShareCounts { model: model.get(t).copied(), cover }
    };
    let checked = select_share_checked(&cands, &counts, &check_one);
    let (sel, notes) = (&checked.selection, &checked.notes);
    for r in &checked.refused {
        logrow(&r.ticker, r.rank.to_string(), "share count", &r.text(), "refused");
    }
    let without: Vec<&str> = checked.without.picks.iter().map(|p| p.ticker.as_str()).collect();
    logrow("", String::new(), "share count", &format!("list without the check: {}", without.join(" ")), "information");
    rows_log.extend(log_rows(&date, &cut, sel, notes));
    let eligible = cands.iter().filter(|c| eligible_values(c).is_some()).count();
    eprintln!("# {RULE_ID}: rebalance {date}, data cut {cut}; {} tickers, {} with a standard-template value, {eligible} eligible; {} picks; skipped by the data check: {}; manual: {}; log: {}", tickers.len(), cands.iter().filter(|c| c.p50.is_some()).count(), sel.picks.len(), if sel.skipped.is_empty() { "none".to_string() } else { sel.skipped.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(",") }, if exclude.is_empty() { "none".to_string() } else { exclude.join(",") }, log.display());
    for line in share_report(&checked) {
        eprintln!("# {line}");
    }
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir).map_err(|x| DcfError(format!("{}: {x}", dir.display())))?;
    }
    let mut text_log = if log.exists() { std::fs::read_to_string(&log).map_err(|x| DcfError(format!("{}: {x}", log.display())))? } else { format!("{LOG_HEADER}\n") };
    for row in &rows_log {
        text_log.push_str(row);
        text_log.push('\n');
    }
    std::fs::write(&log, text_log).map_err(|x| DcfError(format!("{}: {x}", log.display())))?;
    if let Some(why) = &sel.refuse {
        eprintln!("REFUSE: {why}");
        return Ok(false);
    }
    let body = csv(&date, &sel.picks);
    if let Some(o) = out {
        std::fs::write(&o, &body).map_err(|x| DcfError(format!("{o}: {x}")))?;
    }
    print!("{body}");
    Ok(true)
}
