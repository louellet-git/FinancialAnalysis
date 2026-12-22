//! `fa trade insurer blind`: the two steps that give the power of the hypothesis `insurer-put-spread-hedged-v1`, before its one run, and that run.
//!
//! - `--cut`: step one, the error of the model credit. Entry prices only: no result of a spread is calculated.
//! - `--noise`: step two, the standard error of the mean hedged result. The mean, the total, the sign, a t value and the line with the
//!   hedge cost are never printed, logged or returned: `Noise` has no field for them.
//! - `--run`: the one registered run, with the verdict of the `[run]` table. It shows the result.
//!
//! The hedged result of a spread is its result after costs, less the sum over its days of (delta of the seller at the close before) x
//! (return of SPY above cash on the day: price move + dividend yield - bill rate). The code sends no order.

use super::calendar::{iso, parse_iso, session_offset, weekday, Date};
use super::data::Store;
use super::insurer::{entry_day_permitted, exit_trigger, fetch_bars, load_days, model_credit_error, model_legs, spread_for, BarPrices, LegPrices, MarketDay, Policy, Spread};
use super::pricecheck::{bar_cache, occ_symbol, read_bars};
use super::pricing::{bs_delta, norm_cdf, year_fraction, SyntheticPricer, VolSnapshot, CLOSE_MINUTE};
use super::stats::{norm_inv, nw_mean_se};
use crate::portfolio::harness::{code_state, prove_committed};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const HYPOTHESIS: &str = "trading/hypotheses/insurer-put-spread-hedged-v1.toml";
const BAR_FILE: &str = "insurer_blind_SPY_entry_bars.csv";

pub const USAGE: &str = "usage: fa trade insurer blind --fetch [--data DIR] [--cache DIR]   read the bars of the entry days into the local cache (Alpaca keys)
       fa trade insurer blind --cut [--data DIR] [--cache DIR]     step one: the error of the model credit at entry
       fa trade insurer blind --noise --cut-se USD [--data DIR]    step two, one time only: the standard error of the hedged result, and the power
       fa trade insurer blind --run [--data DIR]                    the one registered run, after its gate: it shows the result
Step two hides the result. It needs the gate of Quality and Risk on its code before it runs.";

/// The days of `days` on which the weekly sample writes a spread: the first permitted entry day of each week. The index into `days`.
fn entry_days(days: &[MarketDay]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let week = |d: Date| d - weekday(d) as i32;
    for (i, d) in days.iter().enumerate() {
        if entry_day_permitted(d.date) && out.last().is_none_or(|&j| week(days[j].date) != week(d.date)) {
            out.push(i);
        }
    }
    out
}

/// The delta of the seller of the spread, per share of SPY (positive: the seller gains when SPY goes up).
fn seller_delta(day: &MarketDay, spot: f64, s: &Spread) -> f64 {
    let vol = VolSnapshot::for_symbol("SPY", day.vol, day.vol, day.rate);
    let t = year_fraction(day.date, CLOSE_MINUTE, s.expiry);
    let put = |k: f64| bs_delta(false, spot, k, t, vol.rate, vol.div, SyntheticPricer::implied_vol(spot, k, t, &vol).max(0.01));
    put(s.long) - put(s.short)
}

/// One spread of the weekly sample, in USD at the level of the policy.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Outcome {
    /// The result after costs, before the hedge.
    net: f64,
    /// The share of SPY above cash.
    hedge: f64,
    /// The shares of SPY that the hedge would trade, with the first and the last order.
    shares: f64,
    /// Closed before the last trading day before the expiry.
    early: bool,
}

impl Outcome {
    fn hedged(&self) -> f64 {
        self.net - self.hedge
    }
}

/// The spread that is written on day `i`. `None`: the rule not to write refuses it, or the days end before its exit.
fn outcome(p: &Policy, days: &[MarketDay], i: usize) -> Option<Outcome> {
    let scale = p.model_level / days[i].spot;
    let s = spread_for(p, days[i].date, p.model_level);
    let (half2, fees) = (2.0 * p.half_spread_usd, 2.0 * p.fee_usd);
    let entry = model_legs(&days[i], p.model_level, &s, 0.0);
    let credit = entry.value(s.width());
    let natural = credit - half2;
    if natural <= 0.0 || natural < p.credit_error_multiple * model_credit_error(&days[i], p.model_level, &s, p.model_error_vol) {
        return None;
    }
    let (mut hedge, mut shares, mut held) = (0.0, 0.0, 0.0);
    for w in days[i..].windows(2) {
        let (before, day) = (&w[0], &w[1]);
        let (s0, s1) = (before.spot * scale, day.spot * scale);
        let years = f64::from(day.date - before.date) / 365.0;
        let above_cash = s1 - s0 + (super::pricing::dividend_yield("SPY") - before.rate) * s0 * years;
        let delta = seller_delta(before, s0, &s) * 100.0;
        hedge += delta * above_cash;
        shares += f64::abs(delta - held);
        held = delta;
        let settled = day.date >= s.expiry;
        let legs = model_legs(day, s1, &s, 0.0);
        let exit = exit_trigger(p, day.date, s1, &s, Some(legs.short));
        if settled || exit.is_some() {
            let claim = if settled { s.payoff(s1) } else { legs.value(s.width()) };
            let costs = half2 * 100.0 + fees + if settled { 0.0 } else { half2 * 100.0 } + fees;
            return Some(Outcome { net: (credit - claim) * 100.0 - costs, hedge, shares: shares + held.abs(), early: !settled && day.date < session_offset(s.expiry, -1, false) });
        }
    }
    None
}

/// All that step two gives out. There is no field for the mean, the total, the sign or a t value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noise {
    pub spreads: usize,
    pub weeks: usize,
    /// The Newey-West standard error of the mean, USD a spread.
    pub se: f64,
}

/// The noise of a weekly series. A week with no spread is a gap.
fn noise(weekly: &[Option<f64>], lags: usize) -> Noise {
    let x: Vec<f64> = weekly.iter().map(|v| v.unwrap_or(0.0)).collect();
    let mask: Vec<bool> = weekly.iter().map(Option::is_some).collect();
    let (_, se, spreads) = nw_mean_se(&x, &mask, lags);
    Noise { spreads, weeks: weekly.len(), se }
}

/// Step two on a history.
pub fn hedged_noise(p: &Policy, days: &[MarketDay]) -> Noise {
    noise(&entry_days(days).into_iter().map(|i| outcome(p, days, i).map(|o| o.hedged())).collect::<Vec<_>>(), p.nw_lags)
}

/// The power of the two-sided 5% test at the level of `trials` trials, for a target and the two errors.
pub fn power(target: f64, se_noise: f64, se_cut: f64, trials: usize) -> f64 {
    norm_cdf(target / se_noise.hypot(se_cut) - norm_inv(1.0 - 0.025 / trials as f64))
}

fn render_noise(n: &Noise, target: f64, se_cut: f64, trials: usize) -> String {
    let pw = power(target, n.se, se_cut, trials);
    format!(
        "step two (blind): {} spreads in {} weeks; standard error {:.2} USD a spread\nstandard error of the credit cut {se_cut:.2} USD; target {target:.1} USD; {trials} trials: power {pw:.2}: {}\n",
        n.spreads,
        n.weeks,
        n.se,
        if pw >= super::insurer::POWER_MIN { "the run may be asked for" } else { "the run is refused" }
    )
}

/// The `[run]` table of the hypothesis file.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RunRule {
    credit_cut_usd: f64,
    credit_cut_se: f64,
    #[serde(rename = "command")]
    _command: String,
    #[serde(rename = "verdict")]
    _verdict: String,
    #[serde(rename = "information")]
    _information: String,
    #[serde(rename = "limits")]
    _limits: String,
}

/// The registered result: M, its standard error with the error of the cut, z, and the verdict.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Verdict {
    m: f64,
    se: f64,
    z: f64,
    limit: f64,
    pass: bool,
}

fn verdict(weekly: &[Option<f64>], lags: usize, cut: f64, cut_se: f64, target: f64, trials: usize) -> Verdict {
    let x: Vec<f64> = weekly.iter().map(|v| v.unwrap_or(0.0)).collect();
    let mask: Vec<bool> = weekly.iter().map(Option::is_some).collect();
    let (mean, se, _) = nw_mean_se(&x, &mask, lags);
    let (m, se) = (mean - cut, se.hypot(cut_se));
    let (z, limit) = (m / se, norm_inv(1.0 - 0.025 / trials as f64));
    Verdict { m, se, z, limit, pass: z >= limit && m >= target }
}

fn mean(v: impl Iterator<Item = f64>) -> (f64, usize) {
    let (sum, n) = v.fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    (sum / n as f64, n)
}

fn render_run(p: &Policy, days: &[MarketDay], rule: &RunRule, target: f64) -> String {
    let sample: Vec<(Date, Option<Outcome>)> = entry_days(days).into_iter().map(|i| (days[i].date, outcome(p, days, i))).collect();
    let v = verdict(&sample.iter().map(|x| x.1.map(|o| o.hedged())).collect::<Vec<_>>(), p.nw_lags, rule.credit_cut_usd, rule.credit_cut_se, target, p.trials);
    let all = || sample.iter().filter_map(|x| x.1);
    let (raw, n) = mean(all().map(|o| o.net));
    let mut out = format!(
        "the registered run (model prices, USD a spread at a SPY price of {:.2}): {n} spreads in {} weeks\nM = {:.1} after the credit cut of {:.1}; standard error {:.2}; z {:.2} (limit {:.2}); target {target:.1}\nverdict: {}\n",
        p.model_level, sample.len(), v.m, rule.credit_cut_usd, v.se, v.z, v.limit, if v.pass { "PASS" } else { "FAIL (the premium is not shown)" }
    );
    out += &format!(
        "information, no weight in the verdict: result before the hedge and before the cut {raw:.1}; share of SPY above cash {:.1}; cost of the hedge at 0.01 USD a share {:.1}\n",
        mean(all().map(|o| o.hedge)).0,
        mean(all().map(|o| o.shares * 0.01)).0
    );
    for (from, to) in [(1993, 2003), (2004, 2014), (2015, 2026)] {
        let year = |d: Date| super::calendar::civil_from_days(d).0;
        let (m, n) = mean(sample.iter().filter(|x| (from..=to).contains(&year(x.0))).filter_map(|x| x.1).map(|o| o.hedged() - rule.credit_cut_usd));
        out += &format!("information: M of the entries of {from} to {to}: {m:.1} ({n} spreads)\n");
    }
    let (m, n) = mean(all().filter(|o| o.early).map(|o| o.hedged() - rule.credit_cut_usd));
    out += &format!("information: spreads with an early exit: {n}{}\n", if n > 0 { format!("; their M: {m:.1}") } else { String::new() });
    out
}

/// The one run needs committed code: the header line then names the code that made the result.
fn refuse_dirty(dirty: bool) -> Result<(), String> {
    if dirty {
        return Err("the code has changes that are not committed: the registered run is refused".into());
    }
    Ok(())
}

/// Step one: the model credit less the bar credit at each weekly entry, in USD a spread at the level of the policy.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub weeks: usize,
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub se: f64,
}

pub fn credit_cut(p: &Policy, days: &[MarketDay], bars: &BarPrices) -> Cut {
    let gaps: Vec<Option<f64>> = entry_days(days)
        .into_iter()
        .map(|i| {
            let d = &days[i];
            let s = spread_for(p, d.date, d.spot);
            let bar = bars.legs(d, d.spot, &s, true)?;
            let model = model_legs(d, d.spot, &s, 0.0);
            Some(((model.short - model.long) - (bar.short - bar.long)) * 100.0 * p.model_level / d.spot)
        })
        .collect();
    let x: Vec<f64> = gaps.iter().map(|v| v.unwrap_or(0.0)).collect();
    let mask: Vec<bool> = gaps.iter().map(Option::is_some).collect();
    let (mean, se, n) = nw_mean_se(&x, &mask, p.nw_lags);
    let sd = (gaps.iter().flatten().map(|g| (g - mean).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64).sqrt();
    Cut { weeks: gaps.len(), n, mean, sd, se }
}

/// The two symbols of each entry day, by month: (symbols, first day, last day), and the entry day of each symbol.
type Requests = (Vec<(Vec<String>, Date, Date)>, Vec<(String, Date)>);

fn entry_requests(p: &Policy, days: &[MarketDay]) -> Requests {
    let mut months: BTreeMap<String, (Vec<String>, Date, Date)> = BTreeMap::new();
    let mut wanted = Vec::new();
    for i in entry_days(days) {
        let d = &days[i];
        let s = spread_for(p, d.date, d.spot);
        let e = months.entry(iso(d.date)[..7].to_string()).or_insert_with(|| (Vec::new(), d.date, d.date));
        e.2 = d.date;
        for k in [s.short, s.long] {
            let symbol = occ_symbol("SPY", s.expiry, false, k);
            wanted.push((symbol.clone(), d.date));
            if !e.0.contains(&symbol) {
                e.0.push(symbol);
            }
        }
    }
    (months.into_values().collect(), wanted)
}

#[derive(Debug, Default, PartialEq)]
struct Args {
    fetch: bool,
    cut: bool,
    noise: bool,
    run: bool,
    cut_se: Option<f64>,
    data: Option<PathBuf>,
    cache: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--fetch" => a.fetch = true,
            "--cut" => a.cut = true,
            "--noise" => a.noise = true,
            "--run" => a.run = true,
            "--cut-se" => a.cut_se = Some(it.next().and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite() && *v >= 0.0).ok_or("--cut-se needs an amount in USD, 0 or more")?),
            "--data" => a.data = Some(PathBuf::from(it.next().ok_or("--data needs a directory")?)),
            "--cache" => a.cache = Some(PathBuf::from(it.next().ok_or("--cache needs a directory")?)),
            other => return Err(format!("unknown option {other}")),
        }
    }
    if usize::from(a.fetch) + usize::from(a.cut) + usize::from(a.noise) + usize::from(a.run) != 1 {
        return Err("give one of --fetch, --cut, --noise, --run".into());
    }
    if a.noise != a.cut_se.is_some() {
        return Err("--noise and --cut-se go together: step one comes first".into());
    }
    Ok(a)
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, String> {
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let a = parse_args(args)?;
    let proof = prove_committed(repo, &repo.join(HYPOTHESIS))?;
    let p = Policy::from_hypothesis(&proof.text)?;
    let target = p.target_usd.ok_or("hypothesis file, [policy]: no target_usd")?;
    let store = a.data.clone().map_or_else(|| Store::from_env(repo), Store::new);
    let day = |s: &str| parse_iso(s).ok_or(format!("hypothesis file: '{s}' is not a date"));
    let (days, _) = load_days(&store, day(if a.noise || a.run { &p.start } else { &p.bars_start })?, day(&p.end)?)?;
    if days.last().map(|d| iso(d.date)) != Some(p.end.clone()) {
        return Err(format!("the daily files end before {}: the period of the hypothesis file is not complete", p.end));
    }
    let cache = bar_cache(repo, a.cache.as_deref());
    if a.fetch {
        let (requests, wanted) = entry_requests(&p, &days);
        println!("{}", fetch_bars(repo, "fa trade insurer blind --fetch", requests, &cache, BAR_FILE, Some(&wanted))?);
        return Ok(0);
    }
    let (commit, dirty) = code_state(repo);
    println!("hypothesis {} (commit {}, sha256 {}); code commit {}{}", proof.path, proof.commit, proof.sha256, commit.unwrap_or_default(), if dirty { " (with changes that are not committed)" } else { "" });
    if let (true, Some(se_cut)) = (a.noise, a.cut_se) {
        print!("{}", render_noise(&hedged_noise(&p, &days), target, se_cut, p.trials));
        return Ok(0);
    }
    if a.run {
        // Row A1: no run below a power of 0.5.
        super::insurer::check_entry(&proof.text, false)?;
        refuse_dirty(dirty)?;
        let v: toml::Value = toml::from_str(&proof.text).map_err(|e| format!("hypothesis file: {e}"))?;
        let rule: RunRule = v.get("run").cloned().ok_or("hypothesis file: no [run] table")?.try_into().map_err(|e| format!("hypothesis file, [run]: {e}"))?;
        print!("{}", render_run(&p, &days, &rule, target));
        return Ok(0);
    }
    let rows = read_bars(&cache.join(BAR_FILE));
    if rows.is_empty() {
        return Err(format!("{}: no bars (run --fetch first)", cache.join(BAR_FILE).display()));
    }
    let bars = BarPrices { bars: rows.into_iter().map(|r| ((r.symbol, r.date), (r.close, r.volume))).collect(), min_volume: p.min_bar_volume };
    let c = credit_cut(&p, &days, &bars);
    println!("step one: model credit less bar credit at entry, USD a spread at a SPY price of {:.2}: n {} of {} weeks; mean {:.1}; sd {:.1}; standard error {:.2}", p.model_level, c.n, c.weeks, c.mean, c.sd, c.se);
    Ok(0)
}

#[cfg(test)]
#[path = "insurer_blind_tests.rs"]
mod tests;
