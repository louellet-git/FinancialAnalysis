//! `fa macro signal-b`: signal B of the E7 design page (section 5) with record R1: two long-or-flat trend rules on GLD
//! and URA against buy and hold. Hypothesis: `trading/hypotheses/e7-signal-b-v1.toml` (the choices that the page does
//! not fix are listed there). The command refuses to run when that file is not in HEAD. It reads files only. It gives a
//! test on seen history, no forecast and no order.
//!
//! Point in time: the position of holding month m uses month-end closes up to month m-1 (`signal`) and the bill rate of
//! month m-1. The close of month m gives the return of month m.

use super::CmdError;
use super::ranges::{fund_closes, month_index, month_of_index};
use crate::market::fund_distributions::{self, total_return, Distribution};
use crate::portfolio::harness;
use crate::ratemodels::rng::Rng;
use crate::trading::stats::{deflated_sharpe, mean, skew_kurt, std};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa macro signal-b [--cache DIR]
  Signal B of the E7 design page: long or flat on GLD and URA against buy and hold, holding months 2017-12 to 2026-10.
  --cache DIR   data store, default <repo>/data/raw (GLD and URA closes, macro/fred/TB3MS.csv, URA/distributions.json)
  Needs trading/hypotheses/e7-signal-b-v1.toml committed. Writes no file.";

pub const HYPOTHESIS: &str = "trading/hypotheses/e7-signal-b-v1.toml";
pub const FIRST_HOLD: &str = "2017-12";
pub const LAST_HOLD: &str = "2026-10";
pub const BLOCK: usize = 6;
pub const DRAWS: usize = 10_000;
pub const SEED: u64 = 20_261_206;
pub const MIN_DIFF: f64 = 0.20;
pub const P_PASS: f64 = 0.0125;
pub const TRIALS_PAGE: usize = 25;
/// Condition C1 of the ruling of Quality and Risk (2026-12-22): printed next to each verdict.
pub const LOW_POWER: &str = "low power: 42% GLD, 31% URA (branch 1), 18% branch 2 (this run), at a true Sharpe gain of 0.30 (page, Table 8)";
/// Condition C2: printed next to each pass.
pub const PASS_MEANS: &str = "not evidence of an edge (at this power a pass overstates the gain). It only starts the forward paper record of the page: no sleeve, no capital and no order follow from it";
/// Fund, cost of one side as a share of the traded value, last month of its calibration window (disclosure only).
pub const FUNDS: [(&str, f64, &str); 2] = [("GLD", 0.0010, "2019-12"), ("URA", 0.0020, "2020-12")];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// R1: long if the close is above the close 12 months before (log return above 0).
    Return12,
    /// R2: long if the close is above the mean of the last 10 month-end closes, the present one included.
    Mean10,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::Return12 => "R1 (12-month return)",
            Rule::Mean10 => "R2 (10-month mean)",
        }
    }
}

/// The last close of a calendar month.
#[derive(Debug, Clone, PartialEq)]
pub struct MonthEnd {
    pub month: String,
    pub date: String,
    pub close: f64,
}

/// The month ends of daily closes, up to month `to`. A missing month or a close that is not positive stops the run.
pub fn month_ends(rows: &[(String, f64)], to: &str) -> Result<Vec<MonthEnd>, String> {
    let mut out: Vec<MonthEnd> = vec![];
    let mut last_date = "";
    for (date, close) in rows {
        if date.len() < 7 || &date[..7] > to {
            continue;
        }
        if date.as_str() <= last_date {
            return Err(format!("{date}: the dates are not in ascending order"));
        }
        last_date = date;
        if !(close.is_finite() && *close > 0.0) {
            return Err(format!("{date}: the close {close} is not positive"));
        }
        let m = &date[..7];
        let row = MonthEnd { month: m.to_string(), date: date.clone(), close: *close };
        match out.last_mut() {
            Some(last) if last.month == m => *last = row,
            Some(last) => {
                let next = month_of_index(month_index(&last.month)? + 1);
                if next != m {
                    return Err(format!("no close in {next}"));
                }
                out.push(row);
            }
            None => out.push(row),
        }
    }
    Ok(out)
}

/// The position that the rule decides at month end `i` (true: long). It reads `ends[..=i]` only. None: not enough months.
pub fn signal(rule: Rule, ends: &[MonthEnd], i: usize) -> Option<bool> {
    let c = ends.get(i)?.close;
    match rule {
        Rule::Return12 => Some((c / ends[i.checked_sub(12)?].close).ln() > 0.0),
        Rule::Mean10 => {
            let w = &ends[i.checked_sub(9)?..=i];
            Some(c > w.iter().map(|e| e.close).sum::<f64>() / w.len() as f64)
        }
    }
}

/// One holding month. `rule` and `hold` are the returns after cost; `rf` is the bill return of the month.
#[derive(Debug, Clone, PartialEq)]
pub struct Month {
    pub month: String,
    pub long: bool,
    pub rule: f64,
    pub hold: f64,
    pub rf: f64,
}

/// The holding months `[first, last]`. `rf` is TB3MS in percent a year by month; month m earns the value of month m-1.
/// `dist`: distributions added to the return of the month of the ex-date (the signals stay on the closes).
/// Both the rule and buy and hold start in cash; each switch costs `cost`.
pub fn run(rule: Rule, ends: &[MonthEnd], rf: &BTreeMap<String, f64>, dist: &[Distribution], first: &str, last: &str, cost: f64) -> Result<Vec<Month>, String> {
    let (a, b) = (month_index(first)?, month_index(last)?);
    let mut out = vec![];
    let mut was_long = false;
    for m in a..=b {
        let month = month_of_index(m);
        let j = ends.iter().position(|e| e.month == month).ok_or_else(|| format!("no close in {month}"))?;
        let i = j.checked_sub(1).ok_or_else(|| format!("no close before {month}"))?;
        let long = signal(rule, ends, i).ok_or_else(|| format!("{month}: not enough months before it for {}", rule.name()))?;
        let rate_month = month_of_index(m - 1);
        let rate = rf.get(&rate_month).ok_or_else(|| format!("TB3MS: no value for {rate_month}"))? / 1200.0;
        let r = total_return(ends[i].close, ends[j].close, dist, &ends[i].date, &ends[j].date);
        let switch = if long != was_long { cost } else { 0.0 };
        let entry = if out.is_empty() { cost } else { 0.0 };
        out.push(Month { month, long, rule: if long { r } else { rate } - switch, hold: r - entry, rf: rate });
        was_long = long;
    }
    Ok(out)
}

/// The annual Sharpe ratio of monthly excess returns (sample standard deviation). Equal values give 0.
pub fn sharpe(x: &[f64]) -> f64 {
    if x.len() < 2 || x.iter().all(|v| *v == x[0]) {
        return 0.0;
    }
    mean(x) / std(x, 1) * 12f64.sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffTest {
    pub diff: f64,
    pub p: f64,
    /// The standard deviation of the draws.
    pub se: f64,
}

/// The paired circular block bootstrap of `sharpe(a) - sharpe(b)`: the same months for both. One-sided p against a
/// difference of 0 or less: (1 + draws with d* - d >= d) / (1 + draws).
pub fn sharpe_diff_test(a: &[f64], b: &[f64], block: usize, draws: usize, seed: u64) -> DiffTest {
    assert_eq!(a.len(), b.len());
    let n = a.len();
    let diff = sharpe(a) - sharpe(b);
    let mut rng = Rng::for_path(seed, 0);
    let (mut xa, mut xb) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut all = Vec::with_capacity(draws);
    let mut count = 0usize;
    for _ in 0..draws {
        xa.clear();
        xb.clear();
        while xa.len() < n {
            let s = ((u128::from(rng.next_u64()) * n as u128) >> 64) as usize;
            for j in 0..block.min(n - xa.len()) {
                xa.push(a[(s + j) % n]);
                xb.push(b[(s + j) % n]);
            }
        }
        let d = sharpe(&xa) - sharpe(&xb);
        if d - diff >= diff {
            count += 1;
        }
        all.push(d);
    }
    DiffTest { diff, p: (1.0 + count as f64) / (1.0 + draws as f64), se: std(&all, 1) }
}

/// The largest fall from a peak of the wealth of the monthly returns (start value 1), as a positive share.
pub fn max_drawdown(r: &[f64]) -> f64 {
    let (mut w, mut peak, mut dd) = (1.0f64, 1.0f64, 0.0f64);
    for x in r {
        w *= 1.0 + x;
        peak = peak.max(w);
        dd = dd.max(1.0 - w / peak);
    }
    dd
}

/// The pass rule of the page: both conditions.
pub fn passes(diff: f64, p: f64) -> bool {
    diff >= MIN_DIFF && p < P_PASS
}

/// The words of a verdict, with the conditions C1 and C2 of Quality and Risk.
pub fn verdict_text(pass: bool) -> String {
    if pass {
        format!("PASS on seen history; {LOW_POWER}. A pass is {PASS_MEANS}.")
    } else {
        format!("FAIL: the rule is removed for this fund; {LOW_POWER}.")
    }
}

fn excess(months: &[Month]) -> (Vec<f64>, Vec<f64>) {
    months.iter().map(|m| (m.rule - m.rf, m.hold - m.rf)).unzip()
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let (ma, mb) = (mean(a), mean(b));
    let s = |x: &[f64], mx: f64, y: &[f64], my: f64| x.iter().zip(y).map(|(u, v)| (u - mx) * (v - my)).sum::<f64>();
    s(a, ma, b, mb) / (s(a, ma, a, ma) * s(b, mb, b, mb)).sqrt()
}

/// TB3MS by month ("YYYY-MM" to percent a year).
pub fn tb3ms_months(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let d = super::data::parse_fred(text, "TB3MS")?;
    Ok(d.pts.iter().map(|(day, v)| (super::data::fmt_date(*day)[..7].to_string(), *v)).collect())
}

/// The lines of one fund.
fn fund_report(s: &mut String, fund: &str, cost: f64, cal_end: &str, ends: &[MonthEnd], rf: &BTreeMap<String, f64>, dist: Option<&[Distribution]>) -> Result<(), String> {
    let _ = writeln!(s, "\n== {fund} == cost {:.0} bp a switch (double {:.0} bp); month ends {} to {}", cost * 1e4, cost * 2e4, ends.first().map_or("", |e| &e.month), ends.last().map_or("", |e| &e.month));
    let mut removed = 0;
    for rule in [Rule::Return12, Rule::Mean10] {
        let m = run(rule, ends, rf, &[], FIRST_HOLD, LAST_HOLD, cost)?;
        let (a, b) = excess(&m);
        let t = sharpe_diff_test(&a, &b, BLOCK, DRAWS, SEED);
        let n = m.len();
        let pass = passes(t.diff, t.p);
        removed += usize::from(!pass);
        let _ = writeln!(s, "  {}: N = {n} months, {} long ({:.1}%), {} switches", rule.name(), m.iter().filter(|x| x.long).count(), 100.0 * m.iter().filter(|x| x.long).count() as f64 / n as f64, m.iter().scan(false, |w, x| { let c = x.long != *w; *w = x.long; Some(c) }).filter(|c| *c).count());
        let _ = writeln!(s, "    Sharpe rule {:.3}, buy and hold {:.3}, difference {:+.3}; one-sided p {:.4}; bootstrap SE {:.3}, t {:.2}", sharpe(&a), sharpe(&b), t.diff, t.p, t.se, t.diff / t.se);
        let rets = |f: fn(&Month) -> f64| m.iter().map(f).collect::<Vec<_>>();
        let _ = writeln!(s, "    max drawdown (month ends): rule {:.1}%, buy and hold {:.1}%", 100.0 * max_drawdown(&rets(|x| x.rule)), 100.0 * max_drawdown(&rets(|x| x.hold)));
        let (sk, ku) = skew_kurt(&a);
        let (sr0, dsr) = deflated_sharpe(sharpe(&a) / 12f64.sqrt(), n, sk, ku, TRIALS_PAGE, 1.0 / n as f64);
        let _ = writeln!(s, "    deflated Sharpe ratio of the rule ({TRIALS_PAGE} trials): {dsr:.3} (monthly SR0 {sr0:.3}); reported, does not decide");
        let (a2, b2) = excess(&run(rule, ends, rf, &[], FIRST_HOLD, LAST_HOLD, 2.0 * cost)?);
        let t2 = sharpe_diff_test(&a2, &b2, BLOCK, DRAWS, SEED);
        let _ = writeln!(s, "    double cost: difference {:+.3}, p {:.4} (does not decide)", t2.diff, t2.p);
        match dist {
            Some(d) => {
                let (a3, b3) = excess(&run(rule, ends, rf, d, FIRST_HOLD, LAST_HOLD, cost)?);
                let t3 = sharpe_diff_test(&a3, &b3, BLOCK, DRAWS, SEED);
                let _ = writeln!(s, "    with distributions: Sharpe rule {:.3}, buy and hold {:.3}, difference {:+.3}, p {:.4} (does not decide)", sharpe(&a3), sharpe(&b3), t3.diff, t3.p);
            }
            None if fund == "URA" => {
                let _ = writeln!(s, "    with distributions: NOT RUN (no URA/distributions.json)");
            }
            None => {}
        }
        let cal = run(rule, ends, rf, &[], FIRST_HOLD, cal_end, cost)?;
        let (ca, cb) = excess(&cal);
        let _ = writeln!(s, "    calibration months {FIRST_HOLD} to {cal_end} ({}), disclosure only: S of buy and hold {:.2} (assumed 0.5), correlation {:.2} (assumed 0.8)", cal.len(), sharpe(&cb), correlation(&ca, &cb));
        let _ = writeln!(s, "    VERDICT {fund} {}: {}", rule.name(), verdict_text(pass));
    }
    if removed == 2 {
        let _ = writeln!(s, "  Both rules fail: signal B is removed for {fund}; no direction is claimed.");
    }
    Ok(())
}

/// The report from the files of the cache.
pub fn report(cache: &Path) -> Result<String, String> {
    let p = cache.join("macro").join("fred").join("TB3MS.csv");
    let text = std::fs::read_to_string(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
    let rf = tb3ms_months(&text)?;
    let mut s = String::new();
    let _ = writeln!(s, "E7 signal B, seen history (NOT blind), holding months {FIRST_HOLD} to {LAST_HOLD}. Price closes; costs assumed, not measured.");
    let _ = writeln!(s, "Pass: Sharpe difference >= {MIN_DIFF:.2} AND p < {P_PASS} (paired block bootstrap, block {BLOCK}, {DRAWS} draws, seed {SEED}).");
    let _ = writeln!(s, "Trials: {TRIALS_PAGE} on the page, 4 in signal B; prior_variants 2. Power 18% at a true gain of 0.30 (page, Table 8, assumed S and correlation).");
    for (fund, cost, cal_end) in FUNDS {
        let ends = month_ends(&fund_closes(cache, fund)?, LAST_HOLD)?;
        let dist = if fund == "URA" { fund_distributions::read(cache, fund).map(|r| r.distributions) } else { None };
        fund_report(&mut s, fund, cost, cal_end, &ends, &rf, dist.as_deref()).map_err(|e| format!("{fund}: {e}"))?;
    }
    Ok(s)
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    let cache = match args {
        [] => repo.join("data").join("raw"),
        [h] if h == "-h" || h == "--help" => {
            println!("{USAGE}");
            return Ok(0);
        }
        [f, v] if f == "--cache" && !v.starts_with("--") => {
            let p = PathBuf::from(v);
            if p.is_absolute() {
                p
            } else {
                repo.join(p)
            }
        }
        _ => return Err(Usage("signal-b takes --cache DIR only".into())),
    };
    // The proof of order: the hypothesis file is committed, unchanged, before the data is read.
    let proof = harness::prove_committed(repo, &repo.join(HYPOTHESIS)).map_err(Data)?;
    let (code, dirty) = harness::code_state(repo);
    let (store, _) = harness::store_state(&cache);
    println!("hypothesis {} commit {} ({}); code {}{}; store commit {}", proof.path, proof.commit, proof.commit_time, code.unwrap_or_else(|| "unknown".into()), if dirty { " (dirty)" } else { "" }, store.unwrap_or_else(|| "unknown".into()));
    print!("{}", report(&cache).map_err(Data)?);
    Ok(0)
}

#[cfg(test)]
#[path = "signal_b_tests.rs"]
mod tests;
