//! S3: the targets of the DCF stock sleeve `dcf-stocks` (docs/QUALITY-STANDARDS.md section 8 control 6 g; the rule
//! `trading/hypotheses/dcf-sleeve-paper-v1.toml`).
//!
//! - The targets file `trading/runs/dcf-sleeve-paper-v1/targets-<date>.csv` (committed, read from origin/main): the columns
//!   `rebalance_date,ticker,rank,weight,written_by`, no price, no P50 and no broker id. `fa algo targets` makes it from the CSV
//!   of `fa dcf sleeve`.
//! - The order days and the cap of an order day (6 g): 2 x the names whose target is not the held position, plus 4, at most 44.
//! - The size of an order (6 g): a fractional quantity rounded down to 4 decimals for a fractionable name; whole shares
//!   (the nearest, never above 5% of the sleeve) for a name that is not fractionable or whose fractional order the broker
//!   rejected; the close of a fractional position after a rejected fractional limit sell.
//!
//! This module has no request and no order: the run of the sleeve (`--strategy targets`) uses it.

use crate::trading::calendar::{iso, is_session, parse_iso, session_offset};
use std::collections::HashSet;

/// The folder of the targets files on main.
pub const TARGETS_DIR: &str = "trading/runs/dcf-sleeve-paper-v1";
/// The universe of the rule (rule 1).
pub const UNIVERSE_FILE: &str = "trading/hypotheses/data/dcf_sleeve_universe.txt";
pub const TARGETS_HEADER: &str = "rebalance_date,ticker,rank,weight,written_by";
/// 6 g: at most 20 names, at most 5% a name, at most 100% in all, no short.
pub const MAX_NAMES: usize = 20;
pub const MAX_WEIGHT: f64 = 0.05;
/// 6 g: the cap of an order day: `CAP_PER_NAME` x the names whose target is not the held position + `CAP_EXTRA`, at most `CAP_MAX`.
/// One place for the numbers (the envelope has them too; `check_envelope_constants` compares them).
pub const CAP_PER_NAME: usize = 2;
pub const CAP_EXTRA: usize = 4;
pub const CAP_MAX: usize = 44;
/// 6 g: the order day and the next 3 market days (for the names that did not fill). Rule 8: a rebalance is spread over at most 4 market days.
pub const EXTRA_ORDER_DAYS: i32 = 3;
/// 6 g: a fractional quantity is rounded down to 4 decimals.
pub const FRACTION_DECIMALS: i32 = 4;
/// Rule 4: the rebalance months (March, May, August, November), on the first trading day on or after the 20th.
pub const REBALANCE_MONTHS: [u32; 4] = [3, 5, 8, 11];
pub const REBALANCE_DAY: u32 = 20;

/// The path of the targets file of a date, from the repository root.
pub fn targets_path(date: &str) -> String {
    format!("{TARGETS_DIR}/targets-{date}.csv")
}

/// Rule 4: the rebalance date of a month: the first NYSE session on or after the 20th (the holidays of `calendar`).
pub fn rebalance_date(year: i32, month: u32) -> String {
    iso(session_offset(crate::trading::calendar::days_from_civil(year, month, REBALANCE_DAY), 0, true))
}

/// Is `date` a rebalance date of rule 4?
pub fn is_rebalance_date(date: &str) -> bool {
    let Some(d) = parse_iso(date) else { return false };
    let (y, m, _) = crate::trading::calendar::civil_from_days(d);
    REBALANCE_MONTHS.contains(&m) && rebalance_date(y, m) == date
}

/// One row of a targets file.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub rebalance_date: String,
    pub ticker: String,
    pub rank: usize,
    pub weight: f64,
    pub written_by: String,
}

/// A GitHub login: letters, digits and single hyphens, 1 to 39 characters, not starting or ending with a hyphen.
pub fn is_login(s: &str) -> bool {
    !s.is_empty() && s.len() <= 39 && !s.starts_with('-') && !s.ends_with('-') && !s.contains("--") && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The tickers of the universe file (comments and blank lines dropped).
pub fn parse_universe(text: &str) -> HashSet<String> {
    text.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// The targets of a file of `date`, checked (6 g). The date must be a rebalance date of rule 4 or `first_build` (the first-build date of the
/// order task). Refused: another header or a column too many or too few (a price column is refused), a row of another date, more than 20 names,
/// a weight above 5%, a sum above 100%, a negative weight (a short), a duplicate, a ticker outside the universe, a written_by that is not a login.
pub fn parse_targets(text: &str, date: &str, universe: &HashSet<String>, first_build: Option<&str>) -> Result<Vec<Target>, String> {
    let file = targets_path(date);
    let bad = |why: String| Err(format!("{file}: {why} (6 g: the targets file is refused; no order)"));
    if !(is_rebalance_date(date) || first_build == Some(date)) {
        return bad(format!("the date {date} is not a rebalance date of the rule (the first trading day on or after the 20th of March, May, August or November) and not the first-build date of the order task ({})", first_build.unwrap_or("not set")));
    }
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    match lines.next() {
        Some(h) if h.trim() == TARGETS_HEADER => {}
        other => return bad(format!("the header is {:?}, not '{TARGETS_HEADER}' (no price, no P50, no broker id)", other.unwrap_or(""))),
    }
    let mut out: Vec<Target> = vec![];
    for (n, l) in lines.enumerate() {
        let f: Vec<&str> = l.split(',').map(str::trim).collect();
        if f.len() != 5 {
            return bad(format!("row {}: {} columns, not 5", n + 1, f.len()));
        }
        if f[0] != date {
            return bad(format!("row {}: the date {} is not the date of the file", n + 1, f[0]));
        }
        let ticker = f[1].to_string();
        if !universe.contains(&ticker) {
            return bad(format!("{ticker} is not in {UNIVERSE_FILE}"));
        }
        if out.iter().any(|t| t.ticker == ticker) {
            return bad(format!("{ticker} is in the file twice"));
        }
        let rank = f[2].parse::<usize>().map_err(|_| format!("{file}: row {}: the rank '{}' is not a whole number", n + 1, f[2]))?;
        let weight = f[3].parse::<f64>().ok().filter(|w| w.is_finite()).ok_or_else(|| format!("{file}: row {}: the weight '{}' is not a number", n + 1, f[3]))?;
        if weight < 0.0 {
            return bad(format!("{ticker} has the weight {weight}: a short (long only)"));
        }
        if weight > MAX_WEIGHT + 1e-9 {
            return bad(format!("{ticker} has the weight {weight}, above {MAX_WEIGHT}"));
        }
        if !is_login(f[4]) {
            return bad(format!("row {}: written_by '{}' is not a GitHub login", n + 1, f[4]));
        }
        out.push(Target { rebalance_date: f[0].to_string(), ticker, rank, weight, written_by: f[4].to_string() });
    }
    if out.len() > MAX_NAMES {
        return bad(format!("{} names, more than {MAX_NAMES}", out.len()));
    }
    let sum: f64 = out.iter().map(|t| t.weight).sum();
    if sum > 1.0 + 1e-9 {
        return bad(format!("the weights sum to {sum}, above 100%"));
    }
    if out.is_empty() {
        return bad("no name".into());
    }
    Ok(out)
}

/// `fa algo targets`: the CSV of `fa dcf sleeve` (`rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight`) to the targets
/// form. The price columns are dropped. A CSV with another header, or a login that is not one, is refused.
pub fn from_sleeve_csv(text: &str, written_by: &str) -> Result<String, String> {
    if !is_login(written_by) {
        return Err(format!("--written-by '{written_by}' is not a GitHub login"));
    }
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    if lines.next().map(str::trim) != Some(crate::dcf::sleeve::CSV_HEADER) {
        return Err(format!("the CSV of fa dcf sleeve starts with '{}'", crate::dcf::sleeve::CSV_HEADER));
    }
    let mut out = format!("{TARGETS_HEADER}\n");
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        if f.len() != 8 {
            return Err(format!("a row of the CSV has {} columns, not 8: {l}", f.len()));
        }
        out.push_str(&format!("{},{},{},{},{written_by}\n", f[0], f[1], f[2], f[7]));
    }
    Ok(out)
}

/// The latest targets date on or before `today` among the file names of the folder (`targets-<date>.csv`).
pub fn latest_targets_date(names: &[String], today: &str) -> Option<String> {
    names
        .iter()
        .filter_map(|n| n.rsplit('/').next()?.strip_prefix("targets-")?.strip_suffix(".csv").map(String::from))
        .filter(|d| parse_iso(d).is_some() && d.as_str() <= today)
        .max()
}

/// 6 g: is `today` an order day of the targets of `date`? `Some(0)`: the date itself (the rebalance date or the first-build day); `Some(1..=3)`:
/// one of the next 3 market days (for the names that did not fill). `None`: no new order today.
pub fn order_day(date: &str, today: &str) -> Option<i32> {
    let (d, t) = (parse_iso(date)?, parse_iso(today)?);
    if !is_session(t) || t < d {
        return None;
    }
    (0..=EXTRA_ORDER_DAYS).find(|k| session_offset(d, *k, true) == t)
}

/// 6 g: the cap of an order day for `open_names` names whose target is not the held position.
pub fn order_day_cap(open_names: usize) -> usize {
    (CAP_PER_NAME * open_names + CAP_EXTRA).min(CAP_MAX)
}

/// The size rule that applied to a name (the journal says it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SizeRule {
    /// A fractional quantity in a limit day order (a fractionable name).
    FractionalLimit,
    /// Whole shares: the name is not fractionable, its flag was not readable (fail closed), or the broker rejected its fractional order.
    WholeShares,
}

impl SizeRule {
    pub fn text(self) -> &'static str {
        match self {
            SizeRule::FractionalLimit => "fractional limit (6 g: fractionable, rounded down to 4 decimals)",
            SizeRule::WholeShares => "whole shares (6 g: not fractionable, flag not read, or a fractional reject before; the nearest share, never above 5% of the sleeve)",
        }
    }
}

/// The target quantity of a name: `weight x sleeve value / price`. A fractional quantity is rounded down to 4 decimals. Whole shares are the
/// nearest whole number, rounded down when the nearest is above 5% of the sleeve value.
pub fn target_qty(weight: f64, sleeve_value: f64, price: f64, rule: SizeRule) -> f64 {
    if !(price > 0.0 && sleeve_value > 0.0 && weight > 0.0) {
        return 0.0;
    }
    let raw = weight * sleeve_value / price;
    match rule {
        SizeRule::FractionalLimit => {
            let k = 10f64.powi(FRACTION_DECIMALS);
            ((raw * k) + 1e-9).floor() / k
        }
        SizeRule::WholeShares => {
            let near = raw.round();
            if near * price > MAX_WEIGHT * sleeve_value + 1e-9 {
                (MAX_WEIGHT * sleeve_value / price + 1e-9).floor()
            } else {
                near
            }
        }
    }
}

/// The size rule of a name: fractional only when the asset flag says `fractionable = true` (read from `GET /v2/assets/{symbol}`; `None`: not
/// readable, so whole shares) and no fractional order of the name was rejected on an earlier order day.
pub fn size_rule(fractionable: Option<bool>, rejected_before: bool) -> SizeRule {
    if fractionable == Some(true) && !rejected_before {
        SizeRule::FractionalLimit
    } else {
        SizeRule::WholeShares
    }
}

/// One step of the close of a position (a stop, `fa algo close` or a sell of the rule).
#[derive(Debug, Clone, PartialEq)]
pub enum CloseStep {
    /// A limit sell of the held quantity at least at the bid.
    Limit(f64),
    /// After a rejected fractional limit sell: the whole shares with a limit sell.
    WholeLimit(f64),
    /// After a rejected fractional limit sell: the part below one share with ONE market day order between 09:35 and 15:55 (the only market
    /// order that the controls permit).
    MarketPart(f64),
}

impl CloseStep {
    pub fn text(&self) -> String {
        match self {
            CloseStep::Limit(q) => format!("limit sell of the held {q} at least at the bid"),
            CloseStep::WholeLimit(q) => format!("whole-share fallback: limit sell of {q} at least at the bid"),
            CloseStep::MarketPart(q) => format!("market close of the part {q} below one share (one market day order, 09:35 to 15:55)"),
        }
    }
}

/// The close of a held quantity: first one limit sell of all of it; after the broker rejected a fractional limit sell, the whole shares with a
/// limit sell and the part below one share with one market order.
pub fn close_steps(held: f64, fractional_limit_rejected: bool) -> Vec<CloseStep> {
    if held <= 0.0 {
        return vec![];
    }
    if !fractional_limit_rejected || held.fract().abs() < 1e-9 {
        return vec![CloseStep::Limit(held)];
    }
    let whole = held.trunc();
    let part = ((held - whole) * 1e4).round() / 1e4;
    let mut v = vec![];
    if whole >= 1.0 {
        v.push(CloseStep::WholeLimit(whole));
    }
    if part > 0.0 {
        v.push(CloseStep::MarketPart(part));
    }
    v
}

/// Is a market order of the part below one share allowed now? Only between 09:35 and 15:55 New York (seconds after midnight; the end moves
/// with an early close: `latest`), and only for a part below one share.
pub fn market_part_allowed(part: f64, tod: i64, earliest: i64, latest: i64) -> bool {
    part > 0.0 && part < 1.0 && tod >= earliest && tod < latest
}

/// The facts of an asset on the paper host (`GET /v2/assets/{symbol}`): `tradable` and `fractionable`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssetFacts {
    pub tradable: bool,
    pub fractionable: bool,
}

/// The asset facts of a reply. A reply with no boolean `tradable` or `fractionable` is an error (fail closed).
pub fn parse_asset(v: &serde_json::Value) -> Result<AssetFacts, String> {
    match (v["tradable"].as_bool(), v["fractionable"].as_bool()) {
        (Some(tradable), Some(fractionable)) => Ok(AssetFacts { tradable, fractionable }),
        _ => Err("the asset reply has no tradable or fractionable flag".into()),
    }
}

/// Why a name of the list cannot be traded (Fundamental Research, 2026-12-01: the skip happens when the LIST is made, not in the order code):
/// not tradable, or not fractionable with one share above 5% of the sleeve. `None`: the name can be traded.
pub fn untradable_reason(facts: AssetFacts, price: f64, sleeve_value: f64) -> Option<String> {
    if !facts.tradable {
        return Some("not tradable at the broker".into());
    }
    if !facts.fractionable && price > MAX_WEIGHT * sleeve_value {
        return Some(format!("not fractionable, and one share ({price:.2} USD) is above 5% of the sleeve ({:.2} USD)", MAX_WEIGHT * sleeve_value));
    }
    None
}

/// `fa algo targets --check-assets`: the names of the list that cannot be traded, each with its reason, and the `--exclude` list for a rerun of
/// `fa dcf sleeve`. A name whose facts or close cannot be read is in the list too (fail closed).
pub fn check_list(names: &[String], facts: &mut dyn FnMut(&str) -> Result<AssetFacts, String>, close: &mut dyn FnMut(&str) -> Result<f64, String>, sleeve_value: f64) -> (Vec<(String, String)>, String) {
    let mut out = vec![];
    for n in names {
        let r = facts(n).and_then(|f| close(n).map(|c| (f, c)));
        match r {
            Ok((f, c)) => {
                if let Some(why) = untradable_reason(f, c, sleeve_value) {
                    out.push((n.clone(), why));
                }
            }
            Err(e) => out.push((n.clone(), format!("not checked ({e}): fail closed"))),
        }
    }
    let exclude = out.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(",");
    (out, exclude)
}

/// One order of the plan of a day for one name.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedOrder {
    pub ticker: String,
    pub sell: bool,
    pub qty: f64,
    pub rule: SizeRule,
}

/// The plan of an order day: for each name, the target quantity against the held quantity (the sleeve's ledger); the names held and not in
/// the file are sold in full. Sells first, then buys; one order a name. A name whose difference is below the smallest step (0.0001 share for a
/// fractional name, 1 share in whole shares) needs no order. Only names in the file are bought. A name of the file that is not tradable, or not
/// fractionable with one share above 5% of the sleeve (`facts`), gets no order and an ALERT line: the order code never picks a replacement.
pub fn plan(targets: &[Target], held: &[(String, f64)], sleeve_value: f64, price: &dyn Fn(&str) -> Option<f64>, rule: &dyn Fn(&str) -> SizeRule, facts: &dyn Fn(&str) -> Option<AssetFacts>) -> (Vec<PlannedOrder>, Vec<String>) {
    let (mut sells, mut buys, mut notes) = (vec![], vec![], vec![]);
    for (t, q) in held.iter().filter(|(t, q)| *q > 0.0 && !targets.iter().any(|x| &x.ticker == t)) {
        sells.push(PlannedOrder { ticker: t.clone(), sell: true, qty: *q, rule: if q.fract().abs() < 1e-9 { SizeRule::WholeShares } else { SizeRule::FractionalLimit } });
    }
    for x in targets {
        let Some(p) = price(&x.ticker) else {
            notes.push(format!("{}: no price: no order today", x.ticker));
            continue;
        };
        if let Some(why) = facts(&x.ticker).and_then(|f| untradable_reason(f, p, sleeve_value)) {
            notes.push(format!("ALERT: {} of the targets of {}: {why}: no order (the list is made again with --exclude; the order code picks no replacement)", x.ticker, x.rebalance_date));
            continue;
        }
        let r = rule(&x.ticker);
        let want = target_qty(x.weight, sleeve_value, p, r);
        let have = held.iter().find(|(t, _)| t == &x.ticker).map_or(0.0, |h| h.1);
        let step = if r == SizeRule::FractionalLimit { 1e-4 } else { 1.0 };
        let diff = want - have;
        if diff.abs() + 1e-9 < step {
            continue;
        }
        let o = PlannedOrder { ticker: x.ticker.clone(), sell: diff < 0.0, qty: (diff.abs() * 1e4).round() / 1e4, rule: r };
        if o.sell {
            sells.push(o);
        } else {
            buys.push(o);
        }
    }
    sells.extend(buys);
    (sells, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uni() -> HashSet<String> {
        ["AAA", "BBB", "CCC", "DDD"].iter().map(|s| s.to_string()).collect()
    }

    fn file(date: &str, rows: &[(&str, f64)]) -> String {
        let mut s = format!("{TARGETS_HEADER}\n");
        for (k, (t, w)) in rows.iter().enumerate() {
            s.push_str(&format!("{date},{t},{},{w},louellet-git\n", k + 1));
        }
        s
    }

    #[test]
    fn the_rebalance_dates_of_rule_4_are_the_first_trading_day_on_or_after_the_20th() {
        // 2026-11-20 is a Friday; 2027-03-20 is a Saturday (the Monday 22nd); 2026-12-21 is not a rebalance month.
        assert_eq!(rebalance_date(2026, 11), "2026-11-20");
        assert_eq!(rebalance_date(2027, 3), "2027-03-22");
        assert!(is_rebalance_date("2026-11-20") && is_rebalance_date("2027-03-22"));
        assert!(!is_rebalance_date("2027-03-20") && !is_rebalance_date("2026-12-21") && !is_rebalance_date("2026-11-23"));
    }

    #[test]
    fn the_date_check_of_the_targets_file() {
        let ok = file("2027-03-22", &[("AAA", 0.05), ("BBB", 0.05)]);
        assert_eq!(parse_targets(&ok, "2027-03-22", &uni(), None).unwrap().len(), 2);
        // Not a rebalance date: refused, unless it is the first-build date of the task.
        let first = file("2026-12-02", &[("AAA", 0.05)]);
        assert!(parse_targets(&first, "2026-12-02", &uni(), None).unwrap_err().contains("not a rebalance date"));
        assert!(parse_targets(&first, "2026-12-02", &uni(), Some("2026-12-02")).is_ok());
        assert!(parse_targets(&first, "2026-12-02", &uni(), Some("2026-12-03")).is_err());
        // A row of another date than the file.
        assert!(parse_targets(&file("2027-03-19", &[("AAA", 0.05)]), "2027-03-22", &uni(), None).unwrap_err().contains("not the date of the file"));
    }

    #[test]
    fn a_targets_file_outside_6g_is_refused() {
        let d = "2027-03-22";
        let refused = |text: String, want: &str| {
            let e = parse_targets(&text, d, &uni(), None).unwrap_err();
            assert!(e.contains(want), "{want}: {e}");
        };
        refused(file(d, &[("AAA", 0.051)]), "above 0.05");
        refused(file(d, &[("AAA", -0.01)]), "a short");
        refused(file(d, &[("AAA", 0.05), ("AAA", 0.05)]), "twice");
        refused(file(d, &[("ZZZ", 0.05)]), "not in");
        refused(format!("rebalance_date,ticker,rank,weight,written_by,close\n{d},AAA,1,0.05,louellet-git,10.0\n"), "the header");
        refused(file(d, &[("AAA", 0.05)]).replace("louellet-git", "not a login!"), "not a GitHub login");
        let big: HashSet<String> = (0..21).map(|k| format!("T{k}")).collect();
        let rows: Vec<(String, f64)> = (0..21).map(|k| (format!("T{k}"), 0.04)).collect();
        let text = file(d, &rows.iter().map(|(t, w)| (t.as_str(), *w)).collect::<Vec<_>>());
        assert!(parse_targets(&text, d, &big, None).unwrap_err().contains("more than 20"));
        // A sum above 100% needs more than 20 names at 5%: the count check comes first; with the names of a test universe the sum check acts alone.
        let rows: Vec<(String, f64)> = (0..20).map(|k| (format!("T{k}"), 0.05)).collect();
        let mut text = file(d, &rows.iter().map(|(t, w)| (t.as_str(), *w)).collect::<Vec<_>>());
        assert!(parse_targets(&text, d, &big, None).is_ok(), "20 x 5% = 100%");
        text = text.replacen("0.05", "0.0500001", 1);
        assert!(parse_targets(&text, d, &big, None).is_err(), "above 5% or above 100%");
    }

    #[test]
    fn fa_algo_targets_drops_the_price_columns() {
        let csv = format!("{}\n2027-03-22,AAA,1,120.5000,100.0000,1.205000,2000000000,0.0500\n2027-03-22,BBB,2,50.0000,45.0000,1.111111,900000000,0.0500\n", crate::dcf::sleeve::CSV_HEADER);
        let out = from_sleeve_csv(&csv, "louellet-git").unwrap();
        assert_eq!(out, format!("{TARGETS_HEADER}\n2027-03-22,AAA,1,0.0500,louellet-git\n2027-03-22,BBB,2,0.0500,louellet-git\n"));
        assert!(!out.contains("120.5") && !out.contains("100.0000"));
        assert_eq!(parse_targets(&out, "2027-03-22", &uni(), None).unwrap()[1].ticker, "BBB");
        assert!(from_sleeve_csv(&csv, "bad login").is_err());
        assert!(from_sleeve_csv("a,b\n", "louellet-git").is_err());
    }

    #[test]
    fn the_cap_on_an_order_day_and_on_another_day() {
        // Order day 2027-03-22 (Monday) and the next 3 market days; then no new order.
        assert_eq!(order_day("2027-03-22", "2027-03-22"), Some(0));
        assert_eq!(order_day("2027-03-22", "2027-03-25"), Some(3));
        assert_eq!(order_day("2027-03-22", "2027-03-26"), None, "the 5th market day");
        assert_eq!(order_day("2027-03-22", "2027-03-27"), None, "a Saturday");
        assert_eq!(order_day("2027-03-22", "2027-03-19"), None, "before the date");
        // Good Friday 2027-03-26 is a holiday: the 3rd extra market day of a rebalance of Tuesday 2027-03-23 is Monday 2027-03-29.
        assert_eq!(order_day("2027-03-23", "2027-03-29"), Some(3));
        assert_eq!(order_day_cap(20), 44);
        assert_eq!(order_day_cap(3), 10);
        assert_eq!(order_day_cap(0), 4);
        assert_eq!(latest_targets_date(&["trading/runs/dcf-sleeve-paper-v1/targets-2026-12-02.csv".into(), "targets-2027-03-22.csv".into(), "README.md".into()], "2027-03-24"), Some("2027-03-22".into()));
        assert_eq!(latest_targets_date(&["targets-2027-03-22.csv".into()], "2027-03-21"), None);
    }

    #[test]
    fn the_size_of_a_name_and_a_fractional_reject_that_becomes_whole_shares() {
        // Invented: a sleeve of 20,000 USD, 5% a name = 1,000 USD.
        assert_eq!(target_qty(0.05, 20_000.0, 300.0, SizeRule::FractionalLimit), 3.3333);
        assert_eq!(size_rule(Some(true), false), SizeRule::FractionalLimit);
        // The broker rejected the fractional order: the next order day sends whole shares, the nearest (3.33 -> 3).
        assert_eq!(size_rule(Some(true), true), SizeRule::WholeShares);
        assert_eq!(target_qty(0.05, 20_000.0, 300.0, SizeRule::WholeShares), 3.0);
        // The nearest is 4 (3.6), but 4 x 280 = 1,120 is above 5% of the sleeve: rounded down to 3.
        assert_eq!(target_qty(0.05, 20_000.0, 280.0, SizeRule::WholeShares), 3.0);
        // A flag that is not readable: whole shares (fail closed). One share above 5% of the sleeve: 0 shares (no skip rule in the rule file).
        assert_eq!(size_rule(None, false), SizeRule::WholeShares);
        assert_eq!(target_qty(0.05, 20_000.0, 1_500.0, SizeRule::WholeShares), 0.0);
        assert!(SizeRule::WholeShares.text().contains("whole shares") && SizeRule::FractionalLimit.text().contains("fractional limit"));
    }

    #[test]
    fn the_plan_sells_first_buys_only_names_of_the_file_and_one_order_a_name() {
        let t = |x: &str, w: f64| Target { rebalance_date: "2027-03-22".into(), ticker: x.into(), rank: 1, weight: w, written_by: "louellet-git".into() };
        let targets = vec![t("AAA", 0.05), t("BBB", 0.05)];
        let held = vec![("CCC".to_string(), 2.5), ("BBB".to_string(), 5.0)];
        let px = |x: &str| match x {
            "AAA" => Some(100.0),
            "BBB" => Some(250.0),
            _ => None,
        };
        let ok = |_: &str| Some(AssetFacts { tradable: true, fractionable: true });
        let (p, notes) = plan(&targets, &held, 20_000.0, &px, &|_| SizeRule::FractionalLimit, &ok);
        assert!(notes.is_empty());
        // CCC is not in the file: sold in full; BBB is above its target 4: sell 1; AAA: buy 10. Sells first.
        assert_eq!(p.iter().map(|o| (o.ticker.as_str(), o.sell, o.qty)).collect::<Vec<_>>(), vec![("CCC", true, 2.5), ("BBB", true, 1.0), ("AAA", false, 10.0)]);
        let names: HashSet<&str> = p.iter().map(|o| o.ticker.as_str()).collect();
        assert_eq!(names.len(), p.len(), "one order a name");
        // A name with no price gets no order today.
        let (p, notes) = plan(&[t("DDD", 0.05)], &[], 20_000.0, &px, &|_| SizeRule::WholeShares, &ok);
        assert!(p.is_empty() && notes[0].contains("no price"));
        // At order time: a name that is not tradable, or not fractionable with one share above 5% of the sleeve: no order, an ALERT line, no
        // replacement. AAA costs 100 (0.5% of 20,000): not fractionable is fine; BBB is not tradable.
        let facts = |x: &str| Some(AssetFacts { tradable: x != "BBB", fractionable: false });
        let (p, notes) = plan(&targets, &[], 20_000.0, &px, &|_| SizeRule::WholeShares, &facts);
        assert_eq!(p.iter().map(|o| o.ticker.as_str()).collect::<Vec<_>>(), ["AAA"]);
        assert!(notes.iter().any(|n| n.starts_with("ALERT: BBB") && n.contains("not tradable")), "{notes:?}");
        let (p, notes) = plan(&[t("AAA", 0.05)], &[], 1_000.0, &px, &|_| SizeRule::WholeShares, &|_| Some(AssetFacts { tradable: true, fractionable: false }));
        assert!(p.is_empty() && notes[0].contains("above 5% of the sleeve"), "one share of 100 is above 5% of 1,000: {notes:?}");
    }

    #[test]
    fn the_list_check_names_each_name_that_cannot_be_traded_and_gives_the_exclude_list() {
        // Invented: a sleeve of 20,000 USD (5% = 1,000). AAA: 1,500 a share, not fractionable; BBB: not tradable; CCC: fine; DDD: no reply.
        let names: Vec<String> = ["AAA", "BBB", "CCC", "DDD"].iter().map(|s| s.to_string()).collect();
        let mut facts = |x: &str| match x {
            "AAA" => Ok(AssetFacts { tradable: true, fractionable: false }),
            "BBB" => Ok(AssetFacts { tradable: false, fractionable: true }),
            "CCC" => Ok(AssetFacts { tradable: true, fractionable: false }),
            _ => Err("HTTP 500".to_string()),
        };
        let mut close = |x: &str| Ok(if x == "AAA" { 1_500.0 } else { 100.0 });
        let (bad, exclude) = check_list(&names, &mut facts, &mut close, 20_000.0);
        assert_eq!(exclude, "AAA,BBB,DDD");
        assert!(bad[0].1.contains("not fractionable") && bad[1].1.contains("not tradable") && bad[2].1.contains("fail closed"), "{bad:?}");
        assert!(parse_asset(&serde_json::json!({"tradable": true, "fractionable": false})).is_ok());
        assert!(parse_asset(&serde_json::json!({"tradable": true})).is_err());
    }

    #[test]
    fn the_close_of_a_fractional_position_after_a_rejected_fractional_limit_sell() {
        assert_eq!(close_steps(3.4567, false), vec![CloseStep::Limit(3.4567)]);
        let steps = close_steps(3.4567, true);
        assert_eq!(steps, vec![CloseStep::WholeLimit(3.0), CloseStep::MarketPart(0.4567)]);
        assert!(steps[1].text().contains("market close of the part"));
        assert_eq!(close_steps(0.25, true), vec![CloseStep::MarketPart(0.25)]);
        assert_eq!(close_steps(4.0, true), vec![CloseStep::Limit(4.0)], "a whole position needs no market part");
        // The market order of the part: only between 09:35 and 15:55, and only below one share.
        let (open, last) = (9 * 3600 + 35 * 60, 15 * 3600 + 55 * 60);
        assert!(market_part_allowed(0.4567, 10 * 3600, open, last));
        assert!(!market_part_allowed(0.4567, 9 * 3600 + 34 * 60, open, last) && !market_part_allowed(0.4567, last, open, last));
        assert!(!market_part_allowed(1.0, 10 * 3600, open, last));
    }
}
