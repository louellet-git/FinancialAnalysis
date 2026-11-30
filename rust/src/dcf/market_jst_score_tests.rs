//! Tests of the JST statistics (R-6, R-8, R-9) with answers computed by hand. All values are invented.
use super::*;

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

/// Two countries, 20 index years (two positions in each of the 10 phases). Country A: dx = 1 in each phase, dy = 2 in
/// even phases and 4 in odd phases. Country B: dx = 2, dy = 3. The levels differ between the countries (the means are
/// removed within country and phase).
fn tiny_panel() -> Panel {
    let a: Vec<Cell> = (0..20)
        .map(|pos| {
            let k = pos % 10;
            let later = pos >= 10;
            let x0 = 7.0 + 0.3 * k as f64;
            let y0 = 100.0 + k as f64;
            let dy = if k % 2 == 0 { 2.0 } else { 4.0 };
            Some(if later { (x0 + 1.0, y0 + dy) } else { (x0, y0) })
        })
        .collect();
    let b: Vec<Cell> = (0..20)
        .map(|pos| {
            let k = pos % 10;
            let x0 = -3.0 + 0.1 * (k * k) as f64;
            let y0 = -50.0 - 2.0 * k as f64;
            Some(if pos >= 10 { (x0 + 2.0, y0 + 3.0) } else { (x0, y0) })
        })
        .collect();
    vec![a, b]
}

#[test]
fn r6_b_hat_hand_value() {
    // b_k = (dx_A dy_A + dx_B dy_B) / (dx_A^2 + dx_B^2): even phases (2 + 6) / 5 = 1.6, odd phases (4 + 6) / 5 = 2.0
    near(b_hat(&tiny_panel(), None).unwrap(), 1.8, 1e-9);
}

#[test]
fn r6_b_k_formula_per_phase_and_the_two_pair_rule() {
    // country A has no pair at position 10: it has 1 pair in phase 0 and does not enter that phase. b_0 = dx_B dy_B / dx_B^2 = 6 / 4 = 1.5
    let mut p = tiny_panel();
    p[0][10] = None;
    // phases: 0 -> 1.5, other even phases (4) -> 1.6, odd phases (5) -> 2.0: mean (1.5 + 6.4 + 10) / 10
    near(b_hat(&p, None).unwrap(), 1.79, 1e-9);
    // a country with a single pair in every phase gives no slope at all
    let q: Panel = vec![(0..20).map(|pos| if pos < 10 { Some((pos as f64, pos as f64)) } else { None }).collect()];
    assert_eq!(b_hat(&q, None), None);
}

#[test]
fn r6_a_phase_without_variance_in_x_is_not_counted() {
    let mut p = tiny_panel();
    // phase 3: both countries have the same x at both positions
    for row in p.iter_mut() {
        let x = row[3].unwrap().0;
        row[13] = Some((x, row[13].unwrap().1));
    }
    // 9 phases count: even 0,2,4,6,8 -> 1.6; odd 1,5,7,9 -> 2.0; mean = (8 + 8) / 9
    near(b_hat(&p, None).unwrap(), (5.0 * 1.6 + 4.0 * 2.0) / 9.0, 1e-9);
}

#[test]
fn r6_the_phase_is_the_position_modulo_10_and_a_copy_keeps_the_pairs_together() {
    // the identity map gives the same statistic as `None`; a shift by 10 keeps every position in its phase
    let p = tiny_panel();
    let id: Vec<usize> = (0..20).collect();
    let shift: Vec<usize> = (0..20).map(|k| (k + 10) % 20).collect();
    let b0 = b_hat(&p, None).unwrap();
    near(b_hat(&p, Some(&id)).unwrap(), b0, 1e-15);
    near(b_hat(&p, Some(&shift)).unwrap(), b0, 1e-9);
}

/// A reference of the bootstrap that shares no code with `bootstrap`: it builds each pseudo panel explicitly and computes
/// each b_k by the centered sums.
fn reference_p(panel: &Panel, block: usize, reps: usize, seed: u64) -> (f64, f64) {
    fn stat(panel: &Panel) -> Option<f64> {
        let t = panel[0].len();
        let mut bs = Vec::new();
        for k in 0..10 {
            let (mut num, mut den) = (0.0, 0.0);
            for row in panel {
                let v: Vec<(f64, f64)> = (0..t).filter(|pos| pos % 10 == k).filter_map(|pos| row[pos]).collect();
                if v.len() >= 2 {
                    let n = v.len() as f64;
                    let (mx, my) = (v.iter().map(|c| c.0).sum::<f64>() / n, v.iter().map(|c| c.1).sum::<f64>() / n);
                    for (x, y) in v {
                        num += (x - mx) * (y - my);
                        den += (x - mx) * (x - mx);
                    }
                }
            }
            if den > 1e-12 {
                bs.push(num / den);
            }
        }
        if bs.is_empty() {
            None
        } else {
            Some(bs.iter().sum::<f64>() / bs.len() as f64)
        }
    }
    let t = panel[0].len();
    let b0 = stat(panel).unwrap();
    let mut rng = Pcg64::new(seed);
    let mut hits = 0usize;
    for _ in 0..reps {
        let mut starts = Vec::new();
        while starts.len() * block < t {
            starts.push(rng.bounded(t as u64 - 1).unwrap() as usize);
        }
        let pseudo: Panel = panel.iter().map(|row| (0..t).map(|pos| row[(starts[pos / block] + pos % block) % t]).collect()).collect();
        if let Some(b) = stat(&pseudo) {
            if b - b0 >= b0 {
                hits += 1;
            }
        }
    }
    (b0, (1.0 + hits as f64) / (reps as f64 + 1.0))
}

/// A panel of 3 countries and 60 index years with a noisy positive link, from the repo generator.
fn noisy_panel() -> Panel {
    let mut rng = Pcg64::new(11);
    (0..3)
        .map(|i| {
            (0..60)
                .map(|pos| {
                    if i == 2 && pos % 9 == 4 {
                        return None;
                    }
                    let x = rng.standard_normal();
                    Some((x, 0.12 * x + rng.standard_normal()))
                })
                .collect()
        })
        .collect()
}

#[test]
fn r6_bootstrap_p_with_a_fixed_seed_equals_the_reference_and_is_repeatable() {
    let p = noisy_panel();
    let (b_ref, p_ref) = reference_p(&p, 10, 400, SEED);
    let a = bootstrap(&p, 10, 400, SEED).unwrap();
    let b = bootstrap(&p, 10, 400, SEED).unwrap();
    assert_eq!(a, b); // determinism
    near(a.b_hat, b_ref, 1e-9);
    assert_eq!(a.p, p_ref);
    // the block-20 form against its reference
    let (_, p20) = reference_p(&p, 20, 400, SEED);
    assert_eq!(bootstrap(&p, 20, 400, SEED).unwrap().p, p20);
    // the recorded value of this run (the old output, to catch a change of the draws): K = 400, seed 20261121
    assert_eq!(a.p, RECORDED_P_400);
    // another seed gives another stream
    assert_ne!(bootstrap(&p, 10, 400, SEED + 1).unwrap().p, a.p);
    // the smallest p is 1 / (K + 1)
    assert!(a.p >= 1.0 / 401.0);
}

/// Recorded from the first run of this test (K = 400, seed 20261121, `noisy_panel`).
const RECORDED_P_400: f64 = 69.0 / 401.0;

#[test]
fn r6_bootstrap_uses_the_same_years_for_all_countries() {
    // two identical countries: the pooled statistic of any pseudo-sample equals that of one country, so p is the same
    let one: Panel = vec![noisy_panel().remove(0)];
    let two: Panel = vec![one[0].clone(), one[0].clone()];
    let (a, b) = (bootstrap(&one, 10, 200, SEED).unwrap(), bootstrap(&two, 10, 200, SEED).unwrap());
    near(a.b_hat, b.b_hat, 1e-9);
    assert_eq!(a.p, b.p);
}

#[test]
fn r6_oos_r2_hand_value_and_the_pair_count_rule() {
    // x = pos mod 5, y = 2x + 1 up to position 28; positions 29, 30, 31 add the errors +1, -1, +2.
    let cell = |pos: usize| -> Cell {
        let x = (pos % 5) as f64;
        let e = match pos {
            29 => 1.0,
            30 => -1.0,
            31 => 2.0,
            _ => 0.0,
        };
        Some((x, 2.0 * x + 1.0 + e))
    };
    let p: Panel = vec![(0..32).map(cell).collect()];
    // forecast at 29 (20 pairs, s <= 19), 30 (21), 31 (22). The fit is exact (b = 2): SSE_model = 1 + 1 + 4 = 6.
    // benchmark means: 5 (n = 20), 101/21, 52/11. y: 10, 0, 5.
    let sse_b = 25.0 + (101.0f64 / 21.0).powi(2) + (3.0f64 / 11.0).powi(2);
    let o = oos_r2(&p).unwrap();
    assert_eq!(o.forecasts, 3);
    near(o.r2, 1.0 - 6.0 / sse_b, 1e-12);
    near(o.r2, 0.8755339062284362, 1e-12);
    // 31 positions: the forecasts at 29 and 30 only
    let short: Panel = vec![(0..31).map(cell).collect()];
    assert_eq!(oos_r2(&short).unwrap().forecasts, 2);
    // 29 positions: the first forecast needs 20 pairs with s + 10 <= t: t = 29 is not there (index 28 is the last)
    let none: Panel = vec![(0..29).map(cell).collect()];
    assert_eq!(oos_r2(&none), None);
    // a second country with 10 pairs never forecasts (fewer than 20 pairs) and has the same line: the result does not change
    let mut two = p.clone();
    two.push((0..32).map(|pos| if pos < 10 { cell(pos) } else { None }).collect());
    let o2 = oos_r2(&two).unwrap();
    assert_eq!(o2.forecasts, 3);
    near(o2.r2, o.r2, 1e-12);
}

#[test]
fn r6_oos_r2_is_negative_when_the_slope_is_wrong() {
    // y = -x in the fit years, y = +x afterwards: the forecast is worse than the mean
    let p: Panel = vec![(0..32).map(|pos| {
        let x = (pos % 5) as f64 - 2.0;
        Some((x, if pos < 22 { -x } else { x }))
    }).collect()];
    assert!(oos_r2(&p).unwrap().r2 < 0.0);
}

#[test]
fn r8_the_family_needs_8_pairs_in_one_phase() {
    assert!(in_family(&[true; 80]));
    assert!(in_family(&[true; 79])); // phases 0 to 8 have 8
    assert!(!in_family(&[true; 69])); // phases 0 to 8 have 7
    let mut v = vec![false; 80];
    for k in (3..80).step_by(10) {
        v[k] = true; // phase 3 has 8
    }
    assert!(in_family(&v));
    v[13] = false;
    assert!(!in_family(&v));
}

#[test]
fn r8_holm_and_the_classes() {
    let adj = holm(&[0.01, 0.04, 0.03]);
    near(adj[0], 0.03, 1e-15);
    near(adj[1], 0.06, 1e-15);
    near(adj[2], 0.06, 1e-15);
    // section 5
    assert_eq!(classify(true, false, true, false), Class::Pass);
    assert_eq!(classify(true, false, false, false), Class::Mixed);
    assert_eq!(classify(true, false, true, true), Class::Mixed);
    assert_eq!(classify(true, true, true, false), Class::Fail); // OOS R2 below P1
    assert_eq!(classify(false, false, true, false), Class::Fail); // a country rejection alone is description
}

#[test]
fn r6_the_rejection_rule_and_the_size_condition() {
    let t = |b: f64, p: f64, r2: f64| Test { boot: Some(Boot { b_hat: b, p }), oos: Some(Oos { r2, forecasts: 10 }) };
    assert!(meets_rule(&t(0.5, 0.04, 0.01), None));
    assert!(!meets_rule(&t(0.5, 0.05, 0.01), None)); // p < 0.05, strict
    assert!(!meets_rule(&t(0.5, 0.01, 0.0), None)); // OOS R2 > 0, strict
    let size_ok = Sim { panels: 1000, rejection_rate: 0.08, mean_b_hat: 0.1, p95_b_hat: 0.9 };
    let size_bad = Sim { panels: 1000, rejection_rate: 0.12, mean_b_hat: 0.1, p95_b_hat: 0.9 };
    assert!(meets_rule(&t(0.5, 0.01, 0.1), Some(&size_ok)));
    assert!(!meets_rule(&t(0.5, 0.01, 0.1), Some(&size_bad))); // b_hat must pass the 95th percentile
    assert!(meets_rule(&t(1.0, 0.01, 0.1), Some(&size_bad)));
}

#[test]
fn r9_size_simulation_is_deterministic_and_has_the_design_shape() {
    let mask: Vec<Vec<bool>> = (0..4).map(|i| (0..50).map(|t| !(i == 3 && t < 20)).collect()).collect();
    let a = size_simulation(&mask, 30, 49, SEED).unwrap();
    let b = size_simulation(&mask, 30, 49, SEED).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.panels, 30);
    assert!((0.0..=1.0).contains(&a.rejection_rate));
    assert!(a.p95_b_hat.is_finite() && a.mean_b_hat.is_finite());
    assert_ne!(a, size_simulation(&mask, 30, 49, SEED + 1).unwrap());
    // the constants of the design
    assert_eq!((SIM_PANELS, SIM_K, REPS, SEED, BLOCK, BLOCK_FRAGILE, PHASES), (1000, 999, 10_000, 20_261_121, 10, 20, 10));
}

#[test]
fn r9_simulated_innovations_have_the_stated_correlations() {
    // Large mask, one panel: the mean b_hat under H0 with the Stambaugh setting is above 0 (the bias is positive for a
    // persistent premium and a negative innovation correlation). This is a check of the sign, from 200 panels.
    let mask: Vec<Vec<bool>> = (0..5).map(|_| vec![true; 60]).collect();
    let s = size_simulation(&mask, 200, 19, SEED).unwrap();
    assert!(s.mean_b_hat > 0.0, "{s:?}");
}

// ---- the whole run on an invented panel -----------------------------------------

/// Invented data: countries `names`, years 1890 to 2020, positive dividends, eq_tr = capgain + dividend yield.
fn invented(names: &[&str]) -> Jst {
    let mut rng = Pcg64::new(5);
    let mut j = Jst::new();
    for n in names {
        let mut cpi = 100.0;
        let years: std::collections::BTreeMap<i32, Rec> = (1890..=2020)
            .map(|y| {
                cpi *= 1.0 + 0.03 + 0.01 * rng.standard_normal();
                let cg = 0.05 + 0.15 * rng.standard_normal();
                let dv = 0.03 + 0.005 * rng.standard_normal().abs();
                (y, Rec { eq_tr: Some(cg + dv), eq_capgain: Some(cg), eq_div_rtn: Some(dv), bill_rate: Some(0.02 + 0.01 * rng.standard_normal().abs()), ltrate: Some(4.0 + rng.standard_normal().abs()), cpi: Some(cpi) })
            })
            .collect();
        j.insert(n.to_string(), years);
    }
    j
}

fn small() -> Config {
    Config { series_end: 2020, reps: 99, seed: SEED, sim_panels: 8, sim_k: 19 }
}

#[test]
fn the_whole_run_is_repeatable_and_r1_only_stops_before_the_score() {
    let names = ["Australia", "Germany", "Japan", "UK"];
    let r1 = run(invented(&names), &small(), true).unwrap();
    assert!(r1.class.is_none());
    assert!(r1.text.contains("R1 ITEMS") && r1.text.contains("removed by R-7"));
    assert!(!r1.text.contains("PRIMARY (R-6"));
    let a = run(invented(&names), &small(), false).unwrap();
    let b = run(invented(&names), &small(), false).unwrap();
    assert_eq!(a.text, b.text);
    assert_eq!(a.pairs_csv, b.pairs_csv);
    for s in ["SIZE SIMULATION", "PRIMARY (R-6", "BLOCK-20 CHECK", "COUNTRY TESTS", "LEAVE-ONE-COUNTRY-OUT", "SENSITIVITIES", "DESCRIPTIVE ONLY", "CLASS (section 5)"] {
        assert!(a.text.contains(s), "{s}");
    }
    assert!(a.class.is_some());
    // Germany and Japan lose pairs to R-7; the pairs file marks them
    assert!(a.pairs_csv.lines().any(|l| l.starts_with("Germany,1920,") && l.ends_with(",r7")));
    assert!(!a.pairs_csv.lines().any(|l| l.starts_with("Australia,") && l.ends_with(",r7")));
}

#[test]
fn a_country_that_fails_the_convention_check_leaves_the_primary() {
    let mut j = invented(&["Australia", "Belgium", "UK"]);
    for r in j.get_mut("Belgium").unwrap().values_mut() {
        r.eq_tr = r.eq_tr.map(|x| x + 0.01); // every year fails by 0.01
    }
    let rep = run(j, &small(), true).unwrap();
    assert!(rep.text.contains("Belgium"), "{}", rep.text);
    assert!(rep.text.contains("OUT of the primary"));
    assert!(rep.text.contains("Excluded countries (R-0): Belgium"));
    assert!(!rep.pairs_csv.contains("Belgium,"));
}
