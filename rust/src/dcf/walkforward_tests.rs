//! The tests of `walkforward.rs`.

use super::*;
use crate::dcf::panel::clean_series;

/// Facts with one revenue fact for each fiscal year. `(year, value, filed, form)`.
fn facts(items: &[(i32, f64, &str, &str)]) -> CompanyFacts {
    let list: Vec<String> = items
        .iter()
        .map(|(y, v, filed, form)| format!(r#"{{"start":"{y}-01-01","end":"{y}-12-31","val":{v},"form":"{form}","filed":"{filed}","accn":"a-{y}-{filed}"}}"#))
        .collect();
    serde_json::from_str(&format!(r#"{{"cik":1,"entityName":"X","facts":{{"us-gaap":{{"Revenues":{{"units":{{"USD":[{}]}}}}}}}}}}"#, list.join(","))).unwrap()
}

fn registry() -> Registry {
    Registry::embedded().unwrap()
}

/// Six fiscal years; FY2019 is filed on the last day of 2020, FY2020 one day after it.
fn six_years() -> CompanyFacts {
    facts(&[
        (2015, 100.0, "2016-02-20", "10-K"),
        (2016, 110.0, "2017-02-20", "10-K"),
        (2017, 120.0, "2018-02-20", "10-K"),
        (2018, 130.0, "2019-02-20", "10-K"),
        (2019, 140.0, "2020-12-31", "10-K"),
        (2020, 150.0, "2021-01-01", "10-K"),
        // a restatement of FY2019, filed later: the vintage of the cut 2020 must not read it
        (2019, 999.0, "2021-03-01", "10-K/A"),
    ])
}

fn last_revenue(p: &CompanyPanel) -> (String, f64) {
    let r = p.rows.last().unwrap();
    (r.end.clone(), r.revenue)
}

#[test]
fn a_fiscal_year_filed_one_day_after_the_end_of_the_cut_year_is_not_in_the_table() {
    let f = six_years();
    let reg = registry();
    // cut 2020: FY2019 (filed 2020-12-31) is in, with its first value; FY2020 (filed 2021-01-01) is out
    let p = panel_at(&reg, "X", &f, 2020, None).unwrap();
    assert_eq!(last_revenue(&p), ("2019-12-31".to_string(), 140.0));
    assert_eq!(p.rows.len(), 5);
    // cut 2021: FY2020 is in; the restatement of FY2019 filed on 2021-03-01 is now known, so it is in (999), and it was not in the cut 2020 (140)
    let p = panel_at(&reg, "X", &f, 2021, None).unwrap();
    assert_eq!(p.rows.len(), 6);
    assert_eq!(p.rows[4].revenue, 999.0);
    // cut 2015: the first 10-K is filed in 2016, so there is no panel
    assert!(panel_at(&reg, "X", &f, 2015, None).is_none());
}

#[test]
fn the_poison_changes_the_facts_after_the_date_and_not_the_panel_or_the_observations() {
    let f = six_years();
    let reg = registry();
    // control: the poisoned copy has other values after the date (the test can fail)
    let later = poisoned_after(&f, "2020-12-31", POISON_FACTS).filed_up_to("2021-12-31");
    let p = company_panel(&reg, "X", &later, &mut RuleCounts::default()).unwrap();
    assert_eq!(p.rows.last().unwrap().revenue, 150.0 * POISON_FACTS);
    // the cut keeps only the facts filed by its end: the same panel with and without the poison
    for cut in 2016..=2021 {
        let (a, b) = (panel_at(&reg, "X", &f, cut, None), panel_at(&reg, "X", &f, cut, Some(POISON_FACTS)));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "cut {cut}");
    }
    // the observations of a company: the vintage of the filing day is the same
    for cut in 2016..=2020 {
        let (a, b) = (observations_of(&reg, "X", &f, cut, &[], "", None), observations_of(&reg, "X", &f, cut, &[], "", Some(POISON_FACTS)));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "cut {cut}");
    }
}

#[test]
fn the_observation_date_is_the_filing_date_and_an_amendment_is_not_an_observation() {
    let f = six_years();
    let reg = registry();
    // the 10-K of FY2018 is filed on 2019-02-20: cut 2018
    let o = observations_of(&reg, "X", &f, 2018, &[], "", None);
    assert_eq!(o.len(), 1);
    assert_eq!((o[0].filed.as_str(), o[0].years.last().unwrap().end.as_str(), o[0].years.last().unwrap().revenue), ("2019-02-20", "2018-12-31", Some(130.0)));
    // FY2019 is filed on 2020-12-31 (cut 2019 has no filing in 2020 before it) and FY2020 on 2021-01-01
    let o = observations_of(&reg, "X", &f, 2019, &[], "", None);
    assert_eq!(o.iter().map(|x| x.filed.as_str()).collect::<Vec<_>>(), ["2020-12-31"]);
    // 2021: the amendment of 2021-03-01 gives the same last fiscal year (FY2020): not a second observation; the 10-K of 2021-01-01 is one
    let o = observations_of(&reg, "X", &f, 2020, &[], "", None);
    assert_eq!(o.iter().map(|x| x.filed.as_str()).collect::<Vec<_>>(), ["2021-01-01", ]);
    // the vintage of the 10-K of 2021-01-01 has the first value of FY2019
    assert_eq!(o[0].years.iter().find(|y| y.end == "2019-12-31").unwrap().revenue, Some(140.0));
}

/// G1: a filing after f, at f+1 or f+40 days (a 10-K/A of the same year, or the 10-K of the next year), is not in the observation of f.
#[test]
fn a_filing_one_or_forty_days_after_f_does_not_enter_the_observation_of_f() {
    let reg = registry();
    for (later, label) in [("2019-02-21", "f+1"), ("2019-03-31", "f+40")] {
        for (extra, what) in [((2018, 777.0, later, "10-K/A"), "10-K/A of the same year"), ((2019, 888.0, later, "10-K"), "10-K of the next year")] {
            let f = facts(&[(2016, 110.0, "2017-02-20", "10-K"), (2017, 120.0, "2018-02-20", "10-K"), (2018, 130.0, "2019-02-20", "10-K"), extra]);
            for poison in [None, Some(POISON_FACTS)] {
                let o = observations_of(&reg, "X", &f, 2018, &[], "", poison);
                let at_f = o.iter().find(|x| x.filed == "2019-02-20").unwrap_or_else(|| panic!("{label} {what}: no observation of f"));
                let last = at_f.years.last().unwrap();
                assert_eq!((last.end.as_str(), last.revenue), ("2018-12-31", Some(130.0)), "{label} {what} {poison:?}");
                assert!(at_f.years.iter().all(|y| y.end.as_str() <= "2018-12-31"), "{label} {what}: a year after f is in the vintage");
            }
        }
    }
}

/// G4: the one guard of the blind years. The table cuts 2011 to 2014 feed the blind start years 2012 to 2015 (cut 2014: start year 2015).
#[test]
fn the_shared_guard_of_the_blind_years_has_fixed_answers() {
    assert_eq!(blind_years_in(Some(2013), None), [2013, 2014, 2015]);
    assert_eq!(blind_years_in(None, Some(2012)), [2012]);
    assert!(blind_years_in(Some(2016), None).is_empty() && blind_years_in(None, Some(2011)).is_empty() && blind_years_in(Some(2016), Some(2018)).is_empty());
    assert!(guard_scored_years("x", Some(2015), Some(2015)).is_err());
    assert!(guard_scored_years("x", Some(2016), None).is_ok());
    let e = guard_scored_years("fa dcf pit", Some(2013), None).unwrap_err().to_string();
    assert!(e.contains("[2013, 2014, 2015]") && e.contains("fa dcf pit"), "{e}");
    // the table cuts: 2014 was "not blind" before this guard; the cut 2015 scores the start year 2016, which is not a blind year
    assert!(blind_cut(2011) && blind_cut(2013) && blind_cut(2014) && !blind_cut(2015) && !blind_cut(2020));
}

/// QA part 2, item 1: V1 passes only when all four conditions hold; each one fails alone, the other three pass.
#[test]
fn v1_pass_needs_each_of_its_four_conditions() {
    let sr = |real: f64| StatRow { name: "x".into(), real: Some(real), cut_q: [0.0; 3], pers_q: [0.0; 3], crit: 1.0, condition: true };
    let eval = |mean: f64, above: [bool; 3]| {
        let st = |b: bool| sr(if b { 2.0 } else { 0.5 });
        Evaluation {
            cuts: vec![2017],
            runs: 2,
            h: HResult { runs: 2, mean: 0.0, sd: 0.0, se: 0.0, pass: true, seed7: None },
            v1: V1 { per_cut: vec![], mean, nw: None, cluster: None },
            v2: V2 { per_cut: vec![], share_positive: 0.0, mean_excess: 0.0, nw: None },
            v3: vec![],
            stats: vec![st(above[0]), st(above[1]), st(above[2])],
            cut_rows: vec![],
            pers_rows: vec![],
        }
    };
    assert!(eval(0.1, [true, true, true]).v1_pass());
    assert!(!eval(-0.1, [true, true, true]).v1_pass(), "the mean is not above 0");
    assert!(!eval(0.1, [false, true, true]).v1_pass(), "the mean is not above its critical value");
    assert!(!eval(0.1, [true, false, true]).v1_pass(), "the Newey-West t is not above its critical value");
    assert!(!eval(0.1, [true, true, false]).v1_pass(), "the cluster t is not above its critical value");
}

#[test]
fn the_cut_years_are_parsed() {
    assert_eq!(parse_cuts("2017..2019").unwrap(), vec![2017, 2018, 2019]);
    assert_eq!(parse_cuts("2020").unwrap(), vec![2020]);
    assert!(parse_cuts("2019..2017").is_err());
    assert!(parse_cuts("x").is_err());
}

#[test]
fn the_band_rule_is_the_t1_rule() {
    assert!(band_ok(&[10.0, 80.0, 10.0]));
    assert!(band_ok(&[5.0, 85.0, 10.0]));
    assert!(!band_ok(&[4.9, 85.1, 10.0]));
    assert!(!band_ok(&[20.0, 70.0, 10.0]));
    assert!(!band_ok(&[10.0, 74.0, 16.0]));
}

// ---- design version 5: the placebo, the critical values, H on the centre, the fixture tests of the code gate ----

/// A random number in (-0.5, 0.5) from a state (a fixed generator, so the fixtures have fixed answers).
fn lcg(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
}

/// `cuts` cuts of `n` companies. The score is random in each cut. The 3-year and the 1-year excess returns have the company effect
/// (it persists from cut to cut), `planted` times the score, and noise. The rivals are random signals.
fn synth_pts(cuts: usize, n: usize, seed: u64, planted: f64) -> Vec<Pt> {
    let mut st = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let effect: Vec<f64> = (0..n).map(|_| lcg(&mut st)).collect();
    let mut out = Vec::new();
    for c in 0..cuts {
        for (i, eff) in effect.iter().enumerate() {
            let score = lcg(&mut st);
            let r = 0.3 * eff + planted * score + 0.5 * lcg(&mut st);
            out.push(Pt { cut: 2017 + c as i32, company: i, day: (100 * c + i % 10) as i64, ratio: score, fcf_yield: Some(lcg(&mut st)), earnings_yield: Some(lcg(&mut st)), book_to_price: Some(lcg(&mut st)), r1: Some(r), r3: Some(r) });
        }
    }
    out
}

fn cut_list(n: usize) -> Vec<i32> {
    (0..n as i32).map(|c| 2017 + c).collect()
}

#[test]
fn a_planted_positive_score_passes_v1() {
    let pts = synth_pts(6, 80, 11, 1.0);
    let e = evaluate(&pts, &cut_list(6), 100);
    assert!(e.v1.mean > 0.3, "{}", e.v1.mean);
    assert!(e.v1_pass(), "{:?}", e.stats.iter().map(|x| (x.name.clone(), x.real, x.crit)).collect::<Vec<_>>());
    assert_eq!(e.runs, 100);
    assert_eq!((e.cut_rows.len(), e.pers_rows.len()), (100, 100));
}

/// Runs a long simulation in its own thread pool. In the shared pool it holds each thread until it ends, so the parallel part of a
/// short test waits for minutes.
pub(crate) fn in_own_pool<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new().build().expect("a thread pool").install(f)
}

#[test]
fn a_random_score_passes_v1_in_a_few_percent_of_200_seeds() {
    let passes: usize = in_own_pool(|| {
        (0..200u64)
            .into_par_iter()
            .filter(|seed| {
                let pts = synth_pts(6, 60, 1000 + seed, 0.0);
                evaluate(&pts, &cut_list(6), 300).v1_pass()
            })
            .count()
    });
    let share = passes as f64 / 200.0;
    // Condition 8, amended by the gate 2026-12-01: 1% to 9% (the gate first asked for 2% to 9%). The four conditions of V1 together, with the larger of two critical values, are conservative: over 1,000
    // fixture seeds the rate is 1.9% (19 of 1,000), so 200 seeds can land at 1.5%. The test asks for 1% to 9%: a rate near 0 would mean
    // that V1 cannot pass, a rate above 5% would mean that the critical values are too low.
    assert!((0.01..=0.09).contains(&share), "{passes} of 200");
}

#[test]
fn a_score_equal_to_the_rival_fails_v3() {
    let mut pts = synth_pts(6, 80, 21, 1.0);
    for p in &mut pts {
        p.fcf_yield = Some(p.ratio);
        p.earnings_yield = Some(p.ratio);
        p.book_to_price = Some(p.ratio);
    }
    let e = evaluate(&pts, &cut_list(6), 60);
    assert!(e.v3.iter().all(|v| v.mean_diff == 0.0));
    assert_eq!(e.v3_beaten(), vec![false, false, false]);
    assert!(!e.v3_pass());
    // a rival that is pure noise is beaten by a planted score
    let mut pts = synth_pts(6, 80, 21, 1.0);
    for p in &mut pts {
        p.fcf_yield = p.fcf_yield.map(|x| x * 0.001 + 0.0);
    }
    let e = evaluate(&pts, &cut_list(6), 100);
    assert!(e.v3[0].mean_diff > 0.3, "{}", e.v3[0].mean_diff);
    assert!(e.v3_beaten()[0]);
}

#[test]
fn the_swap_of_v3_negates_the_paired_difference() {
    let pts = synth_pts(5, 40, 5, 1.0);
    let real = v3(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3);
    let swapped = v3_with(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3, Some(&|_| true));
    assert!((real.mean_diff + swapped.mean_diff).abs() < 1e-12);
    let none = v3_with(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3, Some(&|_| false));
    assert_eq!(real.mean_diff, none.mean_diff);
}

#[test]
fn h_reads_the_centre_of_the_placebo_runs() {
    let row = |seed: u64, mean: f64| PlaceboRow { seed, mean, nw3: None, nw0: None, plain: None, cluster: None, v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(0.0, None); 3] };
    // means -1, +1 repeated: mean 0, sd about 1, se about 1 / sqrt(n)
    let centred: Vec<PlaceboRow> = (1..=500u64).map(|k| row(k, if k % 2 == 0 { 0.02 } else { -0.02 })).collect();
    let h = h_result(&centred);
    assert!(h.pass && h.mean.abs() < 1e-12);
    assert!((h.se - h.sd / 500f64.sqrt()).abs() < 1e-15);
    assert_eq!(h.seed7, Some((-0.02, None)));
    // a shifted centre: mean 0.01 with sd 0.02 over 500 runs: 0.01 / (0.02 / sqrt(500)) = 11 se
    let shifted: Vec<PlaceboRow> = (1..=500u64).map(|k| row(k, 0.01 + if k % 2 == 0 { 0.02 } else { -0.02 })).collect();
    assert!(!h_result(&shifted).pass);
    // the real shuffle code is centred
    let pts = synth_pts(6, 80, 3, 0.0);
    let h = h_result(&placebo_rows(&pts, &cut_list(6), 200, false));
    assert!(h.mean.abs() < 0.02, "{}", h.mean);
}

#[test]
fn the_persistent_placebo_keeps_one_partner_for_all_cuts_and_drops_a_name_with_no_partner() {
    // the score encodes the cut and the company: cut * 100 + company
    let mut pts = Vec::new();
    for cut in 2017..2020 {
        for c in 0..8usize {
            if c == 7 && cut > 2017 {
                continue; // company 7 has a point in the first cut only
            }
            pts.push(Pt { cut, company: c, day: 1, ratio: f64::from(cut) * 100.0 + c as f64, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: Some(0.0), r3: Some(0.0) });
        }
    }
    let cuts = [2017, 2018, 2019];
    let all = |_: &Pt| true;
    let out = persistent_points(&pts, &cuts, 7, &all);
    assert_eq!(out, persistent_points(&pts, &cuts, 7, &all), "same seed, same permutation");
    assert_ne!(out, persistent_points(&pts, &cuts, 8, &all));
    let mut partner: HashMap<usize, usize> = HashMap::new();
    for p in &out {
        let (cut, who) = ((p.ratio / 100.0).floor() as i32, (p.ratio % 100.0) as usize);
        assert_eq!(cut, p.cut, "the score comes from the same cut");
        assert_eq!(*partner.entry(p.company).or_insert(who), who, "one partner for all cuts");
    }
    // company 7 is the partner of one company: that company has a point in the first cut only
    let owner = partner.iter().find(|(_, w)| **w == 7).map(|(c, _)| *c);
    if let Some(c) = owner {
        assert_eq!(out.iter().filter(|p| p.company == c).count(), 1);
    }
    // a company with no point in the later cuts has no point there
    assert!(out.iter().all(|p| p.cut == 2017 || p.company != 7));
    // the placebo of the cut keeps the set of scores of each cut
    let sh = shuffled_points(&pts, &cuts, 7, &|_: &Pt| true);
    for cut in cuts {
        let mut a: Vec<f64> = pts.iter().filter(|p| p.cut == cut).map(|p| p.ratio).collect();
        let mut b: Vec<f64> = sh.iter().filter(|p| p.cut == cut).map(|p| p.ratio).collect();
        a.sort_by(|x, y| x.total_cmp(y));
        b.sort_by(|x, y| x.total_cmp(y));
        assert_eq!(a, b);
    }
}

#[test]
fn the_v3_placebo_is_the_paired_swap_centred_at_zero_not_a_shuffle_of_the_score_alone() {
    // MIN-1 of the code gate: a random score and a rival with a known positive rank correlation with the return. Under the
    // paired swap (the design) the placebo difference of V3 is centred near 0. A placebo that shuffles the score alone would
    // keep the rival's correlation on one side and be centred well below 0 (about minus the rival's correlation).
    let cuts = cut_list(6);
    let mut st = 777u64;
    let mut pts = synth_pts(6, 80, 31, 0.0);
    for p in pts.iter_mut() {
        p.fcf_yield = p.r3.map(|r| r + 0.2 * lcg(&mut st));
    }
    let rows = placebo_rows(&pts, &cuts, 200, false);
    let mean_fcf = rows.iter().map(|r| r.v3[0].0).sum::<f64>() / rows.len() as f64;
    assert!(mean_fcf.abs() < 0.05, "the paired-swap placebo of V3 is centred: mean difference {mean_fcf}");
    // the control: the score shuffled alone, the rival kept, is far below 0 on the same data
    let shuffled = shuffled_points(&pts, &cuts, 1, &|p: &Pt| p.r3.is_some());
    let alone = v3_with(&shuffled, &cuts, "fcf", &|p| p.fcf_yield, 3, None);
    assert!(alone.mean_diff < -0.3, "control: a score-only shuffle is centred below 0 ({})", alone.mean_diff);
    // the persistent placebo is centred too
    let rows = placebo_rows(&pts, &cuts, 200, true);
    let mean_p = rows.iter().map(|r| r.v3[0].0).sum::<f64>() / rows.len() as f64;
    assert!(mean_p.abs() < 0.05, "the persistent paired-swap placebo of V3 is centred: {mean_p}");
}

/// The fixture with missing 3-year returns: every third point of a cut has no 3-year return.
fn pts_with_gaps() -> (Vec<Pt>, Vec<i32>) {
    let cuts = cut_list(6);
    let mut pts = synth_pts(6, 60, 4242, 0.0);
    for (k, p) in pts.iter_mut().enumerate() {
        if k % 3 == 0 {
            p.r3 = None;
        }
    }
    (pts, cuts)
}

#[test]
fn the_seed_7_placebo_of_the_cut_is_the_v4_shuffle_of_the_v1_sample() {
    // v4 (commit 07e436e, `shuffle_cut`): the signal of the V1 sample of a cut (points with a score and a 3-year return, in
    // point order) permuted with `shuffle_in_groups`, one group for the cut. v5 must give the same permutation, the same mean
    // and the same Newey-West t for seed 7.
    let (pts, cuts) = pts_with_gaps();
    let v4: Vec<CutVec> = cut_vecs(&pts, &cuts, &|p| Some(p.ratio), &|p| p.r3)
        .into_iter()
        .map(|v| CutVec { sig: shuffle_in_groups(&v.sig, &vec![i64::from(v.cut); v.sig.len()], 7), ..v })
        .collect();
    let v5 = cut_vecs(&shuffled_points(&pts, &cuts, 7, &|p: &Pt| p.r3.is_some()), &cuts, &|p| Some(p.ratio), &|p| p.r3);
    assert_eq!(v4.len(), v5.len());
    for (a, b) in v4.iter().zip(&v5) {
        assert_eq!(a.cut, b.cut);
        assert_eq!(a.sig, b.sig, "the same permutation of the V1 sample in cut {}", a.cut);
        assert_eq!(a.ret, b.ret);
    }
    let r4: Vec<f64> = v4.iter().filter_map(rho).collect();
    let row = placebo_rows(&pts, &cuts, 7, false).into_iter().find(|r| r.seed == 7).unwrap();
    let mean4 = r4.iter().sum::<f64>() / r4.len() as f64;
    assert!((row.mean - mean4).abs() < 1e-12, "the same mean: {} against {}", row.mean, mean4);
    assert_eq!(row.nw3, newey_west(&r4, 3).map(|n| n.t), "the same Newey-West t");
}

#[test]
fn a_point_without_a_3_year_return_never_gives_its_score_to_a_point_with_one() {
    let (pts, cuts) = pts_with_gaps();
    for seed in 1..=50 {
        for persistent in [false, true] {
            let f = |p: &Pt| p.r3.is_some();
            let sh = if persistent { persistent_points(&pts, &cuts, seed, &f) } else { shuffled_points(&pts, &cuts, seed, &f) };
            for cut in &cuts {
                // the scores that the 3-year points hold after the shuffle come only from 3-year points of the same cut
                let mut from: Vec<f64> = pts.iter().filter(|p| p.cut == *cut && p.r3.is_some()).map(|p| p.ratio).collect();
                let got: Vec<f64> = sh.iter().filter(|p| p.cut == *cut && p.r3.is_some()).map(|p| p.ratio).collect();
                from.sort_by(|a, b| a.total_cmp(b));
                for v in &got {
                    assert!(from.binary_search_by(|x| x.total_cmp(v)).is_ok(), "seed {seed}, cut {cut}: a 3-year point got the score of a point without one");
                }
                if !persistent {
                    // the placebo of the cut keeps the set of scores of the sample, and a point outside the sample keeps its score
                    let mut g = got.clone();
                    g.sort_by(|a, b| a.total_cmp(b));
                    assert_eq!(g, from);
                    for (a, b) in pts.iter().zip(&sh).filter(|(a, _)| a.cut == *cut && a.r3.is_none()) {
                        assert_eq!(a.ratio, b.ratio);
                    }
                } else {
                    // the persistent placebo holds only points of the sample
                    assert!(sh.iter().all(|p| p.r3.is_some()));
                }
            }
        }
    }
}

/// For each of 1,000 fixture seeds with a random score: whether each V1 condition ALONE is met (the Newey-West t, the two-way cluster
/// t, the mean above the 95th percentile of the placebo means). Made once for the three tests.
fn single_condition_counts() -> &'static [usize; 3] {
    static COUNTS: std::sync::OnceLock<[usize; 3]> = std::sync::OnceLock::new();
    COUNTS.get_or_init(|| {
        in_own_pool(|| {
            (0..1000u64)
                .into_par_iter()
                .map(|seed| {
                    let e = evaluate(&synth_pts(6, 60, 5000 + seed, 0.0), &cut_list(6), 200);
                    [e.stats[1].above(), e.stats[2].above(), e.stats[0].above()].map(usize::from)
                })
                .reduce(|| [0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]])
        })
    })
}

#[test]
fn the_newey_west_t_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
    let n = single_condition_counts()[0];
    assert!((20..=80).contains(&n), "{n} of 1000");
}

#[test]
fn the_cluster_t_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
    let n = single_condition_counts()[1];
    assert!((20..=80).contains(&n), "{n} of 1000");
}

#[test]
fn the_placebo_mean_condition_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
    let n = single_condition_counts()[2];
    assert!((20..=80).contains(&n), "{n} of 1000");
}

#[test]
fn the_placebo_rows_have_no_random_part_beyond_the_seed_and_the_csv_has_both_kinds() {
    let pts = synth_pts(5, 40, 9, 0.5);
    let cuts = cut_list(5);
    let (a, b) = (placebo_rows(&pts, &cuts, 20, false), placebo_rows(&pts, &cuts, 20, true));
    assert_eq!(a, placebo_rows(&pts, &cuts, 20, false));
    assert_ne!(a, b);
    let csv = placebo_csv(&a, &b);
    assert_eq!(csv.lines().count(), 41);
    assert!(csv.lines().all(|l| l.split(',').count() == 16));
    assert!(csv.lines().nth(1).unwrap().starts_with("cut,1,") && csv.lines().nth(21).unwrap().starts_with("persistent,1,"));
    // the plain t of 1 2 3 4 5: mean 3, sd sqrt(2.5), t = 3 / (sqrt(2.5) / sqrt(5)) = 3 / sqrt(0.5)
    assert!((plain_t(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap() - 3.0 / 0.5f64.sqrt()).abs() < 1e-12);
    assert!(plain_t(&[1.0, 1.0, 1.0]).is_none());
}

#[test]
fn the_critical_value_is_the_larger_of_the_two_95th_percentiles() {
    let row = |mean: f64| PlaceboRow { seed: 1, mean, nw3: Some(mean), nw0: None, plain: None, cluster: None, v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(0.0, None); 3] };
    let cut: Vec<PlaceboRow> = (0..101).map(|k| row(f64::from(k) / 100.0)).collect(); // 0.00 to 1.00: 95th percentile 0.95
    let pers: Vec<PlaceboRow> = (0..101).map(|k| row(2.0 * f64::from(k) / 100.0)).collect(); // 95th percentile 1.90
    let x = stat_row("t", Some(1.5), &cut, &pers, |r| r.nw3, true);
    assert!((x.cut_q[2] - 0.95).abs() < 1e-9 && (x.pers_q[2] - 1.90).abs() < 1e-9 && (x.crit - 1.90).abs() < 1e-9);
    assert!(!x.above());
    assert!(stat_row("t", Some(1.95), &cut, &pers, |r| r.nw3, true).above());
    assert!(!stat_row("t", None, &cut, &pers, |r| r.nw3, true).above());
}

fn row(ticker: &str, cut: i32, filed: &str, value: Option<f64>) -> ObsRow {
    ObsRow {
        ticker: ticker.into(),
        cut,
        filed: filed.into(),
        class: "standard",
        price: Some((0, 10.0)),
        refusal: None,
        value: value.map(|p50| Value {
            dist: ModelDist { p10: p50, p25: p50, p50, p75: p50, p90: p50, mean: p50, base_revenue: 1e9 },
            ratio: p50 / 10.0,
            ratios: Ratios::default(),
            size: 1,
            r1: Some(0.1),
            r3: Some(0.3),
            x1: Some(0.01),
            x3: Some(0.03),
        }),
        band: None,
    }
}

#[test]
fn the_poison_comparison_lists_the_row_that_moved() {
    let tables = BTreeMap::new();
    let a = vec![row("A", 2018, "2019-02-20", Some(12.0)), row("B", 2018, "2019-02-21", Some(8.0))];
    let same = compare_poison(&tables, &a, &tables, &a.clone());
    assert!(same.pass() && same.rows == 2);
    let mut b = a.clone();
    b[1].value.as_mut().unwrap().dist.p50 = 8.0001;
    let moved = compare_poison(&tables, &a, &tables, &b);
    assert!(!moved.pass());
    assert_eq!(moved.differences, vec!["row B 2018 filed 2019-02-21".to_string()]);
    // a different row count fails too
    assert!(!compare_poison(&tables, &a, &tables, &a[..1]).pass());
    // no rows at all is not a pass
    assert!(!compare_poison(&tables, &[], &tables, &[]).pass());
}

// ---- a tiny end to end: synthetic companies, the table of each cut, the models, the page ----

const COMPANIES: usize = 45;

/// Fiscal years 2008 to 2021 of company `k`: the revenue follows a growth that varies by company and year.
fn synthetic_years(k: usize) -> Vec<YearData> {
    let mut rev = 1.5e9 * (1.0 + 0.05 * k as f64);
    let mut state = 12345u64 + k as u64 * 7919;
    let mut next = move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
    };
    (0..14)
        .map(|i| {
            rev *= 1.0 + 0.06 + 0.2 * next();
            YearData {
                end: format!("{}-12-31", 2008 + i),
                filed: format!("{}-02-20", 2009 + i),
                revenue: Some(rev),
                operating_cash_flow: Some((0.14 + 0.02 * next()) * rev),
                capex: Some(0.04 * rev),
                sbc: Some(0.01 * rev),
                income_tax: Some(0.03 * rev),
                pretax_income: Some(0.12 * rev),
                total_debt: Some(0.3 * rev),
                cash: Some(0.1 * rev),
                shares: Some(100e6),
                shares_outstanding: Some(100e6),
                net_income_common: Some(0.09 * rev),
                equity_common: Some(0.5 * rev),
                ..Default::default()
            }
        })
        .collect()
}

fn panel_of(k: usize, years: &[YearData]) -> CompanyPanel {
    let rows = clean_series(super::super::auto::raw_years(years), &mut RuleCounts::default());
    CompanyPanel { ticker: format!("T{k:02}"), name: String::new(), template: "standard".into(), rows }
}

fn company(k: usize, cuts: &[i32]) -> CompanyInput {
    let all = synthetic_years(k);
    let mut c = CompanyInput { ticker: format!("T{k:02}"), first_filing: Some("2009-02-20".into()), final_years: all.clone(), ..Default::default() };
    for cut in cuts {
        let upto: Vec<YearData> = all.iter().filter(|y| y.end.as_str() <= cut_end(*cut).as_str()).cloned().collect();
        c.panels.insert(*cut, panel_of(k, &upto));
        c.obs.push(ObsInput { cut: *cut, filed: format!("{}-02-20", cut + 1), template: "standard".into(), years: upto });
    }
    c
}

/// Daily closes from 2009-01-01: a trend that differs by company.
fn close(k: usize, day: i64) -> f64 {
    let a = mapcheck::dates::parse("2009-01-01").unwrap();
    20.0 + 0.3 * k as f64 + 0.004 * (day - a) as f64 * (1.0 + 0.02 * (k % 5) as f64) + 2.0 * ((day - a) as f64 * 0.05 + k as f64).sin()
}

fn series(k: usize) -> Vec<(String, f64)> {
    let (a, z) = (mapcheck::dates::parse("2009-01-01").unwrap(), mapcheck::dates::parse("2023-12-31").unwrap());
    (a..=z).map(|d| (mapcheck::dates::format(d), close(k, d))).collect()
}

struct Free(Vec<String>);
impl UniverseSource for Free {
    fn label(&self) -> String {
        "a fixture with the companies that left".into()
    }
    fn survivorship_free(&self) -> bool {
        true
    }
    fn tickers_at(&self, _cut: i32) -> Vec<String> {
        self.0.clone()
    }
    fn leavers_after(&self, _cut: i32) -> Option<Vec<(String, usize)>> {
        Some(vec![("merger".into(), 2)])
    }
}

fn report<'a>(u: &'a dyn UniverseSource, poison: PoisonResult, inputs: &'a [CompanyInput], rows: &'a [ObsRow], tables: &'a BTreeMap<i32, CutTable>, cuts: &[i32]) -> Report<'a> {
    Report {
        args: "fa dcf walkforward --cuts 2016..2017".into(),
        cuts: cuts.to_vec(),
        universe: u,
        inputs,
        rows,
        tables,
        poison,
        store_commit: "STORE".into(),
        code_commit: "CODE".into(),
        design_commit: "DESIGN".into(),
        price_range: "2009 to 2023".into(),
        seconds: 1.0,
        beta_line: None,
        eval: evaluate(&points(rows, true), cuts, 30),
        blind: None,
    }
}

#[test]
fn a_tiny_end_to_end_gives_rows_with_the_dates_prices_and_returns_of_the_rules_and_a_page() {
    let cuts = [2016, 2017, 2018, 2019];
    let inputs: Vec<CompanyInput> = (0..COMPANIES).map(|k| company(k, &cuts)).collect();
    let tables = tables_of(&inputs, &cuts);
    assert_eq!(tables.len(), 4);
    assert!(tables[&2016].companies == COMPANIES && !tables[&2016].table.cell.is_empty());
    let prices = |t: &str| t.strip_prefix('T').and_then(|n| n.parse::<usize>().ok()).map(series);
    let rules = Rules::default();
    let run = Run { tables: &tables, rules: &rules, curves: None, index: None, poison_prices: None };
    let rows = compute(&inputs, &prices, &run);
    assert_eq!(rows.len(), COMPANIES * 4);
    let r = rows.iter().find(|r| r.ticker == "T03" && r.cut == 2016).unwrap();
    // the filing is on 2017-02-20; the price is the close of the next day
    let (d0, p0) = r.price.unwrap();
    assert_eq!(mapcheck::dates::format(d0), "2017-02-21");
    assert!((p0 - close(3, d0)).abs() < 1e-12);
    let v = r.value.as_ref().expect("a value");
    assert!((v.ratio - v.dist.p50 / p0).abs() < 1e-12);
    // the returns: the price one year (365 days) and three years (1095 days, as `fa dcf returns`) later
    assert!((v.r1.unwrap() - (close(3, d0 + 365) / p0 - 1.0)).abs() < 1e-12);
    assert!((v.r3.unwrap() - (close(3, d0 + 1095) / p0 - 1.0)).abs() < 1e-12);
    // the excess return: the return less the equal weight of all valued names of the cut over the same window
    let names: Vec<usize> = rows.iter().filter(|x| x.cut == 2016 && x.value.is_some()).map(|x| x.ticker[1..].parse().unwrap()).collect();
    let ew1 = names.iter().map(|k| close(*k, d0 + 365) / close(*k, d0) - 1.0).sum::<f64>() / names.len() as f64;
    let ew3 = names.iter().map(|k| close(*k, d0 + 1095) / close(*k, d0) - 1.0).sum::<f64>() / names.len() as f64;
    assert!((v.x1.unwrap() - (v.r1.unwrap() - ew1)).abs() < 1e-9);
    assert!((v.x3.unwrap() - (v.r3.unwrap() - ew3)).abs() < 1e-9);
    // the mean excess of the cut over the names is 0 for the names that share the entry day (same window)
    // the rival ratios come from the last fiscal year of the vintage (FY2016): equity / market cap
    let rev16 = synthetic_years(3)[8].revenue.unwrap();
    assert!((v.ratios.book_to_price.unwrap() - 0.5 * rev16 / (100e6 * p0)).abs() < 1e-9);
    assert!((v.ratios.earnings_yield.unwrap() - 0.09 * rev16 / (100e6 * p0)).abs() < 1e-9);
    // the band row: the model of the vintage against the real FY2017 to FY2019
    let b = r.band.as_ref().expect("a band row");
    assert_eq!(b.year, 2016);
    assert!((b.rev_act[0] - synthetic_years(3)[9].revenue.unwrap()).abs() < 1e-6);

    // part P: the poison run gives the same rows and tables
    let inputs_p: Vec<CompanyInput> = inputs.clone();
    let tables_p = tables_of(&inputs_p, &cuts);
    let run_p = Run { tables: &tables_p, rules: &rules, curves: None, index: None, poison_prices: Some(POISON_PRICES) };
    let rows_p = compute(&inputs_p, &prices, &run_p);
    let poison = compare_poison(&tables, &rows, &tables_p, &rows_p);
    assert!(poison.pass(), "{:?}", poison.differences);

    // the page on the list of today: SURVIVOR BIAS in the first lines, S = FAIL, the total cannot pass
    let universe = TodayList { name: "fixture".into(), tickers: inputs.iter().map(|c| c.ticker.clone()).collect() };
    let page = render(&report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts));
    let lines: Vec<&str> = page.lines().collect();
    assert!(lines[1].starts_with("Store commit: STORE. Code commit: CODE."));
    assert!(lines[2].starts_with("SURVIVOR BIAS") && lines[2].contains("S = FAIL"));
    assert!(lines[3].starts_with("DESIGN VERSION 5: third change after a seen result (version 5)") && lines[4].starts_with("Disclosure (2026-12-01)") && lines[5].starts_with("Years of data") && lines[5].contains("Returns are price returns (no dividends)"));
    assert!(page.contains("| TOTAL |") && page.contains("TOTAL = FAIL: SURVIVOR BIAS"));
    // the scope of the TOTAL and the group rows (validation of the run of record, 2026-12-01)
    assert!(page.contains("TOTAL of the seen cuts 2016-2019 only; no blind cut in this run; not blind (design changed after a seen result)."));
    assert!(page.contains("Run 1 is the record of design version 3 (TOTAL FAIL); this run is the record of design version 5; both stay."));
    assert!(page.contains("come with the M1 universe, in a report page with no pass rule"));
    assert!(page.contains(", DESIGN. The pass rules") && page.contains("Token cost: 0") && page.contains("Variants of the family: 3"));
    assert!(page.contains("design changed after a seen result; not blind") && page.contains("DESIGN VERSION 5"));
    assert!(page.contains("| S | SURVIVOR BIAS (names of today) | FAIL |") && page.contains("| H | mean rank correlation +0.035, Newey-West t 2.59 | FAIL |") && page.contains("| TOTAL | S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 PASS | FAIL |"), "the run 1 rows");
    assert!(page.contains("| H | mean rank correlation -0.041, Newey-West t -2.76 (seed 7) | FAIL |"), "the version 4 rows");
    assert!(page.contains("standard error") && page.contains("2 se =") && page.contains("Placebo distributions (30 runs"));
    assert!(page.contains("not available until M1 (no exit data, no number)"));
    // the order of the first lines
    let at = |s: &str| page.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(at("Store commit") < at("SURVIVOR BIAS") && at("SURVIVOR BIAS") < at("Years of data") && at("Years of data") < at("Counts for each base year") && at("Counts for each base year") < at("Share of the 10-K filings") && at("Share of the 10-K filings") < at("Run time") && at("Run time") < at("## Pass table"));
    // H first: with a placebo t of 2.0 or more (or no t) the page stops and prints no V row as a result
    let stopped = page.contains("STOPPED AFTER H");
    let v1_line = page.lines().find(|l| l.starts_with("| V1 rank |")).unwrap();
    assert_eq!(stopped, v1_line.contains("not read: H failed first"));
    assert_eq!(stopped, !page.contains("- V1 (3-year return):"));
    // MIN-2 of the code gate: with H forced to FAIL the page stops and prints no V row as a result; with H forced to PASS it does
    let mut failed = report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts);
    failed.eval.h.pass = false;
    let page = render(&failed);
    assert!(page.contains("STOPPED AFTER H"), "an H FAIL stops the page");
    for part in ["| V1 rank |", "| V2 spread |", "| V3 rivals |"] {
        let line = page.lines().find(|l| l.starts_with(part)).unwrap();
        assert!(line.contains("not read: H failed first") && line.ends_with("FAIL (not read) |"), "{part} after an H FAIL: {line}");
    }
    assert!(!page.contains("- V1 (3-year return):"), "no V detail row after an H FAIL");
    let mut passed = report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts);
    passed.eval.h.pass = true;
    let page = render(&passed);
    assert!(!page.contains("STOPPED AFTER H"));
    assert!(!page.lines().find(|l| l.starts_with("| V1 rank |")).unwrap().contains("not read"));
    // the hook: a universe with the companies that left prints no SURVIVOR BIAS and S passes
    let free = Free(inputs.iter().map(|c| c.ticker.clone()).collect());
    let page = render(&report(&free, poison.clone(), &inputs, &rows, &tables, &cuts));
    assert!(!page.contains("SURVIVOR BIAS:") && !page.contains("TOTAL = FAIL: SURVIVOR BIAS"));
    assert!(page.contains("| S survivorship |") && page.contains("universe of each date | PASS"));
    assert!(page.contains("merger 2"));
    // a poison run that moved a row fails the part P
    let moved = PoisonResult { rows: 5, tables: 2, differences: vec!["row A 2016 filed x".into()] };
    assert!(render(&report(&universe, moved, &inputs, &rows, &tables, &cuts)).contains("| FAIL |"));
}

/// `--counts-only` refuses the placebo options (it computes no placebo), before any store read.
#[test]
fn counts_only_refuses_the_placebo_options() {
    let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    for extra in [["--placebo-csv", "x.csv"], ["--placebo-seeds", "5"]] {
        let mut args = a(&["--cuts", "2009..2013", "--counts-only", "--cache", "/nonexistent"]);
        args.extend(a(&extra));
        let e = command_inner(Path::new("/nonexistent"), &args).unwrap_err().to_string();
        assert!(e.contains("--counts-only computes no placebo"), "{e}");
    }
}

fn a(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// The guard: a blind cut with neither --counts-only nor --blind-read-of-record is refused before any store read.
#[test]
fn a_blind_cut_without_the_flag_is_refused_before_the_store() {
    for cuts in ["2010", "2009..2013", "2012..2018"] {
        let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", cuts, "--cache", "/nonexistent"])).unwrap_err().to_string();
        assert!(e.contains("belong to the blind table"), "{cuts}: {e}");
    }
    // a seen cut passes the guard (and then fails on the missing store, which shows that the guard came first above)
    let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2017", "--cache", "/nonexistent"])).unwrap_err().to_string();
    assert!(!e.contains("blind table"), "{e}");
    let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2017", "--blind-read-of-record"])).unwrap_err().to_string();
    assert!(e.contains("needs a cut of the blind table"), "{e}");
    let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2010", "--counts-only", "--blind-read-of-record"])).unwrap_err().to_string();
    assert!(e.contains("exclude each other"), "{e}");
}

/// --counts-only on a blind cut runs the real command on an empty store: it passes the guard, it never calls `evaluate`, and the page
/// has no B, H or V line.
#[test]
fn counts_only_on_a_blind_cut_calls_no_evaluation_and_prints_no_b_h_or_v() {
    let dir = std::env::temp_dir().join(format!("fa-wf-counts-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("_corporate")).unwrap();
    std::fs::write(dir.join("_corporate").join("splits.csv"), "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check,source,status,ex_date_estimated\n").unwrap();
    let tickers = dir.join("tickers.txt");
    std::fs::write(&tickers, "# none\n").unwrap();
    let out = dir.join("page.md");
    let before = EVAL_CALLS.with(|c| c.get());
    command_inner(&dir, &a(&["--cuts", "2010..2011", "--cache", &dir.to_string_lossy(), "--tickers-file", &tickers.to_string_lossy(), "--counts-only", "--out", &out.to_string_lossy()])).unwrap();
    assert_eq!(EVAL_CALLS.with(|c| c.get()), before, "--counts-only called evaluate");
    let page = std::fs::read_to_string(&out).unwrap();
    assert!(page.contains("| 2010 | blind |") && page.contains("| 2011 | blind |"), "{page}");
    for word in ["V1", "V2", "V3", "placebo", "poison", "Pass table", "| B ", "H placebo", "TOTAL"] {
        assert!(!page.contains(word), "the counts-only page has '{word}':\n{page}");
    }
    // the counter works: one direct call of evaluate moves it
    let _ = evaluate(&[], &[2010], 2);
    assert_eq!(EVAL_CALLS.with(|c| c.get()), before + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// --blind-read-of-record is logged before any store read, and a second read of the same cuts under the same design file is refused.
#[test]
fn the_blind_read_of_record_is_refused_a_second_time() {
    let repo = std::env::temp_dir().join(format!("fa-wf-blind-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(repo.join("analysis/priors")).unwrap();
    std::fs::write(repo.join(DESIGN_FILE), "design text\n").unwrap();
    let args = a(&["--cuts", "2009..2013", "--cache", "/nonexistent", "--blind-read-of-record"]);
    // the first read passes the guard and is logged; it then fails on the missing store
    let e = command_inner(&repo, &args).unwrap_err().to_string();
    assert!(!e.contains("second read"), "{e}");
    let log = std::fs::read_to_string(repo.join(BLIND_READ_LOG)).unwrap();
    assert_eq!(log.lines().count(), 2, "{log}");
    assert!(log.lines().nth(1).unwrap().contains("\t2009,2010,2011,2012,2013\t"), "{log}");
    // the second read is refused
    let e = command_inner(&repo, &args).unwrap_err().to_string();
    assert!(e.contains("a second read is refused"), "{e}");
    // cuts that share a start year with the logged read are refused too (guard of any shared year); disjoint cuts, or a changed design file, are a new read
    assert!(command_inner(&repo, &a(&["--cuts", "2010..2013", "--cache", "/nonexistent", "--blind-read-of-record"])).unwrap_err().to_string().contains("second read"));
    assert!(!command_inner(&repo, &a(&["--cuts", "2015..2016", "--cache", "/nonexistent", "--blind-read-of-record"])).unwrap_err().to_string().contains("second read"));
    std::fs::write(repo.join(DESIGN_FILE), "design text, changed\n").unwrap();
    assert!(!command_inner(&repo, &args).unwrap_err().to_string().contains("second read"));
    let _ = std::fs::remove_dir_all(&repo);
}
