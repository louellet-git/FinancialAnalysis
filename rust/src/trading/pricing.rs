//! Option pricing. The pricer is a MODEL, not market quotes (same as the Python pricer).
//!
//! - ATM vol from the vol index (VIX for SPY, VXN for QQQ), VIX1D for one trading day or
//!   less, linear in time between them out to 30 trading days.
//! - Skew: IV multiplier quadratic in the standardized log-moneyness (puts richer).
//! - Spread: half-spread = clip(0.5% of mid, $0.01, $0.05) for each leg. Long legs pay the
//!   ask, short legs receive the bid. The engine charges the commission.
//! - Time to expiry is a variance clock (`year_fraction`): overnight decay and a U-shaped
//!   intraday variance profile, so one close-to-close day is 1/252 of a year.
//! - European Black-Scholes, settled at intrinsic on expiry.
//!
//! Every floating-point operation keeps the order of the Python code, so the results are
//! the same to the last digits (`erf` comes from the `libm` crate; Python uses the C library).

use super::calendar::{session_count, Date};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const SESSION_MINUTES: f64 = 390.0;
pub const TRADING_DAYS: f64 = 252.0;
const MINUTES_PER_YEAR: f64 = 252.0 * 390.0; // floor for a tiny T only
const OVERNIGHT_WEIGHT: f64 = 0.25;
const OPEN_W: f64 = 2.0;
const CLOSE_W: f64 = 1.5;
const EDGE: f64 = 30.0;
const VARIANCE_UNITS_PER_YEAR: f64 = 252.0 * 390.0 * (1.0 + OVERNIGHT_WEIGHT);

/// Minute of the day of the session close (16:00).
pub const CLOSE_MINUTE: i32 = 16 * 60;

pub fn norm_cdf(x: f64) -> f64 {
    0.5 * (1.0 + libm::erf(x / std::f64::consts::SQRT_2))
}

pub fn intrinsic(call: bool, spot: f64, strike: f64) -> f64 {
    if call {
        (spot - strike).max(0.0)
    } else {
        (strike - spot).max(0.0)
    }
}

/// Black-Scholes-Merton with a continuous dividend yield `div` (A-159). `div` 0 is plain Black-Scholes.
pub fn bs_price(call: bool, spot: f64, strike: f64, t: f64, rate: f64, div: f64, vol: f64) -> f64 {
    if t <= 0.0 || vol <= 0.0 {
        return intrinsic(call, spot, strike);
    }
    let sq = vol * t.sqrt();
    let d1 = ((spot / strike).ln() + (rate - div + 0.5 * vol * vol) * t) / sq;
    let d2 = d1 - sq;
    let disc = (-rate * t).exp();
    let fwd = spot * (-div * t).exp();
    if call {
        fwd * norm_cdf(d1) - strike * disc * norm_cdf(d2)
    } else {
        strike * disc * norm_cdf(-d2) - fwd * norm_cdf(-d1)
    }
}

pub fn bs_delta(call: bool, spot: f64, strike: f64, t: f64, rate: f64, div: f64, vol: f64) -> f64 {
    if t <= 0.0 || vol <= 0.0 {
        let itm = if call { spot > strike } else { spot < strike };
        return if itm {
            if call { 1.0 } else { -1.0 }
        } else {
            0.0
        };
    }
    let d1 = ((spot / strike).ln() + (rate - div + 0.5 * vol * vol) * t) / (vol * t.sqrt());
    let eq = (-div * t).exp();
    if call {
        eq * norm_cdf(d1)
    } else {
        eq * (norm_cdf(d1) - 1.0)
    }
}

/// Variance units from the open to `x` minutes into the session.
fn cum_weight(x: f64) -> f64 {
    let mid_w = (SESSION_MINUTES - EDGE * (OPEN_W + CLOSE_W)) / (SESSION_MINUTES - 2.0 * EDGE);
    let x = x.max(0.0).min(SESSION_MINUTES);
    let late = SESSION_MINUTES - EDGE;
    OPEN_W * x.min(EDGE) + mid_w * (x - EDGE).max(0.0).min(late - EDGE) + CLOSE_W * (x - late).max(0.0)
}

/// Variance-time years from `now` (date and minute of the day) to the 16:00 close on
/// `expiry`. It counts the U-shaped rest of today's session, one overnight for each session
/// boundary, and full later sessions. A full close-to-close day is exactly 1/252.
pub fn year_fraction(today: Date, minute: i32, expiry: Date) -> f64 {
    if expiry < today {
        return 0.0;
    }
    let mins_left = ((CLOSE_MINUTE - minute) as f64).max(0.0).min(SESSION_MINUTES);
    let mut units = SESSION_MINUTES - cum_weight(SESSION_MINUTES - mins_left);
    if expiry > today {
        let sessions_after = session_count(today + 1, expiry + 1);
        units += (sessions_after as f64) * SESSION_MINUTES * (1.0 + OVERNIGHT_WEIGHT);
    }
    units / VARIANCE_UNITS_PER_YEAR
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolSnapshot {
    /// 30-day ATM IV (decimal).
    pub atm: f64,
    /// About 1-day ATM IV (decimal).
    pub short: f64,
    pub rate: f64,
    /// Continuous dividend yield of the underlying (A-159): `dividend_yield(symbol)`.
    pub div: f64,
    /// Multiplier of the ATM volatility, `atm_scale(symbol)` (B2). `atm` and `short` stay the index values, so a bot
    /// that reads the index level for a rule (`Ctx::vol`) sees the index.
    pub scale: f64,
}

impl VolSnapshot {
    /// The snapshot of an underlying from its index values (decimal), with the ATM scale (B2) and the dividend
    /// yield (B1) of the symbol.
    pub fn for_symbol(symbol: &str, atm: f64, short: f64, rate: f64) -> VolSnapshot {
        VolSnapshot { atm, short, rate, div: dividend_yield(symbol), scale: atm_scale(symbol) }
    }
}

/// Continuous dividend yield of an underlying, a constant (A-159). Trailing 12 months of cash
/// dividends (Alpaca corporate actions, ex dates 2025-12-19 to 2026-09-18) over the close of
/// 2026-11-18: SPY 7.582717 / 730.20 = 1.04%; QQQ 3.09182 / 659.51 = 0.47%. Other symbols: 0.
pub fn dividend_yield(symbol: &str) -> f64 {
    match symbol {
        "SPY" => 0.0104,
        "QQQ" => 0.0047,
        _ => 0.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quote {
    pub bid: f64,
    pub ask: f64,
    pub mid: f64,
    pub iv: f64,
    pub delta: f64,
}

// Research knobs of the model price (stage 1b of the alpha-1 ticket). The defaults (1, 1, false) keep
// every old result. They are process-wide: set them once, before the run, with `set_price_knobs`.
static SPREAD_MULT: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0
static SKEW_MULT: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0
static MID_FILL: AtomicBool = AtomicBool::new(false);
static ATM_MULT: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0

/// The ATM volatility of the pricer is this multiple of the volatility index of the underlying (B2, A-140). The
/// first version used the index as it is (1.00) and added the skew on top. Against the Alpaca bar closes
/// (`fa trade pricecheck`, 2024-02 to 2026-11) the model vol was 0.6 to 0.9 vol points too high for SPY and 0.5
/// too low for QQQ at 1.00; the means are +0.08 vol points (SPY at 0.95) and -0.12 (QQQ at 1.03), all options (A-140). The skew stays: without it
/// the puts at K/S 0.90 to 0.95 were 9 vol points too cheap. The scale is a fit on 2024 to 2026 and is used for
/// all years of the backtest: that is an extrapolation (A-140).
pub fn atm_scale(symbol: &str) -> f64 {
    match symbol {
        "SPY" => 0.95,
        "QQQ" => 1.03,
        _ => 1.0,
    }
}

/// Research knob: a further multiplier of the ATM volatility, on top of `atm_scale` (default 1).
/// Process-wide, like the other knobs.
pub fn set_atm_mult(mult: f64) {
    ATM_MULT.store(mult.to_bits(), Ordering::Relaxed);
}

/// The knob in force.
pub fn atm_mult() -> f64 {
    f64::from_bits(ATM_MULT.load(Ordering::Relaxed))
}

/// Set the multiplier of the half-spread, the multiplier of the skew slope and curve, and the
/// mid fill (bid and ask equal to the mid: a better price than the default, a reference only).
pub fn set_price_knobs(spread_mult: f64, skew_mult: f64, mid_fill: bool) {
    SPREAD_MULT.store(spread_mult.to_bits(), Ordering::Relaxed);
    SKEW_MULT.store(skew_mult.to_bits(), Ordering::Relaxed);
    MID_FILL.store(mid_fill, Ordering::Relaxed);
}

/// The model pricer with its default parameters.
pub struct SyntheticPricer;

const SKEW_SLOPE: f64 = -0.12; // IV change for each unit of standardized moneyness (puts richer)
const SKEW_CURVE: f64 = 0.03; // smile curvature
const MULT_FLOOR: f64 = 0.6;
const MULT_CAP: f64 = 2.5;
const SPREAD_REL: f64 = 0.005;
const SPREAD_MIN: f64 = 0.01;
const SPREAD_MAX: f64 = 0.05;

impl SyntheticPricer {
    pub fn atm_vol(t: f64, vol: &VolSnapshot) -> f64 {
        let t1 = 1.0 / TRADING_DAYS;
        let t30 = 30.0 / TRADING_DAYS;
        if t <= t1 {
            return vol.short;
        }
        if t >= t30 {
            return vol.atm;
        }
        let w = (t - t1) / (t30 - t1);
        (1.0 - w) * vol.short + w * vol.atm
    }

    pub fn implied_vol(spot: f64, strike: f64, t: f64, vol: &VolSnapshot) -> f64 {
        let atm = (Self::atm_vol(t, vol) * vol.scale * atm_mult()).max(0.01);
        let tt = t.max(1.0 / MINUTES_PER_YEAR);
        let z = (strike / spot).ln() / (atm * tt.sqrt());
        let z = z.max(-6.0).min(6.0);
        let k = f64::from_bits(SKEW_MULT.load(Ordering::Relaxed));
        let mult = 1.0 + SKEW_SLOPE * k * z + SKEW_CURVE * k * z * z;
        atm * mult.max(MULT_FLOOR).min(MULT_CAP)
    }

    /// Quote of one option at `now` (date, minute of the day).
    pub fn quote(call: bool, strike: f64, expiry: Date, today: Date, minute: i32, spot: f64, vol: &VolSnapshot) -> Quote {
        let t = year_fraction(today, minute, expiry);
        if t <= 0.0 {
            let px = intrinsic(call, spot, strike);
            return Quote { bid: px, ask: px, mid: px, iv: 0.0, delta: bs_delta(call, spot, strike, 0.0, 0.0, 0.0, 0.0) };
        }
        let iv = Self::implied_vol(spot, strike, t, vol);
        let mid = bs_price(call, spot, strike, t, vol.rate, vol.div, iv);
        let m = f64::from_bits(SPREAD_MULT.load(Ordering::Relaxed));
        let half = if MID_FILL.load(Ordering::Relaxed) { 0.0 } else { (SPREAD_REL * m * mid).max(SPREAD_MIN * m).min(SPREAD_MAX * m) };
        let bid = (mid - half).max(0.0);
        Quote { bid, ask: mid + half, mid, iv, delta: bs_delta(call, spot, strike, t, vol.rate, vol.div, iv) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::calendar::days_from_civil;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    #[test]
    fn normal_cdf_hand_values() {
        close(norm_cdf(0.0), 0.5, 1e-15);
        close(norm_cdf(1.0), 0.841_344_746_068_542_9, 1e-12);
        close(norm_cdf(-1.96), 0.024_997_895_148_220_435, 1e-12);
    }

    #[test]
    fn black_scholes_hand_values() {
        // S=100 K=100 T=1 r=5% vol=20%: call 10.4506, put 5.5735 (textbook values).
        close(bs_price(true, 100.0, 100.0, 1.0, 0.05, 0.0, 0.2), 10.450_583_572_185_565, 1e-9);
        close(bs_price(false, 100.0, 100.0, 1.0, 0.05, 0.0, 0.2), 5.573_526_022_256_971, 1e-9);
        // Put-call parity: C - P = S - K exp(-rT).
        let c = bs_price(true, 123.0, 117.0, 0.3, 0.04, 0.0, 0.27);
        let p = bs_price(false, 123.0, 117.0, 0.3, 0.04, 0.0, 0.27);
        close(c - p, 123.0 - 117.0 * (-0.04f64 * 0.3).exp(), 1e-9);
        // Expired option: intrinsic value; delta is 0 or 1.
        close(bs_price(true, 105.0, 100.0, 0.0, 0.05, 0.0, 0.2), 5.0, 0.0);
        close(bs_delta(false, 95.0, 100.0, 0.0, 0.0, 0.0, 0.0), -1.0, 0.0);
        close(bs_delta(true, 95.0, 100.0, 0.0, 0.0, 0.0, 0.0), 0.0, 0.0);
        close(bs_delta(true, 100.0, 100.0, 1.0, 0.05, 0.0, 0.2), 0.636_830_651_175_619_4, 1e-9);
    }

    #[test]
    fn the_atm_scale_is_applied_by_symbol_and_the_skew_stays() {
        assert_eq!(atm_mult(), 1.0);
        assert_eq!((atm_scale("SPY"), atm_scale("QQQ"), atm_scale("IWM")), (0.95, 1.03, 1.0));
        // SPY: an index of 20 gives an ATM vol of 19 at one year (the skew multiplier is 1 at the money).
        let vol = VolSnapshot::for_symbol("SPY", 0.20, 0.16, 0.0);
        assert_eq!((vol.atm, vol.short, vol.scale), (0.20, 0.16, 0.95)); // the index values stay
        close(SyntheticPricer::implied_vol(100.0, 100.0, 1.0 / 252.0, &vol), 0.152, 1e-12);
        assert_eq!(vol.div, 0.0104);
        let iv = SyntheticPricer::implied_vol(100.0, 100.0, 1.0, &vol);
        close(iv, 0.19, 1e-12);
        close(SyntheticPricer::implied_vol(100.0, 100.0, 1.0, &VolSnapshot::for_symbol("QQQ", 0.20, 0.20, 0.04)), 0.206, 1e-12);
        // A put 10% out of the money is richer than the ATM vol: the skew stays.
        assert!(SyntheticPricer::implied_vol(100.0, 90.0, 0.25, &vol) > 0.19);
    }

    #[test]
    fn dividend_yield_fixed_answers() {
        // S=K=100, T=1, r=5%, q=2%, vol 20% (closed form, checked with an independent calculation).
        close(bs_price(true, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2), 9.227_005_508_154_036, 1e-9);
        close(bs_price(false, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2), 6.330_080_627_549_918, 1e-9);
        close(bs_delta(true, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2), 0.586_851_146_134_764, 1e-9);
        close(bs_delta(false, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2), -0.393_347_527_171_991_9, 1e-9);
        // Parity with a yield: C - P = S exp(-qT) - K exp(-rT).
        let c = bs_price(true, 123.0, 117.0, 0.3, 0.04, 0.015, 0.27);
        let p = bs_price(false, 123.0, 117.0, 0.3, 0.04, 0.015, 0.27);
        close(c - p, 123.0 * (-0.015f64 * 0.3).exp() - 117.0 * (-0.04f64 * 0.3).exp(), 1e-9);
        // A yield lowers a call and raises a put; the same call delta and put delta differ by exp(-qT).
        assert!(bs_price(true, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2) < bs_price(true, 100.0, 100.0, 1.0, 0.05, 0.0, 0.2));
        assert!(bs_price(false, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2) > bs_price(false, 100.0, 100.0, 1.0, 0.05, 0.0, 0.2));
        close(bs_delta(true, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2) - bs_delta(false, 100.0, 100.0, 1.0, 0.05, 0.02, 0.2), (-0.02f64).exp(), 1e-12);
        // Deep in the money call, long time: value tends to S exp(-qT) - K exp(-rT).
        close(bs_price(true, 1000.0, 1.0, 1.0, 0.05, 0.02, 0.2), 1000.0 * (-0.02f64).exp() - (-0.05f64).exp(), 1e-6);
        assert_eq!(dividend_yield("SPY"), 0.0104);
        assert_eq!(dividend_yield("QQQ"), 0.0047);
    }

    #[test]
    fn variance_clock() {
        let mon = days_from_civil(2026, 11, 16);
        let tue = mon + 1;
        let fri = mon + 4;
        let next_mon = mon + 7;
        let day = 1.0 / 252.0;
        // One full close-to-close day is 1/252.
        close(year_fraction(mon, CLOSE_MINUTE, tue), day, 1e-12);
        // Friday close to Monday close is also one day (the weekend counts as one overnight).
        close(year_fraction(fri, CLOSE_MINUTE, next_mon), day, 1e-12);
        // From the open of the expiry day: the whole session without the overnight.
        close(year_fraction(mon, 9 * 60 + 30, mon), 1.0 / 252.0 / 1.25, 1e-12);
        // Expired: zero. At the close of the expiry day nothing is left.
        assert_eq!(year_fraction(tue, 600, mon), 0.0);
        assert!(year_fraction(mon, CLOSE_MINUTE, mon) <= 0.0);
        // The first half hour carries more variance than a midday half hour.
        let first = year_fraction(mon, 9 * 60 + 30, mon) - year_fraction(mon, 10 * 60, mon);
        let mid = year_fraction(mon, 12 * 60, mon) - year_fraction(mon, 12 * 60 + 30, mon);
        assert!(first > mid);
    }

    #[test]
    fn skew_and_spread_rules() {
        let vol = VolSnapshot { atm: 0.20, short: 0.16, rate: 0.04, div: 0.0, scale: 1.0 };
        let today = days_from_civil(2026, 11, 16);
        let exp = today + 7;
        let put = SyntheticPricer::quote(false, 95.0, exp, today, CLOSE_MINUTE, 100.0, &vol);
        let call = SyntheticPricer::quote(true, 105.0, exp, today, CLOSE_MINUTE, 100.0, &vol);
        assert!(put.iv > call.iv, "puts are richer than calls");
        for q in [put, call] {
            assert!(q.bid <= q.mid && q.mid <= q.ask);
            let half = q.ask - q.mid;
            assert!((0.01 - 1e-12..=0.05 + 1e-12).contains(&half));
        }
        // ATM vol: the short vol at one day or less, the 30-day vol at 30 days or more.
        close(SyntheticPricer::atm_vol(1.0 / 252.0, &vol), 0.16, 0.0);
        close(SyntheticPricer::atm_vol(30.0 / 252.0, &vol), 0.20, 0.0);
        close(SyntheticPricer::atm_vol(15.5 / 252.0, &vol), 0.18, 1e-12);
        // Expired quote: intrinsic value with no spread.
        let q = SyntheticPricer::quote(true, 90.0, today, today, CLOSE_MINUTE, 100.0, &vol);
        assert_eq!((q.bid, q.ask, q.mid), (10.0, 10.0, 10.0));
    }
}
