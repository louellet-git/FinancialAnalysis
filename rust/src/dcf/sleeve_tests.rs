//! Tests of `fa dcf sleeve` (`sleeve.rs`), written before the first run: the eligibility rules, the rank and its tie, the
//! skip of a failed name, the data cut, and that price points after the cut are not read.

use super::sleeve::*;
use crate::market::prices::PricePoint;

fn cand(t: &str, p50: Option<f64>, rev: f64, close: Option<f64>, dv: Option<f64>) -> Candidate {
    Candidate { ticker: t.into(), p50, base_revenue: rev, close, dollar_volume: dv }
}

#[test]
fn each_eligibility_rule_removes_a_name() {
    let ok = |t: &str, r: f64| cand(t, Some(r * 10.0), 1e9, Some(10.0), Some(20e6));
    let c = vec![
        ok("GOOD", 1.0),
        cand("NOVALUE", None, 1e9, Some(10.0), Some(20e6)),
        cand("NEG", Some(-1.0), 1e9, Some(10.0), Some(20e6)),
        cand("BIG", Some(50.0), 30e9, Some(10.0), Some(20e6)),
        cand("NOCLOSE", Some(50.0), 1e9, None, Some(20e6)),
        cand("CHEAP", Some(50.0), 1e9, Some(4.99), Some(20e6)),
        cand("THIN", Some(50.0), 1e9, Some(10.0), Some(9.99e6)),
        cand("SHORT", Some(50.0), 1e9, Some(10.0), None),
    ];
    let p = select(&c);
    assert_eq!(p.iter().map(|x| x.ticker.as_str()).collect::<Vec<_>>(), vec!["GOOD"]);
    assert_eq!(p[0].weight, 0.05);
}

#[test]
fn the_rank_is_p50_over_close_with_a_tie_by_ticker_and_twenty_names() {
    // 25 eligible names: ratio 25 - i; names B and A share the top ratio; a failed name with the highest ratio is skipped
    let mut c: Vec<Candidate> = (0..25).map(|i| cand(&format!("T{i:02}"), Some((25 - i) as f64 * 10.0), 1e9, Some(10.0), Some(20e6))).collect();
    c.push(cand("B", Some(300.0), 1e9, Some(10.0), Some(20e6)));
    c.push(cand("A", Some(300.0), 1e9, Some(10.0), Some(20e6)));
    c.push(cand("FAIL", Some(1e6), 1e9, Some(10.0), Some(1.0)));
    let p = select(&c);
    assert_eq!(p.len(), NAMES);
    assert_eq!((p[0].ticker.as_str(), p[1].ticker.as_str(), p[2].ticker.as_str()), ("A", "B", "T00"));
    assert_eq!(p[19].ticker, "T17");
    assert!(p.windows(2).all(|w| w[0].ratio >= w[1].ratio));
    assert_eq!(p.iter().map(|x| x.rank).collect::<Vec<_>>(), (1..=20).collect::<Vec<_>>());
}

#[test]
fn the_data_cut_is_the_trading_day_before_the_date() {
    let idx: Vec<(String, f64)> = ["2026-11-18", "2026-11-19", "2026-11-20", "2026-11-23"].iter().map(|d| (d.to_string(), 1.0)).collect();
    assert_eq!(data_cut(&idx, "2026-11-23").as_deref(), Some("2026-11-20"));
    assert_eq!(data_cut(&idx, "2026-11-21").as_deref(), Some("2026-11-20"));
    assert_eq!(data_cut(&idx, "2026-11-18"), None);
}

fn pt(d: &str, close: f64, volume: i64) -> PricePoint {
    PricePoint { date: d.into(), open: close, high: close, low: close, close, volume }
}

#[test]
fn points_after_the_cut_are_not_read() {
    let days: Vec<String> = (1..=25).map(|i| format!("2026-10-{i:02}")).collect();
    let base: Vec<PricePoint> = days.iter().enumerate().map(|(i, d)| pt(d, 10.0 + i as f64, 1_000_000)).collect();
    let cut = "2026-10-22";
    let (c0, v0) = close_and_volume(&base, cut);
    assert_eq!(c0, Some(31.0));
    // the 20 days 2026-10-03 to 2026-10-22: closes 12 to 31, dollar volume median (21 + 22) / 2 million
    assert_eq!(v0, Some(21.5e6));
    let mut later = base.clone();
    for p in later.iter_mut().filter(|p| p.date.as_str() > cut) {
        p.close = 1e6;
        p.volume = 0;
    }
    assert_eq!(close_and_volume(&later, cut), (c0, v0));
    // no close on the cut day: no close; fewer than 20 days: no volume
    assert_eq!(close_and_volume(&base, "2026-10-26").0, None);
    assert_eq!(close_and_volume(&base[..10], "2026-10-10").1, None);
}

#[test]
fn the_csv_has_the_header_of_the_order_task() {
    let p = select(&[cand("X", Some(20.0), 1e9, Some(10.0), Some(20e6))]);
    let s = csv("2026-12-01", &p);
    assert_eq!(s, "rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight\n2026-12-01,X,1,20.0000,10.0000,2.000000,1000000000,0.0500\n");
}
