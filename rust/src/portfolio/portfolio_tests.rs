//! The tests of `mod.rs`.

use super::*;

const D0: &str = "2020-01-27";

/// Consecutive calendar days from 2020-01-27 (a Monday), `n` days; the close is `f(i)`.
fn series(n: i64, f: impl Fn(i64) -> f64) -> Series {
    let d0 = mapcheck::dates::parse(D0).unwrap();
    (0..n).map(|i| (d0 + i, f(i))).collect()
}

fn prices(items: Vec<(&str, Series)>) -> Prices {
    Prices(items.into_iter().map(|(t, s)| (t.to_string(), s)).collect())
}

/// Fixed weights by rebalance index.
struct Fixed(Vec<Vec<(&'static str, f64)>>, std::sync::atomic::AtomicUsize);
impl Fixed {
    fn new(w: Vec<Vec<(&'static str, f64)>>) -> Fixed {
        Fixed(w, std::sync::atomic::AtomicUsize::new(0))
    }
}
impl Strategy for Fixed {
    fn name(&self) -> &str {
        "fixed"
    }
    fn weights(&self, _: &View, _: &[String]) -> Result<Vec<(String, f64)>, String> {
        let i = self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(self.0[i.min(self.0.len() - 1)].iter().map(|(t, w)| (t.to_string(), *w)).collect())
    }
}

fn cfg(cost_bp: f64, end_day: i64) -> Config {
    let d0 = mapcheck::dates::parse(D0).unwrap();
    Config { start: d0, end: d0 + end_day, rebalance: Rebalance::Monthly, cost_bp }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// The hold fixture: SPY flat, A rises 1 a day from 100, B flat at 200; 40 days, rebalances at day 0, 5 (Feb 1) and 34 (Mar 1).
fn hold_run(cost_bp: f64, w: Vec<Vec<(&'static str, f64)>>, hold: bool) -> Report {
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |i| 100.0 + i as f64)), ("B", series(40, |_| 200.0))]);
    run_mode(&p, &["A".into(), "B".into()], &Fixed::new(w), &cfg(cost_bp, 39), hold).unwrap()
}

#[test]
fn hold_keeps_the_shares_of_a_name_that_stays_in_the_targets() {
    let r = hold_run(0.0, vec![vec![("A", 1.0)]; 3], true);
    near(r.nav[39], 1.39); // 1 / 100 shares at 139, no trade after the first day
    assert_eq!(r.trades.len(), 1);
    near(r.turnover_total, 0.5); // only the first buy: 1 / 1 / 2
}

#[test]
fn hold_sells_an_exit_at_its_close_and_buys_the_new_name_with_the_value() {
    let r = hold_run(0.0, vec![vec![("A", 1.0)], vec![("B", 1.0)], vec![("B", 1.0)]], true);
    near(r.nav[5], 1.05); // A sold at 105, B bought with 1.05
    near(r.nav[39], 1.05); // B flat
    let sale = r.trades.iter().find(|t| t.ticker == "A" && !t.buy).unwrap();
    near(sale.price, 105.0);
    near(sale.before, 1.0);
    near(sale.after, 0.0);
    let buy = r.trades.iter().find(|t| t.ticker == "B" && t.buy).unwrap();
    near(buy.after, 1.0);
}

#[test]
fn hold_gives_a_new_entry_its_target_weight_of_the_current_value() {
    // day 0: A 0.5 (0.005 shares). Day 5: A is 0.525, the value is 1.025, B gets 0.4 * 1.025 = 0.41 of the cash 0.5.
    let r = hold_run(0.0, vec![vec![("A", 0.5)], vec![("A", 0.5), ("B", 0.4)], vec![("A", 0.5), ("B", 0.4)]], true);
    near(r.nav[5], 1.025);
    near(r.nav[39], 0.005 * 139.0 + 0.41 + 0.09); // A keeps 0.005 shares, B 0.00205 shares, cash 0.09
    let b = r.trades.iter().find(|t| t.ticker == "B").unwrap();
    near(b.after, 0.4);
    assert!(!r.trades.iter().any(|t| t.ticker == "A" && t.date != r.trades[0].date)); // A is not traded again
}

#[test]
fn hold_charges_the_cost_on_the_traded_value_only() {
    // 100 bp: the first buy of 1 / 1.01 costs 0.01 / 1.01; the held name is not traded again
    let r = hold_run(100.0, vec![vec![("A", 1.0)]; 3], true);
    near(r.cost_total, 0.01 / 1.01);
    near(r.nav[0], 1.0 / 1.01);
    // an exit and an entry: the sale of 1.05 * (1 / 1.01) / 1 and the purchase are both charged
    let e = hold_run(100.0, vec![vec![("A", 1.0)], vec![("B", 1.0)], vec![("B", 1.0)]], true);
    let v0: f64 = 1.0 / 1.01; // value after the first buy: shares 1/1.01/100
    let sold = v0 * 1.05;
    let after_sales: f64 = sold - 0.01 * sold; // value of the day less the cost of the sale (the cash is the proceeds)
    let cash = sold * 0.99;
    let buy = after_sales.min(cash / 1.01);
    near(e.cost_total, 0.01 / 1.01 + 0.01 * (sold + buy));
}

#[test]
fn hold_buys_on_the_value_after_the_cost_of_the_sales_when_the_cash_is_enough() {
    // 100 bp. Day 0: A 0.5 costs 0.005 (cash 0.495). Day 5: A is 0.525, the value 1.02. A leaves: the sale of 0.525 costs
    // 0.00525, so the base of the new buy is 1.02 - 0.00525 = 1.01475 and B gets 0.4 of it = 0.4059 (the cash 1.01475 is
    // enough: no scaling). The cost of the day is 0.01 * (0.525 + 0.4059).
    let r = hold_run(100.0, vec![vec![("A", 0.5)], vec![("B", 0.4)], vec![("B", 0.4)]], true);
    let bought: f64 = 0.4 * (1.02 - 0.01 * 0.525);
    let cost_day5 = 0.01 * (0.525 + bought);
    let b = r.trades.iter().find(|t| t.ticker == "B").unwrap();
    near(b.after, bought / (1.02 - cost_day5));
    near(r.cost_total, 0.005 + cost_day5);
    // B is flat and not traded again: the value on the last day = B + the cash
    near(r.nav[39], 1.02 - cost_day5);
}

#[test]
fn hold_scales_the_new_buys_down_to_the_cash() {
    // day 5: the value is 1.025, B wants 0.5 * 1.025 = 0.5125, the cash is 0.5: B gets 0.5, the cash is 0
    let r = hold_run(0.0, vec![vec![("A", 0.5)], vec![("A", 0.5), ("B", 0.5)], vec![("A", 0.5), ("B", 0.5)]], true);
    near(r.nav[5], 1.025);
    near(r.nav[39], 0.005 * 139.0 + 0.5);
    let b = r.trades.iter().find(|t| t.ticker == "B").unwrap();
    near(b.after, 0.5 / 1.025);
}

#[test]
fn without_hold_the_run_is_the_old_run() {
    let w = vec![vec![("A", 1.0)], vec![("B", 0.5)], vec![("B", 0.5)]];
    let (a, b) = (hold_run(10.0, w.clone(), false), {
        let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |i| 100.0 + i as f64)), ("B", series(40, |_| 200.0))]);
        run(&p, &["A".into(), "B".into()], &Fixed::new(w), &cfg(10.0, 39)).unwrap()
    });
    assert_eq!((a.nav, a.cost_total, a.turnover_total, a.trades.len()), (b.nav, b.cost_total, b.turnover_total, b.trades.len()));
}

#[test]
fn rebalance_days_are_the_first_day_of_each_month_and_quarter() {
    let cal: Vec<i64> = series(100, |_| 1.0).iter().map(|x| x.0).collect(); // 2020-01-27 to 2020-05-05
    let m: Vec<String> = rebalance_days(&cal, cal[0], cal[99], Rebalance::Monthly).iter().map(|d| mapcheck::dates::format(*d)).collect();
    assert_eq!(m, ["2020-01-27", "2020-02-01", "2020-03-01", "2020-04-01", "2020-05-01"]);
    let q: Vec<String> = rebalance_days(&cal, cal[0], cal[99], Rebalance::Quarterly).iter().map(|d| mapcheck::dates::format(*d)).collect();
    assert_eq!(q, ["2020-01-27", "2020-04-01"]);
}

#[test]
fn weekly_days_are_the_friday_or_the_last_trading_day_of_the_week() {
    let d = |s: &str| mapcheck::dates::parse(s).unwrap();
    // Weekdays from Monday 2020-01-27 to Friday 2020-02-14, less the holiday Friday 2020-02-07, plus Wednesday 2020-02-19
    // (a week that the data ends before its Friday).
    let mut cal: Vec<i64> = (d("2020-01-27")..=d("2020-02-14")).filter(|x| (x + 3).rem_euclid(7) < 5).filter(|x| *x != d("2020-02-07")).collect();
    cal.extend([d("2020-02-17"), d("2020-02-18"), d("2020-02-19")]);
    let days: Vec<String> = rebalance_days(&cal, d("2020-01-29"), d("2020-02-19"), Rebalance::Weekly).iter().map(|x| mapcheck::dates::format(*x)).collect();
    // the start is a Wednesday: the first day is the Friday 01-31, not the start day
    assert_eq!(days, ["2020-01-31", "2020-02-06", "2020-02-14"]);
}

#[test]
fn one_ticker_no_cost_return_and_drawdown() {
    // A: 100, 110, 99 on the first three days. All in A on the first day.
    let a = series(3, |i| [100.0, 110.0, 99.0][i as usize]);
    let p = prices(vec![("SPY", series(3, |_| 50.0)), ("A", a)]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 1.0)]]), &cfg(0.0, 2)).unwrap();
    assert_eq!(r.nav.len(), 3);
    near(r.nav[1], 1.1);
    near(r.fund.total, -0.01);
    near(r.fund.max_drawdown, 99.0 / 110.0 - 1.0);
    near(r.cost_total, 0.0);
    near(r.turnover_total, 0.5); // one purchase of the whole value: 1 / 2
    near(r.bench_perf.total, 0.0);
}

#[test]
fn cost_on_the_entry() {
    // 10 bp on the traded value; the cost comes out of the portfolio: value 1 -> targets 0.999, cost 0.001 * 0.999.
    let p = prices(vec![("SPY", series(3, |_| 50.0)), ("A", series(3, |_| 100.0))]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 1.0)]]), &cfg(10.0, 2)).unwrap();
    near(r.cost_total, 0.001 * 0.999);
    near(r.nav[0], 1.0 - 0.001 * 0.999);
    near(r.nav[2], 1.0 - 0.001 * 0.999); // the price is flat: no other change
}

#[test]
fn days_with_no_position_are_counted() {
    // 40 days from 2020-01-27; rebalances on day 0, day 5 (Feb 1) and day 34 (Mar 1). The second one is all cash.
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |_| 100.0))]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 1.0)], vec![], vec![("A", 1.0)]]), &cfg(0.0, 39)).unwrap();
    assert_eq!(r.rebalances, 3);
    assert_eq!(r.cash_days, 29); // days 5 to 33
    assert!(r.scored.is_empty());
}

#[test]
fn switch_on_the_rebalance_date_turnover_and_cash() {
    // 40 days. A rises 1 a day from 100; B is flat at 200. Rebalance 1 (day 0): all A. Rebalance 2 (day 5, 2020-02-01):
    // A is 105, value 1.05; half to B, half cash.
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |i| 100.0 + i as f64)), ("B", series(40, |_| 200.0))]);
    let r = run(&p, &["A".into(), "B".into()], &Fixed::new(vec![vec![("A", 1.0)], vec![("B", 0.5)]]), &cfg(0.0, 39)).unwrap();
    assert_eq!(r.rebalances, 3); // Jan 27, Feb 1, Mar 1
    near(r.nav[5], 1.05);
    near(r.nav[39], 1.05); // B flat, cash flat
    near(r.fund.max_drawdown, 0.0);
    // turnover: start 1/2; second 1.05 sold and 0.525 bought: 1.575 / 1.05 / 2 = 0.75; third: B 0.5 -> 0.5 and A none: 0
    near(r.turnover_total, 0.5 + 0.75);
    // the targets of each rebalance date
    let d = |s: &str| mapcheck::dates::parse(s).unwrap();
    assert_eq!(
        r.targets,
        vec![(d("2020-01-27"), vec![("A".to_string(), 1.0)]), (d("2020-02-01"), vec![("B".to_string(), 0.5)]), (d("2020-03-01"), vec![("B".to_string(), 0.5)])]
    );
}

#[test]
fn benchmark_is_spy_from_the_first_rebalance_date() {
    let p = prices(vec![("SPY", series(5, |i| 100.0 + 10.0 * i as f64)), ("A", series(5, |_| 10.0))]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 1.0)]]), &cfg(0.0, 4)).unwrap();
    near(r.bench_perf.total, 0.4);
    near(r.bench[2], 1.2);
}

#[test]
fn the_series_starts_on_the_first_rebalance_date_with_a_position() {
    let p = prices(vec![("SPY", series(40, |i| 100.0 + i as f64)), ("A", series(40, |_| 10.0))]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![], vec![("A", 1.0)]]), &cfg(0.0, 39)).unwrap();
    assert_eq!(mapcheck::dates::format(r.dates[0]), "2020-02-01");
    near(r.nav[0], 1.0);
    near(r.bench[0], 1.0);
    near(r.bench_perf.total, 139.0 / 105.0 - 1.0);
    assert!(run(&p, &["A".into()], &Fixed::new(vec![vec![]]), &cfg(0.0, 39)).is_err());
}

#[test]
fn bad_weights_are_refused() {
    let p = prices(vec![("SPY", series(3, |_| 50.0)), ("A", series(3, |_| 100.0))]);
    let u = ["A".to_string()];
    assert!(run(&p, &u, &Fixed::new(vec![vec![("A", 0.7), ("A", 0.7)]]), &cfg(0.0, 2)).is_err());
    assert!(run(&p, &u, &Fixed::new(vec![vec![("A", -0.1)]]), &cfg(0.0, 2)).is_err());
    assert!(run(&p, &u, &Fixed::new(vec![vec![("Z", 0.1)]]), &cfg(0.0, 2)).is_err());
}

#[test]
fn a_ticker_twice_in_the_weights_is_refused() {
    let p = prices(vec![("SPY", series(3, |_| 50.0)), ("A", series(3, |_| 100.0))]);
    let e = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 0.3), ("A", 0.3)]]), &cfg(0.0, 2)).unwrap_err();
    assert!(e.contains("twice"), "{e}");
}

#[test]
fn a_stale_close_is_not_bought_and_a_held_ticker_that_stops_trading_is_sold_at_its_last_close() {
    // 40 days. A has closes on days 0 to 9 only (100 -> 109), then stops. The first rebalance (day 0) buys A. The
    // second (day 5, 2020-02-01) keeps A. The third (day 34, 2020-03-01): A is 25 days old, more than STALE_DAYS.
    let a: Series = series(10, |i| 100.0 + i as f64);
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", a)]);
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![("A", 1.0)], vec![("A", 1.0)], vec![("A", 1.0)]]), &cfg(0.0, 39)).unwrap();
    assert_eq!(r.rebalances, 3);
    assert_eq!(r.skipped, 1); // the third target is dropped: no fresh close
    assert_eq!(r.stale_sales, 1); // and A is sold at its last close (109)
    near(r.nav[39], 1.09); // the value stays at the last close: no loss for a ticker that failed
    // a stale ticker is never bought
    let r = run(&p, &["A".into()], &Fixed::new(vec![vec![], vec![], vec![("A", 1.0)]]), &cfg(0.0, 39));
    assert!(r.is_err()); // no position on any rebalance date
}

#[test]
fn a_ticker_with_a_late_first_price_is_bought_when_it_has_a_close() {
    // B has no close before day 5. The target on day 0 drops B (no price); on day 5 (2020-02-01) B is bought.
    let b: Series = series(40, |_| 20.0).into_iter().filter(|x| x.0 >= mapcheck::dates::parse(D0).unwrap() + 5).collect();
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |_| 10.0)), ("B", b)]);
    let w = vec![vec![("A", 0.5), ("B", 0.5)], vec![("A", 0.5), ("B", 0.5)]];
    let r = run(&p, &["A".into(), "B".into()], &Fixed::new(w), &cfg(0.0, 39)).unwrap();
    assert_eq!(r.skipped, 1);
    near(r.nav[0], 1.0); // half in A, half cash on the first day
    near(r.nav[39], 1.0); // flat prices; the second rebalance adds B at 20 with the cash
    // the second rebalance puts the cash into B: turnover 0.5 / 2 on top of the first 0.5 / 2
    near(r.turnover_total, 0.25 + 0.25);
}

#[test]
fn volatility_does_not_count_the_entry_cost_as_a_return() {
    // The first value is 0.99 (the entry cost) and the value is flat after it: the volatility is 0.
    let days: Vec<i64> = (0..10).collect();
    let mut nav = vec![0.99; 10];
    let p = perf(&nav, &days);
    assert!(p.vol.abs() < 1e-12, "{}", p.vol);
    nav[5] = 1.0;
    assert!(perf(&nav, &days).vol > 0.0);
}

#[test]
fn equal_weight_holds_each_ticker_with_a_fresh_close() {
    use strategies::EqualWeight;
    let p = prices(vec![("SPY", series(40, |_| 50.0)), ("A", series(40, |_| 10.0)), ("B", series(40, |i| 20.0 + i as f64)), ("C", series(5, |_| 1.0))]);
    let u: Vec<String> = ["A", "B", "C"].iter().map(|t| t.to_string()).collect();
    let d = mapcheck::dates::parse(D0).unwrap();
    let w = EqualWeight.weights(&View::new(d + 20, &p), &u).unwrap(); // C last traded on day 4: stale
    assert_eq!(w, vec![("A".to_string(), 0.5), ("B".to_string(), 0.5)]);
    let r = run(&p, &u, &EqualWeight, &cfg(0.0, 39)).unwrap();
    assert!(r.fund.total > 0.0);
}

#[test]
fn view_refuses_the_rebalance_day_and_later() {
    let p = prices(vec![("A", series(10, |i| 100.0 + i as f64))]);
    let d = mapcheck::dates::parse(D0).unwrap() + 5;
    let v = View::new(d, &p);
    assert_eq!(v.closes("A").len(), 5);
    assert_eq!(v.last_close("A"), Some((d - 1, 104.0)));
    assert_eq!(v.close_asof("A", d - 1).unwrap(), Some((d - 1, 104.0)));
    assert!(v.close_asof("A", d).is_err());
    assert!(v.close_asof("A", d + 3).is_err());
}

/// A strategy that reads the price of the rebalance day.
struct Cheat;
impl Strategy for Cheat {
    fn name(&self) -> &str {
        "cheat"
    }
    fn weights(&self, v: &View, _: &[String]) -> Result<Vec<(String, f64)>, String> {
        v.close_asof("A", v.date())?;
        Ok(vec![("A".into(), 1.0)])
    }
}

#[test]
fn a_strategy_that_reads_the_rebalance_day_fails() {
    let p = prices(vec![("SPY", series(3, |_| 50.0)), ("A", series(3, |_| 100.0))]);
    let e = run(&p, &["A".into()], &Cheat, &cfg(0.0, 2)).unwrap_err();
    assert!(e.contains("look-ahead"), "{e}");
}

#[test]
fn weights_do_not_change_when_the_prices_of_the_rebalance_day_and_later_change() {
    use strategies::Momentum;
    // 30 tickers over 500 days; the strategy decides on day 450.
    let n = 500;
    let mk = |future: f64| -> Prices {
        let mut items = Vec::new();
        for k in 0..30i64 {
            let name: &'static str = Box::leak(format!("T{k:02}").into_boxed_str());
            items.push((name, series(n, move |i| if i >= 450 { future * 100.0 } else { 100.0 * (1.0 + 0.001 * (k + 1) as f64).powi(i as i32) })));
        }
        prices(items)
    };
    let universe: Vec<String> = (0..30).map(|k| format!("T{k:02}")).collect();
    let d = mapcheck::dates::parse(D0).unwrap() + 450;
    let (a, b) = (mk(1.0), mk(7.0));
    let wa = Momentum.weights(&View::new(d, &a), &universe).unwrap();
    let wb = Momentum.weights(&View::new(d, &b), &universe).unwrap();
    assert_eq!(wa, wb);
    assert_eq!(wa.len(), 6); // top quintile of 30
    assert_eq!(wa[0].0, "T24"); // the six highest drifts T24 to T29, in ticker order
}
