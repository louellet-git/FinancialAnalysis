//! The tests of `strategies.rs`.

use super::*;

#[test]
fn top_quintile_is_equal_weight_of_the_highest_scores() {
    let scored: Vec<(String, f64)> = (0..20).map(|i| (format!("T{i:02}"), i as f64)).collect();
    let w = top_quintile(scored);
    assert_eq!(w.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["T16", "T17", "T18", "T19"]);
    assert!(w.iter().all(|x| (x.1 - 0.25).abs() < 1e-12));
}

#[test]
fn the_sector_top_quintile_keeps_the_sector_weights_of_the_list() {
    // sector A: 10 tickers (A0..A9, score = index), sector B: 2 tickers, one ticker with no sector (Other)
    let mut scored: Vec<(String, f64)> = (0..10).map(|i| (format!("A{i}"), i as f64)).collect();
    scored.extend([("B0".to_string(), 5.0), ("B1".to_string(), 1.0), ("Z".to_string(), 0.0)]);
    let sectors: BTreeMap<String, String> = (0..10).map(|i| (format!("A{i}"), "A".to_string())).chain([("B0".into(), "B".into()), ("B1".into(), "B".into())]).collect();
    let w = top_quintile_by_sector(scored, &sectors);
    // A: weight 10/13 over its top 2 (A8, A9); B: 2/13 on its top 1 (B0); Other: 1/13 on Z
    let n = 13.0;
    let want = [("A8", 5.0 / n), ("A9", 5.0 / n), ("B0", 2.0 / n), ("Z", 1.0 / n)];
    assert_eq!(w.len(), want.len());
    for ((t, x), (wt, wx)) in w.iter().zip(want) {
        assert_eq!(t, wt);
        assert!((x - wx).abs() < 1e-12, "{t} {x} {wx}");
    }
    assert!((w.iter().map(|x| x.1).sum::<f64>() - 1.0).abs() < 1e-12);
    assert!(top_quintile_by_sector((0..MIN_SCORED - 1).map(|i| (format!("T{i}"), 0.0)).collect(), &sectors).is_empty());
}

#[test]
fn too_few_scored_tickers_give_cash() {
    let scored: Vec<(String, f64)> = (0..MIN_SCORED - 1).map(|i| (format!("T{i}"), i as f64)).collect();
    assert!(top_quintile(scored).is_empty());
}

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

fn scores(n: usize) -> Vec<(String, f64)> {
    (0..n).map(|i| (format!("T{i:02}"), i as f64)).collect()
}

#[test]
fn a_list_of_10_to_14_scores_gives_two_tickers() {
    assert!(top_quintile(scores(9)).is_empty());
    for n in 10..=14 {
        let w = top_quintile(scores(n));
        assert_eq!(w.len(), 2, "{n} scores");
        assert!(w.iter().all(|x| (x.1 - 0.5).abs() < 1e-12));
    }
    assert_eq!(top_quintile(scores(15)).len(), 3);
}

#[test]
fn ties_at_the_cut_go_to_the_first_ticker_name() {
    // 10 scores; the top 2 slots: T00 has the one highest score, five tickers tie for the second place.
    let mut v: Vec<(String, f64)> = vec![("T00".into(), 9.0)];
    v.extend(["T05", "T03", "T09", "T01", "T07"].iter().map(|t| (t.to_string(), 5.0)));
    v.extend(["T02", "T04", "T06", "T08"].iter().map(|t| (t.to_string(), 1.0)));
    let w = top_quintile(v.clone());
    assert_eq!(w.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["T00", "T01"]);
    v.reverse(); // the input order does not change the result
    assert_eq!(top_quintile(v), w);
}

const FACTS: &str = r#"{"facts":{"us-gaap":{"Revenues":{"units":{"USD":[
        {"start":"2019-01-01","end":"2019-12-31","val":100,"form":"10-K","filed":"2020-02-20","accn":"0000000001-20-000001"},
        {"start":"2019-01-01","end":"2019-12-31","val":1000,"form":"10-K/A","filed":"2021-03-01","accn":"0000000001-21-000002"},
        {"start":"2020-01-01","end":"2020-12-31","val":120,"form":"10-K","filed":"2021-02-19","accn":"0000000001-21-000001"}]}}}}}"#;

#[test]
fn a_vintage_has_the_value_of_the_filings_before_the_date_not_the_restatement() {
    let reg = Registry::embedded().unwrap();
    let facts: CompanyFacts = serde_json::from_str(FACTS).unwrap();
    let (_, v) = vintages_of(&reg, "T", &facts, 0, &[], "2026-11-21").unwrap();
    assert_eq!(v.0.len(), 3);
    assert_eq!(v.known_accession(d("2021-03-02")), Some("0000000001-21-000002")); // the filing of the vintage in use
    assert_eq!(v.known_accession(d("2021-03-01")), Some("0000000001-21-000001"));
    assert_eq!(v.known_accession(d("2020-02-20")), None);
    assert!(v.known(d("2020-02-20")).is_empty()); // filed on the day: not before it
    let y = v.known(d("2020-02-21"));
    assert_eq!((y.len(), y[0].revenue), (1, Some(100.0)));
    let y = v.known(d("2021-03-01")); // the restatement is filed on this day: not known
    assert_eq!((y.len(), y[0].revenue, y[1].revenue), (2, Some(100.0), Some(120.0)));
    let y = v.known(d("2021-03-02"));
    assert_eq!((y[0].revenue, y[1].revenue), (Some(1000.0), Some(120.0)));
    // `from` drops the vintages that no decision from that day on uses (keeps the last one before it)
    let (_, v) = vintages_of(&reg, "T", &facts, d("2021-02-25"), &[], "2026-11-21").unwrap();
    assert_eq!(v.0.len(), 2);
    assert_eq!(v.known(d("2021-02-25")).len(), 2);
}

#[test]
fn a_fact_with_no_filing_date_is_not_in_a_vintage() {
    let facts: CompanyFacts = serde_json::from_str(r#"{"facts":{"us-gaap":{"Revenues":{"units":{"USD":[
            {"start":"2019-01-01","end":"2019-12-31","val":100,"form":"10-K"}]}}}}}"#).unwrap();
    assert!(facts.annual_filing_dates().is_empty());
    assert!(facts.filed_up_to("2099-01-01").entries(&mapcheck::registry::Tag { full: "us-gaap/Revenues".into(), namespace: "us-gaap".into(), name: "Revenues".into() }, "USD").is_empty());
}

// ---- ValueRank: a poison test of the point-in-time rule ----

const N: usize = 12;

/// One fiscal year `i` (0 = 2012) of ticker `k`; `scale` multiplies each money value.
fn fy(k: usize, i: usize, scale: f64) -> YearData {
    let rev = scale * 1000.0 * (1.0 + 0.15 * k as f64) * (1.0 + 0.03 * i as f64);
    YearData {
        end: format!("{}-12-31", 2012 + i),
        filed: format!("{}-02-20", 2013 + i),
        revenue: Some(rev),
        operating_cash_flow: Some(0.15 * rev),
        capex: Some(0.04 * rev),
        sbc: Some(0.01 * rev),
        income_tax: Some(0.03 * rev),
        pretax_income: Some(0.12 * rev),
        total_debt: Some(0.3 * rev),
        cash: Some(0.1 * rev),
        shares: Some(100.0),
        shares_outstanding: Some(100.0),
        ..Default::default()
    }
}

/// The restatement factor of ticker `k`: it differs by ticker, so a poison changes the rank (a uniform scale keeps it).
fn poison_scale(k: usize) -> f64 {
    1.0 + 400.0 * ((k * 7) % N) as f64
}

/// The price factor of ticker `k` from the poison date on: it differs by ticker. A factor of 1000 puts one huge weekly
/// return into the beta of the ticker, so a strategy that reads the series after the date changes its rank.
fn price_poison(k: usize) -> f64 {
    if k % 4 == 2 { 1000.0 } else { 1.0 + 0.5 * (k % 3) as f64 }
}

/// Per ticker: vintage 1 (filed 2020-02-20) has FY2012 to FY2019. Vintage 2 (filed 2021-02-19) is poisoned: all years
/// restated by a factor that differs by ticker (`poison_scale`) and FY2020 added.
fn vintages(k: usize) -> Vintages {
    let v1: Vec<YearData> = (0..8).map(|i| fy(k, i, 1.0)).collect();
    let v2: Vec<YearData> = (0..9).map(|i| fy(k, i, poison_scale(k))).collect();
    Vintages(vec![(d("2020-02-20"), v1), (d("2021-02-19"), v2)], vec![])
}

/// Daily closes from 2017-01-01 to 2021-12-31; from `poison_from` on the close is larger by a factor that differs by ticker.
fn closes(k: usize, poison_from: &str) -> Vec<(String, f64)> {
    let (a, z, p) = (d("2017-01-01"), d("2021-12-31"), d(poison_from));
    (a..=z).map(|day| (mapcheck::dates::format(day), if day >= p { price_poison(k) } else { 1.0 } * (15.0 + 0.5 * k as f64 + 0.001 * (day - a) as f64) * (market_level(day - a) / 100.0).powf(0.4 + 0.25 * (k % 5) as f64))).collect()
}

/// The level of the market index `n` days after 2017-01-01.
fn market_level(n: i64) -> f64 {
    100.0 + 0.01 * n as f64 + 3.0 * (n as f64 * 0.37).sin()
}

/// The market index. The tickers move with it (different betas), so the beta needs 104 weeks of both series.
fn market() -> Vec<(String, f64)> {
    let (a, z) = (d("2017-01-01"), d("2021-12-31"));
    (a..=z).map(|day| (mapcheck::dates::format(day), market_level(day - a))).collect()
}

fn rank(years: &BTreeMap<String, Vintages>, poison_from: &str, at: &str) -> Vec<(String, f64)> {
    let series: BTreeMap<String, Vec<(String, f64)>> = (0..N).map(|k| (format!("T{k:02}"), closes(k, poison_from))).collect();
    with_rank(years, &series, at, |s, view, universe| s.weights(view, universe).unwrap())
}

/// Runs `f` on a `ValueRank` of the fixture (curve none, 100 paths, seed 7).
fn with_rank<T>(years: &BTreeMap<String, Vintages>, series: &BTreeMap<String, Vec<(String, f64)>>, at: &str, f: impl FnOnce(&ValueRank, &View, &[String]) -> T) -> T {
    with_rank_index(years, series, &market(), at, f)
}

/// As `with_rank`, with the market index given.
fn with_rank_index<T>(years: &BTreeMap<String, Vintages>, series: &BTreeMap<String, Vec<(String, f64)>>, index: &[(String, f64)], at: &str, f: impl FnOnce(&ValueRank, &View, &[String]) -> T) -> T {
    with_rank_full(years, series, index, None, Pick::Top, at, |s, v, u| f(&s, v, u))
}

/// As `with_rank_index`, with the sectors and the pick given; `f` gets the scorer itself (the weekly strategy owns one).
fn with_rank_full<T>(years: &BTreeMap<String, Vintages>, series: &BTreeMap<String, Vec<(String, f64)>>, index: &[(String, f64)], sectors: Option<BTreeMap<String, String>>, pick: Pick, at: &str, f: impl FnOnce(ValueRank, &View, &[String]) -> T) -> T {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (table, fade) = crate::dcf::auto_cli::load_table(&repo.join(crate::dcf::auto::DEFAULT_TABLE)).map_err(|e| e.0).unwrap();
    let rules = crate::dcf::auto_pit::parse_rules("").map_err(|e| e.0).unwrap();
    let params = RetParams { table: &table, fade: &fade, rules: &rules, curves: None, index: None, lag: 100, paths: 100, seed: 7 };
    let prices = crate::portfolio::Prices::from_raw(series);
    let s = ValueRank { years: years.clone(), series, index: Some(index), params, scored: Default::default(), sectors, pick, signals: Default::default(), panel: None, signal: Signal::P50Ratio, shuffle: None };
    let universe: Vec<String> = series.keys().cloned().collect();
    f(s, &View::new(d(at), &prices), &universe)
}

// ---- the split basis: the k-test ----

/// A `PeriodData` with the values of a `YearData` (the variables that the model reads).
fn period_of(reg: &Registry, y: &YearData) -> mapcheck::mapper::PeriodData {
    let mut values = vec![None; reg.variables.len()];
    let mut put = |name: &str, v: Option<f64>| {
        if let (Some(i), Some(v)) = (reg.try_var(name), v) {
            values[i] = Some(v);
        }
    };
    put("revenue", y.revenue);
    put("operating_cash_flow", y.operating_cash_flow);
    put("capex_total", y.capex);
    put("sbc_total", y.sbc);
    put("income_tax_expense", y.income_tax);
    put("income_before_tax", y.pretax_income);
    put("total_debt", y.total_debt);
    put("cash_and_short_term_investments", y.cash);
    put("shares_diluted", y.shares);
    put("shares_outstanding", y.shares_outstanding);
    let n = values.len();
    // every value comes from a tag fact filed on `y.filed`
    let filed_of = values.iter().map(|v| v.map(|_| y.filed.clone())).collect();
    mapcheck::mapper::PeriodData { end: y.end.clone(), forms: Forms::Annual, filed: Some(y.filed.clone()), filed_of, values, sources: vec![None; n], raw_extras: Default::default(), form: None }
}

/// The same period as shown in another filing (a later 10-K that repeats it as a comparative).
fn filed_on(mut p: mapcheck::mapper::PeriodData, filed: &str) -> mapcheck::mapper::PeriodData {
    p.filed = Some(filed.to_string());
    p.filed_of = p.values.iter().map(|v| v.map(|_| filed.to_string())).collect();
    p
}

const TODAY: &str = "2026-11-21";
/// The ex-date of the split of the k-test; the decisions of the test are before it.
const D: &str = "2021-06-01";

fn splitter(k: usize) -> bool {
    k.is_multiple_of(3)
}

type Closes = BTreeMap<String, Vec<(String, f64)>>;

/// The fixture company set with a k:1 split on `D` for the tickers T00, T03, T06 and T09 (`kf` None: no split). The SEC
/// facts before `D` are unchanged; a fact dated after `D` has the shares times k. The closes before `D` are divided by k
/// (the store adjusts them). The vintages go through `YearData::from_period` with the rows of `splits`.
fn k_copy(kf: Option<f64>) -> (BTreeMap<String, Vintages>, Closes) {
    let reg = Registry::embedded().unwrap();
    let mut splits = Vec::new();
    let mut years = BTreeMap::new();
    let mut series = BTreeMap::new();
    for k in 0..N {
        let t = format!("T{k:02}");
        let kk = kf.filter(|_| splitter(k));
        if let Some(f) = kk {
            splits.push(Split { ticker: t.clone(), ex_date: D.into(), old_rate: 1.0, new_rate: f, factor: f, kind: "forward".into(), sec_check: "match".into() });
        }
        let v = Vintages(
            vintages(k)
                .0
                .into_iter()
                .map(|(day, ys)| {
                    let ys = ys
                        .iter()
                        .map(|y| {
                            let mut raw = y.clone();
                            // a fact that is filed after the split shows the counts of the new basis
                            let after = raw.filed.as_str() > D;
                            let m = if after { kk.unwrap_or(1.0) } else { 1.0 };
                            raw.shares = raw.shares.map(|s| s * m);
                            raw.shares_outstanding = raw.shares_outstanding.map(|s| s * m);
                            let p = period_of(&reg, &raw);
                            YearData::from_period(&reg, &p, &Basis { splits: &splits, ticker: &t, to: TODAY })
                        })
                        .collect();
                    (day, ys)
                })
                .collect(),
            vec![],
        );
        years.insert(t.clone(), v);
        let c = closes(k, "2030-01-01").into_iter().map(|(day, x)| (day.clone(), match kk { Some(f) if day.as_str() < D => x / f, _ => x })).collect();
        series.insert(t, c);
    }
    (years, series)
}

#[test]
fn the_k_test_no_decision_before_the_split_date_changes() {
    let (years0, series0) = k_copy(None);
    for kf in [2.0, 25.0, 0.1] {
        let (years1, series1) = k_copy(Some(kf));
        for at in ["2020-09-01", "2021-05-01"] {
            let a = with_rank(&years0, &series0, at, |s, v, u| (s.score(v, u), s.weights(v, u).unwrap()));
            let b = with_rank(&years1, &series1, at, |s, v, u| (s.score(v, u), s.weights(v, u).unwrap()));
            assert_eq!(a.0.len(), N, "k {kf} at {at}: all tickers scored");
            assert_eq!(a.1, b.1, "k {kf} at {at}: the decision");
            for ((ta, ra), (tb, rb)) in a.0.iter().zip(&b.0) {
                assert_eq!(ta, tb);
                assert!((ra / rb - 1.0).abs() < 1e-9, "k {kf} at {at} {ta}: P50/price {ra} {rb}");
            }
        }
    }
}

#[test]
fn the_k_test_fails_without_the_correction() {
    // control: the same data with the factor 1 (the defect) moves the P50 / price of the splitters by k
    let (years0, series0) = k_copy(None);
    let (_, series1) = k_copy(Some(25.0));
    let at = "2020-09-01";
    let a = with_rank(&years0, &series0, at, |s, v, u| s.score(v, u));
    let b = with_rank(&years0, &series1, at, |s, v, u| s.score(v, u));
    for ((t, ra), (_, rb)) in a.iter().zip(&b) {
        let k: usize = t[1..].parse().unwrap();
        if splitter(k) {
            assert!(rb / ra > 15.0, "{t}: {ra} {rb}"); // the defect: too high by about the split factor
        } else {
            assert!((rb / ra - 1.0).abs() < 1e-9, "{t}: {ra} {rb}");
        }
    }
}

#[test]
fn the_share_count_takes_the_split_factor_of_the_filing_date_not_the_period_end() {
    let reg = Registry::embedded().unwrap();
    let splits = [Split { ticker: "X".into(), ex_date: D.into(), old_rate: 1.0, new_rate: 25.0, factor: 25.0, kind: "forward".into(), sec_check: "match".into() }];
    let basis = Basis { splits: &splits, ticker: "X", to: TODAY };
    let fy2020 = period_of(&reg, &fy(0, 8, 1.0)); // period end 2020-12-31, filed 2021-02-20 (before the split)
    let counts = |p: &mapcheck::mapper::PeriodData| {
        let y = YearData::from_period(&reg, p, &basis);
        (y.shares, y.shares_outstanding)
    };
    // a split after the filing: the factor (the 10-K shows the old basis)
    assert_eq!(counts(&fy2020), (Some(2500.0), Some(2500.0)));
    // a split between the period end and the filing: the filing shows the new basis already: the factor is 1
    assert_eq!(counts(&filed_on(fy2020.clone(), "2021-08-01")), (Some(100.0), Some(100.0)));
    // the restated comparative of a later filing: 1
    assert_eq!(counts(&filed_on(fy2020.clone(), "2022-02-20")), (Some(100.0), Some(100.0)));
    // the filing date of the split itself: the ex-date is not after the filing: 1
    assert_eq!(counts(&filed_on(fy2020.clone(), D)), (Some(100.0), Some(100.0)));
    // one period with the diluted count from one filing and the count at the end from another: each has its own factor
    let mut mixed = fy2020.clone();
    mixed.filed_of[reg.try_var("shares_outstanding").unwrap()] = Some("2021-08-01".into());
    assert_eq!(counts(&mixed), (Some(2500.0), Some(100.0)));
    // a value with no tag fact (a formula value) takes the filing date of the period
    let mut formula = fy2020.clone();
    formula.filed_of = vec![None; formula.values.len()];
    assert_eq!(counts(&formula), (Some(2500.0), Some(2500.0)));
    // a value with no tag fact does not take the filing of another variable: the diluted count (a formula value, no
    // `filed_of`) takes the filing of the period (2021-02-20: factor 25) although the count at the end is filed later
    let mut other = fy2020.clone();
    other.filed_of[reg.try_var("shares_diluted").unwrap()] = None;
    other.filed_of[reg.try_var("shares_outstanding").unwrap()] = Some("2021-08-01".into());
    assert_eq!(counts(&other), (Some(2500.0), Some(100.0)));
    // the same, with the filing of the period after the split: the diluted count has the factor 1
    other.filed = Some("2021-08-01".into());
    assert_eq!(counts(&other), (Some(100.0), Some(100.0)));
    // no filing date at all: the period end
    formula.filed = None;
    assert_eq!(counts(&formula), (Some(2500.0), Some(2500.0)));
}

fn all_vintages() -> BTreeMap<String, Vintages> {
    (0..N).map(|k| (format!("T{k:02}"), vintages(k))).collect()
}

#[test]
fn value_rank_weights_do_not_move_with_a_fact_filed_after_the_date() {
    let at = "2020-09-01"; // after vintage 1, 17 months before vintage 2
    let clean: BTreeMap<String, Vintages> = (0..N).map(|k| (format!("T{k:02}"), Vintages(vec![vintages(k).0.remove(0)], vec![]))).collect();
    let (a, b) = (rank(&clean, "2030-01-01", at), rank(&all_vintages(), "2030-01-01", at));
    assert_eq!(a.len(), 2, "12 scored tickers: the top 2");
    assert_eq!(a, b);
    // control: the poison is not dead code; after its filing date the weights change
    assert_ne!(rank(&all_vintages(), "2030-01-01", "2021-09-01"), rank(&clean, "2030-01-01", "2021-09-01"));
}

#[test]
fn value_rank_weights_do_not_move_with_a_price_of_the_date_or_later() {
    let at = "2020-09-01";
    let years = all_vintages();
    assert_eq!(rank(&years, "2030-01-01", at), rank(&years, at, at));
}

#[test]
fn value_rank_scores_do_not_move_with_a_market_close_on_the_date_or_later() {
    let years = all_vintages();
    let series: BTreeMap<String, Vec<(String, f64)>> = (0..N).map(|k| (format!("T{k:02}"), closes(k, "2030-01-01"))).collect();
    // the dates: a Friday, the day after (a Saturday), and a Monday
    for at in ["2020-09-04", "2020-09-05", "2020-09-07"] {
        // the market closes ON the date and later are multiplied by 3 (a close of the day D is not known before D)
        let cut: Vec<(String, f64)> = market().into_iter().map(|(day, c)| if day.as_str() >= at { (day, 3.0 * c) } else { (day, c) }).collect();
        let a = with_rank_index(&years, &series, &market(), at, |s, v, u| (s.score(v, u), s.weights(v, u).unwrap()));
        let b = with_rank_index(&years, &series, &cut, at, |s, v, u| (s.score(v, u), s.weights(v, u).unwrap()));
        assert!(!a.0.is_empty());
        assert_eq!(a, b, "{at}");
        // control: a change of the market BEFORE the date does move the scores
        let early: Vec<(String, f64)> = market().into_iter().map(|(day, c)| if day.as_str() < "2020-08-01" && day.as_str() >= "2020-01-01" { (day, 3.0 * c) } else { (day, c) }).collect();
        let c = with_rank_index(&years, &series, &early, at, |s, v, u| s.score(v, u));
        assert_ne!(a.0, c, "{at}");
    }
}

/// The fixture with two sectors of 6 tickers (T00 to T05: P, T06 to T11: Q).
fn two_sectors() -> BTreeMap<String, String> {
    (0..N).map(|k| (format!("T{k:02}"), if k < 6 { "P" } else { "Q" }.to_string())).collect()
}

#[test]
fn pick_bottom_through_value_rank_gives_the_lowest_scores_of_each_sector() {
    let years = all_vintages();
    let series: BTreeMap<String, Vec<(String, f64)>> = (0..N).map(|k| (format!("T{k:02}"), closes(k, "2030-01-01"))).collect();
    let at = "2020-09-04";
    let run = |pick| with_rank_full(&years, &series, &market(), Some(two_sectors()), pick, at, |s, v, u| (s.score(v, u), s.weights(v, u).unwrap()));
    let ((scored, top), (_, bottom)) = (run(Pick::Top), run(Pick::Bottom));
    assert_eq!(scored.len(), N);
    let sectors = two_sectors();
    // the expected sets by hand: the highest and the lowest score of each sector (6 tickers: a fifth is 2 of them rounded up to 1)
    let extreme = |sign: f64, sector: &str| -> String {
        let mut v: Vec<&(String, f64)> = scored.iter().filter(|(t, _)| sectors[t] == sector).collect();
        v.sort_by(|a, b| (sign * b.1).total_cmp(&(sign * a.1)).then(a.0.cmp(&b.0)));
        v[0].0.clone()
    };
    let names = |w: &[(String, f64)]| -> Vec<String> { let mut n: Vec<String> = w.iter().map(|x| x.0.clone()).collect(); n.sort(); n };
    let mut want_top = vec![extreme(1.0, "P"), extreme(1.0, "Q")];
    let mut want_bottom = vec![extreme(-1.0, "P"), extreme(-1.0, "Q")];
    want_top.sort();
    want_bottom.sort();
    assert_eq!(names(&top), want_top);
    assert_eq!(names(&bottom), want_bottom);
    assert_ne!(top, bottom);
}

#[test]
fn the_weekly_strategy_gives_each_open_name_one_39th_for_12_weeks_and_drops_it_at_the_13th() {
    let years = all_vintages();
    let series: BTreeMap<String, Vec<(String, f64)>> = (0..N).map(|k| (format!("T{k:02}"), closes(k, "2030-01-01"))).collect();
    let start = d("2020-09-04");
    type Week = (Vec<(String, f64)>, BTreeMap<String, i64>);
    let weeks: Vec<Week> = with_rank_full(&years, &series, &market(), Some(two_sectors()), Pick::Top, "2020-09-04", |s, _, u| {
        let prices = crate::portfolio::Prices::from_raw(&series);
        let weekly = WeeklyValueRank { base: s, open: Default::default() };
        (0..16).map(|k| (weekly.weights(&View::new(start + 7 * k, &prices), u).unwrap(), weekly.open.lock().unwrap().clone())).collect()
    });
    let mut prev = 0usize;
    for (k, (w, open)) in weeks.iter().enumerate() {
        // each open name has the weight 1/39, whatever the size of the open set (1 / len would give 1/2 here)
        assert!(!w.is_empty() && w.iter().all(|(_, x)| (*x - 1.0 / 39.0).abs() < 1e-12), "week {k}: {w:?}");
        assert_eq!(w.len(), open.len());
        // the open set grows by 3 names at most each week
        assert!(w.len() <= prev + 3, "week {k}");
        prev = w.len();
    }
    // one name for each sector in the first week (the fifth of 6 tickers is 1), entry day = the first Friday
    let first: Vec<&String> = weeks[0].1.keys().collect();
    assert_eq!(first, ["T05", "T10"]);
    assert!(weeks[0].1.values().all(|e| *e == start));
    // the entry day stays for 12 more weeks (weeks 1 to 12) ...
    for k in 1..=12 {
        assert_eq!(weeks[k].1, weeks[0].1, "week {k}");
    }
    // ... and at the 13th week (91 days) the position is dropped; the same names rank first again and enter again that day
    assert!(weeks[13].1.values().all(|e| *e == start + 91), "{:?}", weeks[13].1);
    assert_eq!(weeks[13].1.keys().collect::<Vec<_>>(), first);
}

// ---- the signal panel (T-20261130-signal-panel) ----

/// The fixture and SPY (the market index) as the price series of a run.
fn run_series(cut: Option<i64>) -> BTreeMap<String, Vec<(String, f64)>> {
    let keep = |s: Vec<(String, f64)>| -> Vec<(String, f64)> { s.into_iter().filter(|(day, _)| cut.is_none_or(|c| d(day) < c)).collect() };
    let mut m: BTreeMap<String, Vec<(String, f64)>> = (0..N).map(|k| (format!("T{k:02}"), keep(closes(k, "2030-01-01")))).collect();
    m.insert("SPY".into(), keep(market()));
    m
}

fn tickers() -> Vec<String> {
    (0..N).map(|k| format!("T{k:02}")).collect()
}

/// Runs `f` on a `ValueRank` of the fixture, with the given years, panel, sector rule and pick.
#[allow(clippy::too_many_arguments)]
fn with_panel_scorer<T>(
    years: BTreeMap<String, Vintages>,
    series: &BTreeMap<String, Vec<(String, f64)>>,
    panel: Option<super::super::panel::Scores>,
    sectors: Option<BTreeMap<String, String>>,
    pick: Pick,
    f: impl FnOnce(ValueRank, &crate::portfolio::Prices) -> T,
) -> T {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (table, fade) = crate::dcf::auto_cli::load_table(&repo.join(crate::dcf::auto::DEFAULT_TABLE)).map_err(|e| e.0).unwrap();
    let rules = crate::dcf::auto_pit::parse_rules("").map_err(|e| e.0).unwrap();
    let params = RetParams { table: &table, fade: &fade, rules: &rules, curves: None, index: None, lag: 100, paths: 100, seed: 7 };
    let prices = crate::portfolio::Prices::from_raw(series);
    let index = market();
    let s = ValueRank { years, series, index: Some(&index), params, scored: Default::default(), sectors, pick, signals: Default::default(), panel, signal: Signal::P50Ratio, shuffle: None };
    f(s, &prices)
}

fn calendar(series: &BTreeMap<String, Vec<(String, f64)>>) -> Vec<i64> {
    series["SPY"].iter().map(|x| d(&x.0)).collect()
}

#[test]
fn a_run_with_the_panel_gives_the_same_report_as_the_run_without_it() {
    use crate::portfolio::panel::{build_rows, panel_days, scores_of};
    use crate::portfolio::{run_mode, Config, Rebalance};
    let series = run_series(None);
    let (start, end) = (d("2020-03-02"), d("2021-06-30"));
    let days = panel_days(&calendar(&series), start, end);
    let rows = with_panel_scorer(all_vintages(), &series, None, None, Pick::Top, |s, prices| build_rows(&s, prices, &Default::default(), &tickers(), &days).0);
    assert!(rows.len() > 200, "{}", rows.len());
    let scores = scores_of(&rows);
    for rebalance in [Rebalance::Monthly, Rebalance::Quarterly, Rebalance::Weekly] {
        for (sectors, pick) in [(None, Pick::Top), (Some(two_sectors()), Pick::Top), (Some(two_sectors()), Pick::Bottom)] {
            let cfg = Config { start, end, rebalance, cost_bp: 10.0 };
            let run = |years, panel| {
                with_panel_scorer(years, &series, panel, sectors.clone(), pick, |s, prices| {
                    let r = run_mode(prices, &tickers(), &s, &cfg, false).unwrap();
                    (r, s.scored_counts())
                })
            };
            let direct = run(all_vintages(), None);
            // the run with the panel has no years: no model can run
            let panelled = run(BTreeMap::new(), Some(scores.clone()));
            assert!(direct.0.rebalances > 3 && !direct.0.targets.is_empty());
            assert_eq!(format!("{:?}", direct.0), format!("{:?}", panelled.0), "{rebalance:?} {pick:?}");
            assert_eq!(direct.1, panelled.1);
            // the strategy text and the risk output come from the report: the same
            let risk = |r: &crate::portfolio::Report| format!("{:?}", crate::portfolio::risk::risk(r));
            assert_eq!(risk(&direct.0), risk(&panelled.0));
        }
    }
}

#[test]
fn a_panel_built_on_data_cut_at_day_d_has_the_same_rows_before_d() {
    use crate::portfolio::panel::{build_rows, panel_days};
    // D is a panel day (a Friday). The data are cut at D itself: no close of D or later, so a model that reads the close of D
    // or of the next day (D + 1) gives another row on D, and the test fails.
    let cut = d("2020-09-04");
    let (full, short) = (run_series(None), run_series(Some(cut)));
    let days = panel_days(&calendar(&full), d("2020-03-02"), d("2021-06-30"));
    let before: Vec<i64> = days.iter().copied().filter(|x| *x <= cut).collect();
    assert_eq!(before.last(), Some(&cut), "D is a day of the panel");
    assert!(before.len() > 20 && before.len() < days.len());
    let rows = |years, series| with_panel_scorer(years, series, None, None, Pick::Top, |s, prices| build_rows(&s, prices, &Default::default(), &tickers(), &before).0);
    // the vintage filed on 2021-02-19 is also cut: the facts of the short data end before D
    let short_years: BTreeMap<String, Vintages> = all_vintages().into_iter().map(|(t, v)| (t, Vintages(v.0.into_iter().filter(|x| x.0 < cut).collect(), v.1))).collect();
    let (a, b) = (rows(all_vintages(), &full), rows(short_years, &short));
    assert!(a.len() > 200);
    assert_eq!(a, b);
    // control: the days from D on do differ when the data are cut (the cut is not dead code)
    let after: Vec<i64> = days.iter().copied().filter(|x| *x >= d("2021-03-01")).collect();
    let late = |series| with_panel_scorer(all_vintages(), series, None, None, Pick::Top, |s, prices| build_rows(&s, prices, &Default::default(), &tickers(), &after).0);
    assert_ne!(late(&full), late(&short));
}

// ---- the short side test and the weekly rule (A-009) ----

#[test]
fn the_bottom_quintile_of_each_sector_has_the_sector_weights_of_the_list() {
    // The data of the top test: A has 10 tickers (score = index), B has 2, Z has no sector.
    let mut scored: Vec<(String, f64)> = (0..10).map(|i| (format!("A{i}"), i as f64)).collect();
    scored.extend([("B0".to_string(), 5.0), ("B1".to_string(), 1.0), ("Z".to_string(), 0.0)]);
    let sectors: BTreeMap<String, String> = (0..10).map(|i| (format!("A{i}"), "A".to_string())).chain([("B0".into(), "B".into()), ("B1".into(), "B".into())]).collect();
    let w = bottom_quintile_by_sector(scored, &sectors);
    // A: weight 10/13 over its bottom 2 (A0, A1); B: 2/13 on its bottom 1 (B1); Other: 1/13 on Z
    let n = 13.0;
    let want = [("A0", 5.0 / n), ("A1", 5.0 / n), ("B1", 2.0 / n), ("Z", 1.0 / n)];
    assert_eq!(w.len(), want.len());
    for ((t, x), (wt, wx)) in w.iter().zip(want) {
        assert_eq!(t, wt);
        assert!((x - wx).abs() < 1e-12, "{t} {x} {wx}");
    }
}

/// Scores of 4 sectors: X and Y have 10 tickers (X0..X9 score i; Y0..Y9 score i + 0.5), Z and W have 5 (Z0..Z4 score i;
/// W0..W4 score i - 0.5).
fn four_sectors() -> (Vec<(String, f64)>, BTreeMap<String, String>) {
    let mut scored = Vec::new();
    let mut sectors = BTreeMap::new();
    for (s, n, add) in [("X", 10, 0.0), ("Y", 10, 0.5), ("Z", 5, 0.0), ("W", 5, -0.5)] {
        for i in 0..n {
            scored.push((format!("{s}{i}"), i as f64 + add));
            sectors.insert(format!("{s}{i}"), s.to_string());
        }
    }
    (scored, sectors)
}

#[test]
fn a_small_sector_is_ranked_with_other_and_the_rank_is_the_mid_rank_percentile() {
    // V has 3 scored tickers, and 2 tickers have no sector: together 5 in "Other".
    let scored: Vec<(String, f64)> = [("V0", 5.0), ("V1", 4.0), ("V2", 3.0), ("N0", 2.0), ("N1", 1.0)].iter().map(|(t, x)| (t.to_string(), *x)).collect();
    let sectors: BTreeMap<String, String> = ["V0", "V1", "V2"].iter().map(|t| (t.to_string(), "V".to_string())).collect();
    let r = rank_in_sector(&scored, &sectors);
    assert!(r.iter().all(|x| x.sector == "Other"));
    let rank_of = |t: &str| r.iter().find(|x| x.ticker == t).unwrap().rank;
    for (t, want) in [("V0", 0.9), ("V1", 0.7), ("V2", 0.5), ("N0", 0.3), ("N1", 0.1)] {
        assert!((rank_of(t) - want).abs() < 1e-12, "{t}");
    }
    assert_eq!(r.iter().filter(|x| x.top_fifth).map(|x| x.ticker.as_str()).collect::<Vec<_>>(), ["V0"]);
}

#[test]
fn the_weekly_choice_is_one_for_each_sector_in_the_top_fifth_and_fewer_than_3_when_fewer_qualify() {
    let (scored, sectors) = four_sectors();
    let mut open = BTreeMap::new();
    let d0 = d("2020-01-31");
    // Week 1: the best of each sector is X9 (rank 0.95, score 9), Y9 (0.95, 9.5), Z4 (0.9, 4), W4 (0.9, 3.5).
    // Highest rank first, then the higher score: Y9, X9, Z4. W4 is the fourth: not taken (3 at most).
    assert_eq!(weekly_step(&mut open, d0, &scored, &sectors), ["Y9", "X9", "Z4"]);
    // Week 2: Y9, X9, Z4 are held. W4 (0.9); the next in the top 2 of X and Y (X8 0.85, Y8 0.85 with the higher score).
    // Z has a top fifth of 1 place (held): no Z candidate. The third place goes to Y8, not to X8.
    assert_eq!(weekly_step(&mut open, d0 + 7, &scored, &sectors), ["W4", "Y8", "X8"]);
    // Week 3: all top-fifth places of the 4 sectors are held: no trade (fewer than 3).
    assert!(weekly_step(&mut open, d0 + 14, &scored, &sectors).is_empty());
    assert_eq!(open.len(), 6);
    // One sector with a free place gives one trade
    let mut few = BTreeMap::new();
    let only_w: Vec<(String, f64)> = scored.iter().filter(|x| x.0.starts_with('W')).cloned().collect();
    assert_eq!(weekly_step(&mut few, d0, &only_w, &sectors), ["W4"]);
}

#[test]
fn a_ticker_outside_the_top_fifth_is_never_chosen() {
    let (scored, sectors) = four_sectors();
    let ranked = rank_in_sector(&scored, &sectors);
    // X9 held, X8 held: the next X ticker, X7, is not in the top 2 of 10.
    let held = |t: &str| t == "X9" || t == "X8";
    let new = choose_new(&ranked, &held, 10);
    assert!(!new.iter().any(|t| t.starts_with('X')), "{new:?}");
    assert_eq!(new, ["Y9", "Z4", "W4"]);
}

#[test]
fn the_position_is_dropped_13_weeks_or_91_days_after_the_entry() {
    let d0 = d("2020-01-31");
    let mut open: BTreeMap<String, i64> = [("A".to_string(), d0), ("B".to_string(), d0 + 7)].into_iter().collect();
    weekly_step(&mut open, d0 + 90, &[], &BTreeMap::new());
    assert_eq!(open.len(), 2, "90 days: held");
    weekly_step(&mut open, d0 + 91, &[], &BTreeMap::new());
    assert_eq!(open.keys().collect::<Vec<_>>(), ["B"], "91 days: A is dropped, B (84 days) stays");
    weekly_step(&mut open, d0 + 98, &[], &BTreeMap::new());
    assert!(open.is_empty());
    // 13 weekly Fridays: the entry of week 1 is dropped at week 14 (the call of index 13)
    let (scored, sectors) = four_sectors();
    let mut open = BTreeMap::new();
    weekly_step(&mut open, d0, &scored, &sectors);
    for k in 1..13 {
        weekly_step(&mut open, d0 + 7 * k, &[], &sectors);
        assert_eq!(open.len(), 3, "week {k}");
    }
    weekly_step(&mut open, d0 + 7 * 13, &[], &sectors);
    assert!(open.is_empty());
}

#[test]
fn at_most_39_positions_are_open() {
    let (scored, sectors) = four_sectors();
    let d0 = d("2020-01-31");
    // 38 open positions from last week: room for 1 new
    let mut open: BTreeMap<String, i64> = (0..38).map(|i| (format!("H{i:02}"), d0 - 7)).collect();
    assert_eq!(weekly_step(&mut open, d0, &scored, &sectors), ["Y9"]);
    assert_eq!(open.len(), 39);
    assert!(weekly_step(&mut open, d0 + 7, &scored, &sectors).is_empty());
    assert_eq!(open.len(), 39);
    // 3 a week for 12 weeks and no exit yet: 36, then 39 at the 13th week
    let mut open = BTreeMap::new();
    let mut n = 0;
    for k in 0..13 {
        // each week 4 new sectors of 5 tickers with new names: no ticker is held, 3 qualify
        let mut sc = Vec::new();
        let mut sec = BTreeMap::new();
        for s in ["P", "Q", "R", "T"] {
            for i in 0..5 {
                let t = format!("{s}{k:02}_{i}");
                sc.push((t.clone(), i as f64));
                sec.insert(t, format!("{s}{k:02}"));
            }
        }
        n += weekly_step(&mut open, d0 + 7 * k, &sc, &sec).len();
    }
    assert_eq!((n, open.len()), (39, 39));
}

// ---- the ratio columns, the signal choice and the shuffle (T-20261130-panel-ratios-shuffle) ----

fn year(ocf: Option<f64>, capex: Option<f64>, ni: Option<f64>, equity: Option<f64>, shares: Option<f64>) -> YearData {
    YearData { operating_cash_flow: ocf, capex, net_income_common: ni, equity_common: equity, shares, ..Default::default() }
}

#[test]
fn the_three_ratios_are_over_the_market_cap_with_the_share_count_of_the_model() {
    // market cap = 100 shares x 20 = 2000: FCF (500 - 100) / 2000, earnings 200 / 2000, book -300 / 2000 (a negative equity is kept)
    let r = ratios(&year(Some(500.0), Some(100.0), Some(200.0), Some(-300.0), Some(100.0)), 20.0, false);
    assert_eq!(r, Ratios { fcf_yield: Some(0.2), earnings_yield: Some(0.1), book_to_price: Some(-0.15) });
    // a missing input gives an empty ratio for that ratio only: no capex, no FCF
    let r = ratios(&year(Some(500.0), None, Some(200.0), None, Some(100.0)), 20.0, false);
    assert_eq!(r, Ratios { fcf_yield: None, earnings_yield: Some(0.1), book_to_price: None });
    // no share count (or 0): no ratio, and the share count is not guessed
    assert_eq!(ratios(&year(Some(500.0), Some(100.0), Some(200.0), Some(300.0), None), 20.0, false), Ratios::default());
    assert_eq!(ratios(&year(Some(500.0), Some(100.0), Some(200.0), Some(300.0), Some(0.0)), 20.0, true), Ratios::default());
    // the model's rule `shares_latest`: the count at the end of the period (102) plus the dilution (100 - 98) = 104
    let mut y = year(Some(500.0), Some(100.0), Some(200.0), Some(300.0), Some(100.0));
    y.shares_outstanding = Some(102.0);
    y.shares_basic = Some(98.0);
    assert_eq!(ratios(&y, 20.0, true).earnings_yield, Some(200.0 / 2080.0));
    assert_eq!(ratios(&y, 20.0, false).earnings_yield, Some(200.0 / 2000.0));
}

/// 12 tickers on one day with a cell each: score k; fcf_yield 11 - k; earnings_yield k % 3 (T05 has none); book_to_price k - 5.
fn cells() -> super::super::panel::Scores {
    use super::super::panel::Cell;
    let day: BTreeMap<String, Cell> = (0..N)
        .map(|k| {
            let c = Cell { score: k as f64, accession: format!("A{k}"), fcf_yield: Some(11.0 - k as f64), earnings_yield: (k != 5).then_some((k % 3) as f64), book_to_price: Some(k as f64 - 5.0) };
            (format!("T{k:02}"), c)
        })
        .collect();
    BTreeMap::from([(d("2020-09-04"), day)])
}

/// The scores (ticker, value) of the fixture panel on its day, for a signal and a shuffle.
type Scored = Vec<(String, f64)>;
fn panel_run(signal: Signal, shuffle: Option<u64>) -> (Scored, Scored) {
    with_panel_scorer(BTreeMap::new(), &run_series(None), Some(cells()), None, Pick::Top, |mut s, prices| {
        s.signal = signal;
        s.shuffle = shuffle;
        let v = View::new(d("2020-09-04"), prices);
        (s.score(&v, &tickers()), s.weights(&v, &tickers()).unwrap())
    })
}

fn names(w: &[(String, f64)]) -> Vec<&str> {
    w.iter().map(|x| x.0.as_str()).collect()
}

#[test]
fn the_signal_choice_changes_the_ranking() {
    // 12 names: the top quintile is 2 names, equal weight 1/2
    let (sc, w) = panel_run(Signal::P50Ratio, None);
    assert_eq!((sc.len(), names(&w)), (12, vec!["T10", "T11"]));
    assert!(w.iter().all(|x| x.1 == 0.5));
    assert_eq!(names(&panel_run(Signal::FcfYield, None).1), ["T00", "T01"]);
    assert_eq!(names(&panel_run(Signal::BookToPrice, None).1), ["T10", "T11"]);
    // earnings_yield: T05 has an empty cell, so 11 names are scored; the top value is 2 (T02, T05 left out, T08, T11): the tie goes to the ticker order
    let (sc, w) = panel_run(Signal::EarningsYield, None);
    assert_eq!(sc.len(), 11);
    assert!(!sc.iter().any(|x| x.0 == "T05"));
    assert_eq!(names(&w), ["T02", "T08"]);
    assert_eq!(Signal::parse("fcf_yield"), Ok(Signal::FcfYield));
    assert!(Signal::parse("pe").unwrap_err().contains("p50_ratio, fcf_yield, earnings_yield or book_to_price"));
}

#[test]
fn a_shuffle_with_a_fixed_seed_gives_a_fixed_permutation_that_keeps_the_values() {
    let base: Vec<(String, f64, String)> = (0..8).map(|k| (format!("T{k}"), k as f64, String::new())).collect();
    let run = |seed: u64, day: i64| {
        let mut v = base.clone();
        shuffle_scores(&mut v, seed, day);
        v
    };
    let values = |v: &[(String, f64, String)]| v.iter().map(|x| x.1).collect::<Vec<f64>>();
    // the same seed and day twice: the same result; the tickers keep their order
    assert_eq!(run(7, 18_500), run(7, 18_500));
    assert_eq!(run(7, 18_500).iter().map(|x| x.0.clone()).collect::<Vec<_>>(), base.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
    // the set of values is the same (sorted)
    let mut sorted = values(&run(7, 18_500));
    sorted.sort_by(|a, b| a.total_cmp(b));
    assert_eq!(sorted, values(&base));
    // a different seed or day differs, and the permutation is not the identity
    assert_ne!(values(&run(7, 18_500)), values(&run(1, 18_500)));
    assert_ne!(values(&run(7, 18_500)), values(&run(7, 18_501)));
    assert_ne!(values(&run(7, 18_500)), values(&base));
    // the fixed answer
    assert_eq!(values(&run(7, 18_500)), FIXED_SHUFFLE.to_vec());
}

const FIXED_SHUFFLE: [f64; 8] = [2.0, 4.0, 3.0, 1.0, 0.0, 5.0, 7.0, 6.0];

#[test]
fn a_shuffled_run_is_reproducible_differs_with_the_seed_and_keeps_the_score_values_of_the_date() {
    let (plain, _) = panel_run(Signal::P50Ratio, None);
    let (a, wa) = panel_run(Signal::P50Ratio, Some(7));
    let (b, wb) = panel_run(Signal::P50Ratio, Some(7));
    let (c, _) = panel_run(Signal::P50Ratio, Some(8));
    assert_eq!((&a, &wa), (&b, &wb));
    assert_ne!(a, c);
    assert_ne!(a, plain);
    let vals = |x: &[(String, f64)]| {
        let mut v: Vec<f64> = x.iter().map(|y| y.1).collect();
        v.sort_by(|p, q| p.total_cmp(q));
        v
    };
    assert_eq!(vals(&a), vals(&plain));
    assert_eq!(vals(&c), vals(&plain));
    // the same tickers are scored
    assert_eq!(a.iter().map(|x| &x.0).collect::<Vec<_>>(), plain.iter().map(|x| &x.0).collect::<Vec<_>>());
}

/// A panel with a cell on each calendar day of the run for the tickers that `has(ticker, day)` allows. The score is a function of both.
fn full_panel(start: i64, end: i64, has: impl Fn(usize, i64) -> bool) -> super::super::panel::Scores {
    use super::super::panel::Cell;
    (start..=end)
        .map(|day| {
            let cells: BTreeMap<String, Cell> = (0..N)
                .filter(|k| has(*k, day))
                .map(|k| (format!("T{k:02}"), Cell { score: ((k as i64 * 7 + day * 3) % 11) as f64 + 0.5, accession: format!("A{k}"), fcf_yield: None, earnings_yield: None, book_to_price: None }))
                .collect();
            (day, cells)
        })
        .collect()
}

/// The fixture has 12 names, not 4: a strategy with fewer than `MIN_SCORED` scored names holds cash.
#[test]
fn the_matched_benchmark_has_excess_zero_against_a_strategy_that_holds_all_scored_names_with_a_random_score() {
    use crate::portfolio::{run_mode, Config, Rebalance};
    let series = run_series(None);
    let (start, end) = (d("2020-03-02"), d("2021-06-30"));
    let panel = full_panel(start, end, |_, _| true);
    for cost_bp in [0.0, 10.0] {
        let cfg = Config { start, end, rebalance: Rebalance::Monthly, cost_bp };
        for hold in [false, true] {
            // the strategy: N = all names, a permuted score (the score does not change the weights)
            let (strategy, twin, plain) = with_panel_scorer(BTreeMap::new(), &series, Some(panel.clone()), None, Pick::All, |mut s, prices| {
                s.shuffle = Some(101);
                let a = run_mode(prices, &tickers(), &s, &cfg, hold).unwrap();
                let b = run_mode(prices, &tickers(), &s.all_names_twin(), &cfg, hold).unwrap();
                let c = run_mode(prices, &tickers(), &EqualWeight, &cfg, hold).unwrap();
                (a, b, c)
            });
            assert!(strategy.rebalances > 10 && strategy.fund.annual.is_finite());
            assert_eq!(strategy.fund.annual - twin.fund.annual, 0.0, "cost {cost_bp} hold {hold}");
            // every name is scored on every day, so the matched line is also the plain equal weight of the list
            assert_eq!(twin.fund.annual, plain.fund.annual, "cost {cost_bp} hold {hold}");
        }
    }
}

#[test]
fn matched_report_is_the_twin_run_with_the_cost_and_the_hold_mode_of_the_strategy() {
    use crate::portfolio::{run_mode, Config, Rebalance};
    let series = run_series(None);
    let (start, end) = (d("2020-03-02"), d("2021-06-30"));
    let cut = d("2020-12-01");
    let panel = full_panel(start, end, |k, day| k >= 2 || day < cut);
    let cfg = Config { start, end, rebalance: Rebalance::Monthly, cost_bp: 10.0 };
    with_panel_scorer(BTreeMap::new(), &series, Some(panel), None, Pick::Top, |s, prices| {
        let got = ValueRank::matched_report(prices, &tickers(), &s, &cfg, true).unwrap();
        let want = run_mode(prices, &tickers(), &s.all_names_twin(), &cfg, true).unwrap();
        assert_eq!((&got.nav, &got.trades.len(), got.cost_total), (&want.nav, &want.trades.len(), want.cost_total));
        // the controls: a run without the cost or without the hold mode is a different line, so the test can see a wrong call
        let no_cost = run_mode(prices, &tickers(), &s.all_names_twin(), &Config { cost_bp: 0.0, ..cfg.clone() }, true).unwrap();
        let no_hold = run_mode(prices, &tickers(), &s.all_names_twin(), &cfg, false).unwrap();
        assert!(want.cost_total > 0.0 && got.nav != no_cost.nav && got.nav != no_hold.nav);
    });
}

#[test]
fn strategy_and_matched_run_both_lines_with_the_same_cost_and_hold_mode() {
    use crate::portfolio::{run_mode, Config, Rebalance};
    let series = run_series(None);
    let (start, end) = (d("2020-03-02"), d("2021-06-30"));
    let cut = d("2020-12-01");
    let panel = full_panel(start, end, |k, day| k >= 2 || day < cut);
    let cfg = Config { start, end, rebalance: Rebalance::Monthly, cost_bp: 10.0 };
    with_panel_scorer(BTreeMap::new(), &series, Some(panel), None, Pick::Top, |s, prices| {
        let want_strategy = run_mode(prices, &tickers(), &s, &cfg, true).unwrap();
        let want_matched = run_mode(prices, &tickers(), &s.all_names_twin(), &cfg, true).unwrap();
        let same_cost = |a: &crate::portfolio::Report, b: &crate::portfolio::Report| (a.nav == b.nav) && a.cost_total == b.cost_total && a.trades.len() == b.trades.len();
        let (got, matched) = s.strategy_and_matched(false, true, prices, &tickers(), &cfg, true).unwrap();
        assert!(same_cost(&got, &want_strategy) && same_cost(matched.as_ref().unwrap(), &want_matched));
        assert!(want_strategy.cost_total > 0.0 && want_strategy.nav != want_matched.nav);
    });
}

#[test]
fn the_matched_set_changes_by_date_as_names_gain_or_lose_a_score() {
    use crate::portfolio::{run_mode, Config, Rebalance, View};
    let series = run_series(None);
    let (start, end) = (d("2020-03-02"), d("2021-06-30"));
    let cut = d("2020-12-01");
    // T00 and T01 have a score before the cut only; the other ten always (10 = MIN_SCORED)
    let panel = full_panel(start, end, |k, day| k >= 2 || day < cut);
    let cfg = Config { start, end, rebalance: Rebalance::Monthly, cost_bp: 0.0 };
    with_panel_scorer(BTreeMap::new(), &series, Some(panel), None, Pick::Top, |s, prices| {
        let twin = s.all_names_twin();
        let (early, late) = (twin.weights(&View::new(d("2020-09-04"), prices), &tickers()).unwrap(), twin.weights(&View::new(d("2021-03-05"), prices), &tickers()).unwrap());
        assert_eq!((early.len(), late.len()), (12, 10));
        assert!(early.iter().all(|w| (w.1 - 1.0 / 12.0).abs() < 1e-12) && late.iter().all(|w| (w.1 - 1.0 / 10.0).abs() < 1e-12));
        assert!(!names(&late).iter().any(|t| ["T00", "T01"].contains(t)));
        // the run sees the change, and its line differs from the equal weight of the whole list
        let twin = s.all_names_twin();
        let m = run_mode(prices, &tickers(), &twin, &cfg, false).unwrap();
        let counts = twin.scored_counts();
        assert_eq!((counts.iter().copied().max(), counts.iter().copied().min()), (Some(12), Some(10)));
        let whole = run_mode(prices, &tickers(), &EqualWeight, &cfg, false).unwrap();
        assert!(m.fund.annual != whole.fund.annual);
    });
}
