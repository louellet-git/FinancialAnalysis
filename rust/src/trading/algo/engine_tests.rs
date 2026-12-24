//! The tests of `engine.rs`.

use super::*;

/// A strategy with a fixed script: (read_ms, intent).
struct Script(Vec<(i64, Intent)>);
impl Strategy for Script {
    fn name(&self) -> &'static str {
        "script"
    }
    fn params(&self) -> String {
        String::new()
    }
    fn on_input(&mut self, i: &Input, _pos: i64) -> Vec<Intent> {
        self.0.iter().filter(|(m, _)| *m == i.read_ms).map(|(_, x)| *x).collect()
    }
}

const T0: i64 = 1_790_000_000_000; // 2026-09-21 14:13:20 UTC = 10:13:20 New York, inside the session
fn inp(ms: i64, bid: f64, ask: f64) -> Input {
    Input { quote_ms: ms - 50, read_ms: ms, symbol: "SPY".into(), bid, ask, kind: "quote".into() }
}
fn cfg() -> Config {
    Config { max_pos: 100, long_only: false, max_loss: 1000.0, spread_share: 1.0, latency_ms: 0, fee: 0.01, until_secs: 15 * 3600 + 55 * 60, stop_file: std::env::temp_dir().join("fa-algo-no-such-stop-file"), kill_file: None, feed: "test".into() }
}
fn buy(q: i64) -> Intent {
    Intent { side: Side::Buy, qty: q, limit: None }
}
fn sell(q: i64) -> Intent {
    Intent { side: Side::Sell, qty: q, limit: None }
}

#[test]
fn buy_at_ask_sell_at_bid_with_fees_and_never_at_the_deciding_input() {
    let mut e = Engine::new(cfg(), Script(vec![(T0, buy(10)), (T0 + 1000, sell(10))]), None);
    e.on_input(&inp(T0, 99.90, 100.10)); // decision, latency 0: still no fill on this input
    assert_eq!(e.position(), 0);
    e.on_input(&inp(T0 + 500, 99.90, 100.10)); // buy 10 at 100.10, fee 0.10
    assert_eq!(e.position(), 10);
    e.on_input(&inp(T0 + 1000, 100.40, 100.60)); // decision to sell
    e.on_input(&inp(T0 + 1500, 100.40, 100.60)); // sell 10 at 100.40, fee 0.10
    assert_eq!(e.position(), 0);
    let s = e.finish();
    // net = -1001.0 - 0.1 + 1004.0 - 0.1 = 2.8 ; gross = 3.0
    assert!((s.pnl_net - 2.8).abs() < 1e-9, "{}", s.pnl_net);
    assert!((s.pnl_gross - 3.0).abs() < 1e-9);
    assert!((s.fees - 0.2).abs() < 1e-9);
    assert_eq!((s.fills, s.decisions), (2, 2));
    assert!(s.text().contains("(simulated)") && s.text().contains("not the NBBO") && s.text().contains("feed: test"));
    assert_eq!(s.to_json()["config"]["max_pos"], 100);
}

#[test]
fn spread_share_half_fills_between_mid_and_ask() {
    let mut c = cfg();
    c.spread_share = 0.5;
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    e.on_input(&inp(T0, 99.90, 100.10));
    e.on_input(&inp(T0 + 100, 99.90, 100.10));
    let fill = e.journal.iter().find(|v| v["kind"] == "fill").unwrap();
    assert!((fill["fill_price"].as_f64().unwrap() - 100.05).abs() < 1e-9);
}

#[test]
fn latency_fills_on_a_later_input() {
    let mut c = cfg();
    c.latency_ms = 500;
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    e.on_input(&inp(T0, 99.90, 100.10));
    e.on_input(&inp(T0 + 400, 99.90, 100.10));
    assert_eq!(e.position(), 0);
    e.on_input(&inp(T0 + 600, 100.90, 101.10)); // fills at the ask of THIS input
    assert_eq!(e.position(), 10);
    let fill = e.journal.iter().find(|v| v["kind"] == "fill").unwrap();
    assert_eq!(fill["latency_ms"], 600);
    assert!((fill["fill_price"].as_f64().unwrap() - 101.10).abs() < 1e-9);
}

fn bar(ms: i64, px: f64, kind: &str) -> Input {
    Input { quote_ms: ms, read_ms: ms, symbol: "SPY".into(), bid: px - 0.005, ask: px + 0.005, kind: kind.into() }
}

#[test]
fn bar_mode_fills_at_the_next_bar_open_for_any_latency() {
    let t = T0;
    let day = [bar(t, 100.0, "bar"), bar(t, 100.8, "bar_open"), bar(t + 300_000, 101.0, "bar")];
    for latency in [0, 250, 5000] {
        let mut c = cfg();
        c.latency_ms = latency;
        c.fee = 0.0;
        let mut e = Engine::new(c, Script(vec![(t, buy(10))]), None);
        e.on_input(&day[0]);
        assert_eq!(e.position(), 0, "a bar close never fills (latency {latency})");
        e.on_input(&day[1]);
        assert_eq!(e.position(), 10);
        let fill = e.journal.iter().find(|v| v["kind"] == "fill").unwrap();
        assert!((fill["fill_price"].as_f64().unwrap() - 100.805).abs() < 1e-9, "the ask of the next open");
        assert_eq!((fill["input_kind"].as_str().unwrap(), fill["latency_ms"].as_i64().unwrap()), ("bar_open", 0));
        // The strategy did not see the open input: only one decision exists.
        e.on_input(&day[2]);
        assert_eq!(e.finish().decisions, 1);
    }
}

#[test]
fn limit_cancels_when_broken() {
    let mut e = Engine::new(cfg(), Script(vec![(T0, Intent { side: Side::Buy, qty: 5, limit: Some(100.0) })]), None);
    e.on_input(&inp(T0, 99.90, 100.10));
    e.on_input(&inp(T0 + 100, 99.90, 100.10));
    assert_eq!(e.position(), 0);
    assert!(e.journal.iter().any(|v| v["kind"] == "cancel"));
}

#[test]
fn max_position_clips_and_rejects() {
    let mut e = Engine::new(cfg(), Script(vec![(T0, buy(80)), (T0 + 1000, buy(80)), (T0 + 2000, buy(10))]), None);
    e.on_input(&inp(T0, 99.9, 100.1));
    e.on_input(&inp(T0 + 1000, 99.9, 100.1)); // the first order fills; the second is clipped to 20
    assert_eq!(e.position(), 80);
    e.on_input(&inp(T0 + 2000, 99.9, 100.1)); // the clipped order fills (100); a buy of 10 is rejected
    assert_eq!(e.position(), 100);
    let s = e.finish();
    assert_eq!(s.rejected, 1);
    assert_eq!(e.decisions()[1].qty, 20);
}

#[test]
fn long_only_rejects_a_sell_that_makes_the_position_negative() {
    let mut c = cfg();
    c.long_only = true;
    let mut e = Engine::new(c, Script(vec![(T0, sell(5)), (T0 + 1000, buy(5)), (T0 + 2000, sell(5)), (T0 + 3000, sell(1))]), None);
    for k in 0..5 {
        e.on_input(&inp(T0 + k * 1000, 99.9, 100.1));
    }
    let s = e.finish();
    assert_eq!((s.decisions, s.rejected), (2, 2), "the first and the last sell are rejected");
    assert!(e.journal.iter().any(|v| v["kind"] == "reject" && v["reason"] == "long only"));
}

#[test]
fn max_loss_flattens_and_stops() {
    let mut c = cfg();
    c.max_loss = 50.0;
    c.fee = 0.0;
    let mut e = Engine::new(c, Script(vec![(T0, buy(100))]), None);
    assert!(e.on_input(&inp(T0, 99.9, 100.1)));
    assert!(e.on_input(&inp(T0 + 1000, 99.9, 100.1))); // long 100 at 100.10, mid 100.0: -10
    assert!(e.on_input(&inp(T0 + 2000, 99.7, 99.9))); // mid 99.8: -30
    assert!(!e.on_input(&inp(T0 + 3000, 99.5, 99.7))); // mid 99.6: -50 -> stop
    assert_eq!(e.position(), 0);
    assert_eq!(e.stopped, Some(Stop::MaxLoss));
    assert!(!e.on_input(&inp(T0 + 4000, 99.5, 99.7)));
    let s = e.finish();
    assert!((s.pnl_net - -60.0).abs() < 1e-6, "{}", s.pnl_net); // sold at the bid 99.5
    assert!(s.text().contains("approximate"));
}

#[test]
fn until_stops_and_flattens() {
    let mut c = cfg();
    // T0 is 10:13:20 New York (EDT); stop at 10:14.
    c.until_secs = 10 * 3600 + 14 * 60;
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    assert!(e.on_input(&inp(T0, 99.9, 100.1)));
    assert!(e.on_input(&inp(T0 + 1000, 99.9, 100.1)));
    assert_eq!(e.position(), 10);
    assert!(!e.on_input(&inp(T0 + 41_000, 99.9, 100.1))); // 10:14:01
    assert_eq!((e.position(), e.stopped), (0, Some(Stop::Until)));
}

/// The 15:55 New York stop across the two time changes of 2026 (EST is UTC-5, EDT is UTC-4).
#[test]
fn the_end_time_follows_new_york_time_across_dst() {
    use crate::trading::calendar::days_from_civil;
    // (date, UTC hour of 15:55 New York)
    for (y, m, d, utc_hour) in [(2026, 3, 6, 20), (2026, 3, 9, 19), (2026, 10, 30, 19), (2026, 11, 2, 20)] {
        let t = days_from_civil(y, m, d) as i64 * 86_400_000 + utc_hour * 3_600_000 + 55 * 60_000;
        let mut e = Engine::new(cfg(), Script(vec![]), None);
        assert!(e.on_input(&inp(t - 1000, 99.9, 100.1)), "{y}-{m}-{d}: 15:54:59 runs");
        assert!(!e.on_input(&inp(t, 99.9, 100.1)), "{y}-{m}-{d}: 15:55:00 stops");
        assert_eq!(e.stopped, Some(Stop::Until));
    }
}

#[test]
fn kill_file_flattens_and_stops() {
    let path = std::env::temp_dir().join(format!("fa-algo-stop-{}", std::process::id()));
    let mut c = cfg();
    c.stop_file = path.clone();
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    assert!(e.on_input(&inp(T0, 99.9, 100.1)));
    assert!(e.on_input(&inp(T0 + 1000, 99.9, 100.1)));
    assert_eq!(e.position(), 10);
    std::fs::write(&path, "stop").unwrap();
    let go = e.on_input(&inp(T0 + 2000, 99.9, 100.1));
    std::fs::remove_file(&path).unwrap();
    assert!(!go);
    assert_eq!((e.position(), e.stopped), (0, Some(Stop::Kill)));
}

#[test]
fn the_committed_kill_file_flattens_and_stops_like_the_stop_file() {
    let path = std::env::temp_dir().join(format!("fa-algo-kill-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut c = cfg();
    c.kill_file = Some(path.clone());
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    assert!(e.on_input(&inp(T0, 99.9, 100.1)));
    assert!(e.on_input(&inp(T0 + 1000, 99.9, 100.1)));
    std::fs::write(&path, "kill").unwrap();
    let go = e.on_input(&inp(T0 + 2000, 99.9, 100.1));
    std::fs::remove_file(&path).unwrap();
    assert!(!go);
    assert_eq!((e.position(), e.stopped), (0, Some(Stop::Kill)));
}

#[test]
fn a_start_position_can_be_sold_by_the_rule_and_long_only_stays() {
    let mut c = cfg();
    c.long_only = true;
    let mut e = Engine::new(c, Script(vec![(T0, sell(1)), (T0 + 5000, sell(1))]), None).with_start_position(1, 100.0);
    assert_eq!(e.position(), 1);
    assert!(e.on_input(&inp(T0, 99.9, 100.1)));
    assert!(e.on_input(&inp(T0 + 1000, 100.9, 101.1))); // the sell fills at the bid 100.9
    assert_eq!(e.position(), 0);
    assert!(e.on_input(&inp(T0 + 5000, 100.9, 101.1))); // a second sell would be short: refused
    assert_eq!(e.decisions().len(), 1);
    let s = e.finish();
    assert!((s.pnl_gross - 0.9).abs() < 1e-9 && s.rejected == 1, "{} {}", s.pnl_gross, s.rejected);
}

#[test]
fn drawdown_and_latency_summary() {
    let mut c = cfg();
    c.fee = 0.0;
    let mut e = Engine::new(c, Script(vec![(T0, buy(10))]), None);
    e.on_input(&inp(T0, 100.0, 100.0));
    e.on_input(&inp(T0 + 1000, 100.0, 100.0)); // long 10 at 100
    e.on_input(&inp(T0 + 2000, 102.0, 102.0)); // +20
    e.on_input(&inp(T0 + 3000, 99.0, 99.0)); // -10, drawdown 30
    let s = e.finish();
    assert!((s.max_drawdown - 30.0).abs() < 1e-9);
    assert!(s.compute_p99_ms >= s.compute_median_ms);
}
