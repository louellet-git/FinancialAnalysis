//! The tests of `sleeve_report.rs`.

use super::super::panel::{check_use, Header};
use super::super::Prices;
use super::*;

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

/// An eligible candidate; the ratio is `ratio`.
fn cand(t: &str, ratio: f64) -> Candidate {
    Candidate { ticker: t.into(), p50: Some(ratio * 10.0), base_revenue: 1e9, close: Some(10.0), dollar_volume: Some(20e6) }
}

fn no_flags(_: &str) -> sleeve::CheckResult {
    (Vec::new(), Vec::new())
}

fn names(p: &DatePlan) -> Vec<&str> {
    p.selection.picks.iter().map(|x| x.ticker.as_str()).collect()
}

fn row(t: &str, close_day: &str, p50: f64, rev: Option<f64>, dv: Option<f64>) -> PanelRow {
    PanelRow { date: d("2020-03-20"), ticker: t.into(), close_day: d(close_day), close: 10.0, p50, score: p50 / 10.0, accession: String::new(), fcf_yield: None, earnings_yield: None, book_to_price: None, p10: None, p25: None, p75: None, p90: None, mean: None, base_revenue: rev, dollar_volume_med20: dv }
}

/// 25 names T00 to T24 with the ratio 25 - i (T00 the highest).
fn field() -> Vec<Candidate> {
    (0..25).map(|i| cand(&format!("T{i:02}"), (25 - i) as f64)).collect()
}

#[test]
fn contributions_sum_by_name_over_two_periods_and_by_name_in_2026() {
    let (d1, d2, d3) = (d("2025-11-20"), d("2026-03-20"), d("2026-05-20"));
    let prices = Prices(BTreeMap::from([
        ("A".to_string(), vec![(d1, 10.0), (d2, 12.0), (d3, 99.0)]),
        ("B".to_string(), vec![(d1, 20.0), (d2, 22.0), (d3, 20.9)]),
        ("C".to_string(), vec![(d2, 50.0), (d3, 60.0)]),
    ]));
    let bench = [(d1, 1.0), (d2, 1.1), (d3, 1.21)];
    let holdings = vec![(d1, vec![("A".to_string(), 0.5), ("B".to_string(), 0.5)]), (d2, vec![("B".to_string(), 0.4), ("C".to_string(), 0.6)])];
    let c = contributions(&holdings, &prices, &bench, d3);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
    // period 1: bench +10%; A 0.5 x (20% - 10%) = 0.05, B 0.5 x (10% - 10%) = 0
    // period 2: bench +10%; B 0.4 x (-5% - 10%) = -0.06, C 0.6 x (20% - 10%) = 0.06
    assert!(near(c.all["A"], 0.05) && near(c.all["B"], -0.06) && near(c.all["C"], 0.06), "{c:?}");
    assert!(near(c.all.values().sum::<f64>(), 0.05));
    assert_eq!(c.y2026.keys().map(String::as_str).collect::<Vec<_>>(), ["B", "C"]);
    assert!(near(c.y2026["B"], -0.06) && near(c.y2026["C"], 0.06));
    let t = contributions_text(&c);
    assert!(t.contains("CONTRIBUTIONS BY NAME (arithmetic, a description)"));
    assert!(t.contains("3 names held; the sum of all contributions +5.00% (before the cost of the sleeve"), "{t}");
    assert!(!t.contains("the same periods from the NAV"), "no NAV line when it is not computed");
    // MIN-1 of the gate: the NAV line and the difference. Sleeve NAV 1.0 -> 1.14 -> 1.254 (+14%, +10%); bench +10%, +10%:
    // NAV excess 0.04 + 0.00 = 0.04; contributions 0.05; difference +1.00%
    let nav = [(d1, 1.0), (d2, 1.14), (d3, 1.254)];
    assert!((period_nav_excess(&[d1, d2], &nav, &bench, d3) - 0.04).abs() < 1e-12);
    let t2 = contributions_text(&Contrib { nav_excess: Some(period_nav_excess(&[d1, d2], &nav, &bench, d3)), ..c.clone() });
    assert!(t2.contains("the same periods from the NAV (after the cost of the sleeve): +4.00%; the difference +1.00%"), "{t2}");
    assert!(t.contains("the 5 largest contributors give 100% of that sum (+5.00%)"), "{t}");
    assert!(t.contains("5 largest: C +6.00%, A +5.00%, B -6.00%"), "{t}");
    assert!(t.contains("5 smallest: B -6.00%, A +5.00%, C +6.00%"), "{t}");
    assert!(t.contains("2026 (the periods that start in 2026), by name from the largest: C +6.00%, B -6.00%; sum "), "{t}");
}

fn series(name: &str, nav: [f64; 5], spy: [f64; 5]) -> Report {
    let dates: Vec<i64> = ["2020-01-02", "2020-01-03", "2020-01-06", "2020-01-07", "2021-01-02"].iter().map(|x| d(x)).collect();
    Report {
        strategy: name.into(),
        fund: super::super::perf(&nav, &dates),
        bench_perf: super::super::perf(&spy, &dates),
        dates,
        nav: nav.to_vec(),
        bench: spy.to_vec(),
        rebalances: 1,
        turnover_total: 0.5,
        cost_total: 0.0,
        skipped: 0,
        stale_sales: 0,
        cash_days: 0,
        scored: Vec::new(),
        targets: Vec::new(),
        trades: Vec::new(),
        invested: nav.to_vec(),
        holdings: Vec::new(),
        signals: Vec::new(),
    }
}

#[test]
fn the_report_form_of_a_fixed_input_copies_the_numbers_of_the_page() {
    let s = series("dcf-sleeve", [1.0, 1.1, 0.99, 1.1, 1.21], [1.0, 1.0, 1.0, 1.0, 1.05]);
    let b = series("eligible-equal-weight", [1.0, 1.05, 1.0, 1.02, 1.1], [1.0, 1.0, 1.0, 1.0, 1.05]);
    let code = Code { commit: Some("abc123".into()), dirty: false };
    let f = report_form_of(&s, &b, 17, code, Some("def456".into()));
    assert_eq!(f.check(), Vec::<String>::new());
    assert_eq!((f.kind, f.prices, f.strategy.as_str(), f.hypothesis.as_deref()), (Kind::StockRule, FormPrices::Market, "dcf-sleeve", Some("dcf-sleeve-paper-v1")));
    assert_eq!((f.start.as_str(), f.end.as_str(), f.oos_start.clone(), f.trades, f.trials), ("2020-01-02", "2021-01-02", None, Some(0), Some(17)));
    assert_eq!(f.lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["dcf-sleeve", "eligible-equal-weight", "SPY"]);
    let near = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-9, "{a:?} {b}");
    // 366 days: annual = nav ^ (365.25 / 366) - 1. The drawdown of the sleeve is 0.99 / 1.1 - 1 = -10%.
    let annual = |end: f64| 100.0 * (end.powf(365.25 / 366.0) - 1.0);
    for (i, (total, dd, end)) in [(21.0, -10.0, 1.21), (10.0, 100.0 * (1.0 / 1.05 - 1.0), 1.1), (5.0, 0.0, 1.05)].into_iter().enumerate() {
        near(f.lines[i].total_pct, total);
        near(f.lines[i].annual_pct, annual(end));
        near(f.lines[i].max_dd_pct, dd);
    }
    near(f.excess_pct_yr, annual(1.21) - annual(1.1));
    // The daily returns are +10%, -10%, +11.11%, +10%: mean 0.052777..., standard deviation (ddof 1) 0.101853...
    let rets = [0.1, -0.1, 1.1 / 0.99 - 1.0, 0.1];
    let mean = rets.iter().sum::<f64>() / 4.0;
    let sd = (rets.iter().map(|x: &f64| (x - mean).powi(2)).sum::<f64>() / 3.0).sqrt();
    near(f.lines[0].sharpe, mean / sd * 252f64.sqrt());
    assert_eq!((f.lines[1].sharpe, f.lines[2].sharpe, f.psr, f.verdict.result), (None, None, None, VerdictResult::NoVerdict));
    assert_eq!(f.dsr, Some(sleeve_dsr(&s.nav, 17).unwrap().prob));
    // A series with no figure gives null, not NaN.
    let none = report_form_of(&Report { fund: super::super::perf(&[], &[]), nav: Vec::new(), ..s.clone() }, &b, 17, f.code.clone(), None);
    assert_eq!((none.lines[0].total_pct, none.lines[0].annual_pct, none.excess_pct_yr, none.dsr, none.lines[0].sharpe), (None, None, None, None, None));
    assert!(!none.log_line().contains("NaN"));
}

#[test]
fn only_the_sleeve_backtest_with_report_out_goes_past_the_option_list_of_the_backtest() {
    let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    assert!(takes_report_out(&a("backtest --strategy dcf-sleeve --report-out f.json")));
    for no in ["backtest --strategy dcf-sleeve", "backtest --strategy value-rank --report-out f.json", "panel --strategy dcf-sleeve --report-out f.json", "backtest --strategy dcf-sleeve --report-out f.json --help", ""] {
        assert!(!takes_report_out(&a(no)), "{no}");
    }
    // The checks of the option list run here too, before any file is read.
    let repo = Path::new("no-such-repository");
    for (args, word) in [
        ("--strategy dcf-sleeve --report-out", "needs a value"),
        ("--strategy dcf-sleeve --report-out f.json --bogus 1", "unknown option"),
        ("--strategy dcf-sleeve --report-out f.json --shuffle 1", "placebo is not a result"),
        ("--strategy dcf-sleeve --report-out f.json --page Cargo.toml", "the file exists"),
        ("--strategy dcf-sleeve --report-out Cargo.toml", "the file exists"),
    ] {
        let e = run(repo, &a(args)).unwrap_err();
        assert!(e.contains(word), "{args}: {e}");
    }
}

#[test]
fn the_monthly_excess_series_has_the_months_of_the_summary() {
    let days = [d("2020-01-15"), d("2020-01-31"), d("2020-02-28")];
    let s = monthly_excess_series(&days, &[1.1, 1.2, 1.5], &days, &[1.0, 1.1, 1.1]);
    assert_eq!(s.iter().map(|x| x.0).collect::<Vec<_>>(), [202001, 202002]);
    assert!((s[0].1 - 0.1).abs() < 1e-12);
    assert_eq!(monthly_excess(&days, &[1.1, 1.2, 1.5], &days, &[1.0, 1.1, 1.1]).months, 2);
}

#[test]
fn each_eligibility_rule_a_to_e_removes_a_name_from_the_rank_and_from_the_benchmark() {
    let cut = d("2020-03-19");
    let good = row("GOOD", "2020-03-19", 20.0, Some(1e9), Some(20e6));
    // (a) a name with no model value has no row, so it is not a candidate at all
    // (b) the revenue: 30e9 is not below the limit; 29.99e9 is; an empty revenue is not
    let rev30 = row("REV30", "2020-03-19", 20.0, Some(30e9), Some(20e6));
    let rev29 = row("REV29", "2020-03-19", 20.0, Some(29.99e9), Some(20e6));
    let norev = row("NOREV", "2020-03-19", 20.0, None, Some(20e6));
    // (c) a close on the day before: a row whose close day is earlier has no close
    let stale = row("STALE", "2020-03-18", 20.0, Some(1e9), Some(20e6));
    // (d) P50 above 0
    let zero = row("ZERO", "2020-03-19", 0.0, Some(1e9), Some(20e6));
    // (e) the close at 5 US$ or more, the dollar volume at 10 million or more
    let mut cheap = row("CHEAP", "2020-03-19", 20.0, Some(1e9), Some(20e6));
    cheap.close = 4.99;
    let mut five = row("FIVE", "2020-03-19", 20.0, Some(1e9), Some(20e6));
    five.close = 5.0;
    let thin = row("THIN", "2020-03-19", 20.0, Some(1e9), Some(9.99e6));
    let edge = row("EDGE", "2020-03-19", 20.0, Some(1e9), Some(10e6));
    let novol = row("NOVOL", "2020-03-19", 20.0, Some(1e9), None);
    let rows = [good, rev30, rev29, norev, stale, zero, cheap, five, thin, edge, novol];
    let refs: Vec<&PanelRow> = rows.iter().collect();
    let plan = plan_date(d("2020-03-20"), "2020-03-19", &candidates(&refs, cut), &no_flags);
    assert_eq!(plan.eligible, ["EDGE", "FIVE", "GOOD", "REV29"]);
    // a name with no model value is not in the list at all
    assert!(!plan.eligible.contains(&"NOMODEL".to_string()));
    // the same set is the sleeve's field (fewer than 20 here: the date refuses, the picks are still ranked)
    let mut p = names(&plan);
    p.sort();
    assert_eq!(p, plan.eligible.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(sleeve::MAX_REVENUE, 30e9);
}

#[test]
fn the_rank_is_p50_over_close_and_a_tie_goes_to_the_first_ticker_in_alphabetical_order() {
    let mut c = field();
    c.push(cand("B", 100.0));
    c.push(cand("A", 100.0));
    c.push(cand("T99", 25.0)); // ties with T00: T00 first
    let plan = plan_date(d("2020-03-20"), "2020-03-19", &c, &no_flags);
    let n = names(&plan);
    assert_eq!(n.len(), 20);
    assert_eq!(&n[..4], ["A", "B", "T00", "T99"]);
    assert_eq!(plan.selection.picks[0].rank, 1);
    assert_eq!(plan.selection.picks[19].rank, 20);
    assert!(plan.selection.refuse.is_none());
}

#[test]
fn a_flagged_name_is_skipped_and_the_next_takes_its_place() {
    let check = |t: &str| if t == "T03" { (vec!["price basis: public float / (close x shares) = 2.00".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    let plan = plan_date(d("2020-03-20"), "2020-03-19", &field(), &check);
    let n = names(&plan);
    assert!(!n.contains(&"T03"));
    assert_eq!(n[2], "T02");
    assert_eq!(n[3], "T04");
    assert_eq!(n[19], "T20", "the 21st name of the rank takes the 20th place");
    assert_eq!(plan.selection.skipped.len(), 1);
    assert_eq!(plan.selection.skipped[0].0, "T03");
    assert_eq!(plan.selection.skipped[0].1, 4, "its rank in the eligible list");
    assert!(plan.selection.refuse.is_none());
    assert_eq!(reason_kind(&plan.selection.skipped[0].2[0]), "price basis (float against close x shares)");
}

#[test]
fn more_than_three_skips_is_a_refuse_and_three_skips_are_not() {
    let flag = |bad: &'static [&'static str]| move |t: &str| if bad.contains(&t) { (vec!["share count since the last 10-K: 2.00 times".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    let three = plan_date(d("2020-03-20"), "c", &field(), &flag(&["T00", "T05", "T09"]));
    assert!(three.selection.refuse.is_none());
    assert_eq!(three.selection.picks.len(), 20);
    let four = plan_date(d("2020-03-20"), "c", &field(), &flag(&["T00", "T05", "T09", "T10"]));
    assert!(four.selection.refuse.as_deref().unwrap().contains("4 names flagged"));
    assert_eq!(refuse_conditions(&four.selection), ["more than 3 of the 20 places need a skip"]);
}

#[test]
fn more_than_ten_picks_with_the_price_basis_not_checked_is_a_refuse_and_ten_are_not() {
    let unchecked = |n: usize| move |t: &str| (Vec::new(), if t[1..].parse::<usize>().unwrap() < n { vec!["price basis not checked: no public float on or before the cut".to_string()] } else { Vec::new() });
    let ten = plan_date(d("2020-03-20"), "c", &field(), &unchecked(10));
    assert_eq!(ten.selection.unchecked, 10);
    assert!(ten.selection.refuse.is_none());
    let eleven = plan_date(d("2020-03-20"), "c", &field(), &unchecked(11));
    assert!(eleven.selection.refuse.as_deref().unwrap().contains("11 of the picks"));
    assert_eq!(refuse_conditions(&eleven.selection), ["more than 10 of the 20 picks with the price basis not checked"]);
}

#[test]
fn fewer_than_twenty_names_is_a_refuse() {
    let c: Vec<Candidate> = field().into_iter().take(19).collect();
    let plan = plan_date(d("2020-03-20"), "c", &c, &no_flags);
    assert_eq!(plan.selection.picks.len(), 19);
    assert!(plan.selection.refuse.as_deref().unwrap().contains("19 names after the data check"));
    assert_eq!(refuse_conditions(&plan.selection), ["fewer than 20 names stay"]);
    // 20 eligible names, one flagged: 19 stay: also a refuse
    let c20: Vec<Candidate> = field().into_iter().take(20).collect();
    let check = |t: &str| if t == "T00" { (vec!["x".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    assert!(plan_date(d("2020-03-20"), "c", &c20, &check).selection.refuse.is_some());
}

#[test]
fn the_data_check_is_the_code_of_the_live_command() {
    // a float of 2.0 times the market value (close 10 x 1000 shares = 10,000; float 20,000... scaled to the 1 million floor)
    let facts = serde_json::json!({"facts": {"dei": {
        "EntityPublicFloat": {"units": {"USD": [{"end": "2019-06-28", "val": 2.0e7, "filed": "2019-08-01", "form": "10-K"}]}},
        "EntityCommonStockSharesOutstanding": {"units": {"shares": [{"end": "2019-07-31", "val": 1.0e6, "filed": "2019-08-01", "form": "10-K"}]}}
    }}});
    let pts = vec![PricePoint { date: "2019-06-28".into(), open: 10.0, high: 10.0, low: 10.0, close: 10.0, volume: 1 }];
    let (flags, notes) = sleeve::check_ticker(Some(&facts), &pts, "2020-03-19");
    assert_eq!(flags.len(), 1, "{flags:?}");
    assert!(flags[0].starts_with("price basis"));
    assert!(notes.is_empty());
    // a filing after the cut is not read: no float, so the price basis is not checked and nothing is flagged
    let (flags, notes) = sleeve::check_ticker(Some(&facts), &pts, "2019-07-01");
    assert!(flags.is_empty());
    assert!(notes.iter().any(|n| n.starts_with("price basis not checked")));
    // no facts file: a flag, not a pass
    assert_eq!(sleeve::check_ticker(None, &pts, "2020-03-19").0, [sleeve::NO_FACTS]);
}

#[test]
fn the_close_of_a_price_file_is_taken_back_to_the_basis_of_the_filed_shares() {
    let sp = Split { ticker: "X".into(), ex_date: "2020-06-01".into(), old_rate: 1.0, new_rate: 4.0, factor: 4.0, kind: "forward".into(), sec_check: String::new() };
    let pt = |date: &str, close: f64| PricePoint { date: date.into(), open: close, high: close, low: close, close, volume: 1 };
    let out = as_traded(vec![pt("2020-05-29", 25.0), pt("2020-06-02", 25.0)], std::slice::from_ref(&sp), "X", "2020-12-31");
    assert_eq!((out[0].close, out[1].close), (100.0, 25.0));
    // the split of another ticker does not change a close
    assert_eq!(as_traded(vec![pt("2020-05-29", 25.0)], &[sp], "Y", "2020-12-31")[0].close, 25.0);
}

// ---- the engine on a small calendar ----

/// SPY and 22 tickers on the weekdays of 2020-03-02 to 2020-06-30; T00 to T21. T(i) closes at 100 + i until the
/// day `jump`, then 2x for the even tickers (the weights drift).
fn world(jump: &str) -> (Prices, Vec<String>) {
    let cal: Vec<i64> = (d("2020-03-02")..=d("2020-06-30")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
    let jump = d(jump);
    let mut m = BTreeMap::new();
    m.insert("SPY".to_string(), cal.iter().map(|x| (*x, 300.0)).collect());
    let tickers: Vec<String> = (0..22).map(|i| format!("T{i:02}")).collect();
    for (i, t) in tickers.iter().enumerate() {
        m.insert(t.clone(), cal.iter().map(|x| (*x, (100.0 + i as f64) * if *x >= jump && i % 2 == 0 { 2.0 } else { 1.0 })).collect());
    }
    (Prices(m), tickers)
}

fn plan_with(date: &str, c: &[Candidate], bad: &'static [&'static str]) -> DatePlan {
    let check = move |t: &str| if bad.contains(&t) { (vec!["x".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    plan_date(d(date), "cut", c, &check)
}

fn cfg(cost_bp: f64) -> Config {
    Config { start: d("2020-03-02"), end: d("2020-06-30"), rebalance: Rebalance::Sleeve, cost_bp }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn the_sleeve_holds_twenty_names_at_one_twentieth_and_trades_only_the_names_that_change() {
    let (prices, tickers) = world("2030-01-01"); // no drift: flat prices
    // 2020-03-20: T00..T19 (T20, T21 lower); 2020-05-20: T20 and T21 now above T18 and T19
    let mut c1: Vec<Candidate> = Vec::new();
    for i in 0..22 {
        c1.push(cand(&format!("T{i:02}"), 100.0 - i as f64));
    }
    let mut c2 = c1.clone();
    c2[20] = cand("T20", 200.0);
    c2[21] = cand("T21", 190.0);
    let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1, &[]), plan_with("2020-05-20", &c2, &[])].into_iter().map(|p| (p.date, p)).collect();
    let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(10.0), false).unwrap();
    assert_eq!(r.holdings.len(), 2);
    for (_, w) in &r.holdings {
        assert_eq!(w.len(), 20);
    }
    // after the first date each name has the weight 1/20 of the value after the cost
    assert!(r.holdings[0].1.iter().all(|(_, x)| (x - 0.05).abs() < 1e-6));
    // the second date: T18 and T19 are sold, T20 and T21 are bought; the 18 others return to 1/20 (a change of 1e-5 or less:
    // the cost of the trade takes a little of each)
    let second: Vec<&super::super::Trade> = r.trades.iter().filter(|t| t.date == d("2020-05-20")).collect();
    let mut sold: Vec<&str> = second.iter().filter(|t| !t.buy && t.after == 0.0).map(|t| t.ticker.as_str()).collect();
    let mut bought: Vec<&str> = second.iter().filter(|t| t.buy && t.before == 0.0).map(|t| t.ticker.as_str()).collect();
    sold.sort();
    bought.sort();
    assert_eq!(sold, ["T18", "T19"]);
    assert_eq!(bought, ["T20", "T21"]);
    assert!(second.iter().filter(|t| t.before > 0.0 && t.after > 0.0).all(|t| (t.after - t.before).abs() < 1e-5));
    assert!(bought.iter().all(|b| second.iter().any(|t| t.ticker == *b && (t.after - 0.05).abs() < 1e-5)));
    assert_eq!(r.trades.iter().filter(|t| t.date == d("2020-03-20")).count(), 20);
    // the cost of 10 bp on each traded value: the first date buys 0.999 of the value (the cost comes out of it, 0.000999);
    // the second date trades about 0.2 of the value 0.999001 (0.0002)
    assert!((r.cost_total - 0.001199).abs() < 5e-7, "{}", r.cost_total);
}

#[test]
fn a_refused_date_keeps_the_positions_with_no_trade_and_no_cost() {
    let (prices, tickers) = world("2020-04-15"); // the even tickers double before the second date
    let c1: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
    let mut c2 = c1.clone();
    c2.truncate(19); // fewer than 20 eligible names: REFUSE
    let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1, &[]), plan_with("2020-05-20", &c2, &[])].into_iter().map(|p| (p.date, p)).collect();
    assert!(plans[&d("2020-05-20")].selection.refuse.is_some());
    let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(10.0), false).unwrap();
    assert!(r.trades.iter().all(|t| t.date == d("2020-03-20")), "no trade on the refused date");
    near(r.cost_total, 0.001 * 0.999);
    // the same 20 names, with the drifted weights: the even tickers doubled, so they weigh 2/3 of the value together
    let (_, w) = &r.holdings[1];
    assert_eq!(w.len(), 20);
    let even: f64 = w.iter().filter(|(t, _)| t[1..].parse::<usize>().unwrap() % 2 == 0).map(|x| x.1).sum();
    assert!(even > 0.6 && even < 0.7, "{even}");
    // the strategy asks for no trade on that date and for a trade on the other
    let v = |day: &str| SleeveStrategy(&plans).keep_positions(&View::new(d(day), &prices));
    assert!(v("2020-05-20"));
    assert!(!v("2020-03-20"));
}

#[test]
fn a_refuse_on_the_first_date_holds_cash_and_the_series_starts_at_the_first_trade() {
    let (prices, tickers) = world("2030-01-01");
    let c1: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
    let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1[..10], &[]), plan_with("2020-05-20", &c1, &[])].into_iter().map(|p| (p.date, p)).collect();
    let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(0.0), false).unwrap();
    assert_eq!(r.dates[0], d("2020-05-20"));
    assert!(r.trades.iter().all(|t| t.date == d("2020-05-20")));
}

#[test]
fn the_benchmark_is_the_equal_weight_of_all_eligible_names_with_no_data_check() {
    let (prices, tickers) = world("2030-01-01");
    let mut c: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
    c[5].dollar_volume = Some(1e6); // not eligible (e)
    let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c, &["T00", "T01", "T02", "T03", "T04", "T06"]), plan_with("2020-05-20", &c, &[])].into_iter().map(|p| (p.date, p)).collect();
    // six flags: the sleeve refuses this date
    assert!(plans[&d("2020-03-20")].selection.refuse.is_some());
    let w = EligibleEqual(&plans).weights(&View::new(d("2020-03-20"), &prices), &tickers).unwrap();
    assert_eq!(w.len(), 21, "all eligible names (the flagged ones too), not 20");
    assert!(!w.iter().any(|(t, _)| t == "T05"));
    assert!(w.iter().all(|(_, x)| (x - 1.0 / 21.0).abs() < 1e-12));
    let r = super::super::run_mode(&prices, &tickers, &EligibleEqual(&plans), &cfg(10.0), false).unwrap();
    assert_eq!(r.holdings[0].1.len(), 21);
}

#[test]
fn a_panel_built_with_other_inputs_is_refused_with_the_name_of_the_field() {
    let rule = parse_rule("id = \"dcf-sleeve-paper-v1\"\nuniverse = \"u.txt\"\nprior_variants = 22\n[params]\npaths = 1000\nseed = 7\ntable = \"t.toml\"\ncost_bp = 10\n").unwrap();
    assert_eq!((rule.paths, rule.seed, rule.cost_bp), (1000, 7, 10.0));
    let now = Provenance { code_key: "k1".into(), store: "s1".into(), store_dirty: "false".into(), splits_sha256: "h1".into(), splits_commit: "c1".into(), live_closes: String::new() };
    let want = rule_want(&rule, "tick".into(), "tab".into(), d("2019-01-02"), d("2020-12-31"));
    let mut h = Header::default();
    for (k, v) in [("code_key", "k1"), ("store", "s1"), ("store_dirty", "false"), ("splits_sha256", "h1"), ("splits_commit", "c1"), ("tickers_sha256", "tick"), ("table_sha256", "tab"), ("paths", "1000"), ("seed", "7"), ("start", "2018-01-01"), ("end", "2021-06-30")] {
        h.0.insert(k.into(), v.into());
    }
    assert!(check_use(&h, &now, &want).is_ok());
    for (k, v) in [("paths", "300"), ("seed", "8"), ("tickers_sha256", "other"), ("table_sha256", "other")] {
        let mut bad = h.clone();
        bad.0.insert(k.into(), v.into());
        let e = check_use(&bad, &now, &want).unwrap_err();
        assert!(e.contains(&format!("{k}: panel {v}")), "{e}");
    }
    // another rule id is refused
    assert!(parse_rule("id = \"other\"\nuniverse = \"u\"\n[params]\npaths = 1000\nseed = 7\ntable = \"t\"\ncost_bp = 10\n").is_err());
}

#[test]
fn the_rule_file_of_the_repository_gives_the_inputs_of_the_rule() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(RULE_FILE)).unwrap();
    let rule = parse_rule(&text).unwrap();
    assert_eq!((rule.paths, rule.seed, rule.cost_bp), (1000, 7, 10.0));
    assert_eq!(rule.table, "analysis/priors/process_priors_2026-11-19.toml");
    assert_eq!(rule.universe, "trading/hypotheses/data/dcf_sleeve_universe.txt");
    assert_eq!((rule.prior_variants, trials(&rule)), (22, 23));
}

#[test]
fn the_monthly_excess_and_the_drawdown_line_have_fixed_answers() {
    // two months: January sleeve +10% and benchmark +5%, February sleeve -2% and benchmark +0%
    let days = [d("2020-01-02"), d("2020-01-31"), d("2020-02-03"), d("2020-02-28")];
    let m = monthly_excess(&days, &[1.0, 1.1, 1.1, 1.078], &days, &[1.0, 1.05, 1.05, 1.05]);
    assert_eq!((m.months, m.above), (2, 1));
    assert!((m.mean - ((0.10 - 0.05) + (-0.02 - 0.0)) / 2.0).abs() < 1e-12, "{}", m.mean);
    assert!(drawdown_line(-0.52, -0.394).ends_with("the sleeve is within"));
    assert!(drawdown_line(-0.62, -0.394).ends_with("the sleeve is BEYOND it"));
    assert!(drawdown_line(-0.52, -0.394).contains("-59.10%"), "{}", drawdown_line(-0.52, -0.394));
}

#[test]
fn the_table_by_year_has_fixed_figures() {
    // two years: the last value of 2019 is 1.10, of 2020 1.21; the second series starts in 2020
    let (da, va) = ([d("2019-06-03"), d("2019-12-31"), d("2020-06-01"), d("2020-12-31")], [1.0, 1.10, 1.0, 1.21]);
    let (db, vb) = ([d("2020-02-03"), d("2020-12-31")], [0.9, 0.99]);
    let t = year_table(&[(&da[..], &va[..]), (&db[..], &vb[..])]);
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].0, "2019");
    near(t[0].1[0].unwrap(), 0.10);
    assert_eq!(t[0].1[1], None);
    near(t[1].1[0].unwrap(), 1.21 / 1.10 - 1.0);
    near(t[1].1[1].unwrap(), 0.99 - 1.0); // no year before: from the start value 1
}

#[test]
fn the_page_starts_with_the_four_lines_and_the_log_has_the_columns_of_the_paper_sleeve() {
    let t = first_lines("price returns (no dividends)");
    let l: Vec<&str> = t.lines().collect();
    assert_eq!(l[0], "NOT BLIND: the rule and its 30 billion cut were chosen on 2017-2026 runs; the table of the rule is fitted on all years; a description, not a test");
    assert_eq!(l[1], "universe: names of today (survivor bias)");
    assert_eq!(l[2], SURVIVOR_FOR_SLEEVE);
    assert_eq!(l[3], "price returns (no dividends)");
    assert_eq!(l[4], "dollar_volume_med20 is the close x the volume of the price file (adjusted for splits only, prices.meta.json): the 10 million US$ floor is in the dollars of each date");
    // the log: a skip and a refuse row
    let check = |t: &str| if t == "T01" { (vec!["a, b".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    let plan = plan_date(d("2020-03-20"), "2020-03-19", &field().into_iter().take(19).collect::<Vec<_>>(), &check);
    let plans: BTreeMap<i64, DatePlan> = [(plan.date, plan)].into_iter().collect();
    let csv = checks_csv(&plans);
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows[0], "rebalance_date,data_cut,ticker,rank,check,detail,action");
    assert_eq!(rows[1], "2020-03-20,2020-03-19,T01,2,data check,\"a, b\",skipped");
    assert!(rows[2].starts_with("2020-03-20,2020-03-19,,,refuse,"));
    assert!(rows[2].ends_with(",no trade"));
}

#[test]
fn the_option_hypothesis_is_refused_with_the_reason() {
    let args: Vec<String> = ["--hypothesis", "trading/hypotheses/dcf-sleeve-paper-v1.toml"].iter().map(|s| s.to_string()).collect();
    let e = run(Path::new("."), &args).unwrap_err();
    assert!(e.contains("not a run of the hypothesis"), "{e}");
    let e = run(Path::new("."), &["--paths".to_string(), "300".to_string()]).unwrap_err();
    assert!(e.contains("--paths is not an option"), "{e}");
}
