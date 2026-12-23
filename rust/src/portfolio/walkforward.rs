//! `fa portfolio walkforward`: the walk-forward choice of the rule and the page of the trade-level backtest (ticket
//! `T-20261121-trade-level-backtest`, chain row V5; the hypothesis `trade-walkforward-v1`).
//!
//! The grid of rules is fixed before the run (the rules file of `fa portfolio trades`). At each signal date `t` the rule in use is
//! the rule with the best mean trade return over ALL its trades with a signal before `t`:
//!
//! - a trade with an exit day before `t` counts with its return after cost;
//! - a trade that is still open at `t` (it has entered before `t`, its exit day is `t` or later) counts with its return marked to
//!   the close of the last trading day before `t`, after the cost of the entry and, for a short, the borrow fee to that day;
//! - a rule qualifies with at least `--min-trades` such trades (30, a convention). Before any rule qualifies, there is no trade.
//!
//! The first version of this step used the closed trades only. That favours the rules that close their winners fast and leave
//! their losers open: the design read of Quality and Risk removed it. The choice at `t` reads trades and prices before `t` only.
//! The walk-forward trades are the trades of the chosen rule with the signal date `t`.
//!
//! The page (`render`) has the five parts of the hypothesis, P1 to P5, each with its value, then the reported figures.

use super::cli::{check_options, opt, publish, refuse_existing, write_new};
use super::harness::{self, sha256_hex, Hypothesis, LastDay};
use super::panel::Provenance;
use super::risk;
use super::trades::{check_fresh, load_bars, mark_return, Bar, Meta, Reason, HEAD_LINES, N_TRADE_COLUMNS};
use crate::dcf::stats::{percentile, sorted_copy};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa portfolio walkforward --trades TRADES --out FILE [--placebo-trades FILE] [--min-trades N] [--cache DIR] [--hypothesis FILE]
  The walk-forward choice of the rule and the page of the trade-level backtest. At each signal date t, the rule in use is the
  rule with the best mean trade return over ALL its trades with a signal before t: a trade with an exit day before t counts with
  its return after cost; a trade still open at t counts with its return marked to the close of the last trading day before t
  (after the entry cost and the borrow fee to that day). A rule needs N such trades (before that: no trade). The walk-forward
  trades are the trades of the chosen rule with the signal date t. Only trades and prices before t are read for the choice.
  The page prints the five parts of the hypothesis trade-walkforward-v1, each with its value:
    P1 the mean excess of the walk-forward trades over 0 with t of 2.0 or more (the mean of the calendar-month means of the
       excess, by signal month; Newey-West standard error, 12 lags)
    P2 the placebo: the same choice on the trades of the shuffled panel (--placebo-trades); its t of P1 is below 2.0 in size
    P3 the mean excess is above 0 in the signals of 2018-2021 and in the signals of 2022 and later
    P4 at least 200 walk-forward trades
    P5 SURVIVOR BIAS: the list is today's list, so the total is \"NOT A PASS: SURVIVOR BIAS\" even if P1 to P4 pass
  Then the figures with no pass rule: long and short apart, the exits by reason, the table by year, the rule chosen at each quarter,
  the run time, the return for a year of capital, the worst 5% of the trades, the short trades again with a borrow fee of 300 bp
  a year, the trial count and the deflated Sharpe ratio, the in-sample best rule (\"chosen with later data, not a result\"), the limits.
  --trades TRADES    the file of `fa portfolio trades` (refused if its code, store or split table is not the current one)
  --placebo-trades F the file of `fa portfolio trades --shuffle SEED` with the same panel and the same rules (for P2)
  --min-trades N (30) the minimum number of trades of a rule before it can be chosen (with --hypothesis: 30)
  --out FILE         the walk-forward trades, in the format of the trades file (a file is never replaced)
  --cache DIR        the data store, for the prices of the open trades and the check of the header (default <repo>/data/raw)
  --hypothesis FILE  a registered hypothesis (trading/hypotheses/<id>.toml, committed, strategy trade-walkforward, no params).
                     The rules of the trades must be the registered grid: the rules file of <id> is
                     trading/hypotheses/data/<id>-rules.toml (committed). The command refuses the run if the rules_sha256 of the
                     header of --trades (or of --placebo-trades) is not the hash of that file:
                     the run writes the add-only log trading/runs/<id>/<UTC time>.json with the variant counts, the number
                     of rules of the grid and the window flags. The universe of the file must be the tickers file of the panel
                     (same hash). No file: an exploratory run, not counted as a variant.
  --read-window ID   only with no --hypothesis: permit the run to read the out-of-sample window of the registered hypothesis ID.
                     Give it one time for each window that the run reaches. An ID that the run does not reach is an error.
  --read-reason TEXT necessary with --read-window: why you read the window. It goes into the window-read record.
  The windows (no --hypothesis): the last day of the run is the latest signal day or exit day of the trades files. The command
  refuses a run that reaches the window of a registered trade-walkforward, value-rank or value-rank-weekly hypothesis (the same
  signal) and does not name it. It reads no price
  file and writes nothing. It also refuses if a hypothesis file cannot be read. A permitted read writes
  trading/runs/<id>/window-read-<UTC time>.json before it reads a price file, and the file stays if the run fails: commit it.
  The prices are market prices (daily bars), the list of tickers is today's list (survivorship).";

pub const IN_SAMPLE_LABEL: &str = "chosen with later data, not a result";

/// P5: the universe is today's list until the universe of each date with the companies that left exists (chain row M1).
pub const SURVIVOR_BIAS: bool = true;

/// The minimum number of trades of a rule (the convention of the hypothesis).
pub const MIN_TRADES: usize = 30;

/// P4: the least number of walk-forward trades.
pub const P4_MIN_TRADES: usize = 200;

/// The limit of the t of the placebo and of P1.
pub const T_LIMIT: f64 = 2.0;

/// The lags of the Newey-West error.
pub const NW_LAGS: usize = 12;

/// The borrow fee of the second look at the shorts, basis points a year.
pub const STRESS_BORROW_BP: f64 = 300.0;

/// The first signal day of the second half of P3.
const HALF_DAY: &str = "2022-01-01";

/// The weeks in a year, for the Sharpe ratio of a week.
const WEEKS: f64 = 52.0;

/// A trade of the file, as the walk-forward reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WfTrade {
    pub rule: u32,
    /// The index in the list of tickers of the file.
    pub ticker: u32,
    pub long: bool,
    pub signal: i64,
    pub entry: i64,
    pub entry_px: f64,
    pub exit: i64,
    pub reason: Reason,
    pub ret: f64,
    /// NaN if the file has no value.
    pub excess: f64,
    /// The line of the trades file (to write the chosen trades).
    pub line: u32,
}

/// The cost and the borrow fee of a rule, basis points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuleCost {
    pub cost_bp: f64,
    pub borrow_bp: f64,
}

/// The trades file: the header, the rules, the tickers, the trades.
#[derive(Debug)]
pub struct TradesFile {
    pub meta: Meta,
    pub rule_ids: Vec<String>,
    pub costs: Vec<RuleCost>,
    pub tickers: Vec<String>,
    pub trades: Vec<WfTrade>,
}

/// Read the text of a trades file. The footer must say the number of trades (a cut file is an error).
pub fn read_trades(text: &str) -> Result<TradesFile, String> {
    let lines: Vec<&str> = text.lines().collect();
    let meta = Meta::parse(lines.first().copied().unwrap_or(""))?;
    let ids_line = lines.get(1).and_then(|l| l.strip_prefix("# rule_ids ")).ok_or("the second line of the trades file is not '# rule_ids ...'")?;
    let rule_ids: Vec<String> = ids_line.split(',').map(str::to_string).collect();
    let cost_line = lines.get(2).and_then(|l| l.strip_prefix("# rule_cost_borrow_bp ")).ok_or("the third line of the trades file is not '# rule_cost_borrow_bp ...'")?;
    let costs: Vec<RuleCost> = cost_line
        .split(',')
        .map(|w| {
            let (c, b) = w.split_once(':').ok_or_else(|| format!("trades: bad cost word '{w}'"))?;
            Ok(RuleCost { cost_bp: c.parse().map_err(|_| format!("trades: bad cost '{c}'"))?, borrow_bp: b.parse().map_err(|_| format!("trades: bad borrow fee '{b}'"))? })
        })
        .collect::<Result<_, String>>()?;
    if costs.len() != rule_ids.len() {
        return Err("the trades file has not the same number of rule ids and of costs".into());
    }
    if lines.get(3).is_none_or(|l| !l.starts_with("rule,ticker,side,signal_date")) {
        return Err("the trades columns are not the expected ones".into());
    }
    let footer = lines.last().and_then(|l| l.strip_prefix("# end n_trades=")).and_then(|n| n.parse::<usize>().ok()).ok_or("the trades file has no footer '# end n_trades=N': the file is cut")?;
    if lines.len() < HEAD_LINES + 1 {
        return Err("the trades file is cut".into());
    }
    let index: HashMap<&str, u32> = rule_ids.iter().enumerate().map(|(k, r)| (r.as_str(), k as u32)).collect();
    let body = &lines[HEAD_LINES..lines.len() - 1];
    let num = |w: &str, what: &str| w.parse::<f64>().map_err(|_| format!("trades: bad {what} '{w}'"));
    let day = |w: &str| mapcheck::dates::parse(w).ok_or_else(|| format!("trades: bad date '{w}'"));
    let parsed: Vec<Result<(WfTrade, &str), String>> = body
        .par_iter()
        .enumerate()
        .map(|(k, l)| {
            let w: Vec<&str> = l.split(',').collect();
            if w.len() != N_TRADE_COLUMNS {
                return Err(format!("trades: a row has {} fields, not {N_TRADE_COLUMNS}: '{l}'", w.len()));
            }
            let side = match w[2] {
                "long" => true,
                "short" => false,
                x => return Err(format!("trades: bad side '{x}'")),
            };
            let tr = WfTrade {
                rule: *index.get(w[0]).ok_or_else(|| format!("trades: unknown rule '{}'", w[0]))?,
                ticker: 0,
                long: side,
                signal: day(w[3])?,
                entry: day(w[4])?,
                entry_px: num(w[5], "entry price")?,
                exit: day(w[6])?,
                reason: Reason::parse(w[8]).ok_or_else(|| format!("trades: bad reason '{}'", w[8]))?,
                ret: num(w[10], "return")?,
                excess: if w[12].is_empty() { f64::NAN } else { num(w[12], "excess")? },
                line: (k + HEAD_LINES) as u32,
            };
            Ok((tr, w[1]))
        })
        .collect();
    let mut tickers: Vec<String> = Vec::new();
    let mut seen: HashMap<String, u32> = HashMap::new();
    let mut trades = Vec::with_capacity(parsed.len());
    for p in parsed {
        let (mut tr, t) = p?;
        tr.ticker = *seen.entry(t.to_string()).or_insert_with(|| {
            tickers.push(t.to_string());
            (tickers.len() - 1) as u32
        });
        trades.push(tr);
    }
    if trades.len() != footer {
        return Err(format!("the footer says {footer} trades, the file has {}", trades.len()));
    }
    Ok(TradesFile { meta, rule_ids, costs, tickers, trades })
}

/// The last bar before `t`: its day and close. This is the only read of a price in the choice: a bar of `t` or later is never read.
pub fn last_close_before(bars: &[Bar], t: i64) -> Option<(i64, f64)> {
    let i = bars.partition_point(|b| b.day < t);
    i.checked_sub(1).map(|k| (bars[k].day, bars[k].c))
}

/// The result of a walk-forward pass.
#[derive(Debug, Clone, PartialEq)]
pub struct Walk {
    /// The signal dates (all distinct signal dates of the trades), in order, and the rule in use on each.
    pub dates: Vec<i64>,
    pub chosen: Vec<Option<u32>>,
    /// The indices (in the list of trades) of the walk-forward trades.
    pub picked: Vec<usize>,
}

/// The rule with the best mean over the sums and counts, among the rules with `min` trades or more. Ties go to the first rule.
fn best_rule(sum: &[f64], cnt: &[usize], min: usize) -> Option<u32> {
    let mut best: Option<(u32, f64)> = None;
    for k in 0..sum.len() {
        if cnt[k] >= min.max(1) {
            let m = sum[k] / cnt[k] as f64;
            if m.is_finite() && best.is_none_or(|(_, b)| m > b) {
                best = Some((k as u32, m));
            }
        }
    }
    best.map(|b| b.0)
}

/// The walk-forward pass. At the date `t` the choice reads the trades with a signal before `t` only: a trade with `exit < t` with its
/// return; a trade that has entered before `t` and exits on `t` or later with its return marked to `mark(ticker, t)` (the last
/// close before `t`: its day and price). `mark` must read no price of `t` or later (`last_close_before`).
pub fn walk_forward(trades: &[WfTrade], costs: &[RuleCost], min_trades: usize, mark: &dyn Fn(u32, i64) -> Option<(i64, f64)>) -> Walk {
    let n_rules = costs.len();
    let mut by_exit: Vec<usize> = (0..trades.len()).collect();
    by_exit.sort_by_key(|&i| (trades[i].exit, i));
    let mut by_signal: Vec<usize> = (0..trades.len()).collect();
    by_signal.sort_by_key(|&i| (trades[i].signal, i));
    let (mut csum, mut ccnt) = (vec![0.0f64; n_rules], vec![0usize; n_rules]);
    let mut active: Vec<usize> = Vec::new();
    let (mut p, mut s, mut q) = (0usize, 0usize, 0usize);
    let (mut dates, mut chosen, mut picked) = (Vec::new(), Vec::new(), Vec::new());
    while q < by_signal.len() {
        let t = trades[by_signal[q]].signal;
        let mut r = q;
        while r < by_signal.len() && trades[by_signal[r]].signal == t {
            r += 1;
        }
        // the closed trades: exit before t (their signal is before t too)
        while p < by_exit.len() && trades[by_exit[p]].exit < t {
            let tr = &trades[by_exit[p]];
            csum[tr.rule as usize] += tr.ret;
            ccnt[tr.rule as usize] += 1;
            p += 1;
        }
        // the trades with a signal before t that are not closed: open at t
        while s < q {
            active.push(by_signal[s]);
            s += 1;
        }
        active.retain(|&i| trades[i].exit >= t);
        let (mut sum, mut cnt) = (csum.clone(), ccnt.clone());
        for &i in &active {
            let tr = &trades[i];
            if tr.entry >= t {
                continue;
            }
            if let Some((day, px)) = mark(tr.ticker, t).filter(|(day, px)| *day >= tr.entry && *day < t && px.is_finite()) {
                let c = costs[tr.rule as usize];
                sum[tr.rule as usize] += mark_return(tr.long, tr.entry_px, px, c.cost_bp, c.borrow_bp, day - tr.entry);
                cnt[tr.rule as usize] += 1;
            }
        }
        let rule = best_rule(&sum, &cnt, min_trades);
        if let Some(k) = rule {
            picked.extend(by_signal[q..r].iter().copied().filter(|&i| trades[i].rule == k));
        }
        dates.push(t);
        chosen.push(rule);
        q = r;
    }
    Walk { dates, chosen, picked }
}

/// The walk-forward pass of a trades file with the bars of the cache for the marks.
pub fn walk_file(tf: &TradesFile, bars: &BTreeMap<String, Vec<Bar>>, min_trades: usize) -> Walk {
    let by_index: Vec<&[Bar]> = tf.tickers.iter().map(|t| bars.get(t).map_or(&[][..], Vec::as_slice)).collect();
    walk_forward(&tf.trades, &tf.costs, min_trades, &|tk, t| last_close_before(by_index[tk as usize], t))
}

// ---- the figures ----

/// The mean and the hit rate of a list of returns.
fn mean_hit(r: &[f64]) -> (f64, f64) {
    if r.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    (r.iter().sum::<f64>() / r.len() as f64, r.iter().filter(|x| **x > 0.0).count() as f64 / r.len() as f64)
}

/// The means of a value by calendar month of the signal (months with a finite value only), in the order of the months.
pub fn monthly_means(items: &[(i64, f64)]) -> Vec<(String, f64)> {
    let mut months: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (d, x) in items.iter().filter(|(_, x)| x.is_finite()) {
        months.entry(mapcheck::dates::format(*d)[..7].to_string()).or_default().push(*x);
    }
    months.into_iter().map(|(m, v)| (m, v.iter().sum::<f64>() / v.len() as f64)).collect()
}

/// The mean of a series, its Newey-West t (Bartlett weights, `lag` lags) and the count. NaN if fewer than 2 values.
pub fn nw_t(x: &[f64], lag: usize) -> (f64, f64, usize) {
    crate::trading::stats::nw_mean_t(x, &vec![true; x.len()], lag)
}

/// P1 of a list of (signal day, excess): the mean of the calendar-month means, its Newey-West t with 12 lags, and the months.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monthly {
    pub mean: f64,
    pub t: f64,
    pub months: usize,
}

pub fn monthly_t(items: &[(i64, f64)]) -> Monthly {
    let m: Vec<f64> = monthly_means(items).into_iter().map(|x| x.1).collect();
    let (mean, t, months) = nw_t(&m, NW_LAGS);
    Monthly { mean, t, months }
}

/// The five parts as pass or fail. `p2` is `None` when the placebo was not run, or has no t.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub p1: bool,
    pub p2: Option<bool>,
    pub p3: bool,
    pub p4: bool,
    pub survivor_bias: bool,
}

/// The total line. A FAIL of P2 is a FAIL whatever P1 says; P1, P3 or P4 not passed is a FAIL; with all of them passed and the
/// survivor bias, the line is "NOT A PASS: SURVIVOR BIAS".
pub fn total_line(v: &Verdict) -> String {
    if v.p2 == Some(false) {
        return format!("TOTAL: FAIL (P2: the placebo has a t of {T_LIMIT:.1} or more in size: the harness or the selection is wrong, whatever P1 says)");
    }
    let failed: Vec<&str> = [("P1", v.p1), ("P3", v.p3), ("P4", v.p4)].iter().filter(|x| !x.1).map(|x| x.0).collect();
    if !failed.is_empty() {
        return format!("TOTAL: FAIL ({} not passed)", failed.join(", "));
    }
    let note = if v.p2.is_none() { " (P2 not run: a pass needs the placebo)" } else { "" };
    if v.survivor_bias {
        format!("TOTAL: NOT A PASS: SURVIVOR BIAS{note}")
    } else if v.p2.is_none() {
        "TOTAL: NOT A PASS (P2 not run: a pass needs the placebo)".to_string()
    } else {
        "TOTAL: PASS".to_string()
    }
}

/// The trial count: the rules of the grid and the variants before the hypothesis file.
pub fn trial_count(n_rules: usize, prior_variants: usize) -> usize {
    n_rules + prior_variants
}

/// The mean return of the trades of each signal date, in date order (the trades of a date are one value).
fn weekly_series(items: impl Iterator<Item = (i64, f64)>) -> Vec<f64> {
    let mut m: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    for (d, r) in items {
        let e = m.entry(d).or_insert((0.0, 0));
        e.0 += r;
        e.1 += 1;
    }
    m.values().map(|(s, n)| s / *n as f64).collect()
}

/// The Sharpe ratio of a series of returns (ddof 1), if it has 3 values and a variance.
fn sharpe(x: &[f64]) -> Option<f64> {
    if x.len() < 3 {
        return None;
    }
    let sd = crate::trading::stats::std(x, 1);
    let s = crate::trading::stats::mean(x) / sd;
    s.is_finite().then_some(s)
}

/// The Sharpe ratio of the weekly series of each rule over all its trades (the other trials of the deflation).
pub fn rule_sharpes(tf: &TradesFile) -> Vec<f64> {
    let mut by: HashMap<(u32, i64), (f64, usize)> = HashMap::new();
    for t in &tf.trades {
        let e = by.entry((t.rule, t.signal)).or_insert((0.0, 0));
        e.0 += t.ret;
        e.1 += 1;
    }
    let mut keys: Vec<(u32, i64)> = by.keys().copied().collect();
    keys.sort_unstable();
    let mut out = Vec::new();
    let mut k = 0;
    while k < keys.len() {
        let rule = keys[k].0;
        let mut series = Vec::new();
        while k < keys.len() && keys[k].0 == rule {
            let (s, n) = by[&keys[k]];
            series.push(s / n as f64);
            k += 1;
        }
        out.extend(sharpe(&series));
    }
    out
}

fn quarter_of(day: i64) -> String {
    let t = mapcheck::dates::format(day);
    let m: u32 = t[5..7].parse().unwrap_or(1);
    format!("{}-Q{}", &t[..4], (m - 1) / 3 + 1)
}

/// The figures of one list of walk-forward trades: count, mean return, hit rate, mean excess, and the t of the monthly means.
fn group_line(label: &str, t: &[&WfTrade]) -> String {
    let rets: Vec<f64> = t.iter().map(|x| x.ret).collect();
    let (mean, hit) = mean_hit(&rets);
    let ex: Vec<(i64, f64)> = t.iter().map(|x| (x.signal, x.excess)).collect();
    let finite: Vec<f64> = ex.iter().map(|x| x.1).filter(|x| x.is_finite()).collect();
    let (mex, _) = mean_hit(&finite);
    let m = monthly_t(&ex);
    format!("  {label}: {} trades, mean return {:+.2}%, hit rate {:.1}%, mean excess {:+.2}%, monthly excess {:+.2}% (t {:.2}, {} months)", t.len(), 100.0 * mean, 100.0 * hit, 100.0 * mex, 100.0 * m.mean, m.t, m.months)
}

/// What the page needs besides the two walks.
pub struct PageInput<'a> {
    pub tf: &'a TradesFile,
    pub walk: &'a Walk,
    /// The file and the walk of the placebo, if it was run.
    pub placebo: Option<(&'a TradesFile, &'a Walk)>,
    pub min_trades: usize,
    pub prior_variants: usize,
    /// The seconds of the walk-forward pass.
    pub seconds: f64,
}

/// The page: P1 to P5 with their values and the total, then the figures with no pass rule, then the limits.
pub fn render(inp: &PageInput) -> (String, Verdict) {
    let tf = inp.tf;
    let t = &tf.trades;
    let w = inp.walk;
    let picked: Vec<&WfTrade> = w.picked.iter().map(|&i| &t[i]).collect();
    let mut s = String::new();
    let _ = writeln!(s, "TRADE-LEVEL WALK-FORWARD. {} rules in the grid; minimum {} trades (closed or marked open); {} trades in the file; {} signal dates.", tf.rule_ids.len(), inp.min_trades, t.len(), w.dates.len());
    let in_use = w.chosen.iter().filter(|c| c.is_some()).count();
    let mut used: Vec<u32> = w.chosen.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let switches = w.chosen.windows(2).filter(|p| p[0].is_some() && p[1].is_some() && p[0] != p[1]).count();
    let _ = writeln!(s, "a rule was in use on {in_use} of {} dates; {} different rules; {switches} changes of the rule.", w.dates.len(), used.len());

    // P1
    let ex: Vec<(i64, f64)> = picked.iter().map(|x| (x.signal, x.excess)).collect();
    let n_ex = ex.iter().filter(|x| x.1.is_finite()).count();
    let p1 = monthly_t(&ex);
    let p1_pass = p1.mean > 0.0 && p1.t >= T_LIMIT;
    let _ = writeln!(s, "\nP1 mean excess of the walk-forward trades: {} (monthly mean {:+.3}%, Newey-West t {:.2} with {NW_LAGS} lags, {} months, {n_ex} trades with an excess; the trade mean is {:+.3}%; pass: mean above 0 and t of {T_LIMIT:.1} or more)", pf(p1_pass), 100.0 * p1.mean, p1.t, p1.months, 100.0 * mean_hit(&ex.iter().map(|x| x.1).filter(|x| x.is_finite()).collect::<Vec<_>>()).0);

    // P2
    let p2 = inp.placebo.map(|(ptf, pw)| {
        let pp: Vec<(i64, f64)> = pw.picked.iter().map(|&i| (ptf.trades[i].signal, ptf.trades[i].excess)).collect();
        (monthly_t(&pp), pw.picked.len())
    });
    let p2_pass = p2.and_then(|(m, _)| m.t.is_finite().then_some(m.t.abs() < T_LIMIT));
    match p2 {
        Some((m, n)) => {
            let _ = writeln!(s, "P2 placebo (shuffled panel, the same {} rules, the same weekly choice): {} (t of P1 {:.2}, monthly mean {:+.3}%, {n} walk-forward trades, {} months; pass: t below {T_LIMIT:.1} in size)", tf.rule_ids.len(), p2_pass.map_or("NOT DEFINED (no t)", pf), m.t, 100.0 * m.mean, m.months);
        }
        None => {
            let _ = writeln!(s, "P2 placebo: NOT RUN (give --placebo-trades with the trades of the shuffled panel): the total cannot be a pass");
        }
    }

    // P3
    let split = mapcheck::dates::parse(HALF_DAY).unwrap_or(0);
    let half = |first: bool| -> (Monthly, usize) {
        let v: Vec<(i64, f64)> = ex.iter().copied().filter(|x| (x.0 < split) == first).collect();
        (monthly_t(&v), v.iter().filter(|x| x.1.is_finite()).count())
    };
    let (h1, n1) = half(true);
    let (h2, n2) = half(false);
    let p3_pass = h1.mean > 0.0 && h2.mean > 0.0;
    let _ = writeln!(
        s,
        "P3 mean excess in each half: {} (signals before {HALF_DAY}: {:+.3}% over {} months, {n1} trades; signals from {HALF_DAY}: {:+.3}% over {} months, {n2} trades; pass: both above 0)",
        pf(p3_pass),
        100.0 * h1.mean,
        h1.months,
        100.0 * h2.mean,
        h2.months
    );

    // P4
    let p4_pass = picked.len() >= P4_MIN_TRADES;
    let _ = writeln!(s, "P4 walk-forward trades: {} ({} trades; pass: {P4_MIN_TRADES} or more)", pf(p4_pass), picked.len());

    // P5
    let _ = writeln!(s, "P5 SURVIVOR BIAS: {} ({})", if SURVIVOR_BIAS { "SURVIVOR BIAS" } else { "none" }, if SURVIVOR_BIAS { "the universe is today's list; the failed companies are missing, which flatters the longs and hurts the shorts; no pass until chain row M1 gives the universe of each date" } else { "the universe of each date" });
    let verdict = Verdict { p1: p1_pass, p2: p2_pass, p3: p3_pass, p4: p4_pass, survivor_bias: SURVIVOR_BIAS };
    let _ = writeln!(s, "{}", total_line(&verdict));

    // reported, no pass rule
    let _ = writeln!(s, "\nREPORTED, NO PASS RULE");
    let rets: Vec<f64> = picked.iter().map(|x| x.ret).collect();
    let (mean, hit) = mean_hit(&rets);
    let _ = writeln!(s, "walk-forward trades: {}; mean return of a trade {:+.2}%; hit rate {:.1}%", rets.len(), 100.0 * mean, 100.0 * hit);
    let _ = writeln!(s, "long and short apart:");
    for (name, long) in [("long", true), ("short", false)] {
        let g: Vec<&WfTrade> = picked.iter().copied().filter(|x| x.long == long).collect();
        let _ = writeln!(s, "{}", group_line(name, &g));
    }
    let _ = writeln!(s, "exits by reason:");
    for r in [Reason::Target, Reason::Stop, Reason::Time] {
        let g: Vec<&WfTrade> = picked.iter().copied().filter(|x| x.reason == r).collect();
        let (m, _) = mean_hit(&g.iter().map(|x| x.ret).collect::<Vec<_>>());
        let _ = writeln!(s, "  {}: {} trades ({:.1}%), mean return {:+.2}%", r.name(), g.len(), if picked.is_empty() { 0.0 } else { 100.0 * g.len() as f64 / picked.len() as f64 }, 100.0 * m);
    }
    let _ = writeln!(s, "by year of the signal:");
    let mut years: BTreeMap<String, Vec<&WfTrade>> = BTreeMap::new();
    for x in &picked {
        years.entry(mapcheck::dates::format(x.signal)[..4].to_string()).or_default().push(x);
    }
    for (y, g) in &years {
        let _ = writeln!(s, "{}", group_line(y, g));
    }
    let _ = writeln!(s, "the rule chosen at the first signal date of each quarter:");
    let mut seen_q: Vec<String> = Vec::new();
    for (d, c) in w.dates.iter().zip(&w.chosen) {
        let q = quarter_of(*d);
        if !seen_q.contains(&q) {
            let _ = writeln!(s, "  {q} ({}): {}", mapcheck::dates::format(*d), c.map_or("no rule (no rule has the minimum)", |k| tf.rule_ids[k as usize].as_str()));
            seen_q.push(q);
        }
    }
    let _ = writeln!(s, "run time of the walk-forward pass: {:.1} s", inp.seconds);
    let days: f64 = picked.iter().map(|x| (x.exit - x.entry) as f64).sum();
    let _ = writeln!(s, "return for a year of capital (365 * the sum of the returns / the sum of the days held): {}", if days > 0.0 { format!("{:+.2}%", 100.0 * 365.0 * rets.iter().sum::<f64>() / days) } else { "not defined".to_string() });
    if rets.is_empty() {
        let _ = writeln!(s, "worst 5% of the trades: no trade");
    } else {
        let sorted = sorted_copy(&rets);
        let k = ((0.05 * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
        let worst = sorted[..k].iter().sum::<f64>() / k as f64;
        let _ = writeln!(s, "worst 5% of the trades: the 5th percentile of the return is {:+.2}%; the mean of the worst {k} trades is {:+.2}%", 100.0 * percentile(&sorted, 5.0), 100.0 * worst);
    }
    // the shorts again with a borrow fee of 300 bp
    let shorts: Vec<&WfTrade> = picked.iter().copied().filter(|x| !x.long).collect();
    let extra = |x: &WfTrade| (STRESS_BORROW_BP - tf.costs[x.rule as usize].borrow_bp) / 1e4 * (x.exit - x.entry) as f64 / 365.0;
    let stressed: Vec<WfTrade> = shorts.iter().map(|x| WfTrade { ret: x.ret - extra(x), excess: x.excess - extra(x), ..**x }).collect();
    let refs: Vec<&WfTrade> = stressed.iter().collect();
    let _ = writeln!(s, "the walk-forward short trades again with a borrow fee of {STRESS_BORROW_BP} bp a year (the same trades, the return less the extra fee for the days held; the choice is not made again):");
    let _ = writeln!(s, "{}", group_line("short, 300 bp", &refs));
    // the trial count and the deflated Sharpe ratio
    let trials = trial_count(tf.rule_ids.len(), inp.prior_variants);
    let _ = writeln!(s, "trial count: {} rules + {} prior variants = {trials}", tf.rule_ids.len(), inp.prior_variants);
    let path = weekly_series(picked.iter().map(|x| (x.signal, x.ret)));
    let others = rule_sharpes(tf);
    match risk::dsr(&path, trials, &others) {
        Some(d) => {
            let a = WEEKS.sqrt();
            let _ = writeln!(
                s,
                "deflated Sharpe ratio of the walk-forward path with {trials} trials: Sharpe {:.2} a year ({:.4} for each signal week, {} weeks with a trade; skew {:.2}, kurtosis {:.2}); SR0 (the best Sharpe of that many trials by chance) {:.2} a year; probability that the true Sharpe is above SR0: {:.3} [{}: the {} rules of the grid]. The path is the mean return of the trades of each signal week: the holds overlap, so it is a rough input, not a capital path.",
                d.sharpe_daily * a,
                d.sharpe_daily,
                d.n_obs,
                d.skew,
                d.kurt,
                d.sr0_daily * a,
                d.prob,
                if others.is_empty() { d.sr_var_source.clone() } else { "the variance of the weekly Sharpe ratios of the rules of the grid and of this path".to_string() },
                others.len()
            );
        }
        None => {
            let _ = writeln!(s, "deflated Sharpe ratio of the walk-forward path with {trials} trials: not defined (fewer than 3 signal weeks with a trade, or no variance)");
        }
    }
    // the in-sample best rule
    let (mut sum, mut cnt) = (vec![0.0; tf.rule_ids.len()], vec![0usize; tf.rule_ids.len()]);
    for x in t {
        sum[x.rule as usize] += x.ret;
        cnt[x.rule as usize] += 1;
    }
    match best_rule(&sum, &cnt, inp.min_trades) {
        Some(k) => {
            let k = k as usize;
            let _ = writeln!(s, "in-sample best rule of the whole period ({IN_SAMPLE_LABEL}): {} with {} trades, mean return of a trade {:+.2}%", tf.rule_ids[k], cnt[k], 100.0 * sum[k] / cnt[k] as f64);
        }
        None => {
            let _ = writeln!(s, "in-sample best rule of the whole period ({IN_SAMPLE_LABEL}): no rule has {} trades", inp.min_trades);
        }
    }
    let _ = writeln!(s, "\nLIMITS: the universe is today's list (SURVIVOR BIAS until chain row M1 gives the companies that left: a pass here is \"consistent with\" an edge on survivors, never a proof); price returns (no dividend; a short pays none); daily bars (a stop or a target that the day range touches fills at its price); the borrow fee of 50 bp a year is an ASSUMPTION (the store has no borrow-fee data); one trade at a time for each ticker is kept inside each rule, so a change of the rule can hold two trades of one ticker; a trade with no exit before the data ends is not in the file. The years 2018 to 2026 were seen by earlier value-signal runs, so the run describes; only a paper record after a sleeve is a test.");
    let _ = writeln!(s, "{}; {}", harness::UNIVERSE_LABEL, harness::PRICE_LABEL);
    (s, verdict)
}

fn pf(b: bool) -> &'static str {
    if b {
        "PASS"
    } else {
        "FAIL"
    }
}

/// The two trades files must come from the same panel and the same grid; the first is real, the second is the placebo.
pub fn check_pair(real: &TradesFile, placebo: &TradesFile) -> Result<(), String> {
    if real.meta.get("shuffle") != "none" {
        return Err(format!("--trades is a placebo file (shuffle {}): give the real trades", real.meta.get("shuffle")));
    }
    if placebo.meta.get("shuffle") == "none" || placebo.meta.get("shuffle").is_empty() {
        return Err("--placebo-trades is not a placebo file (the header has no shuffle seed): make it with fa portfolio trades --shuffle SEED".into());
    }
    if real.rule_ids != placebo.rule_ids || real.costs != placebo.costs {
        return Err("the placebo trades have other rules than the real trades".into());
    }
    for k in ["rules_sha256", "panel_sha256", "panel_start", "panel_end", "trades_end", "panel_paths", "panel_seed", "panel_tickers_sha256", "panel_table_sha256", "borrow_bp_default", "code_key", "store"] {
        if real.meta.get(k) != placebo.meta.get(k) {
            return Err(format!("the placebo trades and the real trades differ in {k} ({} and {})", placebo.meta.get(k), real.meta.get(k)));
        }
    }
    Ok(())
}

/// The minimum of trades of a rule: `--min-trades`, else `MIN_TRADES` (30).
pub fn min_trades_of(args: &[String]) -> Result<usize, String> {
    opt(args, "--min-trades").map_or(Ok(MIN_TRADES), |v| v.parse().map_err(|_| "--min-trades: a whole number".to_string()))
}

/// The grid of the hypothesis `id` is the committed rules file of the convention; the headers of the trades files must hold its hash.
pub fn registered_rules_check(repo: &Path, id: &str, headers: &[(&str, &str)]) -> Result<(), String> {
    let proof = harness::prove_committed(repo, &rules_path(repo, id)).map_err(|e| format!("the registered rules file of the hypothesis (trading/hypotheses/data/{id}-rules.toml): {e}"))?;
    check_registered_rules(&proof.sha256, &proof.path, headers)
}

/// The rules file of a hypothesis `<id>` is `trading/hypotheses/data/<id>-rules.toml`.
pub fn rules_path(repo: &Path, id: &str) -> PathBuf {
    repo.join("trading").join("hypotheses").join("data").join(format!("{id}-rules.toml"))
}

/// The grid of the trades must be the registered grid: each `(name, rules_sha256 of its header)` must equal `registered`.
pub fn check_registered_rules(registered: &str, file: &str, headers: &[(&str, &str)]) -> Result<(), String> {
    for (name, got) in headers {
        if *got != registered {
            return Err(format!("the rules of {name} are not the registered grid: its header has rules_sha256 {got}, the committed {file} has {registered}"));
        }
    }
    Ok(())
}

const KNOWN: [&str; 8] = ["--trades", "--placebo-trades", "--min-trades", "--out", "--cache", "--hypothesis", "--read-window", "--read-reason"];

/// `fa portfolio walkforward`.
pub fn command(repo: &Path, args: &[String]) -> Result<(), String> {
    check_options(args, &KNOWN)?;
    refuse_existing(args, &["--out"])?;
    let trades_file = opt(args, "--trades").ok_or("--trades is needed")?;
    let out_file = opt(args, "--out").ok_or("--out is needed")?;
    let min_trades = min_trades_of(args)?;
    if min_trades == 0 {
        return Err("--min-trades: 1 or more".into());
    }
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let t0 = std::time::Instant::now();
    if opt(args, "--hypothesis").is_some() {
        if let Some(x) = [harness::READ_WINDOW, harness::READ_REASON].iter().find(|x| opt(args, x).is_some()) {
            return Err(format!("{x} is for a run with no hypothesis file: a hypothesis run reads the window of its file"));
        }
    }
    let text = std::fs::read_to_string(trades_file).map_err(|e| format!("{trades_file}: {e}"))?;
    let tf = read_trades(&text)?;
    let placebo_text = opt(args, "--placebo-trades").map(|f| std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))).transpose()?;
    let placebo = placebo_text.as_deref().map(read_trades).transpose()?;
    if tf.trades.is_empty() {
        return Err("the trades file has no trade".into());
    }
    let (first, last) = tf.trades.iter().fold((i64::MAX, i64::MIN), |(a, b), x| (a.min(x.signal), b.max(x.signal)));
    let strategy = harness::WALKFORWARD;
    // A run with no hypothesis file: the registered windows are checked before any price file is read. The run reads up to
    // the latest signal or exit of the trades (the returns of the trades hold the prices of their exit days).
    let read_to = tf.trades.iter().chain(placebo.iter().flat_map(|p| p.trades.iter())).fold(last, |m, x| m.max(x.signal).max(x.exit));
    let permit = match opt(args, "--hypothesis") {
        Some(_) => None,
        None => Some(harness::guard_windows(repo, &harness::TRADES_AND_SIGNAL, first, LastDay::Data(read_to), args)?),
    };
    // Each registered window that this run reads gets a record BEFORE any price file is read (also a run that fails leaves it).
    let (code, dirty) = harness::code_state(repo);
    let mut exploratory_note = String::new();
    let grid = serde_json::json!({
        "n_rules": tf.rule_ids.len(), "rules_sha256": tf.meta.get("rules_sha256"), "panel_sha256": tf.meta.get("panel_sha256"),
        "min_trades": min_trades, "borrow_bp_default": tf.meta.get("borrow_bp_default"), "n_trades": tf.trades.len(),
        "placebo": placebo.as_ref().map(|p| serde_json::json!({ "shuffle": p.meta.get("shuffle"), "n_trades": p.trades.len() })),
        "panel": { "start": tf.meta.get("panel_start"), "end": tf.meta.get("panel_end"), "paths": tf.meta.get("panel_paths"), "seed": tf.meta.get("panel_seed"), "tickers_sha256": tf.meta.get("panel_tickers_sha256"), "table_sha256": tf.meta.get("panel_table_sha256") },
    });
    if let Some(permit) = permit.as_ref().filter(|p| !p.reads.is_empty()) {
        let run = serde_json::json!({
            "code": { "commit": code, "dirty": dirty },
            "run": { "start": mapcheck::dates::format(first), "end": mapcheck::dates::format(read_to) },
            "strategy": strategy, "command": harness::log_args(repo, args), "store": "<store>", "grid": grid,
            "history_incomplete": harness::history_state(repo),
        });
        let files = harness::record_window_reads(repo, permit, &harness::utc_stamp(harness::now_secs()), &run)?;
        for (read, p) in permit.reads.iter().zip(files) {
            let _ = writeln!(exploratory_note, "WARNING: this exploratory run reads the out-of-sample window of '{}' from {}: window read recorded: {p} (commit it with your work)", read.id, mapcheck::dates::format(read.window_start));
        }
    }
    let prov = Provenance::current(&cache);
    check_fresh(&tf.meta.as_panel_header(), &prov)?;
    if let Some(p) = &placebo {
        check_fresh(&p.meta.as_panel_header(), &prov)?;
        check_pair(&tf, p)?;
    }

    // The record of the run is written BEFORE the first result exists.
    let mut state: Option<(PathBuf, harness::Counts, bool, bool, Vec<String>, i64)> = None;
    let mut record = serde_json::Value::Null;
    let mut prior_variants = 0usize;
    match opt(args, "--hypothesis") {
        Some(f) => {
            let proof = harness::prove_committed(repo, &PathBuf::from(f))?;
            let h = Hypothesis::parse(&proof.text)?;
            if let Some(note) = h.power_note() {
                println!("{note}");
            }
            let stem = Path::new(f).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if stem != h.id {
                return Err(format!("the id '{}' of the hypothesis is not the file name '{stem}'", h.id));
            }
            if h.strategy != strategy {
                return Err(format!("the strategy of the hypothesis '{}' is '{}', not {strategy}", h.id, h.strategy));
            }
            if !h.params.is_empty() {
                return Err("a trade-walkforward hypothesis has no params (the grid is the rules file; the minimum is 30)".into());
            }
            let mut headers = vec![("--trades", tf.meta.get("rules_sha256"))];
            if let Some(p) = &placebo {
                headers.push(("--placebo-trades", p.meta.get("rules_sha256")));
            }
            registered_rules_check(repo, &h.id, &headers)?;
            if min_trades != MIN_TRADES {
                return Err(format!("--min-trades {min_trades}: a hypothesis run uses the minimum of the hypothesis, {MIN_TRADES}"));
            }
            if placebo.is_none() {
                eprintln!("fa: WARNING: no --placebo-trades: P2 is not run, and the total cannot be a pass");
            }
            if let Some(why) = harness::history_state(repo) {
                return Err(format!("the git history of the run logs is incomplete ({why}): a hypothesis run is refused, because the variant count could be too low"));
            }
            // the universe of the file is the tickers file of the panel
            let uni = std::fs::read(h.universe_path(repo)).map_err(|e| format!("universe {}: {e}", h.universe))?;
            if harness::sha256_hex(&uni) != tf.meta.get("panel_tickers_sha256") {
                return Err(format!("the universe file of the hypothesis is not the tickers file of the panel (hash {} against {})", harness::sha256_hex(&uni), tf.meta.get("panel_tickers_sha256")));
            }
            let day = |v: &Option<String>| v.as_deref().and_then(mapcheck::dates::parse);
            if day(&h.start).is_some_and(|s| first < s) || day(&h.end).is_some_and(|e| last > e) {
                return Err("the signal dates of the trades are outside the start and end of the hypothesis file".into());
            }
            prior_variants = h.prior_variants.unwrap_or(0) as usize;
            let res = harness::resolve(repo, &h)?;
            let counts = harness::count_runs(repo, &h, &res);
            let read = harness::oos_read(last, res.window_start);
            // the table of the panel is in the fit sample unless it is a cut table of the repository (MIN-B of the V5 validation)
            let in_sample = table_in_sample(&cut_table_hashes(repo), tf.meta.get("panel_table_sha256"), tf.meta.get("panel_start"));
            let (clean, why) = harness::oos_clean(&h, &res.window_id, &counts.earlier_reads, &counts.exploratory_dates, in_sample);
            let stamp = harness::utc_stamp(harness::now_secs());
            record = serde_json::json!({
                "schema": 2, "status": "started", "kind": "trade-walkforward", "id": h.id, "strategy": strategy, "family": res.family, "parent": h.parent, "ancestors": res.chain,
                "run_time_utc": stamp,
                "labels": { "universe": harness::UNIVERSE_LABEL, "prices": harness::PRICE_LABEL },
                "code": { "commit": code, "dirty": dirty },
                "build": { "commit": harness::BUILD_COMMIT, "dirty": harness::BUILD_DIRTY, "is_head": !harness::BUILD_COMMIT.is_empty() && code.as_deref() == Some(harness::BUILD_COMMIT) },
                "store": { "commit": prov.store, "dirty": null },
                "split_table": { "sha256": prov.splits_sha256, "commit": prov.splits_commit },
                "hypothesis": {
                    "file": proof.path, "sha256": proof.sha256, "commit": proof.commit, "commit_time": proof.commit_time, "registered": h.date,
                    "universe": h.universe, "universe_sha256": harness::sha256_hex(&uni), "text": h.hypothesis, "success": h.success, "prior_variants": h.prior_variants,
                },
                "oos_read": read, "oos_clean": clean,
                "oos": { "window_start": mapcheck::dates::format(res.window_start), "window_owner": res.window_id, "reasons_not_clean": why },
                "variant_count": {
                    "hypothesis": counts.variants_id(), "family": counts.variants_family(), "logged_runs_hypothesis": counts.n_id, "logged_runs_family": counts.n_family,
                    "prior_variants_hypothesis": counts.prior_id, "prior_variants_family": counts.prior_family,
                },
                "grid": grid,
                "config": { "command": harness::log_args(repo, args), "start": mapcheck::dates::format(first), "end": mapcheck::dates::format(last), "store": "<store>" },
            });
            let path = harness::write_started(repo, &h.id, &stamp, &record)?;
            eprintln!("run log started: {} (no result is printed before the run ends)", harness::rel_path(repo, &path.to_string_lossy()));
            state = Some((path, counts, read, clean, why, res.window_start));
        }
        None => {
            exploratory_note.push_str("exploratory run: no hypothesis file, not usable for a decision (not counted as a variant; the prior variants are counted as 0)\n");
        }
    }

    let work = || -> Result<(String, String, Verdict, usize, f64), String> {
        let mut names: Vec<String> = tf.tickers.clone();
        if let Some(p) = &placebo {
            names.extend(p.tickers.iter().cloned());
        }
        names.sort();
        names.dedup();
        // a run with no hypothesis file reads no bar after the last day that the guard checked
        let bars = load_bars(&cache, &names, if permit.is_some() { read_to } else { i64::MAX });
        let t1 = std::time::Instant::now();
        let w = walk_file(&tf, &bars, min_trades);
        let pw = placebo.as_ref().map(|p| walk_file(p, &bars, min_trades));
        let secs = t1.elapsed().as_secs_f64();
        let mut lines: Vec<u32> = w.picked.iter().map(|&i| tf.trades[i].line).collect();
        lines.sort_unstable();
        let all: Vec<&str> = text.lines().collect();
        let mut out = String::new();
        for l in &all[..HEAD_LINES] {
            out.push_str(l);
            out.push('\n');
        }
        for l in &lines {
            out.push_str(all[*l as usize]);
            out.push('\n');
        }
        let _ = writeln!(out, "# end n_trades={}", lines.len());
        let rets: Vec<f64> = w.picked.iter().map(|&i| tf.trades[i].ret).collect();
        let mean = if rets.is_empty() { f64::NAN } else { rets.iter().sum::<f64>() / rets.len() as f64 };
        let input = PageInput { tf: &tf, walk: &w, placebo: placebo.as_ref().zip(pw.as_ref()), min_trades, prior_variants, seconds: secs };
        let (page, verdict) = render(&input);
        Ok((page, out, verdict, rets.len(), mean))
    };
    let outcome = work();
    let finish = |extra: serde_json::Value| -> Result<(), String> {
        let Some((path, ..)) = &state else { return Ok(()) };
        let mut rec = record.clone();
        if let (Some(r), Some(e)) = (rec.as_object_mut(), extra.as_object()) {
            r.extend(e.clone());
        }
        harness::finalize(path, &rec)
    };
    match outcome {
        Err(e) => {
            if let Err(f) = finish(serde_json::json!({ "status": "failed", "error": e })) {
                eprintln!("fa: the run log: {f}");
            }
            Err(e)
        }
        Ok((rep, out, verdict, n, mean)) => {
            let mut body = rep;
            body.push_str(&exploratory_note);
            if let Some((path, counts, read, clean, why, window)) = &state {
                let _ = writeln!(body, "hypothesis run: oos-read {read}; oos_clean {clean}; out-of-sample window from {}", mapcheck::dates::format(*window));
                for x in why {
                    let _ = writeln!(body, "  - not clean: {x}");
                }
                let _ = writeln!(body, "runs of this hypothesis: {}; runs of the family: {}; rules in the grid: {} (logged for the deflation of the result)", counts.variants_id(), counts.variants_family(), tf.rule_ids.len());
                let _ = writeln!(body, "run log (done): {}", harness::rel_path(repo, &path.to_string_lossy()));
            }
            if dirty {
                body.push_str("WARNING: the code has changes that are not committed (code_dirty).\n");
            }
            if let Err(e) = write_new(out_file, &out) {
                if let Err(f) = finish(serde_json::json!({ "status": "failed", "error": e })) {
                    eprintln!("fa: the run log: {f}");
                }
                return Err(e);
            }
            let _ = writeln!(body, "walk-forward trades written to {out_file}; wall time {:.1} s", t0.elapsed().as_secs_f64());
            let results = serde_json::json!({
                "walkforward_trades": n, "mean_return_per_trade": mean, "rules_in_grid": tf.rule_ids.len(), "min_trades": min_trades,
                "p1": verdict.p1, "p2": verdict.p2, "p3": verdict.p3, "p4": verdict.p4, "survivor_bias": verdict.survivor_bias, "total": total_line(&verdict),
            });
            publish(|| finish(serde_json::json!({ "status": "done", "results": results })), &body, &mut |t| print!("{t}"))
        }
    }
}

/// The SHA-256 and the cut year of each cut table of the repository: a parameter table (`trading/hypotheses/data/*.toml`,
/// `analysis/priors/*.toml`) whose `[meta]` command has `--cut YEAR` or `--cut=YEAR` (fitted only on the fiscal years up to YEAR).
pub fn cut_table_hashes(repo: &Path) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    for dir in ["trading/hypotheses/data", "analysis/priors"] {
        let Ok(rd) = std::fs::read_dir(repo.join(dir)) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("toml") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            let text = String::from_utf8_lossy(&bytes);
            if let Some(year) = text.lines().take(10).find(|l| l.trim_start().starts_with("command =")).and_then(cut_year) {
                out.push((sha256_hex(&bytes), year));
            }
        }
    }
    out
}

/// The year after `--cut` (`--cut 2016` or `--cut=2016`) in a command line.
pub fn cut_year(command: &str) -> Option<i32> {
    let rest = command.split("--cut").nth(1)?;
    let digits: String = rest.trim_start_matches([' ', '=']).chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The table of the panel is in the fit sample of the window, unless it is a cut table whose cut year is at least 2 years before
/// the first year of the window (the fiscal year of the cut is filed in the next year). An unknown table, or no start, is in sample.
pub fn table_in_sample(cut_tables: &[(String, i32)], table_sha256: &str, window_start: &str) -> bool {
    let start_year: Option<i32> = window_start.get(..4).and_then(|y| y.parse().ok());
    match (cut_tables.iter().find(|(h, _)| h == table_sha256), start_year) {
        (Some((_, cut)), Some(y)) => y < cut + 2,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> i64 {
        mapcheck::dates::parse(s).unwrap()
    }

    const FREE: RuleCost = RuleCost { cost_bp: 0.0, borrow_bp: 0.0 };

    /// A trade of ticker 0 with a signal, an entry the next day and an exit.
    fn t(rule: u32, signal: &str, exit: &str, ret: f64) -> WfTrade {
        WfTrade { rule, ticker: 0, long: true, signal: d(signal), entry: d(signal) + 3, entry_px: 100.0, exit: d(exit), reason: Reason::Time, ret, excess: ret, line: 0 }
    }

    /// A mark that reads no bar: no open trade is counted.
    fn no_mark() -> impl Fn(u32, i64) -> Option<(i64, f64)> {
        |_, _| None
    }

    /// Rule 0 wins (+10%) and rule 1 loses (-10%) on the trades of 2020-01-03; both close on 2020-01-10.
    fn base() -> Vec<WfTrade> {
        vec![
            t(0, "2020-01-03", "2020-01-10", 0.10),
            t(1, "2020-01-03", "2020-01-10", -0.10),
            t(0, "2020-01-10", "2020-01-20", 0.0),
            t(1, "2020-01-10", "2020-01-20", 0.0),
            t(0, "2020-01-17", "2020-01-30", 0.05),
            t(1, "2020-01-17", "2020-01-30", 0.0),
        ]
    }

    fn chosen(w: &Walk) -> Vec<(String, Option<u32>)> {
        w.dates.iter().map(|x| mapcheck::dates::format(*x)).zip(w.chosen.iter().copied()).collect()
    }

    fn at(w: &Walk, day: &str) -> Option<u32> {
        w.chosen[w.dates.iter().position(|x| *x == d(day)).unwrap()]
    }

    fn bar(day: &str, c: f64) -> Bar {
        Bar { day: d(day), o: c, h: c, l: c, c }
    }

    #[test]
    fn a_closed_trade_counts_only_after_its_exit_day() {
        let w = walk_forward(&base(), &[FREE, FREE], 1, &no_mark());
        // 01-03: nothing closed. 01-10: the trades of 01-03 exit ON 01-10: not before it, still nothing.
        // 01-17: they have closed (rule 0 +10%, rule 1 -10%); the trades of 01-10 (exit 01-20) are open and have no mark here.
        assert_eq!(chosen(&w), [("2020-01-03".to_string(), None), ("2020-01-10".to_string(), None), ("2020-01-17".to_string(), Some(0))]);
        assert_eq!(w.picked.len(), 1);
        assert_eq!(base()[w.picked[0]].ret, 0.05);
    }

    #[test]
    fn the_minimum_count_keeps_a_rule_with_few_trades_out() {
        let w = walk_forward(&base(), &[FREE, FREE], 2, &no_mark());
        assert!(w.chosen.iter().all(|c| c.is_none()) && w.picked.is_empty());
    }

    #[test]
    fn a_trade_still_open_counts_with_its_mark_and_the_closed_only_choice_is_not_the_choice() {
        // Rule 0 closed one winner (+5%, exit 01-10). Rule 1 closed one trade at +1% (exit 01-10) and holds an open loser: entry 100,
        // signal 01-03, exit 02-28, the close before 01-17 is 80 (-20%). With the closed trades only, rule 1 wins at 01-17.
        // With the mark, rule 1 has the mean of +1% and -20% = -9.5%, and rule 0 is chosen.
        let tr = vec![
            t(0, "2020-01-03", "2020-01-10", 0.05),
            t(1, "2020-01-03", "2020-01-10", 0.09),
            WfTrade { ticker: 1, ..t(1, "2020-01-03", "2020-02-28", -0.5) },
            t(0, "2020-01-17", "2020-01-30", 0.0),
            t(1, "2020-01-17", "2020-01-30", 0.0),
        ];
        let closed_only = walk_forward(&tr, &[FREE, FREE], 1, &no_mark());
        assert_eq!(at(&closed_only, "2020-01-17"), Some(1), "closed trades only: rule 1 (+9%)");
        let bars: Vec<Vec<Bar>> = vec![vec![], vec![bar("2020-01-03", 100.0), bar("2020-01-16", 80.0), bar("2020-01-17", 1.0)]];
        let mark = |tk: u32, day: i64| last_close_before(&bars[tk as usize], day);
        let w = walk_forward(&tr, &[FREE, FREE], 1, &mark);
        // rule 1: (+9% and -20%) / 2 = -5.5%; rule 0: +5%. The close of 01-17 (1.0) is not read.
        assert_eq!(at(&w, "2020-01-17"), Some(0), "with the mark of the open trade, rule 0");
        // the count: with a minimum of 3, rule 1 has 2 trades (one closed, one open) and rule 0 has 1: nobody qualifies
        let w3 = walk_forward(&tr, &[FREE, FREE], 3, &mark);
        assert_eq!(at(&w3, "2020-01-17"), None);
        let w2 = walk_forward(&tr, &[FREE, FREE], 2, &mark);
        assert_eq!(at(&w2, "2020-01-17"), Some(1), "only rule 1 has 2 trades: it is chosen at -5.5%");
    }

    #[test]
    fn the_mark_of_an_open_trade_has_the_entry_cost_and_the_borrow_fee() {
        // a short: entry 100, the last close before 2020-01-17 is 90 on 2020-01-16; entry day 2020-01-06 (10 days before)
        // cost 10 bp, borrow 365 bp a year: (100 * 0.999 - 90) / 100 - 0.0365 * 10 / 365 = 0.099 - 0.001 = 0.098
        let cost = [RuleCost { cost_bp: 10.0, borrow_bp: 365.0 }, FREE];
        let tr = vec![
            WfTrade { long: false, entry: d("2020-01-06"), ..t(0, "2020-01-03", "2020-03-01", 0.0) },
            t(1, "2020-01-03", "2020-01-10", 0.05),
            t(0, "2020-01-17", "2020-01-30", 0.0),
        ];
        let bars = vec![bar("2020-01-06", 100.0), bar("2020-01-16", 90.0)];
        let mark = |_: u32, day: i64| last_close_before(&bars, day);
        // rule 0: one open short at +9.8%; rule 1: one closed trade at +5%: rule 0 is chosen
        let w = walk_forward(&tr, &cost, 1, &mark);
        assert_eq!(at(&w, "2020-01-17"), Some(0));
        // with a 5.2% closed trade for rule 1 the order flips: the mark is 9.8%, not 10%: check both sides of 9.8%
        let mut hi = tr.clone();
        hi[1].ret = 0.099;
        assert_eq!(at(&walk_forward(&hi, &cost, 1, &mark), "2020-01-17"), Some(1));
        let mut lo = tr;
        lo[1].ret = 0.097;
        assert_eq!(at(&walk_forward(&lo, &cost, 1, &mark), "2020-01-17"), Some(0));
    }

    #[test]
    fn a_trade_that_has_not_entered_before_t_is_not_counted() {
        // the signal is before t, the entry day is t itself: no mark, no count
        let mut tr = base();
        tr.push(WfTrade { entry: d("2020-01-17"), ..t(1, "2020-01-14", "2020-02-20", -0.9) });
        let bars = vec![bar("2020-01-14", 1000.0)];
        let mark = |_: u32, day: i64| last_close_before(&bars, day);
        let w = walk_forward(&tr, &[FREE, FREE], 1, &mark);
        assert_eq!(at(&w, "2020-01-17"), Some(0));
    }

    #[test]
    fn a_planted_future_trade_or_price_does_not_change_the_choice_at_t() {
        let clean = walk_forward(&base(), &[FREE, FREE], 1, &no_mark());
        // plant a huge win for rule 1 that closes ON the date 2020-01-17 and one that closes after it
        let mut planted = base();
        planted.push(t(1, "2020-01-13", "2020-01-17", 5.0));
        planted.push(t(1, "2020-01-14", "2020-01-24", 9.0));
        let w = walk_forward(&planted, &[FREE, FREE], 1, &no_mark());
        assert_eq!(at(&clean, "2020-01-17"), Some(0));
        assert_eq!(at(&w, "2020-01-17"), Some(0), "a trade that exits on t is not closed before t");
        // a trade that enters after t: even with a signal after t it is not read at t
        let mut later = base();
        later.push(t(1, "2020-03-02", "2020-03-09", 3.0));
        let w = walk_forward(&later, &[FREE, FREE], 1, &no_mark());
        assert_eq!(&w.chosen[..clean.chosen.len()], &clean.chosen[..]);
        // control: the planted trade counts once t is after its exit
        let mut after = planted.clone();
        after.push(t(0, "2020-01-24", "2020-02-07", 0.0));
        let w = walk_forward(&after, &[FREE, FREE], 1, &no_mark());
        assert_eq!(at(&w, "2020-01-24"), Some(1));
    }

    #[test]
    fn a_planted_price_on_or_after_t_does_not_change_the_choice() {
        // an open trade of rule 1 (exit after t) with a mark; the bars of the clean and the planted run differ only on t and later
        let tr = vec![
            t(0, "2020-01-03", "2020-01-10", 0.05),
            t(1, "2020-01-03", "2020-02-28", 0.0),
            t(0, "2020-01-17", "2020-01-30", 0.0),
            t(1, "2020-01-17", "2020-01-30", 0.0),
        ];
        let clean = vec![bar("2020-01-03", 100.0), bar("2020-01-16", 99.0)];
        let mut planted = clean.clone();
        planted.push(bar("2020-01-17", 100_000.0));
        planted.push(bar("2020-01-20", 100_000.0));
        let run = |bars: &[Bar]| walk_forward(&tr, &[FREE, FREE], 1, &|_, day| last_close_before(bars, day));
        let (a, b) = (run(&clean), run(&planted));
        assert_eq!(a, b);
        assert_eq!(at(&a, "2020-01-17"), Some(0));
        // control: the same price planted BEFORE t (on 01-16) does change the choice: the open trade of rule 1 is now +100,000%
        let mut early = clean;
        early[1] = bar("2020-01-16", 100_000.0);
        assert_eq!(at(&run(&early), "2020-01-17"), Some(1));
        assert_eq!(last_close_before(&planted, d("2020-01-17")), Some((d("2020-01-16"), 99.0)));
    }

    #[test]
    fn the_newey_west_t_has_fixed_answers() {
        // x = 1, 3, 2, 4; lag 1. m = 2.5; g = -1.5, 0.5, -0.5, 1.5; gamma0 = 5 / 4 = 1.25; gamma1 = (-0.75 - 0.25 - 0.75) / 4 = -0.4375
        // omega = 1.25 + 2 (1 - 1/2) (-0.4375) = 0.8125; var = omega * T / n^2 = 0.8125 / 4
        let (m, tt, n) = nw_t(&[1.0, 3.0, 2.0, 4.0], 1);
        assert_eq!(n, 4);
        assert!((m - 2.5).abs() < 1e-15);
        assert!((tt - 2.5 / (0.8125f64 / 4.0).sqrt()).abs() < 1e-12, "{tt}");
        // x = 1, 2, 4 with 12 lags: the lags are cut at T - 1 = 2; m = 7/3; g = -4/3, -1/3, 5/3;
        // gamma0 = 14/9; gamma1 = (4/9 - 5/9) / 3 = -1/27; gamma2 = (-20/9) / 3 = -20/27
        // omega = 14/9 + 2 (1 - 1/13) (-1/27) + 2 (1 - 2/13) (-20/27); var = omega / 3
        let omega: f64 = 14.0 / 9.0 + 2.0 * (12.0 / 13.0) * (-1.0 / 27.0) + 2.0 * (11.0 / 13.0) * (-20.0 / 27.0);
        let (m, tt, _) = nw_t(&[1.0, 2.0, 4.0], NW_LAGS);
        assert!((m - 7.0 / 3.0).abs() < 1e-15);
        assert!((tt - (7.0 / 3.0) / (omega / 3.0).sqrt()).abs() < 1e-12, "{tt}");
        // fewer than 2 values: no t
        assert!(nw_t(&[1.0], 12).1.is_nan());
    }

    #[test]
    fn p1_is_the_mean_of_the_calendar_month_means_with_the_newey_west_t() {
        // January: 0.0 and 0.2 (mean 0.1); February: 0.3; March: 0.1. A NaN excess is left out. Months: 0.1, 0.3, 0.1.
        let p = [(d("2020-01-10"), 0.0), (d("2020-01-17"), 0.2), (d("2020-02-07"), 0.3), (d("2020-03-06"), 0.1), (d("2020-03-13"), f64::NAN)];
        let means = monthly_means(&p);
        assert_eq!(means.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["2020-01", "2020-02", "2020-03"]);
        let r = monthly_t(&p);
        assert_eq!(r.months, 3);
        let (m, tt, _) = nw_t(&[0.1, 0.3, 0.1], NW_LAGS);
        assert!((r.mean - m).abs() < 1e-15 && (r.mean - 0.5 / 3.0).abs() < 1e-12 && (r.t - tt).abs() < 1e-12);
    }

    #[test]
    fn the_total_line_has_the_survivor_bias_and_the_fail_of_the_placebo() {
        let pass = Verdict { p1: true, p2: Some(true), p3: true, p4: true, survivor_bias: true };
        assert_eq!(total_line(&pass), "TOTAL: NOT A PASS: SURVIVOR BIAS");
        // P2 fails: FAIL whatever P1 says
        assert!(total_line(&Verdict { p2: Some(false), ..pass }).starts_with("TOTAL: FAIL (P2"));
        assert!(total_line(&Verdict { p1: false, p2: Some(false), ..pass }).starts_with("TOTAL: FAIL (P2"));
        // P1, P3 or P4 not passed: FAIL, named
        assert_eq!(total_line(&Verdict { p1: false, p4: false, ..pass }), "TOTAL: FAIL (P1, P4 not passed)");
        // no placebo: not a pass, and it says so
        assert!(total_line(&Verdict { p2: None, ..pass }).starts_with("TOTAL: NOT A PASS: SURVIVOR BIAS (P2 not run"));
        // only without the survivor bias, and with the placebo, is it a PASS (the constant is true: the page never prints it today)
        assert_eq!(total_line(&Verdict { survivor_bias: false, ..pass }), "TOTAL: PASS");
        assert!(total_line(&Verdict { survivor_bias: false, p2: None, ..pass }).starts_with("TOTAL: NOT A PASS (P2"));
    }

    #[test]
    fn the_trial_count_is_the_grid_and_the_prior_variants() {
        assert_eq!(trial_count(144, 22), 166);
    }

    /// A trades file in memory: `n` rules, all trades on a ticker "X".
    fn file(meta: &[(&str, &str)], n: usize, trades: Vec<WfTrade>) -> TradesFile {
        let mut m = Meta::default();
        for (k, v) in meta {
            m.0.insert((*k).into(), (*v).into());
        }
        TradesFile { meta: m, rule_ids: (0..n).map(|k| format!("R{k}")).collect(), costs: vec![FREE; n], tickers: vec!["X".into()], trades }
    }

    /// Weekly trades of 2018 to 2024: signal each Friday, one winner of +`ret` per week, from rule 0.
    fn weekly_trades(ret: f64) -> Vec<WfTrade> {
        let mut v = Vec::new();
        let mut day = d("2018-01-05");
        while day < d("2024-12-31") {
            v.push(WfTrade { rule: 0, ticker: 0, long: true, signal: day, entry: day + 3, entry_px: 100.0, exit: day + 10, reason: Reason::Target, ret, excess: ret, line: 0 });
            day += 7;
        }
        v
    }

    #[test]
    fn the_page_prints_p1_to_p5_with_values_and_the_survivor_bias_total() {
        let mut tr = weekly_trades(0.02);
        // vary the excess a little so that the t is finite: +-1% by week
        for (k, x) in tr.iter_mut().enumerate() {
            x.excess = 0.02 + if k % 2 == 0 { 0.01 } else { -0.01 };
        }
        let tf = file(&[], 2, tr);
        let w = walk_file(&tf, &BTreeMap::new(), 1);
        let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 22, seconds: 0.5 });
        for part in ["P1 mean excess", "P2 placebo: NOT RUN", "P3 mean excess in each half: PASS", "P4 walk-forward trades: PASS", "P5 SURVIVOR BIAS: SURVIVOR BIAS"] {
            assert!(page.contains(part), "{part}\n{page}");
        }
        assert!(page.contains("TOTAL: NOT A PASS: SURVIVOR BIAS (P2 not run"), "{page}");
        assert!(page.contains("trial count: 2 rules + 22 prior variants = 24"));
        assert!(page.contains(&format!("({IN_SAMPLE_LABEL})")));
        assert!(page.contains(harness::UNIVERSE_LABEL) && page.contains("LIMITS"));
        assert!(v.p1 && v.p3 && v.p4 && v.p2.is_none());
        // the shorts at 300 bp and the other reported lines
        for part in ["long and short apart", "exits by reason", "by year of the signal", "the rule chosen at the first signal date of each quarter", "run time", "return for a year of capital", "worst 5%", "borrow fee of 300 bp", "deflated Sharpe ratio"] {
            assert!(page.contains(part), "{part}");
        }
        // with a placebo of the same trades: its t equals the real one and is above 2: the total is a FAIL
        let ptf = file(&[("shuffle", "7")], 2, tf.trades.clone());
        let pw = walk_file(&ptf, &BTreeMap::new(), 1);
        let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: Some((&ptf, &pw)), min_trades: 1, prior_variants: 22, seconds: 0.5 });
        assert_eq!(v.p2, Some(false), "{page}");
        assert!(page.contains("TOTAL: FAIL (P2"), "{page}");
    }

    #[test]
    fn a_rule_that_loses_in_one_half_fails_p3() {
        let mut tr = weekly_trades(0.02);
        for (k, x) in tr.iter_mut().enumerate() {
            x.excess = if x.signal >= d("2022-01-01") { -0.02 } else { 0.02 } + if k % 2 == 0 { 0.003 } else { -0.003 };
        }
        let tf = file(&[], 1, tr);
        let w = walk_file(&tf, &BTreeMap::new(), 1);
        let (page, v) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 22, seconds: 0.0 });
        assert!(!v.p3 && page.contains("P3 mean excess in each half: FAIL"), "{page}");
        assert!(page.contains("TOTAL: FAIL"));
    }

    #[test]
    fn the_shorts_again_with_300_bp_take_the_extra_fee_for_the_days_held() {
        // one short, 50 bp a year in the rule, held 73 days (a fifth of a year): the extra fee is 250 bp * 0.2 = 0.5%
        let mut tr = vec![WfTrade { long: false, entry: d("2020-01-06"), exit: d("2020-01-06") + 73, ret: 0.10, excess: 0.12, ..t(0, "2020-01-03", "2020-03-20", 0.0) }];
        tr.push(WfTrade { signal: d("2020-01-10"), ..tr[0] });
        let mut tf = file(&[], 1, tr);
        tf.costs = vec![RuleCost { cost_bp: 10.0, borrow_bp: 50.0 }];
        let w = Walk { dates: vec![d("2020-01-03"), d("2020-01-10")], chosen: vec![Some(0), Some(0)], picked: vec![0, 1] };
        let (page, _) = render(&PageInput { tf: &tf, walk: &w, placebo: None, min_trades: 1, prior_variants: 0, seconds: 0.0 });
        let line = page.lines().find(|l| l.starts_with("  short, 300 bp")).unwrap();
        assert!(line.contains("2 trades, mean return +9.50%") && line.contains("mean excess +11.50%"), "{line}");
        let plain = page.lines().find(|l| l.starts_with("  short:")).unwrap();
        assert!(plain.contains("mean return +10.00%"), "{plain}");
    }

    #[test]
    fn the_trades_file_reads_back_and_a_cut_file_is_refused() {
        let head = "# fa-trades v1 code_key=abc shuffle=none\n# rule_ids A,B\n# rule_cost_borrow_bp 10:50,10:70\nrule,ticker,side,signal_date,entry_date,entry_price,exit_date,exit_price,reason,days,ret,ew_ret,excess\n";
        let body = "A,X,long,2020-01-03,2020-01-06,100,2020-01-10,110,target,4,0.09,0.01,0.08\nB,Y,short,2020-01-03,2020-01-06,100,2020-01-08,90,time,2,0.1,,\n";
        let text = format!("{head}{body}# end n_trades=2\n");
        let tf = read_trades(&text).unwrap();
        assert_eq!((tf.rule_ids.clone(), tf.costs[1], tf.tickers.clone()), (vec!["A".to_string(), "B".to_string()], RuleCost { cost_bp: 10.0, borrow_bp: 70.0 }, vec!["X".to_string(), "Y".to_string()]));
        assert_eq!(tf.trades.len(), 2);
        let (a, b) = (tf.trades[0], tf.trades[1]);
        assert_eq!((a.rule, a.ticker, a.long, a.entry, a.exit, a.reason, a.ret, a.excess, a.line), (0, 0, true, d("2020-01-06"), d("2020-01-10"), Reason::Target, 0.09, 0.08, 4));
        assert_eq!((b.rule, b.ticker, b.long, b.entry_px, b.line), (1, 1, false, 100.0, 5));
        assert!(b.excess.is_nan());
        assert_eq!(tf.meta.get("shuffle"), "none");
        // a cut file: no footer, or a wrong count
        assert!(read_trades(&format!("{head}{body}")).unwrap_err().contains("footer"));
        assert!(read_trades(&format!("{head}{body}# end n_trades=3\n")).unwrap_err().contains("footer says 3"));
        assert!(read_trades(&format!("{head}A,X,long,2020-01-03\n# end n_trades=1\n")).is_err());
    }

    #[test]
    fn the_placebo_file_must_be_a_shuffle_of_the_same_panel_and_grid() {
        let m = [("shuffle", "none"), ("rules_sha256", "r"), ("panel_sha256", "p"), ("code_key", "c"), ("store", "s")];
        let real = file(&m, 2, vec![]);
        let mut pm = m.to_vec();
        pm[0] = ("shuffle", "7");
        let placebo = file(&pm, 2, vec![]);
        assert_eq!(check_pair(&real, &placebo), Ok(()));
        // the real file given twice, a placebo given as the real one, another panel, another grid
        assert!(check_pair(&real, &real).unwrap_err().contains("not a placebo"));
        assert!(check_pair(&placebo, &real).unwrap_err().contains("placebo file"));
        let mut other = pm.clone();
        other[2] = ("panel_sha256", "q");
        assert!(check_pair(&real, &file(&other, 2, vec![])).unwrap_err().contains("panel_sha256"));
        assert!(check_pair(&real, &file(&pm, 3, vec![])).unwrap_err().contains("other rules"));
    }

    #[test]
    fn the_hypothesis_file_parses_with_the_strategy_of_the_walk_forward() {
        let text = include_str!("../../../trading/hypotheses/trade-walkforward-v1.toml");
        let h = Hypothesis::parse(text).unwrap();
        assert_eq!((h.id.as_str(), h.strategy.as_str(), h.prior_variants, h.params.len()), ("trade-walkforward-v1", harness::WALKFORWARD, Some(22), 0));
        assert_eq!(h.family.as_deref(), Some("trade-walkforward"));
    }

    #[test]
    fn the_sharpe_of_the_rules_uses_the_weekly_mean_of_each_rule() {
        // rule 0: weeks 0.1, 0.2, 0.3 (two trades in the second week: 0.1 and 0.3 -> 0.2): Sharpe = 0.2 / 0.1; rule 1 has two weeks: no value
        let tr = vec![t(0, "2020-01-03", "2020-01-10", 0.1), t(0, "2020-01-10", "2020-01-17", 0.1), t(0, "2020-01-10", "2020-01-17", 0.3), t(0, "2020-01-17", "2020-01-24", 0.3), t(1, "2020-01-03", "2020-01-10", 0.1), t(1, "2020-01-10", "2020-01-17", 0.2)];
        let tf = file(&[], 2, tr);
        let s = rule_sharpes(&tf);
        assert_eq!(s.len(), 1);
        assert!((s[0] - 2.0).abs() < 1e-12, "{s:?}");
        assert!(sharpe(&[0.1, 0.1]).is_none());
    }

    #[test]
    fn the_rules_of_the_trades_must_be_the_registered_grid() {
        assert!(rules_path(Path::new("/r"), "trade-walkforward-v1").ends_with("trading/hypotheses/data/trade-walkforward-v1-rules.toml"));
        // a matching hash passes, for the trades and for the placebo
        assert_eq!(check_registered_rules("aa", "f.toml", &[("--trades", "aa"), ("--placebo-trades", "aa")]), Ok(()));
        // a different rules file is refused, with both hashes in the message
        let e = check_registered_rules("aa", "f.toml", &[("--trades", "aa"), ("--placebo-trades", "bb")]).unwrap_err();
        assert!(e.contains("--placebo-trades") && e.contains("bb") && e.contains("aa") && e.contains("f.toml"), "{e}");
        let e = check_registered_rules("aa", "f.toml", &[("--trades", "cc")]).unwrap_err();
        assert!(e.contains("--trades") && e.contains("cc"), "{e}");
    }

    #[test]
    fn the_default_minimum_is_30_trades() {
        assert_eq!(min_trades_of(&[]), Ok(30));
        assert_eq!(min_trades_of(&["--min-trades".to_string(), "5".to_string()]), Ok(5));
        assert!(min_trades_of(&["--min-trades".to_string(), "x".to_string()]).is_err());
        // rule 0 has n closed trades of +1% before the date 2021-01-01; rule 1 has none
        let run = |n: usize| {
            let mut tr: Vec<WfTrade> = (0..n).map(|k| t(0, "2020-01-03", "2020-01-10", 0.01 + k as f64 * 1e-9)).collect();
            tr.push(t(1, "2021-01-01", "2021-01-08", 0.0));
            walk_forward(&tr, &[FREE, FREE], min_trades_of(&[]).unwrap(), &no_mark())
        };
        assert_eq!(at(&run(29), "2021-01-01"), None, "29 trades: not chosen");
        assert_eq!(at(&run(30), "2021-01-01"), Some(0), "30 trades: chosen");
    }

    /// A git repository in a scratch folder with the rules file of the id `hyp-x` committed (or not).
    fn repo_with_rules(name: &str, commit: bool) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("fa-wf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading/hypotheses/data")).unwrap();
        let text = "[[rule]]\nside=\"long\"\nentry_long_q=\"P10\"\ntarget=\"p50\"\nmax_weeks=13\ncost_bp=10\n";
        std::fs::write(dir.join("trading/hypotheses/data/hyp-x-rules.toml"), text).unwrap();
        let git = |a: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).output().unwrap().status.success(), "{a:?}");
        git(&["init", "-q"]);
        if commit {
            git(&["add", "."]);
            git(&["commit", "-q", "-m", "x"]);
        }
        (dir, harness::sha256_hex(text.as_bytes()))
    }

    #[test]
    fn the_command_path_reads_the_rules_file_of_the_hypothesis_id_and_refuses_another_hash() {
        let (dir, sha) = repo_with_rules("ok", true);
        // the file of the convention, from HEAD: the same hash passes for the trades and the placebo
        assert_eq!(registered_rules_check(&dir, "hyp-x", &[("--trades", sha.as_str()), ("--placebo-trades", sha.as_str())]), Ok(()));
        // another hash is refused, the message names both hashes
        let e = registered_rules_check(&dir, "hyp-x", &[("--trades", sha.as_str()), ("--placebo-trades", "deadbeef")]).unwrap_err();
        assert!(e.contains("deadbeef") && e.contains(&sha) && e.contains("trading/hypotheses/data/hyp-x-rules.toml"), "{e}");
        // an id with no rules file under the convention is refused and the message names the path
        let e = registered_rules_check(&dir, "hyp-y", &[("--trades", sha.as_str())]).unwrap_err();
        assert!(e.contains("hyp-y-rules.toml"), "{e}");
        // a rules file that is not committed is refused
        let (dir2, sha2) = repo_with_rules("nocommit", false);
        let e = registered_rules_check(&dir2, "hyp-x", &[("--trades", sha2.as_str())]).unwrap_err();
        assert!(e.contains("not committed"), "{e}");
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(dir2);
    }
}

#[cfg(test)]
mod cut_table_tests {
    use super::*;

    #[test]
    fn the_cut_table_of_the_repository_is_found_and_the_all_years_table_is_not() {
        // MIN-B of the V5 validation: a run on the cut-2016 table must not print "fitted on all years"
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let tables = cut_table_hashes(&repo);
        let cut = sha256_hex(&std::fs::read(repo.join("trading/hypotheses/data/process_priors_cut2016.toml")).unwrap());
        let all = sha256_hex(&std::fs::read(repo.join("analysis/priors/process_priors_2026-11-19.toml")).unwrap());
        assert!(tables.contains(&(cut.clone(), 2016)), "the cut-2016 table is a cut table with the year 2016");
        assert!(!tables.iter().any(|(h, _)| *h == all), "the table of all years is not");
        // the window: fiscal year 2016 is filed in 2017, so a window from 2018 is out of the sample and one from 2017 is not
        assert!(!table_in_sample(&tables, &cut, "2018-01-01"));
        assert!(table_in_sample(&tables, &cut, "2017-06-01"));
        assert!(table_in_sample(&tables, &all, "2018-01-01"), "the table of all years is in sample");
        assert!(table_in_sample(&tables, &cut, ""), "no start: in sample");
        // both forms of the option
        assert_eq!(cut_year("command = \"fa dcf calibrate --cut 2016 --out x\""), Some(2016));
        assert_eq!(cut_year("command = \"fa dcf calibrate --cut=2024\""), Some(2024));
        assert_eq!(cut_year("command = \"fa dcf calibrate --out x\""), None);
    }
}
