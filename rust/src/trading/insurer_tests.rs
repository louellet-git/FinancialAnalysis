//! Tests of `insurer.rs`. All prices here are invented. The fixed answers come from a hand calculation or from a
//! Black-Scholes calculation made apart from this code.

use super::*;
use crate::trading::pricecheck::parse_occ;

const HYPOTHESIS_TEXT: &str = include_str!("../../../trading/hypotheses/insurer-put-spread-v1.toml");

fn policy() -> Policy {
    Policy::from_hypothesis(HYPOTHESIS_TEXT).unwrap()
}

fn date(s: &str) -> Date {
    parse_iso(s).unwrap()
}

/// One day for each session from `from`, with the given SPY closes; volatility 20, rate 4%.
fn path(from: &str, spots: &[f64]) -> Vec<MarketDay> {
    let mut d = date(from) - 1;
    spots
        .iter()
        .map(|&spot| {
            d += 1;
            while !is_session(d) {
                d += 1;
            }
            MarketDay { date: d, spot, vol: 0.20, rate: 0.04 }
        })
        .collect()
}

/// Invented leg prices: the entry legs on `entry`, the later legs on each other day.
struct Fixed {
    entry: Date,
    at_entry: (f64, f64),
    later: Option<(f64, f64)>,
}

impl LegPrices for Fixed {
    fn legs(&self, day: &MarketDay, _spot: f64, _s: &Spread, entry: bool) -> Option<Legs> {
        let l = if day.date == self.entry { Some(self.at_entry) } else if entry { None } else { self.later };
        l.map(|(short, long)| Legs { short, long })
    }
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

#[test]
fn the_registered_policy_is_control_6f() {
    let p = policy();
    assert_eq!((p.short_below, p.width_usd, p.target_days, p.close_distance, p.extrinsic_floor), (0.03, 5.0, 35, Some(0.01), 0.10));
    assert_eq!((p.contracts, p.half_spread_usd, p.fee_usd, p.credit_error_multiple, p.trials), (1, 0.055, 0.65, 3.0, 21));
    assert!(Policy::from_hypothesis(&HYPOTHESIS_TEXT.replace("contracts = 1", "contracts = 2")).is_err());
    assert!(Policy::from_hypothesis("id = \"x\"").is_err());
}

#[test]
fn strikes_expiry_and_entry_days() {
    let p = policy();
    // 700 x 0.97 = 679, width 5. Monday 2026-03-09 + 35 days is Monday 04-13; the nearest Friday is 04-10.
    let s = spread_for(&p, date("2026-03-09"), 700.0);
    assert_eq!((s.short, s.long, iso(s.expiry)), (679.0, 674.0, "2026-04-10".to_string()));
    assert_eq!(spread_for(&p, date("2026-03-09"), 730.2).short, 708.0); // 708.294
    // 2026-02-27 + 35 days is Good Friday 04-03: the session before it.
    assert_eq!(iso(expiry_for(date("2026-02-27"), 35)), "2026-04-02");
    for k in 0..400 {
        let d = date("2025-01-02") + k;
        if is_session(d) {
            let n = expiry_for(d, 35) - d;
            assert!((31..=38).contains(&n), "{} {n}", iso(d));
        }
    }
    assert!(entry_day_permitted(date("2026-03-09"))); // a Monday
    assert!(!entry_day_permitted(date("2026-03-13"))); // a Friday
    assert!(!entry_day_permitted(date("2026-04-02"))); // the day before Good Friday
    assert!(!entry_day_permitted(date("2026-05-22"))); // Friday before Memorial Day
    assert!(!entry_day_permitted(date("2026-11-25"))); // the day before Thanksgiving
    assert!(!entry_day_permitted(date("2026-03-14"))); // a Saturday
}

#[test]
fn the_payoff_inside_and_outside_the_wings() {
    let s = Spread { expiry: 0, short: 679.0, long: 674.0 };
    for (spot, want) in [(700.0, 0.0), (679.0, 0.0), (677.5, 1.5), (674.0, 5.0), (600.0, 5.0)] {
        close(s.payoff(spot), want, 1e-12);
    }
    close(Legs { short: 9.0, long: 3.0 }.value(5.0), 5.0, 0.0);
    close(Legs { short: 3.0, long: 3.2 }.value(5.0), 0.0, 0.0);
}

#[test]
fn each_exit_rule() {
    let p = policy();
    let s = Spread { expiry: date("2026-04-10"), short: 679.0, long: 674.0 };
    let early = date("2026-03-10");
    // Distance: spot <= 679 + 1% of spot, so the line is 679 / 0.99 = 685.86.
    assert_eq!(exit_trigger(&p, early, 685.8, &s, Some(3.0)), Some(Exit::Distance));
    assert_eq!(exit_trigger(&p, early, 685.9, &s, Some(3.0)), None);
    // Time: the last trading day before Friday 04-10 is Thursday 04-09.
    assert_eq!(exit_trigger(&p, date("2026-04-08"), 700.0, &s, Some(1.0)), None);
    assert_eq!(exit_trigger(&p, date("2026-04-09"), 700.0, &s, Some(1.0)), Some(Exit::Time));
    // Extrinsic. With a distance of 1% each in-the-money put is inside the distance first, so the test moves the
    // distance out of the way. Put at 9.05 with 9 of intrinsic value: extrinsic 0.05 < 0.10.
    let q = Policy { close_distance: Some(-0.05), ..p };
    assert_eq!(exit_trigger(&q, early, 670.0, &s, Some(9.05)), Some(Exit::Extrinsic));
    assert_eq!(exit_trigger(&q, early, 670.0, &s, Some(9.20)), None);
    assert_eq!(exit_trigger(&q, early, 670.0, &s, None), Some(Exit::Extrinsic)); // no quote: the trigger counts as met
    assert_eq!(exit_trigger(&q, early, 680.0, &s, Some(0.05)), None); // out of the money
}

#[test]
fn credit_costs_and_result_by_hand() {
    let p = policy();
    let days = path("2026-03-09", &[700.0, 684.0, 700.0]);
    let fixed = Fixed { entry: days[0].date, at_entry: (1.50, 0.70), later: Some((0.60, 0.40)) };
    let run = simulate(&p, &days, &fixed, None);
    // Day 1: 684 <= 679 + 6.84, a distance close.
    let t = &run.trades[0];
    assert_eq!((t.reason, t.exit, t.short_strike, t.long_strike), (Exit::Distance, days[1].date, 679.0, 674.0));
    close(t.premium, 80.0, 1e-9); // (1.50 - 0.70) x 100
    close(t.claim, 20.0, 1e-9); // (0.60 - 0.40) x 100
    close(t.expense, 2.0 * (11.0 + 1.30), 1e-9); // two legs x 0.055 x 100, two contracts x 0.65, at entry and close
    close(t.net, 35.40, 1e-9);
    close(t.max_loss, (5.0 - 0.69) * 100.0, 1e-9); // the natural credit is 0.80 - 0.11
    // Marks: the entry day is the crossing of the round trip; the sum is the net of the trade.
    close(run.days[0].pnl, -(22.0 + 1.30), 1e-9);
    close(run.days.iter().map(|d| d.pnl).sum::<f64>(), 35.40, 1e-9);
    // Section 9: unearned premium = the natural credit at entry; claim reserve = cost to close (91) - 69.
    close(run.days[0].unearned, 69.0, 1e-9);
    close(run.days[0].claim_reserve, 91.0 - 69.0, 1e-9);
    close(run.days[0].open_loss, 431.0, 1e-9);
    close(run.days[0].assignment_cash, 67_900.0, 1e-9);
    // No new spread on the day of the close, and none in the same week.
    assert_eq!((run.trades.len(), run.open_at_end), (1, 0));
}

#[test]
fn a_missing_price_waits_and_marks_at_the_width_and_expiry_pays_the_payoff() {
    let p = policy();
    let mut days = path("2026-03-09", &[700.0, 684.0]);
    // The next bar is after the expiry (04-10): the spread settles at its payoff there.
    days.push(MarketDay { date: date("2026-04-13"), spot: 677.0, vol: 0.20, rate: 0.04 });
    let fixed = Fixed { entry: days[0].date, at_entry: (1.50, 0.70), later: None };
    let run = simulate(&p, &days, &fixed, None);
    assert_eq!(run.missing_marks, 1);
    // Day 1 has a distance trigger and no price: no close. Equity marks the width: 69 - 1.30 - 500.
    close(run.days[1].equity_change, 80.0 - 11.0 - 1.30 - 500.0, 1e-9);
    let t = &run.trades[0];
    assert_eq!((t.reason, t.exit), (Exit::Expiry, date("2026-04-13")));
    close(t.claim, 200.0, 1e-9); // 679 - 677
    close(t.net, 80.0 - 200.0 - 12.30 - 1.30, 1e-9);
}

#[test]
fn the_credit_rules_refuse_a_thin_or_bad_credit() {
    let p = policy();
    let days = path("2026-03-09", &[700.0]);
    let run = |a: (f64, f64)| simulate(&p, &days, &Fixed { entry: days[0].date, at_entry: a, later: None }, None);
    // The model credit of this spread is 1.1663 and its error 0.1201 (see the model test): 3 x 0.1201 = 0.3604.
    assert_eq!(run((0.471, 0.0)).open_at_end, 1); // natural 0.361
    assert_eq!(run((0.470, 0.0)).refusals.get("credit below the multiple of the model error"), Some(&1));
    assert_eq!(run((0.10, 0.0)).refusals.get("natural credit not positive"), Some(&1));
    assert_eq!(run((6.0, 0.5)).refusals.get("credit at or above the width (bad prices)"), Some(&1));
}

#[test]
fn the_model_price_is_the_pricer_at_a_hand_value() {
    // Black-Scholes apart from this code: S 700, K 679 and 674, T 23/252 (23 sessions from 2026-03-09 to 04-10),
    // r 4%, q 1.04%, ATM 0.20 x 0.95, skew 1 - 0.12 z + 0.03 z^2.
    let day = MarketDay { date: date("2026-03-09"), spot: 700.0, vol: 0.20, rate: 0.04 };
    let s = spread_for(&policy(), day.date, day.spot);
    let l = model_legs(&day, 700.0, &s, 0.0);
    close(l.short, 7.874_630_190_623, 1e-9);
    close(l.long, 6.708_351_860_236, 1e-9);
    // Both legs +2.35 points: credit 1.268158; -2.35 points: 1.046152. The larger change is the lower one.
    close(model_credit_error(&day, 700.0, &s, 0.0235), 1.166_278_330_387 - 1.046_151_663_461, 1e-9);
}

#[test]
fn a_crash_path_loses_the_width_less_the_credit() {
    let p = policy();
    // SPY 700, then 600 the next day (-14%): the short put 679 and the long put 674 are both deep in the money.
    let days = path("2026-03-09", &[700.0, 600.0]);
    let run = simulate(&p, &days, &ModelPrices { shift: 0.0 }, None);
    let t = &run.trades[0];
    assert_eq!(t.reason, Exit::Distance);
    close(t.premium, 116.627_833_038_7, 1e-6);
    // Both legs deep in the money: the spread is near the discounted width.
    assert!(t.claim > 490.0 && t.claim <= 500.0, "{}", t.claim);
    close(t.net, t.premium - t.claim - 24.60, 1e-9);
    assert!(t.net < -390.0 && t.net >= -(t.max_loss + 1.30 + 12.30) - 1e-9, "{}", t.net);
    assert_eq!(full_losses(&run.trades), (usize::from(t.claim >= 499.5), 0));
}

#[test]
fn the_scaled_path_keeps_the_strikes_in_all_years() {
    let p = policy();
    // SPY at 44 (1993): scaled to 730.20 the short strike is 708 and the width 5 USD.
    let days = path("1993-02-01", &[44.0, 40.0]);
    let run = simulate(&p, &days, &ModelPrices { shift: 0.0 }, Some(p.model_level));
    let t = &run.trades[0];
    assert_eq!((t.short_strike, t.long_strike), (708.0, 703.0));
    close(t.scale, 730.20 / 44.0, 1e-12);
    assert!(t.claim > 400.0, "{}", t.claim); // 40 x 730.2 / 44 = 663.8, far below both strikes
}

#[test]
fn no_look_ahead_in_the_volatility_and_the_entry() {
    let p = policy();
    let spots: Vec<f64> = (0..120).map(|i| 700.0 + 12.0 * ((i as f64) * 0.21).sin() + (i % 7) as f64).collect();
    let days = path("2026-03-09", &spots);
    let model = ModelPrices { shift: 0.0 };
    let full = simulate(&p, &days, &model, Some(p.model_level));
    assert!(full.trades.len() >= 3);
    let cut = 60;
    // Truncation: the data end at the cut. Poison: each later value is absurd.
    let mut poisoned = days.clone();
    for d in poisoned.iter_mut().skip(cut) {
        d.spot = 5.0;
        d.vol = 3.0;
        d.rate = 0.5;
    }
    for other in [simulate(&p, &days[..cut], &model, Some(p.model_level)), simulate(&p, &poisoned, &model, Some(p.model_level))] {
        let before = |r: &Run| r.trades.iter().filter(|t| t.exit < days[cut].date).cloned().collect::<Vec<_>>();
        assert!(!before(&full).is_empty());
        assert_eq!(before(&full), before(&other));
        assert_eq!(&full.days[..cut], &other.days[..cut]);
    }
}

#[test]
fn the_report_sums_years_windows_and_capital() {
    let p = policy();
    let days = path("2026-03-09", &[700.0, 684.0, 700.0]);
    let run = simulate(&p, &days, &Fixed { entry: days[0].date, at_entry: (1.50, 0.70), later: Some((0.60, 0.40)) }, None);
    let crashes = [Crash { id: "a".into(), peak: days[1].date, end: days[2].date }, Crash { id: "old".into(), peak: 0, end: 30 }];
    let r = summarize(&p, &run, &days, &crashes, MODEL_LABEL);
    close(r.total.net, 35.40, 1e-9);
    close(r.marked_total, 35.40, 1e-9);
    assert_eq!((r.years.len(), r.years[0].year, r.months), (1, 2026, 1));
    assert_eq!(r.windows.len(), 1); // the window before the data is not a row
    assert_eq!((r.windows[0].spreads, r.windows[0].worst_spread), (1, 0.0));
    close(r.windows[0].marked, 35.40 + 23.30, 1e-9);
    // 58.70 on the cash of day 2 (strike 663: 66,300), with no fall inside the window.
    close(r.windows[0].total_pct, 100.0 * 58.70 / 66_300.0, 1e-9);
    assert_eq!((r.windows[0].worst_drawdown_pct, r.worst_month.as_str()), (0.0, "2026-03"));
    close(r.largest_capital_in_use, 67_900.0, 1e-9);
    close(r.largest_sl, 431.0, 1e-9);
    close(r.lowest_equity, 200_000.0 - 23.30, 1e-9);
    assert_eq!((r.liquidity_failed_days, r.appetite_failed_days), (0, 0));
    // Cash benchmark: 67900 x 4% x 1/365, then the strike of 684 (663) x 4% x 1/365.
    close(r.years[0].cash_interest, (67_900.0 + 66_300.0) * 0.04 / 365.0, 1e-9);
    let text = render(&r, true);
    // Each line with a number says the price source and that the run gives no verdict.
    let label = format!("{MODEL_LABEL}; {MEASUREMENT}");
    assert!(text.lines().filter(|l| !l.is_empty() && !l.starts_with("price label")).all(|l| l.contains(&label)), "{text}");
    assert!(!render(&r, false).contains(MEASUREMENT));
    let gap = render_gap(&Gap::default(), true);
    assert!(gap.lines().filter(|l| !l.is_empty() && !l.starts_with("label") && !l.starts_with("dropped")).all(|l| l.contains(MEASUREMENT)), "{gap}");
}

#[test]
fn the_verdict_needs_a_and_b() {
    let p = policy();
    assert!(verdict(&p, 5.0, 2.1, 10.0).0);
    for (m, t, low) in [(5.0, 1.9, 10.0), (-1.0, 2.5, 10.0), (5.0, 2.1, -1.0)] {
        assert!(!verdict(&p, m, t, low).0, "{m} {t} {low}");
    }
}

#[test]
fn the_entry_of_row_a1_gates_the_run_and_the_power_is_the_hand_value() {
    let e = check_entry(HYPOTHESIS_TEXT, true).unwrap();
    // Phi(12 x sqrt(350) / 190 - 1.96) = Phi(-0.7785) = 0.218.
    close(crate::trading::pricing::norm_cdf(12.0 * 350f64.sqrt() / 190.0 - 1.96), e.power_value, 0.005);
    assert!(policy().measurement_only);
    assert!(check_entry(HYPOTHESIS_TEXT, false).unwrap_err().contains("below 0.5"));
    assert!(check_entry(&HYPOTHESIS_TEXT.replace("power_value = 0.22", "power_value = 0.62"), false).is_ok());
    assert!(check_entry(&HYPOTHESIS_TEXT.replace("prior_real = 0.4", "prior_real = 0.4\nextra = 1"), true).is_err());
    assert!(check_entry("id = \"x\"", true).unwrap_err().contains("[entry]"));
}

#[test]
fn bars_need_volume_at_entry_and_the_gap_is_model_less_bar() {
    let p = policy();
    let days = path("2026-03-09", &[700.0, 684.0]);
    let s = spread_for(&p, days[0].date, 700.0);
    let mut bars = BarPrices { bars: HashMap::new(), min_volume: p.min_bar_volume };
    // Invented closes: the model less 0.10 for the short leg, the model for the long leg.
    for d in &days {
        let m = model_legs(d, d.spot, &s, 0.0);
        for (k, v) in [(s.short, m.short - 0.10), (s.long, m.long)] {
            let symbol = occ_symbol("SPY", s.expiry, false, k);
            assert_eq!(parse_occ("SPY", &symbol), Some((s.expiry, false, k)));
            bars.bars.insert((symbol, d.date), (v, 100.0));
        }
    }
    let run = simulate(&p, &days, &bars, None);
    let g = gap(&p, &run, &days, &bars);
    assert_eq!((g.spread_usd.n, g.short_vol_points.n), (2, 2));
    close(g.spread_usd.mean, 0.10, 1e-9);
    close(g.short_usd.mean, 0.10, 1e-9);
    close(g.long_usd.mean, 0.0, 1e-9);
    close(g.long_vol_points.mean, 0.0, 1e-6);
    assert!(g.short_vol_points.mean > 0.0);
    close(g.credit_usd.mean, 10.0, 1e-7);
    close(g.same_trades_bar_net, run.trades[0].net, 1e-12);
    close(g.same_trades_model_net, run.trades[0].net, 1e-7); // the same 0.10 at entry and close
    // A thin leg: no entry.
    let key = (occ_symbol("SPY", s.expiry, false, s.short), days[0].date);
    let close_of_key = bars.bars[&key].0;
    bars.bars.insert(key, (close_of_key, 9.0));
    let run = simulate(&p, &days, &bars, None);
    assert!(run.trades.is_empty() && run.open_at_end == 0);
}

#[test]
fn bar_requests_group_by_expiry_month() {
    let p = policy();
    let days = path("2026-03-09", &[700.0, 700.0, 701.0]);
    // Monday 03-09 writes to Friday 04-10; Tuesday 03-10 and Wednesday 03-11 to 04-17. 701 x 0.97 = 679.97, so the
    // strikes are 679 and 674 on each day.
    let r = bar_requests(&p, &days);
    assert_eq!(r.len(), 1);
    let want = ["SPY260410P00674000", "SPY260410P00679000", "SPY260417P00674000", "SPY260417P00679000"];
    assert_eq!(r[0].0, want);
    assert_eq!((r[0].1, r[0].2), (days[0].date, days[2].date)); // the end stops at the last day of the data
}

#[test]
fn the_days_take_the_last_earlier_value_and_no_later_one() {
    let dir = std::env::temp_dir().join(format!("fa_insurer_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, rows: &[(&str, f64)]| {
        let body: String = rows.iter().map(|(d, c)| format!("{d} 00:00:00-05:00,{c},{c},{c},{c},0\n")).collect();
        std::fs::write(dir.join(name), format!("Date,open,high,low,close,volume\n{body}")).unwrap();
    };
    write("SPY_1d.csv", &[("2026-03-09", 700.0), ("2026-03-10", 701.0), ("2026-03-11", 702.0)]);
    write("_VIX_1d.csv", &[("2026-03-09", 20.0), ("2026-03-11", 30.0)]);
    write("_IRX_1d.csv", &[("2026-03-06", -0.5), ("2026-03-11", 4.0)]);
    let (days, stale) = load_days(&Store::new(dir.clone()), date("2026-03-09"), date("2026-03-11")).unwrap();
    assert_eq!(stale, 1);
    assert_eq!(days.iter().map(|d| (d.vol, d.rate)).collect::<Vec<_>>(), vec![(0.20, 0.0), (0.20, 0.0), (0.30, 0.04)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_run_without_the_committed_file_is_refused() {
    let dir = std::env::temp_dir().join(format!("fa_insurer_repo_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("trading/hypotheses")).unwrap();
    std::fs::write(dir.join(HYPOTHESIS), HYPOTHESIS_TEXT).unwrap();
    assert!(command(&dir, &[]).unwrap_err().contains("not committed"));
    assert!(parse_args(&["--send".into()]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_fetch_refuses_a_cache_in_the_store_clone() {
    let clone = std::env::temp_dir().join(format!("fa-insurer-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&clone);
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(clone.join(".git/config"), "[remote \"origin\"]\n\turl = https://github.com/louellet-git/fa-data\n").unwrap();
    let e = fetch(&clone, &policy(), &[], &clone.join("alpaca_option_bars")).unwrap_err();
    assert!(e.contains("fa-data") && e.contains("data/local"), "{e}");
    let _ = std::fs::remove_dir_all(&clone);
}
