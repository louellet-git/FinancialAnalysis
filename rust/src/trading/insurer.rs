//! `fa trade insurer`: the backtest of the first policy of the option insurer (chain row I4), one SPY put credit
//! spread at a time (control 6f of `docs/QUALITY-STANDARDS.md`).
//!
//! The policy and each of its values come from `trading/hypotheses/insurer-put-spread-v1.toml`, read from HEAD: the
//! command refuses to run when the file is not committed. Two price sources give the legs of the spread:
//!
//! - MODEL: the pricer of `pricing.rs` (no second pricer), over the full SPY history. Each spread is priced on a price
//!   path that is scaled to one level at its entry, so the strikes and the USD costs keep their weight in all years.
//! - ALPACA HISTORICAL BARS: the close of the daily option bar (the feed of our plan: probably indicative), from
//!   2024-02. A close is the last trade of the day, not a quote. The bars stay in a local cache (git ignores `data/`).
//!
//! Each day has one price point (the close). No result is a market price of a trade that a person can make. Output
//! has aggregates only: no model value of a date (section 9 point 6).

use super::calendar::{civil_from_days, days_from_civil, is_holiday, is_session, iso, parse_iso, session_offset, weekday, Date};
use super::data::Store;
use super::pricecheck::{append, bar_cache, implied_vol, occ_symbol, read_bars};
use super::pricing::{bs_price, dividend_yield, year_fraction, SyntheticPricer, VolSnapshot, CLOSE_MINUTE};
use super::stats::{deflated_sharpe, nw_mean_t, skew_kurt};
use crate::market::alpaca::{Client, Keys};
use crate::market::keys::read_key;
use crate::market::members_cli::guard_not_store;
use crate::portfolio::harness::{code_state, prove_committed, store_state};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const HYPOTHESIS: &str = "trading/hypotheses/insurer-put-spread-v1.toml";
pub const CATASTROPHES: &str = "analysis/macro/calendar/catastrophes.csv";
pub const MODEL_LABEL: &str = "model";
pub const BAR_LABEL: &str = "Alpaca historical bars";

pub const USAGE: &str = "\
fa trade insurer - the backtest of one SPY put credit spread at a time (control 6f)

USAGE:
  fa trade insurer [--data DIR]                  (a) model prices over the full SPY history
  fa trade insurer --bars [--cache DIR]          (a), (b) Alpaca historical bars from 2024-02, (c) the gap
  fa trade insurer --plan [--cache DIR]          the count of symbols and requests of --fetch (no request)
  fa trade insurer blind --help                 the two blind steps of insurer-put-spread-hedged-v1
  fa trade insurer --fetch [--cache DIR]         read the option bars of --plan into the local cache (Alpaca keys)

  --data DIR    the daily files SPY_1d.csv, _VIX_1d.csv, _IRX_1d.csv (default: $TRADING_DATA_DIR, else data/raw/trading)
  --cache DIR   the local bar cache (default: data/local/alpaca_option_bars in the repository; not in the clone of the data store)

The policy is trading/hypotheses/insurer-put-spread-v1.toml. A run that prints a result needs that file committed.
Model prices are model prices. Alpaca historical bars are closes (feed of our plan: probably indicative), not quotes.";

// ------------------------------------------------------------------ the policy

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub underlying: String,
    pub start: String,
    pub end: String,
    pub bars_start: String,
    pub contracts: u32,
    pub short_below: f64,
    pub width_usd: f64,
    /// The width as a share of the price, in place of `width_usd`: the long strike is the whole dollar nearest to it.
    #[serde(default)]
    pub width_share: Option<f64>,
    pub target_days: i32,
    /// `None`: no distance exit.
    #[serde(default)]
    pub close_distance: Option<f64>,
    pub extrinsic_floor: f64,
    pub half_spread_usd: f64,
    pub fee_usd: f64,
    pub model_error_vol: f64,
    pub credit_error_multiple: f64,
    pub model_level: f64,
    pub min_bar_volume: f64,
    pub design_capital_usd: f64,
    pub appetite: f64,
    pub nw_lags: usize,
    pub trials: usize,
    /// The registered choice for a power below 0.5: the run prints no verdict.
    pub measurement_only: bool,
    /// The target edge in USD a spread (the power of `insurer_blind`).
    #[serde(default)]
    pub target_usd: Option<f64>,
}

impl Policy {
    /// The `[policy]` table of the hypothesis file.
    pub fn from_hypothesis(text: &str) -> Result<Policy, String> {
        let v: toml::Value = toml::from_str(text).map_err(|e| format!("hypothesis file: {e}"))?;
        let p = v.get("policy").cloned().ok_or("hypothesis file: no [policy] table")?;
        let p: Policy = p.try_into().map_err(|e| format!("hypothesis file, [policy]: {e}"))?;
        if p.underlying != "SPY" || p.contracts != 1 {
            return Err("the engine runs one SPY contract only (control 6f)".into());
        }
        for (name, d) in [("start", &p.start), ("end", &p.end), ("bars_start", &p.bars_start)] {
            parse_iso(d).ok_or(format!("[policy] {name} '{d}' is not YYYY-MM-DD"))?;
        }
        Ok(p)
    }
}

/// The entry of the idea queue (row A1, `trading/hypotheses/README.md`): the same 8 fields.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub edge_reason: String,
    pub who_pays: String,
    pub target_edge: String,
    pub power: String,
    pub power_value: f64,
    pub cost_usd: f64,
    pub prior_real: f64,
    pub value_if_real: f64,
}

/// Row A1: below this power a run with a verdict is refused; below `POWER_OK` the verdict says "low power".
pub const POWER_MIN: f64 = 0.5;
pub const POWER_OK: f64 = 0.8;

/// The `[entry]` table, with the gate of row A1: no run without it, and no verdict below a power of 0.5.
pub fn check_entry(text: &str, measurement_only: bool) -> Result<Entry, String> {
    let v: toml::Value = toml::from_str(text).map_err(|e| format!("hypothesis file: {e}"))?;
    let e = v.get("entry").cloned().ok_or("hypothesis file: no [entry] table with its power line (row A1)")?;
    let e: Entry = e.try_into().map_err(|e| format!("hypothesis file, [entry]: {e}"))?;
    if [&e.edge_reason, &e.who_pays, &e.target_edge, &e.power].iter().any(|t| t.trim().is_empty()) {
        return Err("hypothesis file, [entry]: an empty text".into());
    }
    if !(0.0..=1.0).contains(&e.power_value) || !(0.0..=1.0).contains(&e.prior_real) {
        return Err("hypothesis file, [entry]: power_value and prior_real are from 0 to 1".into());
    }
    if e.power_value < POWER_MIN && !measurement_only {
        return Err(format!("power {:.2} is below {POWER_MIN}: the run is refused (row A1)", e.power_value));
    }
    Ok(e)
}

/// The inputs of one day, all known at its close.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketDay {
    pub date: Date,
    pub spot: f64,
    /// The volatility index close (decimal).
    pub vol: f64,
    /// The 13-week bill rate (decimal, floor 0).
    pub rate: f64,
}

/// One SPY put credit spread. The prices are per share; one contract has 100 shares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub expiry: Date,
    pub short: f64,
    pub long: f64,
}

impl Spread {
    pub fn width(&self) -> f64 {
        self.short - self.long
    }

    /// The payoff that the writer pays at expiry: 0 above the short strike, the width below the long strike.
    pub fn payoff(&self, spot: f64) -> f64 {
        (self.short - spot).max(0.0) - (self.long - spot).max(0.0)
    }
}

/// The two legs at one close.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Legs {
    pub short: f64,
    pub long: f64,
}

impl Legs {
    /// The value of the spread (short less long), limited to 0 and the width (closes of two legs can cross).
    pub fn value(&self, width: f64) -> f64 {
        (self.short - self.long).max(0.0).min(width)
    }
}

/// A price source. `None`: no price for a leg on that day. `entry` asks for a price that is good enough to open.
pub trait LegPrices {
    fn legs(&self, day: &MarketDay, spot: f64, s: &Spread, entry: bool) -> Option<Legs>;
}

/// The model price of the two legs. `shift` moves the implied volatility of both legs (decimal).
pub fn model_legs(day: &MarketDay, spot: f64, s: &Spread, shift: f64) -> Legs {
    // The short-dated volatility is the 30-day one (CHOICE 8 of the hypothesis file).
    let vol = VolSnapshot::for_symbol("SPY", day.vol, day.vol, day.rate);
    let t = year_fraction(day.date, CLOSE_MINUTE, s.expiry);
    let price = |k: f64| {
        let iv = if t > 0.0 { (SyntheticPricer::implied_vol(spot, k, t, &vol) + shift).max(0.01) } else { 0.0 };
        bs_price(false, spot, k, t, vol.rate, vol.div, iv)
    };
    Legs { short: price(s.short), long: price(s.long) }
}

pub struct ModelPrices {
    pub shift: f64,
}

impl LegPrices for ModelPrices {
    fn legs(&self, day: &MarketDay, spot: f64, s: &Spread, _entry: bool) -> Option<Legs> {
        Some(model_legs(day, spot, s, self.shift))
    }
}

/// The closes of the Alpaca daily bars: (symbol, date) to (close, volume).
pub struct BarPrices {
    pub bars: HashMap<(String, Date), (f64, f64)>,
    pub min_volume: f64,
}

impl BarPrices {
    pub fn get(&self, strike: f64, expiry: Date, date: Date) -> Option<(f64, f64)> {
        self.bars.get(&(occ_symbol("SPY", expiry, false, strike), date)).copied()
    }
}

impl LegPrices for BarPrices {
    fn legs(&self, day: &MarketDay, _spot: f64, s: &Spread, entry: bool) -> Option<Legs> {
        let (short, long) = (self.get(s.short, s.expiry, day.date)?, self.get(s.long, s.expiry, day.date)?);
        if entry && (short.1 < self.min_volume || long.1 < self.min_volume) {
            return None;
        }
        Some(Legs { short: short.0, long: long.0 })
    }
}

/// The model error of the credit: the larger change when both legs move by the error in volatility, up or down.
pub fn model_credit_error(day: &MarketDay, spot: f64, s: &Spread, error_vol: f64) -> f64 {
    let c = |shift: f64| {
        let l = model_legs(day, spot, s, shift);
        l.short - l.long
    };
    let base = c(0.0);
    (c(error_vol) - base).abs().max((c(-error_vol) - base).abs())
}

/// The expiry of a spread written on `today`: the Friday nearest to `today + target_days`, or the session before it.
pub fn expiry_for(today: Date, target_days: i32) -> Date {
    let target = today + target_days;
    // Friday is weekday 4: the offset to the nearest Friday is in -3..=3.
    let off = (4 - weekday(target) as i32 + 3).rem_euclid(7) - 3;
    let mut d = target + off;
    while !is_session(d) {
        d -= 1;
    }
    d
}

/// 6f: no new spread on a Friday or on the trading day before a market holiday.
pub fn entry_day_permitted(d: Date) -> bool {
    let mut next = d + 1;
    while weekday(next) >= 5 {
        next += 1;
    }
    is_session(d) && weekday(d) != 4 && !is_holiday(next)
}

/// The short strike of the policy: the whole dollar at or below (1 - short_below) x price.
pub fn short_strike_for(spot: f64, short_below: f64) -> f64 {
    (spot * (1.0 - short_below) + 1e-9).floor()
}

/// The strikes of the policy at a price: the whole dollar at or below (1 - short_below) x price, and the width below.
pub fn spread_for(p: &Policy, today: Date, spot: f64) -> Spread {
    let short = short_strike_for(spot, p.short_below);
    let long = p.width_share.map_or(short - p.width_usd, |w| (short - w * spot).round());
    Spread { expiry: expiry_for(today, p.target_days), short, long }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Exit {
    /// The last trading day before the expiry.
    Time,
    /// SPY at or below the short strike plus the distance.
    Distance,
    /// The extrinsic value of an in-the-money short put below the floor.
    Extrinsic,
    /// No close was possible before the expiry: the payoff.
    Expiry,
}

/// 6f: SPY at or below the short strike plus the distance (a share of the SPY price).
pub fn distance_met(spot: f64, short: f64, distance: f64) -> bool {
    spot <= short + distance * spot
}

/// 6f: the extrinsic value of a short put: its mid less (the strike less the SPY price).
pub fn put_extrinsic(mid: f64, short: f64, spot: f64) -> f64 {
    mid - (short - spot)
}

/// The exit triggers of 6f at one close. `short_price` is the price of the short put, `None` when there is none.
pub fn exit_trigger(p: &Policy, today: Date, spot: f64, s: &Spread, short_price: Option<f64>) -> Option<Exit> {
    if p.close_distance.is_some_and(|c| distance_met(spot, s.short, c)) {
        return Some(Exit::Distance);
    }
    // 6f: a missing quote counts as a met trigger, when the put is in the money.
    if spot < s.short && short_price.is_none_or(|m| put_extrinsic(m, s.short, spot) < p.extrinsic_floor) {
        return Some(Exit::Extrinsic);
    }
    (today >= session_offset(s.expiry, -1, false)).then_some(Exit::Time)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trade {
    pub entry: Date,
    pub exit: Date,
    pub reason: Exit,
    /// The scale of the price path (1 for real strikes).
    pub scale: f64,
    pub short_strike: f64,
    pub long_strike: f64,
    pub expiry: Date,
    /// USD for one spread. Premium and claim are at the mid; expense is the half-spreads and the fees.
    pub premium: f64,
    pub claim: f64,
    pub expense: f64,
    pub net: f64,
    /// (width - natural credit) x 100: the largest loss before costs of the close (6f).
    pub max_loss: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayMark {
    pub date: Date,
    /// Result of the day after costs (marks at the cost to close).
    pub pnl: f64,
    /// Cumulative result; a missing price marks the spread at its width (section 9 point 4).
    pub equity_change: f64,
    pub open_loss: f64,
    pub assignment_cash: f64,
    pub unearned: f64,
    pub claim_reserve: f64,
    /// The strike of the policy on this day x 100 (the cash of 6f), with or without a spread.
    pub capital: f64,
}

#[derive(Debug, Default)]
pub struct Run {
    pub trades: Vec<Trade>,
    pub days: Vec<DayMark>,
    /// Permitted entry days with no entry, by reason.
    pub refusals: BTreeMap<&'static str, usize>,
    /// Days of an open spread with no price of a leg.
    pub missing_marks: usize,
    pub open_at_end: usize,
}

struct Open {
    s: Spread,
    scale: f64,
    entry: Date,
    premium: f64,
    half_entry: f64,
    natural: f64,
    t_entry: f64,
    /// The last value of the spread at the mid (per share).
    mark: f64,
    /// A trigger fired and no price was there.
    pending: Option<Exit>,
}

/// Run the policy day by day. `level`: scale the price path of each spread to this value at its entry (model part);
/// `None`: real strikes. A decision of a day reads that day and the calendar only.
pub fn simulate(p: &Policy, days: &[MarketDay], prices: &dyn LegPrices, level: Option<f64>) -> Run {
    let mut run = Run::default();
    let mut open: Option<Open> = None;
    let mut realized = 0.0;
    let mut last_cum = 0.0;
    let mut last_week: Option<Date> = None;
    let half2 = 2.0 * p.half_spread_usd; // two legs
    let fees = 2.0 * p.fee_usd;
    for day in days {
        let d = day.date;
        let mut closed_today = false;
        let mut missing = false;
        if let Some(o) = open.as_mut() {
            let spot = day.spot * o.scale;
            let width = o.s.width();
            let legs = prices.legs(day, spot, &o.s, false);
            let mut done: Option<(Exit, f64, f64)> = None; // reason, claim (USD), expense of the close (USD)
            if d >= o.s.expiry {
                done = Some((Exit::Expiry, o.s.payoff(spot) * 100.0, fees));
            } else {
                let trigger = o.pending.or_else(|| exit_trigger(p, d, spot, &o.s, legs.map(|l| l.short)));
                match (trigger, legs) {
                    (Some(r), Some(l)) => done = Some((r, l.value(width) * 100.0, half2 * 100.0 + fees)),
                    (Some(r), None) => o.pending = Some(r),
                    (None, _) => {}
                }
            }
            match legs {
                Some(l) => o.mark = l.value(width),
                None => missing = true,
            }
            if let Some((reason, claim, cost)) = done {
                let entry_cost = o.half_entry * 100.0 + fees;
                realized += o.premium - entry_cost - claim - cost;
                run.trades.push(Trade {
                    entry: o.entry,
                    exit: d,
                    reason,
                    scale: o.scale,
                    short_strike: o.s.short,
                    long_strike: o.s.long,
                    expiry: o.s.expiry,
                    premium: o.premium,
                    claim,
                    expense: entry_cost + cost,
                    net: o.premium - claim - entry_cost - cost,
                    max_loss: (width - o.natural) * 100.0,
                });
                open = None;
                closed_today = true;
                missing = false;
            }
        }
        let scale = level.map_or(1.0, |l| l / day.spot);
        let ref_spot = day.spot * scale;
        if open.is_none() && !closed_today && entry_day_permitted(d) && last_week != Some(d - weekday(d) as i32) {
            let s = spread_for(p, d, ref_spot);
            match prices.legs(day, ref_spot, &s, true) {
                None => *run.refusals.entry("no price of a leg (no bar, or volume below the minimum)").or_insert(0) += 1,
                Some(l) => {
                    let mid = l.short - l.long;
                    let natural = mid - half2;
                    let error = model_credit_error(day, ref_spot, &s, p.model_error_vol);
                    if mid >= s.width() {
                        *run.refusals.entry("credit at or above the width (bad prices)").or_insert(0) += 1;
                    } else if natural <= 0.0 {
                        *run.refusals.entry("natural credit not positive").or_insert(0) += 1;
                    } else if natural < p.credit_error_multiple * error {
                        *run.refusals.entry("credit below the multiple of the model error").or_insert(0) += 1;
                    } else {
                        last_week = Some(d - weekday(d) as i32);
                        open = Some(Open {
                            s,
                            scale,
                            entry: d,
                            premium: mid * 100.0,
                            half_entry: half2,
                            natural,
                            t_entry: year_fraction(d, CLOSE_MINUTE, s.expiry),
                            mark: mid,
                            pending: None,
                        });
                    }
                }
            }
        }
        // The mark of the day.
        let mut m = DayMark { date: d, pnl: 0.0, equity_change: 0.0, open_loss: 0.0, assignment_cash: 0.0, unearned: 0.0, claim_reserve: 0.0, capital: spread_for(p, d, ref_spot).short * 100.0 };
        let (mut cum, mut cum_width) = (realized, realized);
        if let Some(o) = &open {
            let cash = o.premium - o.half_entry * 100.0 - 2.0 * p.fee_usd;
            let cost_to_close = (o.mark + half2) * 100.0;
            let at_width = o.s.width() * 100.0;
            cum += cash - cost_to_close;
            cum_width += cash - if missing { at_width } else { cost_to_close };
            let credit = o.natural * 100.0;
            m.open_loss = (o.s.width() - o.natural) * 100.0;
            m.assignment_cash = o.s.short * 100.0;
            m.unearned = if o.t_entry > 0.0 { credit * (year_fraction(d, CLOSE_MINUTE, o.s.expiry) / o.t_entry).clamp(0.0, 1.0) } else { 0.0 };
            m.claim_reserve = (if missing { at_width } else { cost_to_close } - m.unearned).max(0.0);
        }
        if missing {
            run.missing_marks += 1;
        }
        m.pnl = cum - last_cum;
        m.equity_change = cum_width;
        last_cum = cum;
        run.days.push(m);
    }
    run.open_at_end = usize::from(open.is_some());
    run
}

// ------------------------------------------------------------------ the report

/// A crash of the catastrophe set (a description and a stress window, never an input of the policy).
#[derive(Debug, Clone, PartialEq)]
pub struct Crash {
    pub id: String,
    pub peak: Date,
    pub end: Date,
}

/// The rows with a peak and a trough; the window ends 21 sessions after the trough.
pub fn parse_crashes(text: &str) -> Vec<Crash> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            let (peak, trough) = (parse_iso(c.get(2)?)?, parse_iso(c.get(3)?)?);
            Some(Crash { id: c[0].to_string(), peak, end: session_offset(trough, 21, true) })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Money {
    pub spreads: usize,
    pub premium: f64,
    pub claims: f64,
    pub expenses: f64,
    pub net: f64,
}

impl Money {
    fn add(&mut self, t: &Trade) {
        self.spreads += 1;
        self.premium += t.premium;
        self.claims += t.claim;
        self.expenses += t.expense;
        self.net += t.net;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct YearRow {
    pub year: i32,
    /// The spreads that closed in the year.
    pub closed: Money,
    /// The marked result of the calendar year.
    pub marked: f64,
    pub cash_interest: f64,
    /// SPY price change plus a fixed yield, on the same cash (not a test).
    pub spy: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindowRow {
    /// The name, start and end of the window.
    pub id: String,
    pub start: String,
    pub end: String,
    /// The marked result and the worst drawdown inside the window, % of the cash of 6f at its start.
    pub total_pct: f64,
    pub worst_drawdown_pct: f64,
    pub spreads: usize,
    pub marked: f64,
    pub worst_spread: f64,
    pub exits: BTreeMap<Exit, usize>,
}

/// One result: a plain struct, to map later to the common report form (T-20261222-one-report-form).
#[derive(Debug, Clone, Serialize)]
pub struct InsurerReport {
    pub price_label: &'static str,
    pub from: String,
    pub to: String,
    pub total: Money,
    pub marked_total: f64,
    pub open_at_end: usize,
    pub exits: BTreeMap<Exit, usize>,
    pub refusals: BTreeMap<String, usize>,
    pub missing_marks: usize,
    pub years: Vec<YearRow>,
    pub windows: Vec<WindowRow>,
    pub months: usize,
    pub month_mean: f64,
    pub month_t: f64,
    pub deflated_sharpe_probability: f64,
    pub max_drawdown: f64,
    /// The worst calendar month (YYYY-MM) and its marked result.
    pub worst_month: String,
    pub worst_month_result: f64,
    /// The largest cash that a spread bound (6f: short strike x 100).
    pub largest_capital_in_use: f64,
    /// Model less bar; only in the bar report.
    pub model_gap: Option<GapStats>,
    // Section 9.
    pub capital: f64,
    pub largest_sl: f64,
    pub lowest_equity: f64,
    pub lowest_ratio: f64,
    pub liquidity_failed_days: usize,
    pub appetite_failed_days: usize,
    pub mean_unearned: f64,
    pub mean_claim_reserve: f64,
    pub largest_reserved: f64,
    pub full_losses: usize,
    pub line_stops: usize,
}

/// Full losses (the payoff at the width) and the times that 2 of them fall inside 60 days.
pub fn full_losses(trades: &[Trade]) -> (usize, usize) {
    let full: Vec<Date> = trades.iter().filter(|t| t.claim >= (t.short_strike - t.long_strike) * 100.0 - 0.5).map(|t| t.exit).collect();
    let stops = full.windows(2).filter(|w| w[1] - w[0] <= 60).count();
    (full.len(), stops)
}

pub fn summarize(p: &Policy, run: &Run, days: &[MarketDay], crashes: &[Crash], label: &'static str) -> InsurerReport {
    let year_of = |d: Date| civil_from_days(d).0;
    let mut total = Money::default();
    let mut exits = BTreeMap::new();
    let mut years: BTreeMap<i32, YearRow> = BTreeMap::new();
    let row = |y: i32| YearRow { year: y, closed: Money::default(), marked: 0.0, cash_interest: 0.0, spy: 0.0 };
    for t in &run.trades {
        total.add(t);
        *exits.entry(t.reason).or_insert(0) += 1;
        years.entry(year_of(t.exit)).or_insert_with(|| row(year_of(t.exit))).closed.add(t);
    }
    let mut months: BTreeMap<(i32, u32), f64> = BTreeMap::new();
    let (mut cum, mut peak, mut drawdown) = (0.0f64, 0.0f64, 0.0f64);
    let (mut sl, mut low_e, mut low_r, mut assign, mut liquidity, mut over) = (0.0f64, p.design_capital_usd, f64::INFINITY, 0.0f64, 0, 0);
    let (mut upr, mut claim, mut reserved) = (0.0, 0.0, 0.0f64);
    for (i, m) in run.days.iter().enumerate() {
        let (y, month, _) = civil_from_days(m.date);
        *months.entry((y, month)).or_insert(0.0) += m.pnl;
        let r = years.entry(y).or_insert_with(|| row(y));
        r.marked += m.pnl;
        // The benchmark from the close of one day to the next, on the cash of 6f of the earlier day.
        if i > 0 {
            let (prev, now, cash) = (&days[i - 1], &days[i], run.days[i - 1].capital);
            let span = (now.date - prev.date) as f64 / 365.0;
            r.cash_interest += cash * prev.rate * span;
            r.spy += cash * (now.spot / prev.spot - 1.0 + dividend_yield("SPY") * span);
        }
        cum += m.pnl;
        peak = peak.max(cum);
        drawdown = drawdown.max(peak - cum);
        let e = p.design_capital_usd + m.equity_change;
        low_e = low_e.min(e);
        if m.open_loss > 0.0 {
            sl = sl.max(m.open_loss);
            low_r = low_r.min(e / m.open_loss);
            assign = assign.max(m.assignment_cash);
            liquidity += usize::from(e < m.open_loss + m.assignment_cash);
            over += usize::from(m.open_loss > p.appetite * e);
        }
        upr += m.unearned;
        claim += m.claim_reserve;
        reserved = reserved.max(m.unearned + m.claim_reserve);
    }
    let windows = crashes
        .iter()
        .filter(|c| run.days.first().is_some_and(|f| c.end >= f.date) && run.days.last().is_some_and(|l| c.peak <= l.date))
        .map(|c| {
            let inside: Vec<&Trade> = run.trades.iter().filter(|t| t.entry <= c.end && t.exit >= c.peak).collect();
            let mut ex = BTreeMap::new();
            for t in &inside {
                *ex.entry(t.reason).or_insert(0) += 1;
            }
            let in_window: Vec<&DayMark> = run.days.iter().filter(|m| m.date >= c.peak && m.date <= c.end).collect();
            let (mut sum, mut top, mut dd) = (0.0f64, 0.0f64, 0.0f64);
            for m in &in_window {
                sum += m.pnl;
                top = top.max(sum);
                dd = dd.max(top - sum);
            }
            let base = in_window.first().map_or(f64::NAN, |m| m.capital);
            WindowRow {
                id: c.id.clone(),
                start: iso(c.peak),
                end: iso(c.end),
                total_pct: 100.0 * sum / base,
                worst_drawdown_pct: 100.0 * dd / base,
                spreads: inside.len(),
                marked: sum,
                worst_spread: inside.iter().map(|t| t.net).fold(0.0, f64::min),
                exits: ex,
            }
        })
        .collect();
    let worst = months.iter().min_by(|a, b| a.1.total_cmp(b.1));
    let monthly: Vec<f64> = months.values().copied().collect();
    let (month_mean, month_t, _) = nw_mean_t(&monthly, &vec![true; monthly.len()], p.nw_lags);
    let dsr = if monthly.len() > 2 {
        let n = monthly.len() as f64;
        let sd = (monthly.iter().map(|x| (x - month_mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
        let (skew, kurt) = skew_kurt(&monthly);
        deflated_sharpe(month_mean / sd, monthly.len(), skew, kurt, p.trials, 1.0 / n).1
    } else {
        f64::NAN
    };
    let n_days = run.days.len().max(1) as f64;
    let (full, stops) = full_losses(&run.trades);
    InsurerReport {
        price_label: label,
        from: run.days.first().map_or_else(String::new, |d| iso(d.date)),
        to: run.days.last().map_or_else(String::new, |d| iso(d.date)),
        total,
        marked_total: cum,
        open_at_end: run.open_at_end,
        exits,
        refusals: run.refusals.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        missing_marks: run.missing_marks,
        years: years.into_values().collect(),
        windows,
        months: monthly.len(),
        month_mean,
        month_t,
        deflated_sharpe_probability: dsr,
        max_drawdown: drawdown,
        worst_month: worst.map_or_else(String::new, |((y, m), _)| format!("{y}-{m:02}")),
        worst_month_result: worst.map_or(0.0, |w| *w.1),
        largest_capital_in_use: assign,
        model_gap: None,
        capital: p.design_capital_usd,
        largest_sl: sl,
        lowest_equity: low_e,
        lowest_ratio: low_r,
        liquidity_failed_days: liquidity,
        appetite_failed_days: over,
        mean_unearned: upr / n_days,
        mean_claim_reserve: claim / n_days,
        largest_reserved: reserved,
        full_losses: full,
        line_stops: stops,
    }
}

/// The verdict rule of a file with enough power: A and B must hold. The bar part never gives a verdict.
pub fn verdict(p: &Policy, model_mean: f64, model_t: f64, low_band_total: f64) -> (bool, Vec<String>) {
    let checks = [
        ("A", model_mean > 0.0 && model_t >= 2.0, format!("[{MODEL_LABEL}] mean month {model_mean:.2} USD, t {model_t:.2}; needs mean > 0 and t >= 2")),
        ("B", low_band_total > 0.0, format!("[{MODEL_LABEL}, IV - {:.2} points] total {low_band_total:.0} USD; needs > 0", 100.0 * p.model_error_vol)),
    ];
    let pass = checks.iter().all(|c| c.1);
    (pass, checks.iter().map(|(k, ok, text)| format!("{k} {}: {text}", if *ok { "holds" } else { "fails" })).collect())
}

/// The words next to each number of a run with a power below 0.5 (condition of Quality and Risk, 2026-12-22).
pub const MEASUREMENT: &str = "measurement, no verdict on the edge";

fn labelled(label: &str, measurement_only: bool) -> String {
    if measurement_only { format!("{label}; {MEASUREMENT}") } else { label.to_string() }
}

pub fn render(r: &InsurerReport, measurement_only: bool) -> String {
    let mut s = String::new();
    let l = labelled(r.price_label, measurement_only);
    let t = &r.total;
    let ratio = |a: f64| if t.premium != 0.0 { 100.0 * a / t.premium } else { f64::NAN };
    let _ = writeln!(s, "\n=== [{l}] {} to {}, one SPY put credit spread, 1 contract, USD after costs ===", r.from, r.to);
    let _ = writeln!(s, "[{l}] spreads closed {} (open at the end {}); premium {:.0}, claims {:.0}, expenses {:.0}, net {:.0}; marked result {:.0}", t.spreads, r.open_at_end, t.premium, t.claims, t.expenses, t.net, r.marked_total);
    let _ = writeln!(s, "[{l}] loss ratio {:.1}%, expense ratio {:.1}%, combined ratio {:.1}%", ratio(t.claims), ratio(t.expenses), ratio(t.claims + t.expenses));
    let _ = writeln!(s, "[{l}] month mean {:.2} over {} months, Newey-West t {:.2}; deflated Sharpe probability {:.3}; largest drawdown {:.0}; worst month {} {:.0}", r.month_mean, r.months, r.month_t, r.deflated_sharpe_probability, r.max_drawdown, r.worst_month, r.worst_month_result);
    let _ = writeln!(s, "[{l}] exits: {:?}", r.exits);
    let _ = writeln!(s, "[{l}] permitted entry days with no entry: {:?}; days with no price of a leg: {}", r.refusals, r.missing_marks);
    let _ = writeln!(s, "\nprice label | year | closed | premium | claims | expenses | net | marked | benchmark: cash | SPY, same cash (not a test)");
    for y in &r.years {
        let c = &y.closed;
        let _ = writeln!(s, "{l} | {} | {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0}", y.year, c.spreads, c.premium, c.claims, c.expenses, c.net, y.marked, y.cash_interest, y.spy);
    }
    let _ = writeln!(s, "\nprice label | crash window | start | end | spreads | marked | total % | worst drawdown % | worst spread | exits");
    for w in &r.windows {
        let _ = writeln!(s, "{l} | {} | {} | {} | {} | {:.0} | {:.2} | {:.2} | {:.0} | {:?}", w.id, w.start, w.end, w.spreads, w.marked, w.total_pct, w.worst_drawdown_pct, w.worst_spread, w.exits);
    }
    let _ = writeln!(s, "\n[{l}] section 9: design capital {:.0}; largest SL {:.0}; lowest E {:.0}; lowest R {:.1}; largest capital in use (assignment cash) {:.0}", r.capital, r.largest_sl, r.lowest_equity, r.lowest_ratio, r.largest_capital_in_use);
    let _ = writeln!(s, "[{l}] liquidity test failed on {} days; SL above A x E on {} days", r.liquidity_failed_days, r.appetite_failed_days);
    let _ = writeln!(s, "[{l}] reserves: mean unearned premium {:.1}, mean claim reserve {:.1}, largest reserved liability {:.0}", r.mean_unearned, r.mean_claim_reserve, r.largest_reserved);
    let _ = writeln!(s, "[{l}] full losses {}; line-stop events (2 in 60 days, not applied) {}", r.full_losses, r.line_stops);
    let years = r.months as f64 / 12.0;
    let _ = writeln!(s, "[{l}] net per year {:.0} USD = {:.2}% of the design capital, {:.2}% of the largest assignment cash", r.marked_total / years, 100.0 * r.marked_total / years / r.capital, 100.0 * r.marked_total / years / r.largest_capital_in_use);
    s
}

// ------------------------------------------------------------------ the gap between model and bar

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct GapStats {
    pub n: usize,
    pub mean: f64,
    pub abs_mean: f64,
    pub sd: f64,
    pub median: f64,
    pub p5: f64,
    pub p95: f64,
}

pub fn gap_stats(v: &[f64]) -> GapStats {
    if v.is_empty() {
        return GapStats::default();
    }
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let sd = if v.len() > 1 { (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() } else { 0.0 };
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let q = |p: f64| s[((s.len() - 1) as f64 * p).round() as usize];
    GapStats { n: v.len(), mean, abs_mean: v.iter().map(|x| x.abs()).sum::<f64>() / n, sd, median: q(0.5), p5: q(0.05), p95: q(0.95) }
}

/// Model less bar, for the same contracts and dates: the days of each spread of the bar run, entry to exit.
#[derive(Debug, Default, Serialize)]
pub struct Gap {
    pub spread_usd: GapStats,
    pub short_usd: GapStats,
    pub long_usd: GapStats,
    pub short_vol_points: GapStats,
    pub long_vol_points: GapStats,
    pub dropped: BTreeMap<String, usize>,
    /// The credit of the same spreads on the same entry days: model less bar, USD per spread.
    pub credit_usd: GapStats,
    /// The result of the same spreads, the same dates and costs, at model prices.
    pub same_trades_model_net: f64,
    pub same_trades_bar_net: f64,
}

pub fn gap(p: &Policy, run: &Run, days: &[MarketDay], bars: &BarPrices) -> Gap {
    let (mut spread, mut short, mut long, mut sv, mut lv, mut credit) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut g = Gap::default();
    let drop = |m: &mut BTreeMap<String, usize>, why: &str| *m.entry(why.to_string()).or_insert(0) += 1;
    for t in &run.trades {
        let s = Spread { expiry: t.expiry, short: t.short_strike, long: t.long_strike };
        let mut model_value = (0.0, 0.0); // at entry and at exit (per share)
        for day in days.iter().filter(|d| d.date >= t.entry && d.date <= t.exit) {
            let model = model_legs(day, day.spot, &s, 0.0);
            if day.date == t.entry {
                model_value.0 = model.short - model.long;
            }
            if day.date == t.exit {
                model_value.1 = if t.reason == Exit::Expiry { s.payoff(day.spot) } else { model.value(s.width()) };
            }
            let (Some(a), Some(b)) = (bars.get(s.short, s.expiry, day.date), bars.get(s.long, s.expiry, day.date)) else {
                drop(&mut g.dropped, "no bar of a leg");
                continue;
            };
            if a.1 < p.min_bar_volume || b.1 < p.min_bar_volume {
                drop(&mut g.dropped, "volume below the minimum");
                continue;
            }
            if a.0 < 0.10 || b.0 < 0.10 {
                drop(&mut g.dropped, "close below 0.10 USD");
                continue;
            }
            spread.push((model.short - model.long) - (a.0 - b.0));
            short.push(model.short - a.0);
            long.push(model.long - b.0);
            if day.date == t.entry {
                credit.push(100.0 * ((model.short - model.long) - (a.0 - b.0)));
            }
            let time = year_fraction(day.date, CLOSE_MINUTE, s.expiry);
            let vol = VolSnapshot::for_symbol("SPY", day.vol, day.vol, day.rate);
            for (k, close, out) in [(s.short, a.0, &mut sv), (s.long, b.0, &mut lv)] {
                match implied_vol(false, day.spot, k, time, vol.rate, vol.div, close) {
                    Some(iv) => out.push(100.0 * (SyntheticPricer::implied_vol(day.spot, k, time, &vol) - iv)),
                    None => drop(&mut g.dropped, "a close with no implied volatility (leg)"),
                }
            }
        }
        let cost = 2.0 * p.fee_usd + 200.0 * p.half_spread_usd;
        let exit_cost = if t.reason == Exit::Expiry { 2.0 * p.fee_usd } else { cost };
        g.same_trades_model_net += 100.0 * (model_value.0 - model_value.1) - cost - exit_cost;
        g.same_trades_bar_net += t.net;
    }
    g.spread_usd = gap_stats(&spread);
    g.short_usd = gap_stats(&short);
    g.long_usd = gap_stats(&long);
    g.short_vol_points = gap_stats(&sv);
    g.long_vol_points = gap_stats(&lv);
    g.credit_usd = gap_stats(&credit);
    g
}

pub fn render_gap(g: &Gap, measurement_only: bool) -> String {
    let mut s = format!("\n=== {}: [{MODEL_LABEL}] less [{BAR_LABEL}], the same contracts and dates ===\nlabel | quantity | n | median | mean | mean abs | sd | p5 | p95\n", labelled("gap", measurement_only));
    for (name, v) in [
        ("spread (short less long), USD per share", &g.spread_usd),
        ("short put, USD per share", &g.short_usd),
        ("long put, USD per share", &g.long_usd),
        ("short put, vol points", &g.short_vol_points),
        ("long put, vol points", &g.long_vol_points),
        ("credit at entry, USD per spread", &g.credit_usd),
    ] {
        let _ = writeln!(s, "{} | {name} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3}", labelled("gap", measurement_only), v.n, v.median, v.mean, v.abs_mean, v.sd, v.p5, v.p95);
    }
    let _ = writeln!(s, "dropped from the gap: {:?}", g.dropped);
    let _ = writeln!(s, "{}: the same spreads and dates: net [{MODEL_LABEL}] {:.0} USD; net [{BAR_LABEL}] {:.0} USD", labelled("gap", measurement_only), g.same_trades_model_net, g.same_trades_bar_net);
    s
}

// ------------------------------------------------------------------ the inputs

/// The days of the daily files from `start` to `end`: SPY closes, with the last ^VIX and ^IRX close on or before the
/// day. The second value counts the days with no own ^VIX close.
pub fn load_days(store: &Store, start: Date, end: Date) -> Result<(Vec<MarketDay>, usize), String> {
    let (spy, vix, irx) = (store.need("SPY", "1d")?, store.need("^VIX", "1d")?, store.need("^IRX", "1d")?);
    let (mut i, mut j) = (0, 0);
    let (mut vol, mut rate) = (None, None);
    let (mut out, mut stale) = (Vec::new(), 0);
    for k in 0..spy.len() {
        let d = spy.date[k];
        if d > end {
            break;
        }
        let mut own = false;
        while i < vix.len() && vix.date[i] <= d {
            if vix.px.close[i].is_finite() {
                vol = Some(vix.px.close[i] / 100.0);
                own = vix.date[i] == d;
            }
            i += 1;
        }
        while j < irx.len() && irx.date[j] <= d {
            if irx.px.close[j].is_finite() {
                rate = Some((irx.px.close[j] / 100.0).max(0.0));
            }
            j += 1;
        }
        let spot = spy.px.close[k];
        if d < start || !spot.is_finite() {
            continue;
        }
        if let (Some(vol), Some(rate)) = (vol, rate) {
            stale += usize::from(!own);
            out.push(MarketDay { date: d, spot, vol, rate });
        }
    }
    if out.is_empty() {
        return Err("no day with SPY, ^VIX and ^IRX in the period".into());
    }
    Ok((out, stale))
}

/// The bar requests: for each expiry month, the symbols of the two legs of each permitted entry day, and the dates.
pub fn bar_requests(p: &Policy, days: &[MarketDay]) -> Vec<(Vec<String>, Date, Date)> {
    let last = days.last().map_or(0, |d| d.date);
    let mut months: BTreeMap<(i32, u32), (BTreeSet<String>, Date, Date)> = BTreeMap::new();
    for d in days.iter().filter(|d| entry_day_permitted(d.date)) {
        let s = spread_for(p, d.date, d.spot);
        let (y, m, _) = civil_from_days(s.expiry);
        let e = months.entry((y, m)).or_insert_with(|| (BTreeSet::new(), d.date, s.expiry.min(last)));
        for k in [s.short, s.long] {
            e.0.insert(occ_symbol("SPY", s.expiry, false, k));
        }
        e.1 = e.1.min(d.date);
        e.2 = e.2.max(s.expiry.min(last));
    }
    let mut out = Vec::new();
    for (symbols, from, to) in months.into_values() {
        let symbols: Vec<String> = symbols.into_iter().collect();
        for chunk in symbols.chunks(crate::market::alpaca::SYMBOLS_PER_REQUEST) {
            out.push((chunk.to_vec(), from, to));
        }
    }
    out
}

const BAR_FILE: &str = "insurer_SPY_bars.csv";

fn load_bars(p: &Policy, cache: &Path) -> Result<BarPrices, String> {
    let file = cache.join(BAR_FILE);
    let rows = read_bars(&file);
    if rows.is_empty() {
        return Err(format!("{}: no bars (run `fa trade insurer --fetch` first)", file.display()));
    }
    Ok(BarPrices { bars: rows.into_iter().map(|r| ((r.symbol, r.date), (r.close, r.volume))).collect(), min_volume: p.min_bar_volume })
}

fn fetch(repo: &Path, p: &Policy, days: &[MarketDay], cache: &Path) -> Result<String, String> {
    fetch_bars(repo, "fa trade insurer --fetch", bar_requests(p, days), cache, BAR_FILE, None)
}

/// Read the daily bars of the requests into `file` of the cache. `only`: keep the bars of these (symbol, day) pairs.
pub fn fetch_bars(repo: &Path, name: &str, requests: Vec<(Vec<String>, Date, Date)>, cache: &Path, file: &str, only: Option<&[(String, Date)]>) -> Result<String, String> {
    guard_not_store(cache)?;
    crate::cache_only::refuse_fetch(name)?;
    let id = read_key(repo, "APCA_API_KEY_ID").ok_or("no APCA_API_KEY_ID: --fetch needs the Alpaca key")?;
    let only: Option<BTreeSet<(String, String)>> = only.map(|v| v.iter().map(|(s, d)| (s.clone(), iso(*d))).collect());
    let secret = read_key(repo, "APCA_API_SECRET_KEY").unwrap_or_else(|| "set-by-proxy".into());
    let client = Client::live(Keys { id, secret });
    let done_file = cache.join(file.replace("bars.csv", "requests.csv"));
    let done: BTreeSet<String> = std::fs::read_to_string(&done_file).unwrap_or_default().lines().map(String::from).collect();
    let mut rows = 0;
    for (symbols, from, to) in requests {
        let key = format!("{},{},{},{}", iso(from), iso(to), symbols.len(), symbols.join(" "));
        if done.contains(&key) {
            continue;
        }
        let bars = client.option_bars(&symbols, &iso(from), &iso(to)).map_err(|e| e.to_string())?;
        let mut lines = Vec::new();
        for (s, b) in bars.iter().flat_map(|(s, v)| v.iter().map(move |b| (s, b))) {
            let date = crate::market::alpaca::ny_day(b.utc).0;
            if only.as_ref().is_none_or(|o| o.contains(&(s.clone(), date.clone()))) {
                lines.push(format!("{s},{date},{},{}", b.c, b.v));
            }
        }
        rows += lines.len();
        append(&cache.join(file), "symbol,date,close,volume", &lines)?;
        append(&done_file, "from,to,count,symbols", &[key])?;
    }
    Ok(format!("fa: insurer fetch: {} requests, {rows} bar rows; cache {}", client.requests(), cache.display()))
}

#[derive(Debug, Default, PartialEq)]
struct Args {
    bars: bool,
    plan: bool,
    fetch: bool,
    data: Option<PathBuf>,
    cache: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--bars" => a.bars = true,
            "--plan" => a.plan = true,
            "--fetch" => a.fetch = true,
            "--data" => a.data = Some(PathBuf::from(it.next().ok_or("--data needs a directory")?)),
            "--cache" => a.cache = Some(PathBuf::from(it.next().ok_or("--cache needs a directory")?)),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(a)
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, String> {
    if args.first().is_none_or(|a| a != "blind") && args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    if args.first().is_some_and(|a| a == "blind") {
        return super::insurer_blind::command(repo, &args[1..]);
    }
    let a = parse_args(args)?;
    let file = repo.join(HYPOTHESIS);
    // --plan and --fetch read closes and option bars and print counts only. A result needs the committed file.
    let (text, proof) = if a.plan || a.fetch {
        (std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?, None)
    } else {
        let proof = prove_committed(repo, &file)?;
        (proof.text.clone(), Some(proof))
    };
    let p = Policy::from_hypothesis(&text)?;
    let entry = check_entry(&text, p.measurement_only)?;
    let store = a.data.clone().map_or_else(|| Store::from_env(repo), Store::new);
    let day = |s: &str| parse_iso(s).unwrap_or_else(|| days_from_civil(1970, 1, 1));
    let cache = bar_cache(repo, a.cache.as_deref());
    if a.plan || a.fetch {
        let (days, _) = load_days(&store, day(&p.bars_start), day(&p.end))?;
        if a.fetch {
            println!("{}", fetch(repo, &p, &days, &cache)?);
        } else {
            let r = bar_requests(&p, &days);
            let symbols: usize = r.iter().map(|x| x.0.len()).sum();
            println!("fa: insurer plan: {} sessions from {} to {}, {symbols} option symbols, {} requests (more only for a second page)", days.len(), iso(days[0].date), iso(days[days.len() - 1].date), r.len());
        }
        return Ok(0);
    }
    let proof = proof.ok_or("no proof of the hypothesis file")?;
    let crashes = parse_crashes(&std::fs::read_to_string(repo.join(CATASTROPHES)).map_err(|e| format!("{CATASTROPHES}: {e}"))?);
    let (days, stale) = load_days(&store, day(&p.start), day(&p.end))?;
    if days.last().map(|d| iso(d.date)) != Some(p.end.clone()) {
        return Err(format!("the daily files end before {}: the period of the hypothesis file is not complete", p.end));
    }
    let (commit, dirty) = code_state(repo);
    let (store_commit, _) = store_state(store.dir().parent().unwrap_or(store.dir()));
    println!("hypothesis {} (commit {}, {}, sha256 {})", proof.path, proof.commit, proof.commit_time, proof.sha256);
    println!("code commit {}{}; data store commit {}", commit.unwrap_or_default(), if dirty { " (with changes that are not committed)" } else { "" }, store_commit.unwrap_or_else(|| "not known".into()));
    println!("days with an earlier volatility index close: {stale}; no crash row for 1987 (before the SPY data)");
    if p.measurement_only {
        println!("MEASUREMENT, NO VERDICT on the edge: registered power {:.2} (row A1 asks {POWER_MIN} for a verdict). The power of each part:\n{}", entry.power_value, entry.power.trim());
    } else if entry.power_value < POWER_OK {
        println!("WARNING: low power {:.2} (below {POWER_OK}): the verdict must say \"low power\"", entry.power_value);
    }

    let model = ModelPrices { shift: 0.0 };
    let full = summarize(&p, &simulate(&p, &days, &model, Some(p.model_level)), &days, &crashes, MODEL_LABEL);
    print!("{}", render(&full, p.measurement_only));
    let low = simulate(&p, &days, &ModelPrices { shift: -p.model_error_vol }, Some(p.model_level));
    let low = summarize(&p, &low, &days, &crashes, "model, low side of the error band");
    println!("\n[{}] spreads {}; total {:.0} USD; month mean {:.2}, t {:.2}", labelled(low.price_label, p.measurement_only), low.total.spreads, low.marked_total, low.month_mean, low.month_t);
    if !p.measurement_only {
        let (pass, lines) = verdict(&p, full.month_mean, full.month_t, low.marked_total);
        println!("\n=== verdict of the registered rule (model prices) ===");
        lines.iter().for_each(|l| println!("{l}"));
        println!("{}", if pass { "PASS" } else { "FAIL (not shown)" });
    }
    if !a.bars {
        return Ok(0);
    }
    let bars = load_bars(&p, &cache)?;
    let recent: Vec<MarketDay> = days.iter().filter(|d| d.date >= day(&p.bars_start)).copied().collect();
    let bar_run = simulate(&p, &recent, &bars, None);
    let mut bar = summarize(&p, &bar_run, &recent, &crashes, BAR_LABEL);
    let g = gap(&p, &bar_run, &recent, &bars);
    bar.model_gap = Some(g.spread_usd.clone());
    print!("{}", render(&bar, p.measurement_only));
    // The model over the same period at real strikes (its entry days can differ: a day with no bar is no entry).
    print!("{}", render(&summarize(&p, &simulate(&p, &recent, &model, None), &recent, &crashes, "model, real strikes, the bar period"), p.measurement_only));
    print!("{}", render_gap(&g, p.measurement_only));
    Ok(0)
}

#[cfg(test)]
#[path = "insurer_tests.rs"]
mod tests;
