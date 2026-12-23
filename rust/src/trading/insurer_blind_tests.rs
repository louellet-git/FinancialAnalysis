//! Tests of `insurer_blind.rs`. All prices are invented.

use super::*;
use crate::trading::calendar::{is_session, session_offset};
use std::collections::HashMap;

const TEXT: &str = include_str!("../../../trading/hypotheses/insurer-put-spread-hedged-v1.toml");

fn policy() -> Policy {
    Policy::from_hypothesis(TEXT).unwrap()
}

/// `n` sessions from Monday 2025-01-13 with an invented path: small moves up and down around a drift.
fn path(n: usize, amplitude: f64, rate: f64) -> Vec<MarketDay> {
    let mut d = parse_iso("2025-01-12").unwrap();
    (0..n)
        .map(|i| {
            d += 1;
            while !is_session(d) {
                d += 1;
            }
            let wave = (i as f64 * 1.7).sin() + (i as f64 * 0.31).cos();
            MarketDay { date: d, spot: 600.0 * (1.0 + amplitude * wave), vol: 0.20, rate }
        })
        .collect()
}

#[test]
fn the_policy_is_the_registered_one() {
    let p = policy();
    assert_eq!((p.close_distance, p.width_share, p.trials, p.nw_lags, p.target_usd), (None, Some(0.05), 22, 5, Some(44.7)));
    let s = spread_for(&p, parse_iso("2025-01-13").unwrap(), p.model_level);
    assert_eq!((s.short, s.long), (708.0, 671.0)); // the width of 37 USD of the entry
    // SPY below the short strike is not an exit: only the last trading day and the extrinsic value are.
    let d = parse_iso("2025-01-20").unwrap();
    assert_eq!(exit_trigger(&p, d, 700.0, &s, Some(15.0)), None);
    assert!(exit_trigger(&p, d, 700.0, &s, Some(8.05)).is_some()); // extrinsic 0.05
}

#[test]
fn one_spread_a_week_on_the_first_permitted_day() {
    // 2025-01-20 (Monday) is a holiday: the entry of that week is on Tuesday.
    let days = path(15, 0.0, 0.04);
    let dates: Vec<String> = entry_days(&days).into_iter().map(|i| iso(days[i].date)).collect();
    assert_eq!(dates, ["2025-01-13", "2025-01-21", "2025-01-27", "2025-02-03"]);
}

#[test]
fn the_hedged_result_is_the_result_less_the_spy_share_above_cash() {
    let p = policy();
    let days = path(40, 0.004, 0.03);
    let s = spread_for(&p, days[0].date, p.model_level);
    let k = p.model_level / days[0].spot;
    let last = days.iter().position(|d| d.date >= session_offset(s.expiry, -1, false)).unwrap();
    let value = |i: usize| model_legs(&days[i], days[i].spot * k, &s, 0.0).value(s.width());
    // The share of SPY with the delta from a price difference, and the carry of each day.
    let mut hedge = 0.0;
    for i in 1..=last {
        let (a, b) = (days[i - 1].spot * k, days[i].spot * k);
        let shift = |h: f64| {
            // The volatility of each strike stays (the delta of the model).
            let vol = VolSnapshot::for_symbol("SPY", 0.20, 0.20, 0.03);
            let t = year_fraction(days[i - 1].date, CLOSE_MINUTE, s.expiry);
            let put = |strike: f64| crate::trading::pricing::bs_price(false, a + h, strike, t, vol.rate, vol.div, SyntheticPricer::implied_vol(a, strike, t, &vol));
            put(s.short) - put(s.long)
        };
        let delta = -(shift(0.01) - shift(-0.01)) / 0.02;
        assert!(delta > 0.0);
        hedge += delta * (b - a + (0.0104 - 0.03) * a * f64::from(days[i].date - days[i - 1].date) / 365.0);
    }
    let costs = 4.0 * 0.055 * 100.0 + 4.0 * 0.65;
    let want = (value(0) - value(last) - hedge) * 100.0 - costs;
    let got = outcome(&p, &days, 0).unwrap().hedged();
    assert!((got - want).abs() < 0.05, "{got} {want}");
    // The days end before the exit: no result.
    assert_eq!(outcome(&p, &days[..last], 0), None);
}

#[test]
fn the_output_of_step_two_does_not_depend_on_the_result() {
    let p = policy();
    let days = path(400, 0.01, 0.03);
    let weekly: Vec<Option<f64>> = entry_days(&days).into_iter().map(|i| outcome(&p, &days, i).map(|o| o.hedged())).collect();
    assert!(weekly.iter().flatten().count() > 40);
    let show = |f: &dyn Fn(f64) -> f64| render_noise(&noise(&weekly.iter().map(|v| v.map(f)).collect::<Vec<_>>(), p.nw_lags), 44.7, 5.0, 22);
    let text = show(&|x| x);
    // A gain, a loss and the other sign give the same text, so the text cannot show the mean, the total or the sign.
    assert_eq!(text, show(&|x| x + 1000.0));
    assert_eq!(text, show(&|x| x - 1000.0));
    assert_eq!(text, show(&|x| -x));
    assert_ne!(text, show(&|x| 2.0 * x));
    for word in ["mean", "total", "net", "sign", " t ", "hedge", "profit", "loss"] {
        assert!(!text.contains(word), "{word}: {text}");
    }
    assert_eq!(render_noise(&hedged_noise(&p, &days), 44.7, 5.0, 22), text);
}

#[test]
fn the_standard_error_and_the_power_have_fixed_answers() {
    // 1, 3, 1, 3: variance 1, no lags: sqrt(1 / 4) = 0.5. A gap does not count as a zero.
    let n = noise(&[Some(1.0), Some(3.0), None, Some(1.0), Some(3.0)], 0);
    assert_eq!((n.spreads, n.weeks), (4, 5));
    assert!((n.se - 0.5).abs() < 1e-12);
    // The entry: 0.89 and 0.35 with no error of the cut; 0.5 where the two errors together are 44.7 / 3.052 = 14.65.
    assert!((power(44.7, 10.5, 0.0, 22) - 0.886).abs() < 0.002);
    assert!((power(44.7, 16.8, 0.0, 22) - 0.348).abs() < 0.002);
    assert!((power(44.7, 10.5, (14.646f64.powi(2) - 10.5 * 10.5).sqrt(), 22) - 0.5).abs() < 0.001);
}

#[test]
fn the_text_of_step_two_is_fixed() {
    let text = render_noise(&Noise { spreads: 1500, weeks: 1700, se: 10.5 }, 44.7, 6.88, 22);
    assert_eq!(text, "step two (blind): 1500 spreads in 1700 weeks; standard error 10.50 USD a spread\nstandard error of the credit cut 6.88 USD; target 44.7 USD; 22 trials: power 0.69: the run may be asked for\n");
    // The rule: below a power of 0.5 the run is refused. The limit for this credit cut is 12.93 USD.
    let refused = |se: f64| render_noise(&Noise { spreads: 1500, weeks: 1700, se }, 44.7, 6.88, 22).contains("the run is refused");
    assert!(!refused(12.8) && refused(13.0));
}

#[test]
fn step_one_reads_entry_prices_only() {
    let p = policy();
    let days = path(20, 0.01, 0.03);
    let mut bars = BarPrices { bars: HashMap::new(), min_volume: p.min_bar_volume };
    let (requests, wanted) = entry_requests(&p, &days);
    assert_eq!(wanted.len(), 2 * entry_days(&days).len());
    assert!(requests.iter().all(|r| r.0.iter().all(|s| s.contains('P'))));
    // Each bar credit is 0.20 below the model credit at the real strikes.
    for i in entry_days(&days) {
        let d = &days[i];
        let s = spread_for(&p, d.date, d.spot);
        let m = model_legs(d, d.spot, &s, 0.0);
        bars.bars.insert((occ_symbol("SPY", s.expiry, false, s.short), d.date), (m.short - 0.20, 50.0));
        bars.bars.insert((occ_symbol("SPY", s.expiry, false, s.long), d.date), (m.long, 50.0));
    }
    let c = credit_cut(&p, &days, &bars);
    let level = entry_days(&days).iter().map(|&i| 20.0 * 730.20 / days[i].spot).sum::<f64>() / c.n as f64;
    assert_eq!((c.n, c.weeks), (wanted.len() / 2, wanted.len() / 2));
    assert!((c.mean - level).abs() < 1e-9, "{} {level}", c.mean);
    // A volume below 10 drops the week.
    let first = days[entry_days(&days)[0]];
    let s = spread_for(&p, first.date, first.spot);
    bars.bars.get_mut(&(occ_symbol("SPY", s.expiry, false, s.long), first.date)).unwrap().1 = 9.0;
    assert_eq!(credit_cut(&p, &days, &bars).n, c.n - 1);
}

#[test]
fn step_two_needs_step_one() {
    let a = |v: &[&str]| parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(a(&["--noise"]).is_err() && a(&["--cut", "--cut-se", "3"]).is_err() && a(&["--cut", "--noise", "--cut-se", "3"]).is_err() && a(&["--noise", "--cut-se", "-1"]).is_err());
    assert_eq!(a(&["--noise", "--cut-se", "3.5"]).unwrap().cut_se, Some(3.5));
}

#[test]
fn the_verdict_needs_the_level_and_the_target() {
    // Two values around the mean, no lags, n = 4: standard error 5; with the cut error 12 the total is 13.
    let v = |mean: f64, cut: f64, target: f64| verdict(&[Some(mean - 10.0), Some(mean + 10.0), Some(mean - 10.0), Some(mean + 10.0)], 0, cut, 12.0, target, 22);
    let a = v(140.0, 100.0, 39.0);
    assert!((a.m - 40.0).abs() < 1e-12 && (a.se - 13.0).abs() < 1e-12 && (a.limit - 3.0516).abs() < 1e-3);
    assert!(a.pass); // z = 3.077
    assert!(!v(139.0, 100.0, 39.0).pass); // z = 3.0
    assert!(!v(140.0, 100.0, 41.0).pass); // below the target
    assert!(!v(-140.0, 100.0, 39.0).pass);
}

#[test]
fn an_early_exit_is_before_the_last_trading_day() {
    let p = policy();
    // Flat: the time exit. A fall of 25% on the fifth day: the short put is deep in the money with no extrinsic value.
    let flat = path(40, 0.0, 0.03);
    assert!(!outcome(&p, &flat, 0).unwrap().early);
    let fall: Vec<MarketDay> = flat.iter().enumerate().map(|(i, d)| if i < 5 { *d } else { MarketDay { spot: d.spot * 0.75, ..*d } }).collect();
    assert!(outcome(&p, &fall, 0).unwrap().early);
    let v: toml::Value = toml::from_str(TEXT).unwrap();
    let rule: RunRule = v["run"].clone().try_into().unwrap();
    let m = outcome(&p, &fall, 0).unwrap().hedged() - 91.5;
    // Only the first spread of this path exits early: the later ones start after the fall.
    assert!(render_run(&p, &fall, &rule, 44.7).contains(&format!("early exit: 1; their M: {m:.1}")), "{}", render_run(&p, &fall, &rule, 44.7));
    assert!(render_run(&p, &flat, &rule, 44.7).contains("early exit: 0\n"));
}

#[test]
fn the_run_refuses_code_that_is_not_committed() {
    assert!(refuse_dirty(true).unwrap_err().contains("not committed") && refuse_dirty(false).is_ok());
}

#[test]
fn the_run_shows_its_parts() {
    let p = policy();
    let v: toml::Value = toml::from_str(TEXT).unwrap();
    let rule: RunRule = v["run"].clone().try_into().unwrap();
    assert_eq!((rule.credit_cut_usd, rule.credit_cut_se), (91.5, 6.88));
    let days = path(300, 0.01, 0.03);
    let o: Vec<Outcome> = entry_days(&days).into_iter().filter_map(|i| outcome(&p, &days, i)).collect();
    let m = |f: &dyn Fn(&Outcome) -> f64| o.iter().map(f).sum::<f64>() / o.len() as f64;
    let text = render_run(&p, &days, &rule, 44.7);
    assert!(text.contains(&format!("M = {:.1} after the credit cut of 91.5", m(&|o| o.net - o.hedge) - 91.5)), "{text}");
    assert!(text.contains(&format!("before the cut {:.1}; share of SPY above cash {:.1}; cost of the hedge at 0.01 USD a share {:.1}", m(&|o| o.net), m(&|o| o.hedge), m(&|o| o.shares) * 0.01)), "{text}");
    assert!(text.contains(&format!("2015 to 2026: {:.1} ({} spreads)", m(&|o| o.net - o.hedge) - 91.5, o.len())), "{text}");
    let early: Vec<&Outcome> = o.iter().filter(|o| o.early).collect();
    assert!(text.contains(&format!("spreads with an early exit: {}", early.len())), "{text}");
    // A hedge trades its first delta, each change, and the last delta.
    let s = spread_for(&p, days[0].date, p.model_level);
    let k = p.model_level / days[0].spot;
    let end = days.iter().position(|d| d.date >= session_offset(s.expiry, -1, false)).unwrap();
    let d: Vec<f64> = (0..end).map(|i| 100.0 * seller_delta(&days[i], days[i].spot * k, &s)).collect();
    let want = d[0] + d.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() + d[end - 1];
    assert!((outcome(&p, &days, 0).unwrap().shares - want).abs() < 1e-9);
}
