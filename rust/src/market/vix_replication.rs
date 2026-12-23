//! VIX-REPLICATION: the VIX from one stored SPX chain, with the public Cboe method (Volatility Index Mathematics Methodology).
//!
//! Pure functions, no I/O. The value is a model computation from indicative quotes; it is not a market price.
//! Differences from Cboe: Alpaca indicative quotes of one file (no quote time per contract), the rate of the runner (par
//! curve, linear in time, not the Cboe spline), and the time of the file as "now". There is no tolerance: the result is a
//! measurement.

use super::option_history::occ_root;
use super::options::OptionChainSnapshot;
use crate::trading::calendar::{ny_offset, parse_iso, weekday};
use std::collections::BTreeMap;

pub const ID: &str = "VIX-REPLICATION";
const DAY_MIN: f64 = 1440.0;
const N30: f64 = 30.0 * DAY_MIN;
const N365: f64 = 365.0 * DAY_MIN;

/// (bid, ask) of the call and of the put of one strike.
#[derive(Debug, Clone, Copy, Default)]
pub struct Strike {
    pub k: f64,
    pub call: Option<(f64, f64)>,
    pub put: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub variance: f64,
    pub forward: f64,
    pub k0: f64,
    /// Options in the strip (K0 counts once).
    pub used: usize,
    /// Out-of-the-money options left out for a zero bid (before the stop).
    pub zero_bid: usize,
    /// Out-of-the-money options left out after two zero bids in a row.
    pub after_stop: usize,
}

fn mid(q: Option<(f64, f64)>) -> Option<f64> {
    q.filter(|(b, a)| *b > 0.0 && a >= b).map(|(b, a)| 0.5 * (b + a))
}

/// The variance of one expiry. `strikes` sorted by strike; `t` in years; `r` the rate of the term.
pub fn term_variance(strikes: &[Strike], t: f64, r: f64) -> Option<Term> {
    let grow = (r * t).exp();
    let (k_atm, diff) = strikes.iter().filter_map(|s| Some((s.k, mid(s.call)? - mid(s.put)?))).min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let forward = k_atm + grow * diff;
    let at = strikes.iter().rposition(|s| s.k <= forward)?;
    let k0 = strikes[at].k;
    let centre = 0.5 * (mid(strikes[at].call)? + mid(strikes[at].put)?);
    let (mut zero_bid, mut after_stop) = (0, 0);
    let mut strip = vec![(k0, centre)];
    let mut wing = |side: &mut dyn Iterator<Item = Option<(f64, f64)>>, ks: &mut dyn Iterator<Item = f64>| {
        let mut zeros = 0;
        for (q, k) in side.zip(ks) {
            if zeros >= 2 {
                after_stop += 1;
            } else if let Some(m) = mid(q) {
                zeros = 0;
                strip.push((k, m));
            } else {
                zeros += 1;
                zero_bid += 1;
            }
        }
    };
    wing(&mut strikes[..at].iter().rev().map(|s| s.put), &mut strikes[..at].iter().rev().map(|s| s.k));
    wing(&mut strikes[at + 1..].iter().map(|s| s.call), &mut strikes[at + 1..].iter().map(|s| s.k));
    strip.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = strip.len();
    if n < 3 {
        return None;
    }
    let sum: f64 = (0..n)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let dk = (strip[hi].0 - strip[lo].0) / (hi - lo) as f64;
            dk / (strip[i].0 * strip[i].0) * grow * strip[i].1
        })
        .sum();
    let variance = 2.0 / t * sum - (forward / k0 - 1.0).powi(2) / t;
    Some(Term { variance, forward, k0, used: n, zero_bid, after_stop })
}

/// The 30-day value in VIX points from two terms `(minutes to the expiry, variance)`.
pub fn interpolate(near: (f64, f64), next: (f64, f64)) -> f64 {
    let ((n1, v1), (n2, v2)) = (near, next);
    let w1 = (n2 - N30) / (n2 - n1);
    let total = n1 / N365 * v1 * w1 + n2 / N365 * v2 * (1.0 - w1);
    100.0 * (total * N365 / N30).sqrt()
}

#[derive(Debug, Clone)]
pub struct Replication {
    pub value: f64,
    /// (root, expiry, term) of the near and of the next expiry.
    pub near: (String, String, Term),
    pub next: (String, String, Term),
}

impl Replication {
    pub fn text(&self) -> String {
        let one = |x: &(String, String, Term)| format!("{} {} (strip {}, zero bid {}, after two zero bids {})", x.0, x.1, x.2.used, x.2.zero_bid, x.2.after_stop);
        format!("{:.2} from {} and {}", self.value, one(&self.near), one(&self.next))
    }
}

/// The replication on one SPX chain. `Err` is the reason why the relation is not tested.
/// Expiries: Friday (Thursday when the file has no Friday of that week), more than 23 and less than 37 days; SPX (settles
/// 09:30 New York) goes before SPXW (16:00) on the same date.
pub fn replicate(snap: &OptionChainSnapshot, rate: &mut dyn FnMut(&str, f64) -> Result<f64, String>) -> Result<Replication, String> {
    let stamp = snap.snapshot_time.as_deref().ok_or("the file has no quote time")?;
    let day = parse_iso(&snap.snapshot_date).ok_or("bad snapshot date")?;
    let num = |a: usize, b: usize| stamp.get(a..b).and_then(|x| x.parse::<i64>().ok()).ok_or_else(|| format!("bad quote time {stamp}"));
    let now = day as i64 * 86_400 + num(11, 13)? * 3600 + num(14, 16)? * 60;
    let mut chains: BTreeMap<(String, String), BTreeMap<u64, Strike>> = BTreeMap::new();
    for q in &snap.quotes {
        let root = occ_root(&q.contract_symbol);
        if (root != "SPX" && root != "SPXW") || (q.option_type != "call" && q.option_type != "put") {
            continue;
        }
        let s = chains.entry((q.expiry.clone(), root)).or_default().entry(q.strike.to_bits()).or_insert(Strike { k: q.strike, ..Default::default() });
        let pair = q.ask.map(|a| (q.bid.unwrap_or(0.0), a));
        if q.option_type == "call" {
            s.call = pair;
        } else {
            s.put = pair;
        }
    }
    let minutes = |expiry: &str, root: &str| -> Option<f64> {
        let e = parse_iso(expiry)? as i64;
        let local = e * 86_400 + if root == "SPX" { 9 * 3600 + 1800 } else { 16 * 3600 };
        let utc = local - ny_offset(local + 5 * 3600);
        Some((utc - now) as f64 / 60.0)
    };
    let dates: Vec<i64> = chains.keys().filter_map(|(e, _)| parse_iso(e).map(|d| d as i64)).collect();
    let weekly = |expiry: &str| {
        parse_iso(expiry).is_some_and(|d| match weekday(d) {
            4 => true,
            3 => !dates.contains(&(d as i64 + 1)),
            _ => false,
        })
    };
    // one chain for each date: "SPX" sorts before "SPXW", so the first one of a date is kept
    let mut by_date: BTreeMap<&str, (&str, f64)> = BTreeMap::new();
    for (expiry, root) in chains.keys() {
        if let Some(m) = minutes(expiry, root).filter(|m| *m > 23.0 * DAY_MIN && *m < 37.0 * DAY_MIN && weekly(expiry)) {
            by_date.entry(expiry).or_insert((root, m));
        }
    }
    let near = by_date.iter().filter(|x| x.1 .1 <= N30).max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).ok_or("no weekly expiry between 23 and 30 days")?;
    let next = by_date.iter().filter(|x| x.1 .1 > N30).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).ok_or("no weekly expiry between 30 and 37 days")?;
    let mut term = |expiry: &str, root: &str, m: f64| -> Result<(String, String, Term), String> {
        let mut strikes: Vec<Strike> = chains[&(expiry.to_string(), root.to_string())].values().copied().collect();
        strikes.sort_by(|a, b| a.k.total_cmp(&b.k));
        let t = m / N365;
        let r = rate(&snap.snapshot_date, t)?;
        let x = term_variance(&strikes, t, r).ok_or_else(|| format!("{root} {expiry}: no forward or less than 3 options"))?;
        Ok((root.to_string(), expiry.to_string(), x))
    };
    let a = term(near.0, near.1 .0, near.1 .1)?;
    let b = term(next.0, next.1 .0, next.1 .1)?;
    let value = interpolate((near.1 .1, a.2.variance), (next.1 .1, b.2.variance));
    if !value.is_finite() {
        return Err("the variance is below 0".into());
    }
    Ok(Replication { value, near: a, next: b })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::options::OptionQuote;

    fn s(k: f64, call: f64, put: f64) -> Strike {
        let q = |m: f64| (m > 0.0).then_some((m, m)).or(Some((0.0, 0.1)));
        Strike { k, call: q(call), put: q(put) }
    }

    /// By hand, r = 0, T = 0.25. C - P is least at 100 (+1): F = 101, K0 = 100. Strip: put 90 (1), K0 (4.5), call 110 (1), dK = 10.
    /// 8 x 10 x (1/8100 + 4.5/10000 + 1/12100) - 4 x 0.01^2 = 0.0520881134...
    #[test]
    fn term_variance_fixed_answer() {
        let v = term_variance(&[s(90.0, 11.0, 1.0), s(100.0, 5.0, 4.0), s(110.0, 1.0, 11.0)], 0.25, 0.0).unwrap();
        let want = 8.0 * 10.0 * (1.0 / 8100.0 + 4.5 / 10000.0 + 1.0 / 12100.0) - 0.0004;
        assert!((v.variance - want).abs() < 1e-12, "{}", v.variance);
        assert!((want - 0.052_088_113_47).abs() < 1e-10);
        assert_eq!((v.forward, v.k0, v.used), (101.0, 100.0, 3));
    }

    #[test]
    fn two_zero_bids_stop_the_wing() {
        let base = [s(90.0, 11.0, 1.0), s(100.0, 5.0, 4.0), s(110.0, 1.0, 11.0)];
        let mut more = vec![s(60.0, 41.0, 0.5), s(70.0, 31.0, 0.0), s(80.0, 21.0, 0.0)];
        more.extend(base);
        let v = term_variance(&more, 0.25, 0.0).unwrap();
        assert_eq!((v.variance, v.zero_bid, v.after_stop), (term_variance(&base, 0.25, 0.0).unwrap().variance, 2, 1));
    }

    /// 25 and 32 days, variances 0.04 and 0.0625: weights 2/7 and 5/7; (25 x 0.04 x 2/7 + 32 x 0.0625 x 5/7) / 30 = 0.4/7.
    #[test]
    fn interpolation_fixed_answer() {
        let v = interpolate((25.0 * DAY_MIN, 0.04), (32.0 * DAY_MIN, 0.0625));
        assert!((v - 100.0 * (0.4_f64 / 7.0).sqrt()).abs() < 1e-9, "{v}");
    }

    fn chain(expiries: &[(&str, &str)], time: Option<&str>) -> OptionChainSnapshot {
        let mut quotes = Vec::new();
        for (root, expiry) in expiries {
            for (k, c, p) in [(90.0, 11.0, 1.0), (100.0, 5.0, 4.0), (110.0, 1.0, 11.0)] {
                for (call, m) in [(true, c), (false, p)] {
                    let sym = format!("{root}{}{}{:08}", &expiry.replace('-', "")[2..], if call { 'C' } else { 'P' }, (k * 1000.0) as i64);
                    quotes.push(OptionQuote { contract_symbol: sym, option_type: if call { "call" } else { "put" }.into(), expiry: expiry.to_string(), strike: k, last_price: None, bid: Some(m), ask: Some(m), volume: None, open_interest: None, implied_volatility: None, in_the_money: None });
                }
            }
        }
        OptionChainSnapshot { ticker: "SPX".into(), snapshot_date: "2026-12-21".into(), spot_price: Some(100.0), quotes, source: None, feed: None, quote_kind: None, note: None, snapshot_time: time.map(String::from) }
    }

    #[test]
    fn expiries_are_the_weekly_fridays_around_30_days() {
        // 2027-01-15 is a third Friday (SPX before SPXW), 01-20 is a Wednesday (not used), 01-22 is a Friday.
        let s = chain(&[("SPXW", "2027-01-15"), ("SPX", "2027-01-15"), ("SPXW", "2027-01-20"), ("SPXW", "2027-01-22")], Some("2026-12-21T20:33Z"));
        let r = replicate(&s, &mut |_, _| Ok(0.0)).unwrap();
        assert_eq!((r.near.0.as_str(), r.near.1.as_str(), r.next.1.as_str()), ("SPX", "2027-01-15", "2027-01-22"));
        assert!(r.value > 0.0);
        let none = chain(&[("SPXW", "2027-01-22")], Some("2026-12-21T20:33Z"));
        assert!(replicate(&none, &mut |_, _| Ok(0.0)).unwrap_err().contains("23 and 30"));
        assert!(replicate(&chain(&[], None), &mut |_, _| Ok(0.0)).unwrap_err().contains("no quote time"));
    }
}
