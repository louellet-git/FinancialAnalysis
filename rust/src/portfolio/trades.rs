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
mod tests {
    use super::*;

    fn d(s: &str) -> i64 {
        mapcheck::dates::parse(s).unwrap()
    }

    fn bar(day: &str, o: f64, h: f64, l: f64, c: f64) -> Bar {
        Bar { day: d(day), o, h, l, c }
    }

    /// A panel row with the value bundle P10 50, P25 80, P50 100, P75 120, P90 150, mean 105, on `date` with the close `close`.
    fn row(date: &str, close: f64) -> PanelRow {
        row_of("X", date, close)
    }

    fn row_of(ticker: &str, date: &str, close: f64) -> PanelRow {
        PanelRow {
            date: d(date),
            ticker: ticker.into(),
            close_day: d(date) - 1,
            close,
            p50: 100.0,
            score: 100.0 / close,
            accession: String::new(),
            fcf_yield: None,
            earnings_yield: None,
            book_to_price: None,
            p10: Some(50.0),
            p25: Some(80.0),
            p75: Some(120.0),
            p90: Some(150.0),
            mean: Some(105.0),
            base_revenue: None,
            dollar_volume_med20: None,
        }
    }

    fn rule(side: Side, target: Target, stop: Option<f64>, weeks: u32) -> Rule {
        Rule { id: "r".into(), side, entry_q: if side == Side::Long { 1 } else { 3 }, target, stop, max_weeks: weeks, cost_bp: 0.0, borrow_bp: 0.0 }
    }

    fn ew_of(data: &[TickerData]) -> EwIndex {
        EwIndex::new(data)
    }

    fn run_rule(r: &Rule, rows: Vec<PanelRow>, bars: Vec<Bar>) -> RuleRun {
        let mut m = BTreeMap::new();
        m.insert("X".to_string(), bars);
        let data = build_data(rows, &m);
        simulate_rule(r, &data, &ew_of(&data))
    }

    // Fixture days: 2020-01-03 is a Friday; the entry is Monday 2020-01-06.
    fn flat_then(extra: Vec<Bar>) -> Vec<Bar> {
        let mut v = vec![bar("2020-01-02", 70.0, 71.0, 69.0, 70.0), bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 70.0, 71.0, 69.0, 70.0)];
        v.extend(extra);
        v
    }

    #[test]
    fn the_entry_is_the_open_of_the_first_trading_day_after_the_panel_date() {
        // close of the Friday row 70 <= P25 80: long. The Friday open (70) is not the entry; the Monday open (72) is.
        let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 72.0, 73.0, 71.0, 72.0), bar("2020-01-07", 72.0, 130.0, 71.0, 125.0)];
        let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
        assert_eq!(run.trades.len(), 1);
        let t = &run.trades[0];
        assert_eq!((t.entry_day, t.entry_px, t.signal), (d("2020-01-06"), 72.0, d("2020-01-03")));
        // the target is the P50 of the entry row (100): the day high 130 reaches it on 2020-01-07: exit at 100
        assert_eq!((t.exit_day, t.exit_px, t.reason), (d("2020-01-07"), 100.0, Reason::Target));
    }

    #[test]
    fn no_entry_when_the_next_bar_is_more_than_7_days_later() {
        let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-20", 70.0, 200.0, 69.0, 70.0)];
        let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
        assert!(run.trades.is_empty() && run.no_room == 0 && run.unresolved == 0);
    }

    #[test]
    fn a_long_exits_at_the_target_the_stop_or_the_time_limit() {
        let rowv = vec![row("2020-01-03", 70.0)];
        // target 15%: entry 70 -> 80.5; the high of 01-08 is 81: exit at 80.5
        let bars = flat_then(vec![bar("2020-01-07", 70.0, 75.0, 68.0, 72.0), bar("2020-01-08", 72.0, 81.0, 71.0, 80.0)]);
        let r = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), rowv.clone(), bars.clone());
        assert_eq!((r.trades[0].exit_day, r.trades[0].exit_px, r.trades[0].reason), (d("2020-01-08"), 70.0 * 1.15, Reason::Target));
        // a stop of 2% is 68.6: the low of 01-07 (68) touches it: exit at the stop price 68.6, the target (105) is not reached
        let r = run_rule(&rule(Side::Long, Target::Pct(0.50), Some(0.02), 13), rowv.clone(), bars.clone());
        assert_eq!((r.trades[0].exit_day, r.trades[0].reason), (d("2020-01-07"), Reason::Stop));
        assert!((r.trades[0].exit_px - 68.6).abs() < 1e-9);
        // time limit: 1 week from the entry day 01-06 is 01-13: the first bar on or after it closes the trade at its close
        let bars = flat_then(vec![bar("2020-01-10", 70.0, 71.0, 69.0, 70.5), bar("2020-01-13", 70.0, 71.0, 69.0, 71.0), bar("2020-01-14", 70.0, 71.0, 69.0, 99.0)]);
        let r = run_rule(&rule(Side::Long, Target::Pct(0.50), None, 1), rowv, bars);
        assert_eq!((r.trades[0].exit_day, r.trades[0].exit_px, r.trades[0].reason), (d("2020-01-13"), 71.0, Reason::Time));
    }

    #[test]
    fn a_gap_at_the_open_leaves_at_the_open_price_both_ways() {
        let rowv = vec![row("2020-01-03", 70.0)];
        // long, entry 70, stop 10% = 63, target 15% = 80.5. Gap down: the next open 60 is below the stop: exit at 60, not at 63.
        let bars = flat_then(vec![bar("2020-01-07", 60.0, 62.0, 58.0, 61.0)]);
        let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), rowv.clone(), bars);
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (60.0, Reason::Stop));
        // gap up: the open 85 is above the target 80.5: exit at 85, not at 80.5
        let bars = flat_then(vec![bar("2020-01-07", 85.0, 90.0, 84.0, 88.0)]);
        let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), rowv, bars);
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (85.0, Reason::Target));
        // short (close 130 >= P75 120), entry 130 (the open of 01-06), stop 10% = 143, target 15% = 110.5.
        let srow = vec![row("2020-01-03", 130.0)];
        let sb = |next: Bar| vec![bar("2020-01-02", 130.0, 131.0, 129.0, 130.0), bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), next];
        // gap up through the stop: open 150: exit at 150 (stop)
        let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), srow.clone(), sb(bar("2020-01-07", 150.0, 155.0, 149.0, 152.0)));
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (150.0, Reason::Stop));
        // gap down through the target: open 100: exit at 100 (target)
        let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), srow, sb(bar("2020-01-07", 100.0, 105.0, 99.0, 101.0)));
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (100.0, Reason::Target));
    }

    #[test]
    fn a_day_that_touches_both_the_stop_and_the_target_is_the_stop() {
        // long: entry 70, stop 10% = 63, target 15% = 80.5; the day of 01-07 has low 60 and high 90, open 70
        let bars = flat_then(vec![bar("2020-01-07", 70.0, 90.0, 60.0, 80.0)]);
        let r = run_rule(&rule(Side::Long, Target::Pct(0.15), Some(0.10), 13), vec![row("2020-01-03", 70.0)], bars);
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (63.0, Reason::Stop));
        // short: entry 130, stop 143, target 110.5; high 150 and low 100 the same day
        let sbars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), bar("2020-01-07", 130.0, 150.0, 100.0, 120.0)];
        let r = run_rule(&rule(Side::Short, Target::Pct(0.15), Some(0.10), 13), vec![row("2020-01-03", 130.0)], sbars);
        assert_eq!((r.trades[0].exit_px, r.trades[0].reason), (143.0, Reason::Stop));
    }

    #[test]
    fn the_entry_day_range_counts_for_the_exit() {
        // the entry day itself touches the target (high 81 >= 80.5): exit the same day
        let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 70.0, 81.0, 69.0, 75.0)];
        let r = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), vec![row("2020-01-03", 70.0)], bars);
        assert_eq!((r.trades[0].entry_day, r.trades[0].exit_day, r.trades[0].reason), (d("2020-01-06"), d("2020-01-06"), Reason::Target));
    }

    #[test]
    fn cost_and_borrow_arithmetic_has_fixed_answers() {
        // long: 100 -> 110 with 10 bp on each side: 110 * 0.999 / (100 * 1.001) - 1
        let want = 110.0 * 0.999 / (100.0 * 1.001) - 1.0;
        assert!((trade_return(true, 100.0, 110.0, 10.0, 50.0, 73) - want).abs() < 1e-15);
        assert!((want - 0.097_802_197_802_197_8).abs() < 1e-12);
        // no borrow fee for a long, whatever the days
        assert!((trade_return(true, 100.0, 110.0, 0.0, 500.0, 365) - 0.1).abs() < 1e-12);
        // short: 100 -> 90, 10 bp on each side, 50 bp a year for 73 days (a fifth of a year): 0.0981 - 0.001
        let got = trade_return(false, 100.0, 90.0, 10.0, 50.0, 73);
        assert!((got - (0.0981 - 0.001)).abs() < 1e-12, "{got}");
        // the mark of an open trade: the cost of the entry side and the borrow fee, no exit cost
        assert!((mark_return(true, 100.0, 110.0, 10.0, 50.0, 73) - (110.0 / 100.1 - 1.0)).abs() < 1e-15);
        assert!((mark_return(false, 100.0, 90.0, 10.0, 50.0, 73) - ((99.9 - 90.0) / 100.0 - 0.001)).abs() < 1e-12);
        // the mark and the return of a closed trade differ by the exit cost only (a long)
        let closed = trade_return(true, 100.0, 110.0, 10.0, 0.0, 10);
        assert!((closed - (mark_return(true, 100.0, 110.0 * 0.999, 10.0, 0.0, 10))).abs() < 1e-15);
    }

    #[test]
    fn the_cost_and_the_borrow_fee_reach_the_trade_row() {
        let mut r = rule(Side::Short, Target::Pct(0.10), None, 13);
        r.cost_bp = 10.0;
        r.borrow_bp = 365.0; // 1% for each 3.65 days: 1 bp for each 0.365 days; 4 days held: 4 / 365 * 0.0365 ... fixed below
        let bars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 130.0, 131.0, 129.0, 130.0), bar("2020-01-10", 130.0, 131.0, 116.0, 120.0)];
        let run = run_rule(&r, vec![row("2020-01-03", 130.0)], bars);
        let t = &run.trades[0];
        // entry 130, target 117, exit at 117 on 2020-01-10 (4 days after the entry day 2020-01-06)
        assert_eq!((t.exit_px, t.exit_day - t.entry_day), (117.0, 4));
        let want = (130.0 * 0.999 - 117.0 * 1.001) / 130.0 - 0.0365 * 4.0 / 365.0;
        assert!((t.ret - want).abs() < 1e-12, "{} {want}", t.ret);
    }

    #[test]
    fn a_target_that_the_entry_open_has_already_passed_is_no_room() {
        // close 70 <= P25 80: long; the target P50 100; the entry open 105 is above it: no trade, one no_room
        let bars = vec![bar("2020-01-03", 70.0, 71.0, 69.0, 70.0), bar("2020-01-06", 105.0, 106.0, 104.0, 105.0), bar("2020-01-07", 105.0, 106.0, 104.0, 105.0)];
        let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![row("2020-01-03", 70.0)], bars);
        assert!(run.trades.is_empty());
        assert_eq!((run.no_room, run.unresolved, run.no_target), (1, 0, 0));
        // a short: close 130 >= P75; the target P50 100; the entry open 95 is below it
        let bars = vec![bar("2020-01-03", 130.0, 131.0, 129.0, 130.0), bar("2020-01-06", 95.0, 96.0, 94.0, 95.0)];
        let run = run_rule(&rule(Side::Short, Target::P50, None, 13), vec![row("2020-01-03", 130.0)], bars);
        assert_eq!((run.trades.len(), run.no_room), (0, 1));
    }

    #[test]
    fn a_trade_with_no_exit_before_the_data_ends_is_unresolved() {
        let bars = flat_then(vec![bar("2020-01-07", 70.0, 72.0, 68.0, 71.0)]);
        let run = run_rule(&rule(Side::Long, Target::Pct(0.50), None, 52), vec![row("2020-01-03", 70.0)], bars);
        assert!(run.trades.is_empty());
        assert_eq!((run.unresolved, run.no_room), (1, 0));
    }

    #[test]
    fn a_row_with_the_quantile_or_the_target_missing_gives_no_signal() {
        let bars = flat_then(vec![bar("2020-01-07", 70.0, 200.0, 68.0, 71.0)]);
        let mut r1 = row("2020-01-03", 70.0);
        r1.p25 = None;
        let run = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), vec![r1], bars.clone());
        assert!(run.trades.is_empty() && run.no_room == 0 && run.unresolved == 0);
        // the mean is the target and it is missing: no trade
        let mut r2 = row("2020-01-03", 70.0);
        r2.mean = None;
        let run = run_rule(&rule(Side::Long, Target::Mean, None, 13), vec![r2], bars.clone());
        assert!(run.trades.is_empty());
        assert_eq!(run.no_target, 1, "a missing mean is counted in no_target");
        // a P50 of 0 or less is not a target price: counted, no trade
        let mut r3 = row("2020-01-03", 70.0);
        r3.p50 = -5.0;
        let run = run_rule(&rule(Side::Long, Target::P50, None, 13), vec![r3], bars);
        assert_eq!((run.trades.len(), run.no_target), (0, 1));
    }

    #[test]
    fn one_trade_at_a_time_for_each_ticker_and_rule() {
        // three Fridays with a signal. The first trade enters on 01-06 and exits on 01-15 (target 15% = 80.5, the high of 01-15).
        // The signal of 01-10 comes while it is open: skipped. The signal of 01-17 enters on 01-20, after the exit: a second trade.
        let bars = vec![
            bar("2020-01-03", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-06", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-10", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-13", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-15", 70.0, 82.0, 69.0, 80.0),
            bar("2020-01-17", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-20", 70.0, 71.0, 69.0, 70.0),
            bar("2020-01-22", 70.0, 90.0, 69.0, 85.0),
        ];
        let rows = vec![row("2020-01-03", 70.0), row("2020-01-10", 70.0), row("2020-01-17", 70.0)];
        let run = run_rule(&rule(Side::Long, Target::Pct(0.15), None, 13), rows, bars);
        let got: Vec<(i64, i64)> = run.trades.iter().map(|t| (t.signal, t.exit_day)).collect();
        assert_eq!(got, vec![(d("2020-01-03"), d("2020-01-15")), (d("2020-01-17"), d("2020-01-22"))]);
    }

    #[test]
    fn the_equal_weight_return_and_the_excess_have_fixed_answers() {
        // three names with a row on 2020-01-03: A (the trade), B, C. Entry day 01-06, exit day 01-08.
        // A: open 100 -> close 110 (+10%); B: 50 -> 45 (-10%); C: 20 -> 21 (+5%); D has a bar but no row: not in the weight.
        // The equal weight: (0.10 - 0.10 + 0.05) / 3 = 1/60
        let mk = |t: &str, o: f64, c: f64| {
            let v = vec![bar("2020-01-03", o, o, o, o), bar("2020-01-06", o, o, o, o), bar("2020-01-08", c, c, c, c)];
            (t.to_string(), v)
        };
        let mut bars: BTreeMap<String, Vec<Bar>> = [mk("A", 100.0, 110.0), mk("B", 50.0, 45.0), mk("C", 20.0, 21.0), mk("D", 10.0, 30.0)].into_iter().collect();
        // E has a row but no bar on the exit day: left out of the weight
        bars.insert("E".into(), vec![bar("2020-01-03", 5.0, 5.0, 5.0, 5.0), bar("2020-01-06", 5.0, 5.0, 5.0, 5.0)]);
        let rows = vec![row_of("A", "2020-01-03", 70.0), row_of("B", "2020-01-03", 200.0), row_of("C", "2020-01-03", 200.0), row_of("E", "2020-01-03", 200.0)];
        let data = build_data(rows, &bars);
        let ew = EwIndex::new(&data);
        let got = ew.ret(d("2020-01-03"), d("2020-01-06"), d("2020-01-08")).unwrap();
        assert!((got - 0.05 / 3.0).abs() < 1e-12, "{got}");
        // a date with no row, or a day with no bar: no value
        assert_eq!(ew.ret(d("2020-02-07"), d("2020-01-06"), d("2020-01-08")), None);
        assert_eq!(ew.ret(d("2020-01-03"), d("2020-01-06"), d("2020-01-09")), None);
        // the rule: A is a long (close 70 <= P25 80), target 5% = 105: the bar of 01-08 opens at 110 (a gap): exit at 110
        let run = simulate_rule(&rule(Side::Long, Target::Pct(0.05), None, 13), &data, &ew);
        assert_eq!(run.trades.len(), 1);
        let t = &run.trades[0];
        assert_eq!((data[t.ticker].ticker.as_str(), t.entry_px, t.exit_px, t.exit_day, t.reason), ("A", 100.0, 110.0, d("2020-01-08"), Reason::Target));
        assert!((t.ew - 0.05 / 3.0).abs() < 1e-12);
        // the excess of a long: 0.10 - 1/60; of a short with the same return: 0.10 + 1/60
        assert!((t.excess() - (t.ret - 0.05 / 3.0)).abs() < 1e-15);
        assert!((excess(false, 0.10, 0.05 / 3.0) - (0.10 + 0.05 / 3.0)).abs() < 1e-15);
        assert!(excess(true, 0.1, f64::NAN).is_nan());
    }

    #[test]
    fn the_placebo_permutes_the_value_ratios_across_the_names_and_keeps_the_prices() {
        let mk = |t: &str, close: f64, p50: f64| {
            let mut r = row_of(t, "2020-01-03", close);
            // ratios to the close: p10 0.5 p50, p25 .8 p50 ... only p50 differs by name
            r.p50 = p50;
            r.p10 = Some(p50 * 0.5);
            r.p25 = Some(p50 * 0.8);
            r.p75 = Some(p50 * 1.2);
            r.p90 = Some(p50 * 1.5);
            r.mean = Some(p50 * 1.05);
            r
        };
        let base = vec![mk("A", 10.0, 20.0), mk("B", 100.0, 100.0), mk("C", 1000.0, 500.0), mk("D", 50.0, 25.0)];
        let mut a = base.clone();
        shuffle_values(&mut a, 7);
        let mut b = base.clone();
        shuffle_values(&mut b, 7);
        assert_eq!(a, b, "same seed, same result");
        // the closes stay with their rows; the ratio p50 / close is a permutation of the original ratios
        let mut want: Vec<f64> = base.iter().map(|r| r.p50 / r.close).collect();
        let mut got: Vec<f64> = a.iter().map(|r| r.p50 / r.close).collect();
        want.sort_by(f64::total_cmp);
        got.sort_by(f64::total_cmp);
        for (x, y) in want.iter().zip(&got) {
            assert!((x - y).abs() < 1e-12);
        }
        assert_eq!(a.iter().map(|r| r.close).collect::<Vec<_>>(), base.iter().map(|r| r.close).collect::<Vec<_>>());
        // the bundle moves whole: p25 / p50 is 0.8 on every row, and the score is p50 / close
        assert!(a.iter().all(|r| (r.p25.unwrap() / r.p50 - 0.8).abs() < 1e-12 && (r.score - r.p50 / r.close).abs() < 1e-12));
        // the permutation is the one of `shuffle_permutation(4, 7, date)`: the row k gets the ratios of row perm[k]
        let perm = shuffle_permutation(4, 7, d("2020-01-03"));
        for (k, src) in perm.iter().enumerate() {
            let want = base[*src].p50 / base[*src].close * base[k].close;
            assert!((a[k].p50 - want).abs() < 1e-9);
        }
        assert_ne!(a, base, "the seed 7 moves at least one name");
        // another seed gives another day stream
        let mut c = base;
        shuffle_values(&mut c, 8);
        assert_ne!(a, c);
    }

    #[test]
    fn only_the_weekly_days_are_signal_days() {
        // a calendar of weekdays of January 2020 without Friday 2020-01-10 (a holiday): the week of 01-06 ends on Thursday 01-09
        let cal: Vec<i64> = (d("2020-01-01")..=d("2020-01-24")).filter(|x| (x + 3).rem_euclid(7) < 5 && *x != d("2020-01-10")).collect();
        let days = rebalance_days(&cal, d("2020-01-01"), d("2020-01-24"), Rebalance::Weekly);
        let text: Vec<String> = days.iter().map(|x| mapcheck::dates::format(*x)).collect();
        assert_eq!(text, ["2020-01-03", "2020-01-09", "2020-01-17", "2020-01-24"]);
        let rows = vec![row("2020-01-03", 1.0), row("2020-01-06", 1.0), row("2020-01-09", 1.0), row("2020-01-20", 1.0)];
        let kept: Vec<i64> = weekly_rows(rows, &days).iter().map(|r| r.date).collect();
        assert_eq!(kept, vec![d("2020-01-03"), d("2020-01-09")]);
    }

    #[test]
    fn the_summary_has_fixed_figures() {
        let t = |ret: f64, ew: f64, days: i64| TradeRow { ticker: 0, long: true, signal: 0, entry_day: 100, entry_px: 1.0, exit_day: 100 + days, exit_px: 1.0, reason: Reason::Time, ret, ew };
        let run = RuleRun { trades: vec![t(0.10, 0.02, 10), t(-0.05, 0.01, 30)], no_room: 2, no_target: 1, unresolved: 3 };
        let s = summarize(&run);
        assert_eq!((s.n, s.no_room, s.no_target, s.unresolved), (2, 2, 1, 3));
        assert!((s.mean - 0.025).abs() < 1e-15 && (s.hit - 0.5).abs() < 1e-15 && (s.mean_days - 20.0).abs() < 1e-15);
        // the excess: 0.08 and -0.06: mean 0.01
        assert!((s.mean_excess - 0.01).abs() < 1e-15);
        // a year of capital: 365 * 0.05 / 40
        assert!((s.per_year - 365.0 * 0.05 / 40.0).abs() < 1e-12);
        assert!(summarize(&RuleRun::default()).mean.is_nan());
    }

    #[test]
    fn the_rules_parser_reads_the_fields_and_refuses_a_wrong_rule() {
        let ok = "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"mean\"\nstop=0.15\nmax_weeks=26\ncost_bp=10\n\n[[rule]]\nid=\"s\"\nside=\"short\"\nentry_short_q=\"P90\"\ntarget=0.3\nmax_weeks=13\ncost_bp=10\nborrow_bp=70\n";
        let r = parse_rules(ok, 50.0).unwrap();
        assert_eq!((r[0].id.as_str(), r[0].entry_q, r[0].target, r[0].stop, r[0].borrow_bp), ("r0001", 0, Target::Mean, Some(0.15), 50.0));
        assert_eq!((r[1].side, r[1].entry_q, r[1].target, r[1].stop, r[1].borrow_bp), (Side::Short, 4, Target::Pct(0.3), None, 70.0));
        for bad in [
            "[[rule]]\nside=\"long\"\nentry_long_q=\"P90\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
            "[[rule]]\nside=\"long\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
            "[[rule]]\nside=\"short\"\nentry_long_q=\"P10\"\nentry_short_q=\"P75\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
            "[[rule]]\nside=\"both\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n",
            "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=-1\nmax_weeks=13\ncost_bp=10\n",
        ] {
            assert!(parse_rules(bad, 50.0).is_err(), "{bad}");
        }
        assert!(parse_rules("", 50.0).is_err());
    }

    /// The rules file of the hypothesis trade-walkforward-v1: 144 rules, each combination of the grid once.
    #[test]
    fn the_rules_file_of_the_hypothesis_has_the_144_rules_of_the_grid_each_once() {
        let text = include_str!("../../../trading/hypotheses/data/trade-walkforward-v1-rules.toml");
        let rules = parse_rules(text, 0.0).unwrap();
        assert_eq!(rules.len(), 144);
        let mut seen = std::collections::BTreeSet::new();
        for r in &rules {
            let stop = r.stop.map_or("none".to_string(), |s| s.to_string());
            let target = match r.target {
                Target::P50 => "p50".to_string(),
                Target::Mean => "mean".to_string(),
                Target::Pct(x) => x.to_string(),
            };
            assert_eq!((r.cost_bp, r.borrow_bp), (10.0, 50.0), "{}", r.id);
            assert!(seen.insert((r.side == Side::Long, r.entry_q, target, stop, r.max_weeks)), "a combination twice: {}", r.id);
        }
        // the full product: 2 sides x 2 quantiles x 4 targets x 3 stops x 3 limits
        let mut want = 0;
        for long in [true, false] {
            for q in if long { [0, 1] } else { [3, 4] } {
                for t in ["p50", "mean", "0.15", "0.3"] {
                    for s in ["none", "0.15", "0.3"] {
                        for w in [13, 26, 52] {
                            assert!(seen.contains(&(long, q, t.to_string(), s.to_string(), w)), "missing {long} {q} {t} {s} {w}");
                            want += 1;
                        }
                    }
                }
            }
        }
        assert_eq!((want, seen.len()), (144, 144));
        assert_eq!(rules.iter().filter(|r| r.side == Side::Long).count(), 72);
        let ids: std::collections::BTreeSet<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids.len(), 144);
    }

    #[test]
    fn the_header_and_the_head_lines_read_back() {
        let mut m = Meta::default();
        m.0.insert("code_key".into(), "abc".into());
        m.0.insert("panel_start".into(), "2018-01-05".into());
        assert_eq!(Meta::parse(&m.line()).unwrap(), m);
        assert!(Meta::parse("# fa-panel v2 a=b").is_err());
        let rules = parse_rules("[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n", 50.0).unwrap();
        let head = head_lines(&m, &rules);
        assert_eq!(head.lines().count(), HEAD_LINES);
        assert!(head.contains("# rule_ids r0001\n# rule_cost_borrow_bp 10:50\n"));
        assert!(head.ends_with(&format!("{TRADE_COLUMNS}\n")));
        assert_eq!(TRADE_COLUMNS.split(',').count(), N_TRADE_COLUMNS);
        // the panel keys of a trades header
        assert_eq!(m.as_panel_header().get("start"), "2018-01-05");
    }

    #[test]
    fn a_file_with_a_code_key_that_is_not_the_current_one_is_refused() {
        let mut m = Meta::default();
        for (k, v) in [("code_key", "old"), ("store", "s1"), ("store_dirty", "false"), ("splits_sha256", "x"), ("splits_commit", "y"), ("panel_start", "2018-01-05"), ("panel_end", "2020-01-03"), ("panel_paths", "1000"), ("panel_seed", "7"), ("panel_tickers_sha256", "t"), ("panel_table_sha256", "u")] {
            m.0.insert(k.into(), v.into());
        }
        let now = Provenance { code_key: "new".into(), store: "s1".into(), store_dirty: "false".into(), splits_sha256: "x".into(), splits_commit: "y".into(), live_closes: String::new() };
        let e = check_fresh(&m.as_panel_header(), &now).unwrap_err();
        assert!(e.contains("code_key"), "{e}");
        let same = Provenance { code_key: "old".into(), ..now };
        assert_eq!(check_fresh(&m.as_panel_header(), &same), Ok(()));
    }
}
