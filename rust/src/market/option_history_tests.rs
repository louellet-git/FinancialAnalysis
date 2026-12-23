//! The tests of `option_history.rs`.

use super::*;
use crate::market::option_iv::black76;
use std::cell::Cell;

const R: f64 = 0.04;
const Q: f64 = 0.014;

/// A known surface: the volatility is `0.18 + 1.2 * ln(K/F)^2` (a smile), the same for a call and a put.
fn sigma(k: f64, f: f64) -> f64 {
    0.18 + 1.2 * (k / f).ln().powi(2)
}

fn forward(spot: f64, t: f64) -> f64 {
    spot * ((R - Q) * t).exp()
}

struct Synthetic {
    spots: Vec<(String, f64)>,
    count: Cell<usize>,
    /// The contract that has no trade on any day.
    silent: String,
}

impl Synthetic {
    fn new() -> Synthetic {
        let dates = ["2024-03-04", "2024-03-05", "2024-03-06", "2024-03-07", "2024-03-08"];
        Synthetic { spots: dates.iter().enumerate().map(|(i, d)| (d.to_string(), 500.0 + 2.0 * i as f64)).collect(), count: Cell::new(0), silent: "SPY240621C00500000".into() }
    }
    fn universe() -> Vec<Contract> {
        let mut v = Vec::new();
        for expiry in ["2024-03-15", "2024-04-19", "2024-06-21", "2025-06-20"] {
            for k in (350..=650).step_by(5) {
                for call in [true, false] {
                    v.push(Contract { symbol: format!("SPY{}{}{}{}{:08}", &expiry[2..4], &expiry[5..7], &expiry[8..10], if call { "C" } else { "P" }, k * 1000), expiry: expiry.into(), call, strike: k as f64 });
                }
            }
        }
        v
    }
}

impl OptionHistorySource for Synthetic {
    fn name(&self) -> &'static str {
        "synthetic"
    }
    fn bars_per_request(&self) -> usize {
        100
    }
    fn spot_closes(&self, _u: &str, from: &str, to: &str) -> Result<BTreeMap<String, f64>, String> {
        self.count.set(self.count.get() + 1);
        Ok(self.spots.iter().filter(|(d, _)| d.as_str() >= from && d.as_str() <= to).cloned().collect())
    }
    fn contracts(&self, _u: &str, q: &ContractQuery) -> Result<Vec<Contract>, String> {
        self.count.set(self.count.get() + 1);
        Ok(Self::universe().into_iter().filter(|c| c.expiry >= q.expiry_from && c.expiry <= q.expiry_to && c.strike >= q.strike_min && c.strike <= q.strike_max).collect())
    }
    fn closes(&self, contracts: &[Contract], from: &str, to: &str) -> Result<Vec<DayClose>, String> {
        self.count.set(self.count.get() + 1);
        let mut out = Vec::new();
        for c in contracts.iter().filter(|c| c.symbol != self.silent) {
            for (d, spot) in self.spots.iter().filter(|(d, _)| d.as_str() >= from && d.as_str() <= to) {
                let t = (parse_iso(&c.expiry).unwrap() - parse_iso(d).unwrap()) as f64 / 365.0;
                if t <= 0.0 {
                    continue;
                }
                let (f, df) = (forward(*spot, t), (-R * t).exp());
                out.push(DayClose { symbol: c.symbol.clone(), date: d.clone(), close: black76(c.call, f, c.strike, t, df, sigma(c.strike, f)), volume: 10.0 });
            }
        }
        Ok(out)
    }
    fn requests(&self) -> usize {
        self.count.get()
    }
}

fn flat_rate() -> impl FnMut(&str, f64) -> Result<f64, String> {
    |_, _| Ok(R)
}

#[test]
fn the_builder_recovers_the_known_surface_and_the_forward() {
    let src = Synthetic::new();
    let mut rate = flat_rate();
    let built = build_range(&src, "SPY", "2024-03-04", "2024-03-08", &Selection { max_days: 365, money_lo: 0.8, money_hi: 1.2 }, &mut rate).unwrap();
    assert_eq!(built.days.len(), 5);
    let day = &built.days[2];
    let snap = &day.snapshot;
    assert_eq!((snap.snapshot_date.as_str(), snap.spot_price), ("2024-03-06", Some(504.0)));
    assert_eq!(snap.quote_kind.as_deref(), Some("close"));
    assert_eq!(snap.source.as_deref(), Some("synthetic-history"));
    assert!(snap.quotes.iter().all(|q| q.bid.is_none() && q.ask.is_none() && q.last_price.is_some()));
    // The forward of each expiry is the true forward, from parity.
    for f in &day.forwards {
        let t = (parse_iso(&f.expiry).unwrap() - parse_iso("2024-03-06").unwrap()) as f64 / 365.0;
        assert!(f.from_parity, "{f:?}");
        assert!((f.forward - forward(504.0, t)).abs() < 2e-6, "{f:?} true {}", forward(504.0, t));
    }
    // The implied volatility of each usable quote is the volatility of the surface.
    let mut checked = 0;
    for q in &snap.quotes {
        let t = (parse_iso(&q.expiry).unwrap() - parse_iso("2024-03-06").unwrap()) as f64 / 365.0;
        let f = forward(504.0, t);
        match q.implied_volatility {
            Some(iv) => {
                assert!((iv - sigma(q.strike, f)).abs() < 5e-5, "{} iv {iv} true {}", q.contract_symbol, sigma(q.strike, f));
                checked += 1;
            }
            None => {
                // No volatility: deep in the money, or a price at the intrinsic value.
                let itm = if q.option_type == "call" { q.strike < f * 0.99 } else { q.strike > f * 1.01 };
                let p = q.last_price.unwrap();
                let intrinsic = if q.option_type == "call" { (f - q.strike).max(0.0) } else { (q.strike - f).max(0.0) };
                assert!(itm || p <= intrinsic * (-R * t).exp() + 1e-9, "{} has no volatility", q.contract_symbol);
            }
        }
    }
    assert!(checked > 100, "{checked}");
    // The metrics of the live code run on the snapshot: the ATM volatility is near the smile minimum.
    let metrics = super::super::options::compute_chain_metrics(snap);
    let atm = metrics.expiries[0].atm_iv.unwrap();
    assert!((atm - 0.18).abs() < 0.01, "{atm}");
}

#[test]
fn selection_and_no_trade_filter() {
    let src = Synthetic::new();
    let mut rate = flat_rate();
    let built = build_range(&src, "SPY", "2024-03-04", "2024-03-08", &Selection { max_days: 200, money_lo: 0.9, money_hi: 1.1 }, &mut rate).unwrap();
    let snap = &built.days[0].snapshot;
    assert!(snap.quotes.iter().all(|q| q.expiry != "2025-06-20"), "an expiry beyond 200 days is out");
    assert!(snap.quotes.iter().all(|q| q.strike >= 500.0 * 0.9 && q.strike <= 500.0 * 1.1), "strikes in the moneyness range of the date");
    assert!(snap.quotes.iter().all(|q| q.contract_symbol != "SPY240621C00500000"), "a contract with no trade has no row");
    assert!(built.contracts_listed > built.contracts_with_bars);
    // A contract that expires on the date, or has volume 0, is out.
    let c = Contract { symbol: "SPY240304C00500000".into(), expiry: "2024-03-04".into(), call: true, strike: 500.0 };
    let c2 = Contract { symbol: "SPY240315C00500000".into(), expiry: "2024-03-15".into(), call: true, strike: 500.0 };
    let mut rate = flat_rate();
    let built = day_snapshot("x", "SPY", "2024-03-04", 500.0, &[(&c, 1.0, 5.0), (&c2, 5.0, 0.0)], &Selection::default(), &mut rate).unwrap();
    assert!(built.snapshot.quotes.is_empty());
    // With no parity pair the forward is spot / discount factor, and the note says so.
    let c3 = Contract { symbol: "SPY240315C00510000".into(), expiry: "2024-03-15".into(), call: true, strike: 510.0 };
    let built = day_snapshot("x", "SPY", "2024-03-04", 500.0, &[(&c3, 3.0, 5.0)], &Selection::default(), &mut rate).unwrap();
    assert!(!built.forwards[0].from_parity);
    assert!(built.snapshot.note.unwrap().contains("parity for 0 of 1"));
}

#[test]
fn a_range_of_dates_costs_one_set_of_requests_and_not_one_for_each_date() {
    let mut rate = flat_rate();
    let sel = Selection { max_days: 365, money_lo: 0.8, money_hi: 1.2 };
    let range = Synthetic::new();
    build_range(&range, "SPY", "2024-03-04", "2024-03-08", &sel, &mut rate).unwrap();
    let per_date = Synthetic::new();
    for (d, _) in &per_date.spots {
        build_range(&per_date, "SPY", d, d, &sel, &mut rate).unwrap();
    }
    // 1 underlying request + 1 contract request + ceil(contracts / 100) requests of closes. The window has 3 expiries
    // (the 2025 expiry is out) and 43 strikes: 258 contracts, 3 batches. Each single date repeats the same 5 requests.
    assert!(Synthetic::universe().len() > 100);
    assert_eq!(range.requests(), 2 + 3);
    assert_eq!(per_date.requests(), 5 * (2 + 3), "each date asks again for the underlying, the list and every batch");
}

#[test]
fn a_rate_error_stops_the_build() {
    let src = Synthetic::new();
    let mut bad = |_: &str, _: f64| -> Result<f64, String> { Err("no curve".into()) };
    assert_eq!(build_range(&src, "SPY", "2024-03-04", "2024-03-08", &Selection::default(), &mut bad).unwrap_err(), "no curve");
}

#[test]
fn adjusted_roots_are_not_in_the_surface() {
    let a = ContractInfo { symbol: "SPY240419C00500000".into(), expiry: "2024-04-19".into(), call: true, strike: 500.0, open_interest: None };
    let b = ContractInfo { symbol: "SPY1240419C00500000".into(), expiry: "2024-04-19".into(), call: true, strike: 500.0, open_interest: None };
    assert!(contract_from_info("spy", &a).is_some());
    assert!(contract_from_info("SPY", &b).is_none());
}

#[test]
fn index_roots_and_contracts() {
    let info = |sym: &str| ContractInfo { symbol: sym.into(), expiry: "2026-11-20".into(), call: true, strike: 6500.0, open_interest: None };
    // Real symbols of the Alpaca list (2026-11-20): the monthly root, the weekly root, and a root that is not in the surface.
    assert!(contract_from_info("SPX", &info("SPX261120C06500000")).is_some());
    assert!(contract_from_info("SPX", &info("SPXW261123C03000000")).is_some());
    assert!(contract_from_info("SPX", &info("SPXO261118C06300000")).is_none());
    assert!(contract_from_info("VIX", &info("VIXW261124C00010000")).is_some());
    assert!(contract_from_info("SPY", &info("SPXW261123C03000000")).is_none(), "a stock has its own root only");
    assert_eq!(roots_of("spx"), ["SPX", "SPXW"]);
    assert_eq!(roots_of("spy"), ["SPY"]);
}

#[test]
fn index_candidates_follow_the_symbol_rules() {
    // 2024-06-17 (Monday) to 2024-06-21 (Friday, the third Friday): SPXW on four days, SPX on the third Friday.
    let c = index_candidates("SPX", "2024-06-17", "2024-06-21", 5300.0, 5310.0);
    assert_eq!(c.len(), 5 * 3 * 2, "5 days, strikes 5300 5305 5310, call and put");
    assert!(c.iter().any(|x| x.symbol == "SPXW240617C05300000"));
    assert!(c.iter().any(|x| x.symbol == "SPX240621P05310000"));
    assert!(!c.iter().any(|x| x.symbol.starts_with("SPXW240621")));
    assert!(index_candidates("SPX", "2024-06-22", "2024-06-23", 5300.0, 5310.0).is_empty(), "a weekend has no expiry");
    // VIX: Wednesdays. 2024-07-17 is 30 days before the third Friday 2024-08-16: the monthly root.
    let v = index_candidates("VIX", "2024-07-15", "2024-07-24", 12.0, 13.0);
    assert!(v.iter().any(|x| x.symbol == "VIX240717C00012500"), "monthly");
    assert!(v.iter().any(|x| x.symbol == "VIXW240724P00013000"), "weekly");
    assert!(v.iter().all(|x| x.expiry == "2024-07-17" || x.expiry == "2024-07-24"));
    assert!(index_candidates("XYZ", "2024-06-17", "2024-06-21", 1.0, 2.0).is_empty());
}

#[test]
fn vix_history_file_and_level_errors() {
    let text = "DATE,OPEN,HIGH,LOW,CLOSE\n06/06/2024,12.9,13.1,12.2,12.4\n06/07/2024,12.690000,13.080000,12.110000,12.220000\n06/10/2024,12.0,12.5,11.9,12.1\nbad line\n";
    let m = parse_vix_history(text, "2024-06-06", "2024-06-07").unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(m["2024-06-07"], 12.22);
    // No level: a clear text, never a range of numbers that are not numbers.
    let sel = Selection::default();
    let e = contract_query("alpaca", "SPX", &BTreeMap::new(), "2024-06-07", "2024-06-07", &sel).unwrap_err();
    assert!(e.contains("no level of SPX") && !e.contains("NaN") && !e.contains("inf"), "{e}");
    assert!(contract_query("alpaca", "VIX", &BTreeMap::new(), "2024-06-07", "2024-06-07", &sel).unwrap_err().contains("fa sync --only vix"));
    let bad: BTreeMap<String, f64> = [("2024-06-07".to_string(), f64::NAN)].into();
    assert!(contract_query("alpaca", "SPX", &bad, "2024-06-07", "2024-06-07", &sel).unwrap_err().contains("not a price"));
    let ok: BTreeMap<String, f64> = [("2024-06-07".to_string(), 100.0)].into();
    let q = contract_query("alpaca", "XYZ", &ok, "2024-06-07", "2024-06-07", &sel).unwrap();
    assert_eq!((q.strike_min, q.strike_max, q.expiry_to.as_str()), (90.0, 110.0, "2024-10-05"));
}

#[test]
fn a_chain_with_bid_and_ask_and_no_volatility_gets_forward_level_and_volatility() {
    // An index chain with no level and no implied volatility: bid and ask are tight mids of a known Black-76 surface.
    let (f, days) = (7050.0, 7);
    let t = days as f64 / 365.0;
    let df = (-0.04f64 * t).exp();
    let mut quotes = Vec::new();
    for k in (6800..=7300).step_by(25) {
        for call in [true, false] {
            let p = black76(call, f, k as f64, t, df, 0.16);
            quotes.push(OptionQuote { contract_symbol: format!("SPXW261127{}{:08}", if call { "C" } else { "P" }, k * 1000), option_type: if call { "call" } else { "put" }.into(), expiry: "2026-11-27".into(), strike: k as f64, last_price: None, bid: Some(p - 0.05), ask: Some(p + 0.05), volume: None, open_interest: None, implied_volatility: None, in_the_money: None });
        }
    }
    let mut snap = OptionChainSnapshot { ticker: "SPX".into(), snapshot_date: "2026-11-20".into(), spot_price: None, quotes, source: None, feed: None, quote_kind: None, note: None, snapshot_time: None };
    let mut rate = flat_rate();
    let fill = fill_from_mids(&mut snap, &mut rate).unwrap();
    assert_eq!((fill.expiries, fill.expiries_with_parity), (1, 1));
    let spot = snap.spot_price.expect("a level from parity");
    assert!((spot - f).abs() < 0.2, "{spot}");
    assert!(fill.filled > 20, "{}", fill.filled);
    for q in snap.quotes.iter().filter(|q| q.implied_volatility.is_some()) {
        assert!((q.implied_volatility.unwrap() - 0.16).abs() < 0.005, "{} {:?}", q.contract_symbol, q.implied_volatility);
    }
    // A quote that has a volatility keeps it.
    snap.quotes[0].implied_volatility = Some(0.5);
    snap.spot_price = None;
    fill_from_mids(&mut snap, &mut rate).unwrap();
    assert_eq!(snap.quotes[0].implied_volatility, Some(0.5));
}

/// Prices (strike, call, put) with put-call parity for the forward `f`: C - P = df * (F - K), so K + (C - P) / df = F.
fn parity_prices(f: f64, df: f64) -> Vec<(f64, f64, f64)> {
    (6980..=7040).step_by(10).map(|k| (k as f64, 100.0 + df * (f - k as f64), 100.0)).collect()
}

fn occ(root: &str, k: f64, call: bool) -> String {
    format!("{root}261218{}{:08}", if call { "C" } else { "P" }, (k * 1000.0) as i64)
}

#[test]
fn occ_root_is_the_text_before_the_last_15_characters() {
    assert_eq!(occ_root("SPXW261218C07000000"), "SPXW");
    assert_eq!(occ_root("SPX261218P07000000"), "SPX");
    assert_eq!(occ_root("SPY240419C00500000"), "SPY");
    assert_eq!(occ_root("SPY   240419C00500000"), "SPY", "padded OCC form");
    assert_eq!(occ_root("SPY1260117C00500000"), "SPY1", "adjusted root");
    assert_eq!(occ_root("BAD"), "");
    assert_eq!(occ_root("SPX2612xxC07000000"), "");
}

#[test]
fn fill_from_mids_keeps_two_roots_of_one_expiry_apart() {
    // 2026-11-20 to 2026-12-18 (a third Friday): 28 days. SPX has the forward 7000, SPXW the forward 7010, same strikes.
    let df = (-R * 28.0 / 365.0).exp();
    let mut quotes = Vec::new();
    for (root, f) in [("SPX", 7000.0), ("SPXW", 7010.0)] {
        for (k, c, p) in parity_prices(f, df) {
            for (call, m) in [(true, c), (false, p)] {
                quotes.push(OptionQuote { contract_symbol: occ(root, k, call), option_type: if call { "call" } else { "put" }.into(), expiry: "2026-12-18".into(), strike: k, last_price: None, bid: Some(m - 0.05), ask: Some(m + 0.05), volume: None, open_interest: None, implied_volatility: None, in_the_money: None });
            }
        }
    }
    let mut snap = OptionChainSnapshot { ticker: "SPX".into(), snapshot_date: "2026-11-20".into(), spot_price: None, quotes, source: None, feed: None, quote_kind: None, note: None, snapshot_time: None };
    let mut rate = flat_rate();
    let fill = fill_from_mids(&mut snap, &mut rate).unwrap();
    assert_eq!((fill.expiries, fill.expiries_with_parity), (2, 2), "two series, not one expiry");
    // The same strike gives a different volatility in each series: each has its own forward.
    let t28 = 28.0 / 365.0;
    let iv_of = |root: &str| snap.quotes.iter().find(|q| q.contract_symbol == occ(root, 6980.0, false)).unwrap().implied_volatility.unwrap();
    let (iv_x, iv_w) = (iv_of("SPX"), iv_of("SPXW"));
    assert!((iv_x - implied_vol(false, 100.0, 7000.0, 6980.0, t28, df).unwrap()).abs() < 1e-5, "SPX {iv_x}");
    assert!((iv_w - implied_vol(false, 100.0, 7010.0, 6980.0, t28, df).unwrap()).abs() < 1e-5, "SPXW {iv_w}");
    assert!((iv_x - iv_w).abs() > 1e-3, "{iv_x} {iv_w}");
    // 28 days is beyond the 10 days of the level, so no level; the forwards show in the volatilities: a put at the forward
    // of its own root has the volatility of its own price, so the check is on the level of a nearer expiry below.
    assert_eq!(fill.level_from, None);
    // The same chain with the expiry 7 days away: the level is the forward of the first root in the order of the keys (SPX).
    let mut near = snap.clone();
    near.snapshot_date = "2026-12-11".into();
    near.spot_price = None;
    let df7 = (-R * 7.0 / 365.0).exp();
    for q in &mut near.quotes {
        let root = occ_root(&q.contract_symbol);
        let f = if root == "SPX" { 7000.0 } else { 7010.0 };
        let (_, c, p) = parity_prices(f, df7).into_iter().find(|x| x.0 == q.strike).unwrap();
        let m = if q.option_type == "call" { c } else { p };
        q.bid = Some(m - 0.05);
        q.ask = Some(m + 0.05);
        q.implied_volatility = None;
    }
    let fill = fill_from_mids(&mut near, &mut rate).unwrap();
    assert_eq!((fill.expiries, fill.expiries_with_parity), (2, 2));
    let (root, expiry, n, f) = fill.level_from.clone().unwrap();
    assert_eq!((root.as_str(), expiry.as_str(), n), ("SPX", "2026-12-18", 7));
    assert!((f - 7000.0).abs() < 1e-6, "SPX forward {f}");
    // Each root alone gives its own forward: remove SPX and the level is the SPXW forward.
    let mut only_w = near.clone();
    only_w.quotes.retain(|q| occ_root(&q.contract_symbol) == "SPXW");
    only_w.spot_price = None;
    let fill = fill_from_mids(&mut only_w, &mut rate).unwrap();
    let (root, _, _, f) = fill.level_from.unwrap();
    assert_eq!(root, "SPXW");
    assert!((f - 7010.0).abs() < 1e-6, "SPXW forward {f}");
}

#[test]
fn day_snapshot_gives_one_forward_for_each_root_of_an_expiry() {
    let df = (-R * 28.0 / 365.0).exp();
    let mut contracts = Vec::new();
    for (root, f) in [("SPX", 7000.0), ("SPXW", 7010.0)] {
        for (k, c, p) in parity_prices(f, df) {
            for (call, m) in [(true, c), (false, p)] {
                contracts.push((Contract { symbol: occ(root, k, call), expiry: "2026-12-18".into(), call, strike: k }, m, 5.0));
            }
        }
    }
    let entries: Vec<(&Contract, f64, f64)> = contracts.iter().map(|(c, m, v)| (c, *m, *v)).collect();
    let mut rate = flat_rate();
    let built = day_snapshot("x", "SPX", "2026-11-20", 7000.0, &entries, &Selection::default(), &mut rate).unwrap();
    assert_eq!(built.forwards.len(), 2);
    let (a, b) = (&built.forwards[0], &built.forwards[1]);
    assert_eq!((a.root.as_str(), b.root.as_str()), ("SPX", "SPXW"));
    assert!(a.from_parity && b.from_parity);
    assert!((a.forward - 7000.0).abs() < 1e-5, "{a:?}");
    assert!((b.forward - 7010.0).abs() < 1e-5, "{b:?}");
    assert!(built.snapshot.note.unwrap().contains("parity for 2 of 2 series"));
    assert_eq!(built.snapshot.quotes.len(), entries.len(), "no quote is lost");
}

#[test]
fn a_stock_chain_has_one_series_for_each_expiry() {
    let src = Synthetic::new();
    let mut rate = flat_rate();
    let built = build_range(&src, "SPY", "2024-03-04", "2024-03-04", &Selection { max_days: 200, money_lo: 0.9, money_hi: 1.1 }, &mut rate).unwrap();
    let f = &built.days[0].forwards;
    assert_eq!(f.len(), 3, "three expiries in 200 days");
    assert!(f.iter().all(|x| x.root == "SPY"));
    let mut e: Vec<&str> = f.iter().map(|x| x.expiry.as_str()).collect();
    e.dedup();
    assert_eq!(e.len(), 3);
}

#[test]
fn the_plan_line_comes_before_the_closes() {
    struct Spy(Synthetic, std::cell::RefCell<Vec<String>>);
    impl OptionHistorySource for Spy {
        fn name(&self) -> &'static str {
            "spy"
        }
        fn bars_per_request(&self) -> usize {
            500
        }
        fn spot_closes(&self, u: &str, f: &str, t: &str) -> Result<BTreeMap<String, f64>, String> {
            self.0.spot_closes(u, f, t)
        }
        fn contracts(&self, u: &str, q: &ContractQuery) -> Result<Vec<Contract>, String> {
            self.0.contracts(u, q)
        }
        fn closes(&self, c: &[Contract], f: &str, t: &str) -> Result<Vec<DayClose>, String> {
            assert!(!self.1.borrow().is_empty(), "the plan is announced first");
            self.0.closes(c, f, t)
        }
        fn requests(&self) -> usize {
            self.0.requests()
        }
        fn announce(&self, line: &str) {
            self.1.borrow_mut().push(line.to_string());
        }
    }
    let src = Spy(Synthetic::new(), Default::default());
    let mut rate = flat_rate();
    build_range(&src, "SPY", "2024-03-04", "2024-03-04", &Selection::default(), &mut rate).unwrap();
    let lines = src.1.borrow();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("contracts (expiry 2024-03-04 to 2024-07-02") && lines[0].contains("requests of closes"), "{}", lines[0]);
}
