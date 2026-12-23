//! The tests of `calibrate.rs`.

use super::*;

fn d(s: &str) -> i64 {
    mapcheck::dates::parse(s).unwrap()
}

fn prices(items: Vec<(&str, Vec<(i64, f64)>)>) -> Prices {
    Prices(items.into_iter().map(|(t, s)| (t.to_string(), s)).collect())
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn row(date: i64, ticker: &str, rank: f64, excess: Option<f64>) -> RankRow {
    RankRow { date, ticker: ticker.into(), sector: "S".into(), rank, ratio: 1.0, fwd: excess, excess }
}

fn entry(date: i64, ticker: &str, excess: Option<f64>, reentry: bool) -> EntryRow {
    EntryRow { row: row(date, ticker, 0.95, excess), reentry }
}

#[test]
fn the_forward_return_is_from_the_close_of_the_day_to_the_last_close_on_or_before_day_plus_91() {
    let d0 = d("2020-01-31");
    // closes on the days 0, 1, 90, 92 only; the close of day 91 is missing: the last close on or before it is day 90
    let s = vec![(d0, 100.0), (d0 + 1, 101.0), (d0 + 90, 120.0), (d0 + 92, 150.0)];
    let p = prices(vec![("A", s)]);
    near(forward_return(&p, "A", d0, d0 + 200).unwrap(), 0.20);
    // no close on the day itself (d0 + 2): the close of the day before is the start (101); the end day is d0 + 93: close of day 92
    near(forward_return(&p, "A", d0 + 2, d0 + 200).unwrap(), 150.0 / 101.0 - 1.0);
    // the data end before the day + 91: no outcome
    assert_eq!(forward_return(&p, "A", d0, d0 + 90), None);
    near(forward_return(&p, "A", d0, d0 + 91).unwrap(), 0.20);
    // a close older than STALE_DAYS on the day: no outcome
    assert_eq!(forward_return(&p, "A", d0 + 20, d0 + 200), None);
    assert_eq!(forward_return(&p, "Z", d0, d0 + 200), None);
}

#[test]
fn deciles_and_the_weekly_spread_have_fixed_answers() {
    assert_eq!([0.0, 0.0999, 0.1, 0.55, 0.8999, 0.9, 0.95, 1.0].map(decile), [0, 0, 1, 5, 8, 9, 9, 9]);
    let rows = [
        row(1, "A", 0.95, Some(0.10)),
        row(1, "B", 0.92, Some(0.20)), // top decile mean 0.15
        row(1, "C", 0.50, Some(9.0)),  // the middle is not in the spread
        row(1, "D", 0.05, Some(-0.05)),
        row(1, "E", 0.02, Some(0.05)), // bottom decile mean 0.00
        row(2, "A", 0.95, Some(0.30)),
        row(2, "D", 0.05, Some(0.10)), // spread 0.20
        row(3, "A", 0.95, None),       // no outcome: no spread on day 3
        row(3, "D", 0.05, Some(0.10)),
        row(4, "A", 0.95, Some(0.10)), // no bottom decile on day 4
    ];
    let r: Vec<&RankRow> = rows.iter().collect();
    let sp = weekly_spreads(&r);
    assert_eq!(sp.len(), 2);
    assert_eq!(sp[0].0, 1);
    near(sp[0].1, 0.15);
    near(sp[1].1, 0.20);
    let m = decile_means(&r);
    near(m[9].0, (0.10 + 0.20 + 0.30 + 0.10) / 4.0);
    assert_eq!((m[9].1, m[0].1, m[5].1, m[3].1), (4, 4, 1, 0));
    assert!(m[3].0.is_nan());
}

#[test]
fn the_13_phases_take_every_13th_week() {
    let s: Vec<(i64, f64)> = (0..30).map(|i| (i, i as f64)).collect();
    let m = phase_means(&s);
    assert_eq!(m.len(), 13);
    near(m[0], (0.0 + 13.0 + 26.0) / 3.0); // weeks 0, 13, 26
    near(m[4], (4.0 + 17.0) / 2.0); // weeks 4 and 17 (the week 30 is not in the series)
    near(m[12], (12.0 + 25.0) / 2.0);
    assert_eq!(phase_means(&s[..5]).len(), 5); // a short series: the phases with no week are left out
    assert!(phase_means(&[]).is_empty());
}

#[test]
fn percentiles_and_the_distribution_have_fixed_answers() {
    let xs = [-0.2, -0.1, 0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]; // 11 points
    let s = dist(&xs);
    assert_eq!(s.n, 11);
    near(s.hit, 8.0 / 11.0); // 0.0 is not above 0
    near(s.mean, 0.3);
    near(s.p10, -0.1); // h = 0.1 * 10 = 1
    near(s.p5, -0.15); // h = 0.5: halfway between -0.2 and -0.1
    assert!(dist(&[]).mean.is_nan());
}

#[test]
fn the_bootstrap_is_deterministic_with_a_seed_and_the_seed_matters() {
    let series: Vec<(f64, f64)> = (0..60).map(|i| (((i * 37) % 11) as f64 - 4.0, 1.0)).collect();
    let a = block_bootstrap(&series, 4, 2000, 7, 0.0).unwrap();
    let b = block_bootstrap(&series, 4, 2000, 7, 0.0).unwrap();
    let c = block_bootstrap(&series, 4, 2000, 8, 0.0).unwrap();
    assert_eq!(a, b);
    assert_ne!(a.se, c.se);
}

#[test]
fn a_bootstrap_p_of_zero_is_written_as_below_one_over_reps() {
    assert_eq!(p_text(0.0, 10_000), "below 1/10000");
    assert_eq!(p_text(0.0123, 10_000), "0.0123");
    let b = block_bootstrap(&[(2.0, 1.0); 10], 3, 500, 7, 0.0).unwrap();
    assert!(boot_line("x", Some(b)).contains("one-sided p below 1/500"));
}

#[test]
fn the_bootstrap_is_right_on_known_cases() {
    // A constant series above the null: every resample equals the data, p = 0, se = 0, the interval is the point.
    let b = block_bootstrap(&[(2.0, 1.0); 10], 3, 500, 7, 0.0).unwrap();
    near(b.stat, 2.0);
    near(b.se, 0.0);
    near(b.p, 0.0);
    near(b.lo, 2.0);
    near(b.hi, 2.0);
    // The same series, null equal to the data: p = 1.
    near(block_bootstrap(&[(2.0, 1.0); 10], 3, 500, 7, 2.0).unwrap().p, 1.0);
    // +1, -1, +1, -1 with blocks of 2: each block sums to 0, so every resample has the mean 0 (the data mean).
    let alt = [(1.0, 1.0), (-1.0, 1.0), (1.0, 1.0), (-1.0, 1.0)];
    let b = block_bootstrap(&alt, 2, 500, 7, 0.0).unwrap();
    near(b.stat, 0.0);
    near(b.se, 0.0);
    // A block as long as the series gives a rotation: the mean does not move.
    let s: Vec<(f64, f64)> = (0..8).map(|i| (i as f64, 1.0)).collect();
    near(block_bootstrap(&s, 8, 300, 7, 0.0).unwrap().se, 0.0);
    // The standard error of a mean of 100 values, half 0 and half 1, with blocks of 1: sd 0.5 / sqrt(100) = 0.05.
    let iid: Vec<(f64, f64)> = (0..100).map(|i| ((i % 2) as f64, 1.0)).collect();
    let b = block_bootstrap(&iid, 1, 20000, 7, 0.5).unwrap();
    near(b.stat, 0.5);
    assert!((b.se - 0.05).abs() < 0.003, "{}", b.se);
    assert!((b.p - 0.5).abs() < 0.05, "{}", b.p); // the data are at the null: p near one half
    assert!((b.lo - (0.5 - 1.96 * 0.05)).abs() < 0.02 && (b.hi - (0.5 + 1.96 * 0.05)).abs() < 0.02, "{} {}", b.lo, b.hi);
    // A ratio statistic: 2 hits of 3 entries in week 1 and 0 of 1 in week 2 is 2 of 4.
    near(block_bootstrap(&[(2.0, 3.0), (0.0, 1.0)], 1, 100, 7, 0.5).unwrap().stat, 0.5);
    assert_eq!(block_bootstrap(&[], 1, 100, 7, 0.0), None);
    assert_eq!(block_bootstrap(&[(1.0, 0.0)], 1, 100, 7, 0.0), None);
}

#[test]
fn the_base_rate_difference_is_the_hit_of_the_entries_less_the_share_of_all_scored_names() {
    // Week 1: 4 scored names with excess +, +, -, - (base 0.5); 2 entries: +, + (hit 1.0): difference +0.5.
    // Week 2: 2 scored names +, - (base 0.5); 1 entry: - (hit 0): difference -0.5. Week 3: an entry with no outcome: no week.
    let rows = [row(1, "A", 0.9, Some(0.1)), row(1, "B", 0.8, Some(0.2)), row(1, "C", 0.3, Some(-0.1)), row(1, "D", 0.2, Some(-0.2)), row(2, "A", 0.9, Some(0.1)), row(2, "B", 0.8, Some(-0.1)), row(3, "A", 0.9, None)];
    let ent = [entry(1, "A", Some(0.1), false), entry(1, "B", Some(0.2), false), entry(2, "B", Some(-0.1), false), entry(3, "A", None, false)];
    let r = base_rate_differences(&rows, &ent);
    assert_eq!(r.len(), 2);
    near(r[0].1, 0.5);
    near(r[1].1, -0.5);
}

#[test]
fn the_tail_test_uses_only_entries_that_closed_before_the_week() {
    // 40 entries on day 0, with the excess 1..40 (in units of 0.01). They close on day 91: a week W sees them only if 0 + 91 < W.
    let mut ent: Vec<EntryRow> = (1..=40).map(|i| entry(0, &format!("T{i}"), Some(i as f64 / 100.0), false)).collect();
    // week 91: the entries of day 0 closed on day 91, not before it: no stated figure (nothing closed before day 91)
    // week 98: 40 closed entries. Three entries of that week: 0.045 (below the P10), 0.003 (below the P5 and the P10), 0.5.
    ent.extend([entry(98, "N1", Some(0.045), false), entry(98, "N2", Some(0.003), false), entry(98, "N3", Some(0.5), false)]);
    ent.push(entry(91, "N4", Some(-5.0), false)); // the week 91: no figure
    ent.push(entry(105, "N5", None, false)); // no outcome: not a week
    let tw = tail_weeks(&ent, 0);
    assert_eq!(tw.len(), 1);
    let w = &tw[0];
    assert_eq!((w.date, w.closed, w.n), (98, 40, 3));
    // sorted 0.01 .. 0.40: P10: h = 0.1 * 39 = 3.9: 0.04 + 0.9 * 0.01 = 0.049; P5: h = 1.95: 0.02 + 0.95 * 0.01 = 0.0295
    near(w.p10, 0.049);
    near(w.p5, 0.0295);
    assert_eq!((w.below10, w.below5), (2, 1));
    // a window with fewer than MIN_TAIL closed entries gives no week; `from` cuts the early weeks
    assert!(tail_weeks(&ent[..20], 0).is_empty());
    assert!(tail_weeks(&ent, 99).is_empty());
}

#[test]
fn the_windows_file_is_parsed() {
    let w = parse_windows("# a comment\nname,start,end\n2020-03,2020-02-21,2021-03-16\n2026-11 (open),2026-11-04,2026-11-19\n").unwrap();
    assert_eq!(w.len(), 2);
    assert_eq!((w[0].name.as_str(), w[0].start, w[0].end), ("2020-03", d("2020-02-21"), d("2021-03-16")));
    assert!(parse_windows("x,2020-01-01,notadate").is_err());
}

/// 3 years of weekly data (2018 to 2020), 12 weeks in each, with a top decile (A) that beats the bottom (B) by `gap`.
fn weekly_fixture(gap: f64) -> (Vec<RankRow>, Vec<EntryRow>) {
    let mut rows = Vec::new();
    let mut ent = Vec::new();
    for (yi, y) in [2018, 2019, 2020].iter().enumerate() {
        for w in 0..12 {
            let day = d(&format!("{y}-03-01")) + 7 * w;
            let g = gap + 0.01 * ((w % 3) as f64 - 1.0) + 0.001 * yi as f64;
            rows.push(row(day, "A", 0.95, Some(g / 2.0)));
            rows.push(row(day, "B", 0.05, Some(-g / 2.0)));
            ent.push(entry(day, "A", Some(g / 2.0), w % 2 == 1));
        }
    }
    (rows, ent)
}

#[test]
fn the_summary_gives_each_test_its_rule_its_value_and_a_verdict() {
    let p = StatParams { block_weeks: 6, seed: 7, reps: 300 };
    let (rows, ent) = weekly_fixture(0.04);
    let win = [Window { name: "W".into(), start: d("2019-03-01"), end: d("2019-05-01") }];
    let t = summary(&rows, &ent, &win, &p);
    // d_w = gap + 0.01 * (w % 3 - 1) + 0.001 * year index: the mean over 36 weeks is 0.04 + 0.001
    assert!(t.contains("d_w over 36 weeks, block 6: mean +4.10%"), "{t}");
    assert!(t.contains("T2 PASS"), "{t}");
    assert!(t.contains("check block 13") && t.contains("check block 52"), "{t}");
    assert!(t.contains("13 phases"), "{t}");
    assert!(t.contains("worst 13-week d_w: +3.00% on 2018-03-01"), "{t}"); // the week with w % 3 == 0 gives gap - 0.01 = 0.03; the first is 2018-03-01
    // by year: each year has d_w mean gap + 0.001 * yi; entries are half of it (g / 2)
    assert!(t.contains("2018: +2.00% (12), +4.00% (12)"), "{t}");
    assert!(t.contains("2020: +2.10% (12), +4.20% (12)"), "{t}");
    // 3 years: fewer than 7: T4 fails by the rule even if every year is above 0
    assert!(t.contains("years 3/3 (need 7 and 7)"), "{t}");
    assert!(t.contains("T4 FAIL"), "{t}");
    // the entries have a hit rate of 100% and the base rate is 50%: difference +50%
    assert!(t.contains("hit rate less base rate over 36 weeks: mean +50.00%"), "{t}");
    assert!(t.contains("Rule A PASS"), "{t}");
    // fewer than 30 entries closed before any week from 2019-01: no stated figure, Rule B fails
    assert!(t.contains("0 entries in 0 weeks") && t.contains("Rule B FAIL"), "{t}");
    assert!(t.contains("W 2019-03-01 to 2019-05-01: d_w +4.10% (9), entries +2.05% (9), tail 0.0% / 0.0% (0)"), "{t}");
    assert!(t.contains("NOT ALL PASS"), "{t}");
    // a negative gap fails T2
    let (rows, ent) = weekly_fixture(-0.04);
    assert!(summary(&rows, &ent, &[], &p).contains("T2 FAIL"));
}

// ---- no look-ahead: the score does not read the outcome ----

/// A score of the view only: the close before the date over the close 30 days before it (it reads closes before the day).
fn momentum_score(v: &View, universe: &[String]) -> Vec<(String, f64)> {
    universe
        .iter()
        .filter_map(|t| {
            let (_, last) = v.last_close(t)?;
            let (_, old) = v.close_asof(t, v.date() - 30).ok().flatten()?;
            Some((t.clone(), last / old - 1.0))
        })
        .collect()
}

fn fixture(poison_from: i64) -> (Prices, Vec<String>, BTreeMap<String, String>) {
    let names: Vec<String> = (0..10).map(|k| format!("T{k}")).collect();
    let start = d("2020-01-01");
    let mut items = Vec::new();
    for (k, n) in names.iter().enumerate() {
        let s: Vec<(i64, f64)> = (0..300).map(|i| (start + i, if start + i >= poison_from { 1000.0 * (k as f64 + 1.0) } else { 50.0 * (1.0 + 0.002 * ((k as f64 + 1.0) * (i as f64)).sin() + 0.0005 * k as f64 * i as f64) })).collect();
        items.push((n.as_str(), s));
    }
    let mut p = prices(items.iter().map(|(n, s)| (*n, s.clone())).collect());
    p.0.insert("SPY".into(), (0..300).map(|i| (start + i, 100.0)).collect());
    let sectors = names.iter().enumerate().map(|(k, n)| (n.clone(), if k < 5 { "X".to_string() } else { "Y".to_string() })).collect();
    (p, names, sectors)
}

#[test]
fn a_price_after_the_date_does_not_change_the_score_the_rank_or_the_entries_only_the_outcome() {
    let rdays: Vec<i64> = (0..6).map(|i| d("2020-05-01") + 7 * i).collect(); // all before the poison day
    let poison = d("2020-06-15");
    let last = d("2020-01-01") + 299;
    let (clean_p, names, sectors) = fixture(i64::MAX);
    let (bad_p, _, _) = fixture(poison);
    let (r1, e1) = collect(&clean_p, &names, &momentum_score, &sectors, &rdays, last);
    let (r2, e2) = collect(&bad_p, &names, &momentum_score, &sectors, &rdays, last);
    assert_eq!(r1.len(), r2.len());
    assert!(!r1.is_empty() && !e1.is_empty());
    let key = |r: &RankRow| (r.date, r.ticker.clone(), r.sector.clone(), r.rank.to_bits(), r.ratio.to_bits());
    for (a, b) in r1.iter().zip(&r2) {
        assert_eq!(key(a), key(b));
    }
    assert_eq!(e1.iter().map(|e| (e.row.date, e.row.ticker.clone(), e.reentry)).collect::<Vec<_>>(), e2.iter().map(|e| (e.row.date, e.row.ticker.clone(), e.reentry)).collect::<Vec<_>>());
    // control: the outcome does change (the poison is not dead code)
    assert!(r1.iter().zip(&r2).any(|(a, b)| a.fwd != b.fwd));
}

#[test]
fn the_outcome_is_the_return_less_the_mean_of_the_scored_list_and_the_entries_are_marked() {
    // 6 tickers in one sector (5 or more scored: its own sector). Score = the ticker number: T5 is always the best.
    let start = d("2020-01-03"); // a Friday
    let names: Vec<String> = (0..6).map(|k| format!("T{k}")).collect();
    let mut items: Vec<(&str, Vec<(i64, f64)>)> = Vec::new();
    for (k, n) in names.iter().enumerate() {
        // the close is 100 up to the day 91 after the first rebalance day, and 100 * (1 + 0.1 k) from then on
        let s: Vec<(i64, f64)> = (0..400).map(|i| (start + i, if i >= 91 { 100.0 * (1.0 + 0.1 * k as f64) } else { 100.0 })).collect();
        items.push((n.as_str(), s));
    }
    let mut p = prices(items);
    p.0.insert("SPY".into(), (0..400).map(|i| (start + i, 100.0)).collect());
    let sectors: BTreeMap<String, String> = names.iter().map(|n| (n.clone(), "X".to_string())).collect();
    let score = |_: &View, u: &[String]| -> Vec<(String, f64)> { u.iter().map(|t| (t.clone(), t[1..].parse::<f64>().unwrap())).collect() };
    let rdays = [start, start + 7, start + 98]; // the day 98: its horizon day 189 is in the data
    let (rows, entries) = collect(&p, &names, &score, &sectors, &rdays, start + 399);
    // day 0: returns 0, 0.1, ..., 0.5; the mean 0.25; the excess of T5 is 0.25
    let t5 = rows.iter().find(|r| r.date == start && r.ticker == "T5").unwrap();
    near(t5.fwd.unwrap(), 0.5);
    near(t5.excess.unwrap(), 0.25);
    near(rows.iter().find(|r| r.date == start && r.ticker == "T0").unwrap().excess.unwrap(), -0.25);
    // day 98: all closes are flat between the day 98 and the day 189: the outcome is 0 for each
    near(rows.iter().find(|r| r.date == start + 98 && r.ticker == "T5").unwrap().excess.unwrap(), 0.0);
    // the best (top fifth of 6 is 1 place) is T5 on day 0; on day 7 T5 is held: no other ticker is in the top fifth
    assert_eq!(entries.len(), 2);
    assert_eq!((entries[0].row.date, entries[0].row.ticker.as_str(), entries[0].reentry), (start, "T5", false));
    // day 98 = 98 days after the entry: T5 was dropped (91 days or more) and chosen again: a re-entry
    assert_eq!((entries[1].row.date, entries[1].row.ticker.as_str(), entries[1].reentry), (start + 98, "T5", true));
    let csv = entries_csv(&entries);
    assert!(csv.starts_with("date,ticker,sector,rank,ratio,reentry,fwd_13w,excess_13w\n2020-01-03,T5,X,0.916667,5.000000,false,0.500000,0.250000\n"), "{csv}");
    assert!(ranks_csv(&rows).starts_with("date,ticker,sector,rank,ratio,fwd_13w,excess_13w\n"));
}
