//! `fa portfolio trades`: the trade simulator of the trade-level backtest (ticket `T-20261121-trade-level-backtest`, chain row V5).
//!
//! A rule reads the panel row of the date `t` of one ticker (the close of the day before and the quantiles of the model)
//! and the daily bars from the day after `t` on, only to fill the trade. Only the weekly days of the panel are signal days
//! (the Friday, or the last trading day of the week). A trade enters at the OPEN of the first trading day after `t` (the
//! daily open of the price file, not an auction fill). It leaves at the first of: the target, the stop, the time limit.
//! Exits use the daily bars:
//!
//! - long: a gap of the open at or below the stop leaves at the open (reason `stop`); a gap of the open at or above the
//!   target leaves at the open (`target`); the day low at or below the stop leaves at the stop; the day high at or above
//!   the target leaves at the target. Short: the mirror (the high at or above the stop, the low at or below the target).
//! - a day that reaches both the stop and the target counts as the stop (the bars do not give the order: the adverse one).
//! - the entry day is checked too: the orders work from the open.
//! - the time limit is the close of the first trading day on or after `entry day + 7 * max_weeks` days (`time`).
//! - a trade whose target is already reached by the entry open (the signal is old) is not made (counted as `no_room`).
//! - a trade that has no exit before the data of the ticker ends is not in the result (counted as `unresolved`).
//! - one trade at a time for each ticker and rule: a new trade enters after the exit day of the last one.
//! - a row with the quantile of the entry (or the target) missing gives no signal.
//!
//! Return (on the entry price, `c` = cost_bp / 10,000 on each side): long `exit (1 - c) / (entry (1 + c)) - 1`; short
//! `(entry (1 - c) - exit (1 + c)) / entry - borrow_bp / 10,000 * days / 365` (`days` = calendar days held). The borrow
//! fee is an input (`--borrow-bp`, default 50 a year, an ASSUMPTION: the store has no borrow-fee data).
//!
//! The excess of a trade (spec "THE MEASURE" of `trade-walkforward-v1`): its return after cost less the return of the equal
//! weight of the scored names of the same panel date over the same days (`EwIndex`), with the sign of the side.
//!
//! The simulator is a function of the panel rows and the bars: no hidden state, the rules run in parallel.

use super::cli::{check_options, day_of, opt, refuse_existing, write_new};
use super::harness::{self, sha256_hex, LastDay};
use super::panel::{check_use, read_panel, Header, PanelRow, Provenance, Want};
use super::strategies::shuffle_permutation;
use super::{rebalance_days, Rebalance};
use crate::dcf::stats::{percentile, sorted_copy};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa portfolio trades --panel PANEL --cache DIR --rules RULES --out TRADES [--summary FILE] [--borrow-bp N] [--shuffle SEED] [--end D]
  The trade simulator. For each rule of the grid (a TOML list), each ticker, each weekly day of the panel: a signal from the
  panel row of that day only; the trade enters at the OPEN of the first trading day after the panel day (the daily open of the
  price file, not an auction fill) and leaves at the first of the target, the stop and the time limit. The daily bars are
  read from the entry day on, only to fill the trade. Rules run in parallel. No network. A file is never replaced.
  --panel PANEL      the file of `fa portfolio panel`. It is refused if its code, store or split table is not the current one.
  --cache DIR        the data store, for the daily bars and the SPY calendar (default <repo>/data/raw)
  --rules RULES      TOML: one [[rule]] table for each rule, with the fields
                       id            text, optional (default r0001, r0002, ... in the order of the file)
                       side          \"long\" or \"short\"
                       entry_long_q  \"P10\", \"P25\" or \"P50\": long if the close of the day before is at or below this quantile
                                     of the value (needed for a long rule)
                       entry_short_q \"P50\", \"P75\" or \"P90\": short if the close is at or above it (needed for a short rule)
                       target        \"p50\" (the P50 of the entry row), \"mean\" (the mean of the entry row) or a number: the
                                     move from the entry price, 0.15 = 15% (up for a long, down for a short)
                       stop          a number, the loss from the entry price (0.2 = 20%), or \"none\" (default)
                       max_weeks     the time limit in weeks from the entry day
                       cost_bp       cost on each side, in basis points
                       borrow_bp     the borrow fee of a short, basis points a year (default: --borrow-bp)
                     The grid of the hypothesis trade-walkforward-v1: trading/hypotheses/data/trade-walkforward-v1-rules.toml
  --out TRADES       one row for each trade: rule, ticker, side, signal date, entry date and price, exit date and price,
                     reason (target, stop, time), days, return after cost (and the borrow fee), the return of the equal weight
                     of the scored names of the signal day over the same days, and the excess. One header, one footer line.
  --summary FILE     one row for each rule: the count, the mean return of a trade, the mean excess, the hit rate, the mean days,
                     the return for a year of capital (365 * the sum of the returns / the sum of the days), the P10 and the P5 of
                     the return of a trade, the signals not made (no_room), the signals with no target value (no_target) and
                     the trades with no exit in the data (unresolved)
  --borrow-bp N (50) the borrow fee of a short, basis points a year. An ASSUMPTION (general collateral): the store has no
                     borrow-fee data. A rule can set its own.
  --shuffle SEED     the PLACEBO run (P2 of the hypothesis): on each signal day, the value bundle (P10 to P90 and the mean, each
                     over the close of its own row) is permuted across the names (the same seeded permutation as
                     `fa portfolio backtest --shuffle`). The signal has no information, so the excess is noise. The header
                     holds the seed: `fa portfolio walkforward --placebo-trades` needs it.
  --end D            the last day of the run: no panel row and no bar after it is used (a trade with no exit by then counts as unresolved,
                     so the last weeks have too many quick exits). The header holds it as trades_end.
  --read-window ID --read-reason TEXT   as for backtest: the windows of trade-walkforward, value-rank and value-rank-weekly
                     (the same signal) apply. The command refuses a run that reaches one and does not name it, before it reads a bar. With no --end,
                     the run ends on the day before the first window that the call does not name.
  Limits: the daily bars only (a stop or a target that the day range touches is filled at its price: no queue, no slippage
  beyond the cost); price returns (no dividend, a short pays none); today's list of tickers (survivorship).";

/// A daily bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub day: i64,
    pub o: f64,
    pub h: f64,
    pub l: f64,
    pub c: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Long,
    Short,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    P50,
    Mean,
    /// The move from the entry price, as a fraction.
    Pct(f64),
}

/// A rule of the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: String,
    pub side: Side,
    /// The quantile of the entry: 0 = P10, 1 = P25, 2 = P50, 3 = P75, 4 = P90 (`quantile`).
    pub entry_q: usize,
    pub target: Target,
    pub stop: Option<f64>,
    pub max_weeks: u32,
    pub cost_bp: f64,
    pub borrow_bp: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    id: Option<String>,
    side: String,
    entry_long_q: Option<String>,
    entry_short_q: Option<String>,
    target: toml::Value,
    stop: Option<toml::Value>,
    max_weeks: u32,
    cost_bp: f64,
    borrow_bp: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    rule: Vec<RawRule>,
}

fn quantile_index(text: &str, allowed: &[usize], what: &str) -> Result<usize, String> {
    let i = match text.to_ascii_uppercase().as_str() {
        "P10" => 0,
        "P25" => 1,
        "P50" => 2,
        "P75" => 3,
        "P90" => 4,
        _ => return Err(format!("{what} '{text}': P10, P25, P50, P75 or P90")),
    };
    if allowed.contains(&i) {
        Ok(i)
    } else {
        Err(format!("{what} '{text}' is not allowed here"))
    }
}

/// The quantile `i` (0 = P10 ... 4 = P90) of the value of a panel row. `None`: the cell is empty or not a positive price.
pub fn quantile(row: &PanelRow, i: usize) -> Option<f64> {
    let v = match i {
        0 => row.p10,
        1 => row.p25,
        2 => Some(row.p50),
        3 => row.p75,
        _ => row.p90,
    };
    v.filter(|x| x.is_finite())
}

/// Parse the TOML list of rules. `default_borrow_bp` fills a rule with no `borrow_bp`.
pub fn parse_rules(text: &str, default_borrow_bp: f64) -> Result<Vec<Rule>, String> {
    let raw: RawFile = toml::from_str(text).map_err(|e| format!("rules file: {e}"))?;
    let mut out: Vec<Rule> = Vec::new();
    for (k, r) in raw.rule.into_iter().enumerate() {
        let id = r.id.unwrap_or_else(|| format!("r{:04}", k + 1));
        if id.is_empty() || id.contains(|c: char| c == ',' || c.is_whitespace()) {
            return Err(format!("rule id '{id}': no comma and no space"));
        }
        if out.iter().any(|o| o.id == id) {
            return Err(format!("rule id '{id}' twice"));
        }
        let err = |m: &str| format!("rule {id}: {m}");
        let side = match r.side.as_str() {
            "long" => Side::Long,
            "short" => Side::Short,
            x => return Err(err(&format!("side '{x}': long or short"))),
        };
        let (own, other, own_name, allowed): (&Option<String>, &Option<String>, &str, &[usize]) = match side {
            Side::Long => (&r.entry_long_q, &r.entry_short_q, "entry_long_q", &[0, 1, 2]),
            Side::Short => (&r.entry_short_q, &r.entry_long_q, "entry_short_q", &[2, 3, 4]),
        };
        if other.is_some() {
            return Err(err("an entry quantile of the other side is set: it would be ignored"));
        }
        let entry_q = quantile_index(own.as_deref().ok_or_else(|| err(&format!("{own_name} is needed")))?, allowed, own_name).map_err(|e| err(&e))?;
        let target = match &r.target {
            toml::Value::String(s) if s.eq_ignore_ascii_case("p50") => Target::P50,
            toml::Value::String(s) if s.eq_ignore_ascii_case("mean") => Target::Mean,
            toml::Value::Float(x) if *x > 0.0 && x.is_finite() => Target::Pct(*x),
            toml::Value::Integer(x) if *x > 0 => Target::Pct(*x as f64),
            _ => return Err(err("target: \"p50\", \"mean\" or a positive number (the move as a fraction)")),
        };
        let stop = match &r.stop {
            None => None,
            Some(toml::Value::String(s)) if s.eq_ignore_ascii_case("none") => None,
            Some(toml::Value::Float(x)) if *x > 0.0 && x.is_finite() => Some(*x),
            Some(toml::Value::Integer(x)) if *x > 0 => Some(*x as f64),
            _ => return Err(err("stop: a positive number (the loss as a fraction) or \"none\"")),
        };
        if r.max_weeks == 0 {
            return Err(err("max_weeks is 1 or more"));
        }
        if !(0.0..=1000.0).contains(&r.cost_bp) {
            return Err(err("cost_bp is 0 to 1000"));
        }
        let borrow_bp = r.borrow_bp.unwrap_or(default_borrow_bp);
        if !(0.0..=10_000.0).contains(&borrow_bp) {
            return Err(err("borrow_bp is 0 to 10000"));
        }
        out.push(Rule { id, side, entry_q, target, stop, max_weeks: r.max_weeks, cost_bp: r.cost_bp, borrow_bp });
    }
    if out.is_empty() {
        return Err("rules file: no [[rule]]".into());
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Target,
    Stop,
    Time,
}

impl Reason {
    pub fn name(self) -> &'static str {
        match self {
            Reason::Target => "target",
            Reason::Stop => "stop",
            Reason::Time => "time",
        }
    }

    pub fn parse(s: &str) -> Option<Reason> {
        [Reason::Target, Reason::Stop, Reason::Time].into_iter().find(|r| r.name() == s)
    }
}

/// The exit of a trade that entered at the open of `bars[i0]`: the first of the stop, the target and the time limit, with
/// the rules of the module text. `target` and `stop` are prices (`stop` on the loss side of the entry). The index of the exit
/// bar, the exit price and the reason; `None` if the data ends first.
pub fn fill(bars: &[Bar], i0: usize, long: bool, target: f64, stop: Option<f64>, limit_day: i64) -> Option<(usize, f64, Reason)> {
    for (i, b) in bars.iter().enumerate().skip(i0) {
        if long {
            if i > i0 {
                if stop.is_some_and(|s| b.o <= s) {
                    return Some((i, b.o, Reason::Stop));
                }
                if b.o >= target {
                    return Some((i, b.o, Reason::Target));
                }
            }
            if let Some(s) = stop.filter(|s| b.l <= *s) {
                return Some((i, s, Reason::Stop));
            }
            if b.h >= target {
                return Some((i, target, Reason::Target));
            }
        } else {
            if i > i0 {
                if stop.is_some_and(|s| b.o >= s) {
                    return Some((i, b.o, Reason::Stop));
                }
                if b.o <= target {
                    return Some((i, b.o, Reason::Target));
                }
            }
            if let Some(s) = stop.filter(|s| b.h >= *s) {
                return Some((i, s, Reason::Stop));
            }
            if b.l <= target {
                return Some((i, target, Reason::Target));
            }
        }
        if b.day >= limit_day {
            return Some((i, b.c, Reason::Time));
        }
    }
    None
}

/// The return of a trade after the cost on each side and, for a short, the borrow fee for the calendar days held.
pub fn trade_return(long: bool, entry: f64, exit: f64, cost_bp: f64, borrow_bp: f64, days: i64) -> f64 {
    let c = cost_bp / 1e4;
    if long {
        exit * (1.0 - c) / (entry * (1.0 + c)) - 1.0
    } else {
        (entry * (1.0 - c) - exit * (1.0 + c)) / entry - borrow_bp / 1e4 * days as f64 / 365.0
    }
}

/// The return of a trade that is still open, marked to the price `mark` of the day `days` calendar days after the entry: the
/// cost of the entry side and, for a short, the borrow fee to that day. The cost of the exit side is not paid yet.
pub fn mark_return(long: bool, entry: f64, mark: f64, cost_bp: f64, borrow_bp: f64, days: i64) -> f64 {
    let c = cost_bp / 1e4;
    if long {
        mark / (entry * (1.0 + c)) - 1.0
    } else {
        (entry * (1.0 - c) - mark) / entry - borrow_bp / 1e4 * days as f64 / 365.0
    }
}

/// One ticker: its panel rows (by date) and its bars (by day), and for each row the first bar after the panel date.
#[derive(Debug, Clone)]
pub struct TickerData {
    pub ticker: String,
    pub bars: Vec<Bar>,
    pub rows: Vec<PanelRow>,
    /// The index of the bar of the entry (the first trading day after the panel date, at most 7 days later), if any.
    pub entry: Vec<Option<usize>>,
}

/// A bar is usable if the four prices are finite and above 0.
fn good(b: &Bar) -> bool {
    [b.o, b.h, b.l, b.c].iter().all(|x| x.is_finite() && *x > 0.0)
}

/// Group the rows by ticker and bind the bars. A ticker with no bar is left out.
pub fn build_data(rows: Vec<PanelRow>, bars: &BTreeMap<String, Vec<Bar>>) -> Vec<TickerData> {
    let mut by: BTreeMap<String, Vec<PanelRow>> = BTreeMap::new();
    for r in rows {
        by.entry(r.ticker.clone()).or_default().push(r);
    }
    by.into_iter()
        .filter_map(|(ticker, mut rows)| {
            let b: Vec<Bar> = bars.get(&ticker)?.iter().copied().filter(good).collect();
            if b.is_empty() {
                return None;
            }
            rows.sort_by_key(|r| r.date);
            let entry = rows
                .iter()
                .map(|r| {
                    let i = b.partition_point(|x| x.day <= r.date);
                    b.get(i).filter(|x| x.day - r.date <= 7).map(|_| i)
                })
                .collect();
            Some(TickerData { ticker, bars: b, rows, entry })
        })
        .collect()
}

/// The rows of the weekly days only (`days` sorted).
pub fn weekly_rows(rows: Vec<PanelRow>, days: &[i64]) -> Vec<PanelRow> {
    rows.into_iter().filter(|r| days.binary_search(&r.date).is_ok()).collect()
}

/// The PLACEBO: on each date, permute the value bundle across the rows. The bundle is the ratio of each of P10, P25, P50, P75,
/// P90 and the mean to the close of its own row, so the scale of a price does not matter; a row gets the ratios of another row
/// times its own close. The permutation is `shuffle_permutation(n, seed, date)` of the rows of the date in the order of the ticker.
pub fn shuffle_values(rows: &mut [PanelRow], seed: u64) {
    rows.sort_by(|a, b| (a.date, &a.ticker).cmp(&(b.date, &b.ticker)));
    let mut start = 0;
    while start < rows.len() {
        let date = rows[start].date;
        let end = rows[start..].iter().position(|r| r.date != date).map_or(rows.len(), |k| start + k);
        let group = &mut rows[start..end];
        let ratios: Vec<[Option<f64>; 6]> = group
            .iter()
            .map(|r| {
                let over = |x: Option<f64>| x.map(|v| v / r.close).filter(|v| v.is_finite());
                [over(r.p10), over(r.p25), over(Some(r.p50)), over(r.p75), over(r.p90), over(r.mean)]
            })
            .collect();
        for (k, src) in shuffle_permutation(group.len(), seed, date).into_iter().enumerate() {
            let (r, q) = (&mut group[k], ratios[src]);
            let times = |x: Option<f64>| x.map(|v| v * r.close);
            r.p10 = times(q[0]);
            r.p25 = times(q[1]);
            r.p50 = times(q[2]).unwrap_or(f64::NAN);
            r.p75 = times(q[3]);
            r.p90 = times(q[4]);
            r.mean = times(q[5]);
            r.score = r.p50 / r.close;
        }
        start = end;
    }
}

/// The equal weight of the scored names of a panel date, for the measure of the excess. The bars of all tickers on the common
/// calendar (a day with no bar: NaN).
pub struct EwIndex {
    days: Vec<i64>,
    open: Vec<Vec<f64>>,
    close: Vec<Vec<f64>>,
    /// For each panel date, the indices (in the list of `TickerData`) of the names with a row on that date.
    members: BTreeMap<i64, Vec<usize>>,
}

impl EwIndex {
    pub fn new(data: &[TickerData]) -> EwIndex {
        let mut days: Vec<i64> = data.iter().flat_map(|d| d.bars.iter().map(|b| b.day)).collect();
        days.sort_unstable();
        days.dedup();
        let mut open = Vec::with_capacity(data.len());
        let mut close = Vec::with_capacity(data.len());
        let mut members: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for (k, d) in data.iter().enumerate() {
            let (mut o, mut c) = (vec![f64::NAN; days.len()], vec![f64::NAN; days.len()]);
            for b in &d.bars {
                if let Ok(i) = days.binary_search(&b.day) {
                    o[i] = b.o;
                    c[i] = b.c;
                }
            }
            open.push(o);
            close.push(c);
            for r in &d.rows {
                members.entry(r.date).or_default().push(k);
            }
        }
        EwIndex { days, open, close, members }
    }

    /// The mean over the scored names of the panel date of `close(exit day) / open(entry day) - 1`; the names with both prices
    /// only. `None`: no such name.
    pub fn ret(&self, date: i64, entry_day: i64, exit_day: i64) -> Option<f64> {
        let (e, x) = (self.days.binary_search(&entry_day).ok()?, self.days.binary_search(&exit_day).ok()?);
        let (mut sum, mut n) = (0.0, 0usize);
        for &k in self.members.get(&date)? {
            let r = self.close[k][x] / self.open[k][e] - 1.0;
            if r.is_finite() {
                sum += r;
                n += 1;
            }
        }
        (n > 0).then(|| sum / n as f64)
    }
}

/// One trade.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeRow {
    /// The index in the list of `TickerData`.
    pub ticker: usize,
    pub long: bool,
    pub signal: i64,
    pub entry_day: i64,
    pub entry_px: f64,
    pub exit_day: i64,
    pub exit_px: f64,
    pub reason: Reason,
    pub ret: f64,
    /// The return of the equal weight over the same days (NaN: not known).
    pub ew: f64,
}

impl TradeRow {
    /// The return less the return of the equal weight with the sign of the side (a short against a short of the equal weight).
    pub fn excess(&self) -> f64 {
        excess(self.long, self.ret, self.ew)
    }
}

/// `ret - ew` for a long, `ret + ew` for a short (NaN if `ew` is NaN).
pub fn excess(long: bool, ret: f64, ew: f64) -> f64 {
    if long {
        ret - ew
    } else {
        ret + ew
    }
}

/// The trades of one rule over all tickers, and the counts of the signals not made.
#[derive(Debug, Clone, Default)]
pub struct RuleRun {
    pub trades: Vec<TradeRow>,
    /// The entry open is at or beyond the target already.
    pub no_room: usize,
    /// The target value is missing or not a price above 0 (the mean of the row is empty, or the P50 or the mean is 0 or less).
    pub no_target: usize,
    /// No exit before the data ends.
    pub unresolved: usize,
}

/// Run one rule. Reads, for the row of date `t`, the row itself and the bars from the entry day on.
pub fn simulate_rule(rule: &Rule, data: &[TickerData], ew: &EwIndex) -> RuleRun {
    let mut run = RuleRun::default();
    let long = rule.side == Side::Long;
    let mut memo: HashMap<(i64, i64, i64), f64> = HashMap::new();
    for (ti, d) in data.iter().enumerate() {
        let mut busy_until = i64::MIN; // the exit day of the last trade of this ticker
        for (k, row) in d.rows.iter().enumerate() {
            let Some(i0) = d.entry[k] else { continue };
            let entry_bar = d.bars[i0];
            if entry_bar.day <= busy_until {
                continue;
            }
            let Some(q) = quantile(row, rule.entry_q) else { continue };
            let signal = if long { row.close <= q } else { row.close >= q };
            if !signal {
                continue;
            }
            let entry = entry_bar.o;
            let target = match rule.target {
                Target::P50 => Some(row.p50),
                Target::Mean => row.mean,
                Target::Pct(x) => Some(if long { entry * (1.0 + x) } else { entry * (1.0 - x) }),
            };
            let target = target.unwrap_or(f64::NAN);
            if !target.is_finite() || target <= 0.0 {
                run.no_target += 1;
                continue;
            }
            if (long && entry >= target) || (!long && entry <= target) {
                run.no_room += 1;
                continue;
            }
            let stop = rule.stop.map(|s| if long { entry * (1.0 - s) } else { entry * (1.0 + s) });
            let limit = entry_bar.day + 7 * i64::from(rule.max_weeks);
            let Some((j, px, reason)) = fill(&d.bars, i0, long, target, stop, limit) else {
                run.unresolved += 1;
                continue;
            };
            let exit_day = d.bars[j].day;
            busy_until = exit_day;
            let ew_ret = *memo.entry((row.date, entry_bar.day, exit_day)).or_insert_with(|| ew.ret(row.date, entry_bar.day, exit_day).unwrap_or(f64::NAN));
            run.trades.push(TradeRow {
                ticker: ti,
                long,
                signal: row.date,
                entry_day: entry_bar.day,
                entry_px: entry,
                exit_day,
                exit_px: px,
                reason,
                ret: trade_return(long, entry, px, rule.cost_bp, rule.borrow_bp, exit_day - entry_bar.day),
                ew: ew_ret,
            });
        }
    }
    run
}

/// The figures of one rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub mean: f64,
    /// The mean excess over the trades that have one.
    pub mean_excess: f64,
    pub hit: f64,
    pub mean_days: f64,
    /// 365 * the sum of the returns / the sum of the days held: the return for a year of capital.
    pub per_year: f64,
    pub p10: f64,
    pub p5: f64,
    pub no_room: usize,
    pub no_target: usize,
    pub unresolved: usize,
}

pub fn summarize(run: &RuleRun) -> Stats {
    let n = run.trades.len();
    let nan = f64::NAN;
    let counts = (run.no_room, run.no_target, run.unresolved);
    if n == 0 {
        return Stats { n, mean: nan, mean_excess: nan, hit: nan, mean_days: nan, per_year: nan, p10: nan, p5: nan, no_room: counts.0, no_target: counts.1, unresolved: counts.2 };
    }
    let r: Vec<f64> = run.trades.iter().map(|t| t.ret).collect();
    let ex: Vec<f64> = run.trades.iter().map(TradeRow::excess).filter(|x| x.is_finite()).collect();
    let sum: f64 = r.iter().sum();
    let days: f64 = run.trades.iter().map(|t| (t.exit_day - t.entry_day) as f64).sum();
    let s = sorted_copy(&r);
    Stats {
        n,
        mean: sum / n as f64,
        mean_excess: if ex.is_empty() { nan } else { ex.iter().sum::<f64>() / ex.len() as f64 },
        hit: r.iter().filter(|x| **x > 0.0).count() as f64 / n as f64,
        mean_days: days / n as f64,
        per_year: if days > 0.0 { 365.0 * sum / days } else { nan },
        p10: percentile(&s, 10.0),
        p5: percentile(&s, 5.0),
        no_room: counts.0,
        no_target: counts.1,
        unresolved: counts.2,
    }
}

/// The text of a day (a table for the days of the bars: the format of a day is slow for millions of rows).
struct Days {
    base: i64,
    text: Vec<String>,
}

impl Days {
    fn new(lo: i64, hi: i64) -> Days {
        Days { base: lo, text: (lo..=hi).map(mapcheck::dates::format).collect() }
    }
    fn get(&self, d: i64) -> &str {
        self.text.get((d - self.base) as usize).map_or("", String::as_str)
    }
}

/// The columns of the trades file.
pub const TRADE_COLUMNS: &str = "rule,ticker,side,signal_date,entry_date,entry_price,exit_date,exit_price,reason,days,ret,ew_ret,excess";
/// The number of columns of the trades file.
pub const N_TRADE_COLUMNS: usize = 13;

/// A number for the file: empty if it is not finite.
fn num(x: f64) -> String {
    if x.is_finite() {
        x.to_string()
    } else {
        String::new()
    }
}

fn rule_csv(rule: &Rule, run: &RuleRun, data: &[TickerData], days: &Days) -> String {
    let mut s = String::with_capacity(run.trades.len() * 120);
    for t in &run.trades {
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            rule.id,
            data[t.ticker].ticker,
            if t.long { "long" } else { "short" },
            days.get(t.signal),
            days.get(t.entry_day),
            t.entry_px,
            days.get(t.exit_day),
            t.exit_px,
            t.reason.name(),
            t.exit_day - t.entry_day,
            t.ret,
            num(t.ew),
            num(t.excess())
        );
    }
    s
}

pub const SUMMARY_COLUMNS: &str = "rule,trades,mean_return,mean_excess,hit_rate,mean_days,return_per_capital_year,p10_return,p5_return,no_room,no_target,unresolved";

fn summary_line(id: &str, s: &Stats) -> String {
    format!("{id},{},{},{},{},{},{},{},{},{},{},{}", s.n, s.mean, s.mean_excess, s.hit, s.mean_days, s.per_year, s.p10, s.p5, s.no_room, s.no_target, s.unresolved)
}

/// Run the grid: the rules in parallel, in chunks (the trade text of a chunk is written, then dropped). Returns the stats of
/// each rule in the order of the rules, and the number of trades. `sink` gets the CSV text of each rule in the order of the rules.
pub fn run_grid(rules: &[Rule], data: &[TickerData], mut sink: impl FnMut(&str) -> Result<(), String>) -> Result<(Vec<Stats>, usize), String> {
    let (lo, hi) = data.iter().flat_map(|d| d.bars.iter().map(|b| b.day)).fold((i64::MAX, i64::MIN), |(a, b), x| (a.min(x), b.max(x)));
    let days = if lo <= hi { Days::new(lo, hi) } else { Days::new(0, 0) };
    let ew = EwIndex::new(data);
    let mut stats = Vec::with_capacity(rules.len());
    let mut n_trades = 0;
    for chunk in rules.chunks(32) {
        let done: Vec<(String, Stats)> = chunk
            .par_iter()
            .map(|r| {
                let run = simulate_rule(r, data, &ew);
                (rule_csv(r, &run, data, &days), summarize(&run))
            })
            .collect();
        for (text, st) in done {
            sink(&text)?;
            n_trades += st.n;
            stats.push(st);
        }
    }
    Ok((stats, n_trades))
}

/// The daily bars of the tickers from the cache up to the day `last`, by ticker (a ticker with no file is not in the map).
pub fn load_bars(cache: &Path, tickers: &[String], last: i64) -> BTreeMap<String, Vec<Bar>> {
    tickers
        .par_iter()
        .filter_map(|t| {
            let p = crate::market::prices::read_cache(&crate::market::prices::cache_path(cache, t)).ok()?;
            let mut v: Vec<Bar> = p.into_iter().filter_map(|x| Some(Bar { day: mapcheck::dates::parse(x.date.get(..10)?)?, o: x.open, h: x.high, l: x.low, c: x.close })).collect();
            v.retain(|b| b.day <= last);
            v.sort_by_key(|b| b.day);
            Some((t.clone(), v))
        })
        .collect()
}

// ---- the header of the trades file ----

/// The first line of a trades file up to the version.
const MAGIC: &str = "# fa-trades v1 ";

/// The header line of a trades file: `key=value` words (no space in a value).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Meta(pub BTreeMap<String, String>);

impl Meta {
    pub fn line(&self) -> String {
        let words: Vec<String> = self.0.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("{MAGIC}{}", words.join(" "))
    }

    pub fn parse(line: &str) -> Result<Meta, String> {
        let rest = line.strip_prefix(MAGIC).ok_or("the first line is not a 'fa-trades v1' header")?;
        let mut m = BTreeMap::new();
        for w in rest.split_whitespace() {
            let (k, v) = w.split_once('=').ok_or_else(|| format!("header word '{w}' is not key=value"))?;
            m.insert(k.to_string(), v.to_string());
        }
        Ok(Meta(m))
    }

    pub fn get(&self, k: &str) -> &str {
        self.0.get(k).map_or("", String::as_str)
    }

    /// The keys of the panel in the form that `check_use` reads: the keys of the provenance as they are, the others without the
    /// prefix `panel_`.
    pub fn as_panel_header(&self) -> Header {
        let mut h = BTreeMap::new();
        for k in ["code_key", "store", "store_dirty", "splits_sha256", "splits_commit"] {
            h.insert(k.to_string(), self.get(k).to_string());
        }
        for k in ["start", "end", "paths", "seed", "tickers_sha256", "table_sha256"] {
            h.insert(k.to_string(), self.get(&format!("panel_{k}")).to_string());
        }
        Header(h)
    }
}

/// The panel (or the trades file) must come from the code, the store and the split table of this run. `h` holds the keys of the
/// panel header; the parameters of the run are the ones of the file itself (only the code, the store and the split table can differ).
pub fn check_fresh(h: &Header, now: &Provenance) -> Result<(), String> {
    let parse = |k: &str| h.get(k).parse::<u64>().map_err(|_| format!("the header has no number for {k}"));
    let day = |k: &str| mapcheck::dates::parse(h.get(k)).ok_or_else(|| format!("the header has no date for {k}"));
    let want = Want {
        tickers_sha256: h.get("tickers_sha256").to_string(),
        table_sha256: h.get("table_sha256").to_string(),
        paths: parse("paths")? as usize,
        seed: parse("seed")?,
        start: day("start")?,
        end: day("end")?,
    };
    check_use(h, now, &want)
}

/// The header lines before the first trade: the header, the rule ids and the cost and the borrow fee of each rule, the columns.
pub fn head_lines(meta: &Meta, rules: &[Rule]) -> String {
    let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    let costs: Vec<String> = rules.iter().map(|r| format!("{}:{}", r.cost_bp, r.borrow_bp)).collect();
    format!("{}\n# rule_ids {}\n# rule_cost_borrow_bp {}\n{TRADE_COLUMNS}\n", meta.line(), ids.join(","), costs.join(","))
}

/// The number of lines of `head_lines`.
pub const HEAD_LINES: usize = 4;

const KNOWN: [&str; 10] = ["--panel", "--cache", "--rules", "--out", "--summary", "--borrow-bp", "--shuffle", "--end", "--read-window", "--read-reason"];

/// `fa portfolio trades`.
pub fn command(repo: &Path, args: &[String]) -> Result<(), String> {
    check_options(args, &KNOWN)?;
    refuse_existing(args, &["--out", "--summary"])?;
    let panel_file = opt(args, "--panel").ok_or("--panel is needed")?;
    let rules_file = opt(args, "--rules").ok_or("--rules is needed")?;
    let out_file = opt(args, "--out").ok_or("--out is needed")?;
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let borrow: f64 = opt(args, "--borrow-bp").map_or(Ok(50.0), |v| v.parse().map_err(|_| format!("--borrow-bp '{v}': a number")))?;
    let shuffle: Option<u64> = opt(args, "--shuffle").map(|v| v.parse().map_err(|_| format!("--shuffle '{v}': a whole number"))).transpose()?;
    let t0 = std::time::Instant::now();
    let rules_text = std::fs::read_to_string(rules_file).map_err(|e| format!("{rules_file}: {e}"))?;
    let rules = parse_rules(&rules_text, borrow)?;
    let panel_bytes = std::fs::read(panel_file).map_err(|e| format!("{panel_file}: {e}"))?;
    let (ph, rows) = read_panel(&String::from_utf8_lossy(&panel_bytes))?;
    let (start, panel_end) = (mapcheck::dates::parse(ph.get("start")).ok_or("the panel header has no start")?, mapcheck::dates::parse(ph.get("end")).ok_or("the panel header has no end")?);
    // the registered windows of the trades and of their signal, and the record of each named one, before any bar is read
    let asked_end = day_of(args, "--end")?;
    let permit = harness::guard_windows(repo, &harness::TRADES_AND_SIGNAL, start, asked_end.map_or(LastDay::Open, LastDay::Asked), args)?;
    let read_files = harness::record_reads_of(repo, &permit, start, asked_end, "trades", args)?;
    let prov = Provenance::current(&cache);
    check_fresh(&ph, &prov)?;
    let spy = load_bars(&cache, &["SPY".to_string()], i64::MAX);
    let mut cal: Vec<i64> = spy.get("SPY").ok_or_else(|| format!("no price file of SPY in {}", cache.display()))?.iter().map(|b| b.day).collect();
    let data_end = *cal.last().ok_or("SPY has no prices")?;
    let (last, cut_note) = match asked_end {
        Some(d) => (d, None),
        None => permit.open_end(data_end),
    };
    cal.retain(|d| *d <= last);
    let end = panel_end.min(last);
    for line in cut_note.iter().cloned().chain(read_files.iter().map(|p| format!("window read recorded: {p} (commit it with your work)"))) {
        println!("{line}");
    }
    let weekly = rebalance_days(&cal, start, end, Rebalance::Weekly);
    let n_panel_rows = rows.len();
    let mut rows = weekly_rows(rows, &weekly);
    if let Some(seed) = shuffle {
        shuffle_values(&mut rows, seed);
    }
    let tickers: Vec<String> = {
        let mut v: Vec<String> = rows.iter().map(|r| r.ticker.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    let bars = load_bars(&cache, &tickers, last);
    let data = build_data(rows, &bars);
    let t_load = t0.elapsed().as_secs_f64();

    let mut h = Header::default();
    prov.put(&mut h);
    let mut meta = Meta(h.0);
    for k in ["start", "end", "paths", "seed", "tickers_sha256", "table_sha256"] {
        meta.0.insert(format!("panel_{k}"), ph.get(k).to_string());
    }
    for (k, v) in [
        ("panel_sha256", sha256_hex(&panel_bytes)),
        ("rules_sha256", sha256_hex(rules_text.as_bytes())),
        ("n_rules", rules.len().to_string()),
        ("borrow_bp_default", borrow.to_string()),
        ("shuffle", shuffle.map_or("none".to_string(), |s| s.to_string())),
        ("calendar", "weekly".to_string()),
    ] {
        meta.0.insert(k.to_string(), v);
    }
    if last < data_end {
        meta.0.insert("trades_end".to_string(), mapcheck::dates::format(last));
    }
    let mut f = std::io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(out_file).map_err(|e| format!("{out_file}: {e} (the command does not replace a file)"))?);
    let io = |e: std::io::Error| format!("{out_file}: {e}");
    f.write_all(head_lines(&meta, &rules).as_bytes()).map_err(io)?;
    let t1 = std::time::Instant::now();
    let (stats, n_trades) = run_grid(&rules, &data, |t| f.write_all(t.as_bytes()).map_err(io))?;
    writeln!(f, "# end n_trades={n_trades}").map_err(io)?;
    f.flush().map_err(io)?;
    let secs = t1.elapsed().as_secs_f64();

    let mut summary = format!("{SUMMARY_COLUMNS}\n");
    for (r, s) in rules.iter().zip(&stats) {
        summary.push_str(&summary_line(&r.id, s));
        summary.push('\n');
    }
    if let Some(p) = opt(args, "--summary") {
        write_new(p, &summary)?;
    }
    println!(
        "trades written: {out_file} ({n_trades} trades of {} rules over {} tickers and {} weekly panel rows of {n_panel_rows}). Panel and bars loaded in {t_load:.1} s; the rules ran and were written in {secs:.1} s.",
        rules.len(),
        data.len(),
        data.iter().map(|d| d.rows.len()).sum::<usize>()
    );
    println!("borrow fee of a short: {borrow} bp a year unless the rule sets its own (an ASSUMPTION: the store has no borrow-fee data). Entry at the daily open, not an auction fill. Today's list of tickers (survivorship).");
    if let Some(s) = shuffle {
        println!("PLACEBO (shuffle {s}): the value bundle is permuted across the names on each signal day; the result is noise, not a strategy.");
    }
    let mut best: Vec<(usize, f64)> = stats.iter().enumerate().filter(|(_, s)| s.n > 0).map(|(k, s)| (k, s.mean)).collect();
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("rules with the best mean return of a trade over the WHOLE period (a description, chosen with later data: not a result; the result is the walk-forward):");
    for (k, _) in best.iter().take(5) {
        println!("  {}", summary_line(&rules[*k].id, &stats[*k]));
    }
    if prov.store_dirty != "false" {
        println!("WARNING: the store has changes that are not committed (store_dirty={} in the header).", prov.store_dirty);
    }
    Ok(())
}

#[cfg(test)]
#[path = "trades_tests.rs"]
mod tests;
