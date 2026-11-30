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
    let size_ok = Sim { panels: 1000, rejection_rate: 0.08, mean_b_hat: 0.1, p95_b_hat: 0.9, no_slope: 0 };
    let size_bad = Sim { panels: 1000, rejection_rate: 0.12, mean_b_hat: 0.1, p95_b_hat: 0.9, no_slope: 0 };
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
fn r9_the_mean_b_hat_under_h0_is_positive_in_the_stambaugh_setting() {
    // The mean b_hat under H0 with the Stambaugh setting is above 0 (the bias is positive for a persistent premium and a
    // negative innovation correlation). This is a check of the sign, from 200 panels.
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

// ---- the size-simulation generator (test review MAJ-1) -------------------------------------

fn corr(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma) * (x - ma);
        sbb += (y - mb) * (y - mb);
    }
    sab / (saa * sbb).sqrt()
}

#[test]
fn r9_the_generator_has_the_stated_moments() {
    let mut rng = Pcg64::new(SEED);
    let n = 40_000; // the standard error of a correlation is about 0.005; the tolerance is 0.03
    let g = simulate_series(3, n, &mut rng);
    // premium innovations and return innovations, same country: -0.7; different countries: -0.35
    near(corr(&g.eps[0], &g.r[0]), -0.7, 0.03);
    near(corr(&g.eps[1], &g.r[1]), -0.7, 0.03);
    near(corr(&g.eps[0], &g.r[1]), -0.35, 0.03);
    // two countries: 0.5 in the premium innovations and 0.5 in the returns
    near(corr(&g.eps[0], &g.eps[1]), 0.5, 0.03);
    near(corr(&g.eps[1], &g.eps[2]), 0.5, 0.03);
    near(corr(&g.r[0], &g.r[2]), 0.5, 0.03);
    // unit variance of the innovations and of the returns
    let var = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64;
    near(var(&g.eps[0]), 1.0, 0.05);
    near(var(&g.r[0]), 1.0, 0.05);
    // the premium is an AR(1) with rho 0.9: x_s = eps_s + 0.9 x_(s-1), lag-1 autocorrelation 0.9, variance 1 / (1 - 0.81)
    for s in 1..50 {
        near(g.x[0][s], g.eps[0][s] + 0.9 * g.x[0][s - 1], 1e-12);
    }
    near(corr(&g.x[0][1..], &g.x[0][..n - 1]), 0.9, 0.02);
    near(var(&g.x[0][100..]), 1.0 / (1.0 - 0.81), 0.6);
    // the return does not depend on the premium level: its correlation with the lagged premium level is about 0
    near(corr(&g.r[0][1..], &g.x[0][..n - 1]), 0.0, 0.03);
    // the same seed gives the same series; another seed does not
    let h = simulate_series(3, 50, &mut Pcg64::new(SEED));
    assert_eq!(h.x[0][..], simulate_series(3, 50, &mut Pcg64::new(SEED)).x[0][..]);
    assert_ne!(h.x[0][..], simulate_series(3, 50, &mut Pcg64::new(SEED + 1)).x[0][..]);
}

#[test]
fn r9_the_outcome_of_a_simulated_pair_is_the_mean_of_the_next_10_returns() {
    // one country, burn-in 2, 3 index positions, steps = 2 + 3 + 10 = 15; x_s = 100 + s, r_s = s
    let x = vec![(0..15).map(|s| 100.0 + s as f64).collect::<Vec<f64>>()];
    let r = vec![(0..15).map(|s| s as f64).collect::<Vec<f64>>()];
    let panel = sim_panel(&x, &r, &[vec![true, false, true]], 2);
    // t = 0: step 2: predictor 102, returns of steps 3 to 12: (3 + ... + 12) / 10 = 7.5; t = 2: step 4: 5..14: 9.5
    assert_eq!(panel, vec![vec![Some((102.0, 7.5)), None, Some((104.0, 9.5))]]);
}

#[test]
fn r0b_15_each_panel_has_its_own_seed_and_its_own_block_draws() {
    assert_eq!(panel_seed(SEED, 1), 20_261_122);
    assert_ne!(panel_seed(SEED, 1), panel_seed(SEED, 2));
    let draws = |seed: u64| -> Vec<u64> {
        let mut r = Pcg64::new(seed);
        (0..20).map(|_| r.bounded(99).unwrap()).collect()
    };
    assert_ne!(draws(panel_seed(SEED, 1)), draws(panel_seed(SEED, 2)));
    assert_eq!(draws(panel_seed(SEED, 7)), draws(panel_seed(SEED, 7)));
    // the simulation depends on the base seed and not on the order of the panels
    let mask: Vec<Vec<bool>> = (0..3).map(|_| vec![true; 40]).collect();
    assert_eq!(size_simulation(&mask, 12, 29, SEED), size_simulation(&mask, 12, 29, SEED));
}

// ---- the decisions of the run (test review MIN) -----------------------------------------------

fn row(b: Option<(f64, f64)>, fam: bool) -> CountryRow {
    CountryRow { boot: b.map(|(b_hat, p)| Boot { b_hat, p }), in_family: fam }
}

#[test]
fn r8_country_decisions_family_rejections_and_positive_count() {
    // family: A (p 0.01), B (p 0.02), D (no result: p = 1); C (p 0.001) is outside the family; E has a negative slope.
    let rows = [row(Some((0.5, 0.01)), true), row(Some((0.4, 0.02)), true), row(Some((0.9, 0.001)), false), row(None, true), row(Some((-0.2, 0.5)), true)];
    let d = country_decisions(&rows);
    // Holm with m = 4: sorted 0.01, 0.02, 0.5, 1: 0.04, max(0.04, 0.06), ...
    near(d.adjusted[0].unwrap(), 0.04, 1e-12);
    near(d.adjusted[1].unwrap(), 0.06, 1e-12);
    near(d.adjusted[4].unwrap(), 1.0, 1e-12); // 0.5 x 2 = 1.0
    near(d.adjusted[3].unwrap(), 1.0, 1e-12);
    assert_eq!(d.adjusted[2], None);
    assert!(d.any_reject); // 0.04 < 0.05
    assert_eq!(d.positive, 3); // A, B and C (outside the family but with a positive slope); E is negative; D has none
    // the country outside the family does not reject even with a tiny p
    let only_outside = country_decisions(&[row(Some((0.9, 0.0001)), false), row(Some((0.3, 0.3)), true)]);
    assert!(!only_outside.any_reject);
    // Holm raises 0.03 and 0.03 to 0.06: no rejection
    assert!(!country_decisions(&[row(Some((0.5, 0.03)), true), row(Some((0.5, 0.03)), true)]).any_reject);
    // the adjusted p must be below 0.05: exactly 0.05 does not reject
    assert!(!country_decisions(&[row(Some((0.5, 0.05)), true)]).any_reject);
    assert!(country_decisions(&[row(Some((0.5, 0.049)), true)]).any_reject);
    // an empty family
    let e = country_decisions(&[row(Some((0.5, 0.001)), false)]);
    assert!(!e.any_reject && e.positive == 1);
}

#[test]
fn r9_fragile_at_the_edge_and_the_engine_below_p1_rule() {
    assert!(!is_fragile(true, Some(0.10))); // 0.10 exactly is not fragile
    assert!(is_fragile(true, Some(0.11)));
    assert!(!is_fragile(false, Some(0.5))); // only a primary pass can be fragile
    assert!(!is_fragile(true, None));
    let o = |r2: f64| Some(Oos { r2, forecasts: 5 });
    assert!(oos_below(o(0.01), o(0.02)));
    assert!(!oos_below(o(0.02), o(0.01)));
    assert!(!oos_below(o(0.02), o(0.02))); // equal is not below
    assert!(oos_below(None, o(0.02))); // a missing R2 on either side counts as below
    assert!(oos_below(o(0.02), None));
    assert!(oos_below(None, None));
}

// ---- record R0b item 13: the common pairs ------------------------------------------------------------

#[test]
fn r0b_13_the_failure_rule_compares_the_oos_r2_on_the_common_pairs() {
    // x = pos mod 5; the engine panel has 44 positions, y = -2x - 5 in positions 0..9 and y = 2x + 1 after; P1 has the
    // same cells from position 10 on (none before)
    let cell = |pos: usize| -> Cell {
        let x = (pos % 5) as f64;
        Some((x, if pos < 10 { -2.0 * x - 5.0 } else { 2.0 * x + 1.0 }))
    };
    let engine: Panel = vec![(0..44).map(cell).collect()];
    let p1: Panel = vec![(0..44).map(|p| if p >= 10 { cell(p) } else { None }).collect()];
    let (ec, pc) = common_panels(&engine, &p1);
    assert_eq!(count_pairs(&ec[0]), 34);
    assert_eq!(ec, pc);
    assert_eq!(pc, p1);
    // P1 forecasts at positions 39 to 43 (pairs 10 .. t - 10 number t - 19 >= 20); the fit is exact: R2 = 1
    let p_own = oos_r2(&p1).unwrap();
    assert_eq!(p_own.forecasts, 5);
    near(p_own.r2, 1.0, 1e-12);
    // on its own pairs the engine forecasts from position 29 and the early pairs spoil the fit: R2 below P1
    let e_own = oos_r2(&engine).unwrap();
    assert!(e_own.r2 < p_own.r2 - 1e-6, "{} {}", e_own.r2, p_own.r2);
    assert!(oos_below(Some(e_own), Some(p_own)), "on the own pairs the engine would fail");
    // on the common pairs the two panels are equal: R2 is equal and the engine does not fail
    let (e_c, p_c) = (oos_r2(&ec).unwrap(), oos_r2(&pc).unwrap());
    near(e_c.r2, p_c.r2, 1e-12);
    assert_eq!(e_c.forecasts, 5);
    assert!(!oos_below(Some(e_c), Some(p_c)));
    // a cell only the engine has is removed from the engine panel; a cell only P1 has is removed from the P1 panel
    let a: Panel = vec![vec![Some((1.0, 1.0)), Some((2.0, 2.0)), None]];
    let b: Panel = vec![vec![None, Some((5.0, 5.0)), Some((6.0, 6.0))]];
    let (ac, bc) = common_panels(&a, &b);
    assert_eq!(ac, vec![vec![None, Some((2.0, 2.0)), None]]);
    assert_eq!(bc, vec![vec![None, Some((5.0, 5.0)), None]]);
}

// ---- more statistics tests ---------------------------------------------------------------------------------------

#[test]
fn r6_a_block_that_covers_the_whole_series_gives_p_one_or_the_minimum() {
    // with one block of the full length every pseudo-sample is a rotation of the series: it holds the same pairs in each
    // phase when the length is 20 (two positions in each phase), so b* = b_hat. b* - b_hat = 0 >= b_hat only when b_hat <= 0.
    let pos = tiny_panel();
    let neg: Panel = pos.iter().map(|r| r.iter().map(|c| c.map(|(x, y)| (x, -y))).collect()).collect();
    near(b_hat(&neg, None).unwrap(), -1.8, 1e-9);
    assert_eq!(bootstrap(&neg, 20, 50, SEED).unwrap().p, 1.0);
    assert_eq!(bootstrap(&pos, 20, 50, SEED).unwrap().p, 1.0 / 51.0);
}

#[test]
fn r6_the_bootstrap_reference_with_a_length_that_is_not_a_multiple_of_the_block() {
    let p: Panel = noisy_panel().iter().map(|r| r[..57].to_vec()).collect();
    let (b_ref, p_ref) = reference_p(&p, 10, 300, SEED);
    let a = bootstrap(&p, 10, 300, SEED).unwrap();
    near(a.b_hat, b_ref, 1e-9);
    assert_eq!(a.p, p_ref);
    let (_, p_ref20) = reference_p(&p, 20, 300, SEED);
    assert_eq!(bootstrap(&p, 20, 300, SEED).unwrap().p, p_ref20);
}

#[test]
fn r6_oos_with_two_countries_of_different_slopes_and_a_hand_pooled_b() {
    // x = pos mod 5 in both countries. A: y = 3x; B: y = x. The within-country Sxx is the same for both, so the pooled
    // slope is (3 Sxx + Sxx) / (2 Sxx) = 2 at each date. T = 32: forecasts at positions 29, 30, 31 for both countries.
    let a: Vec<Cell> = (0..32).map(|p| Some(((p % 5) as f64, 3.0 * (p % 5) as f64))).collect();
    let b: Vec<Cell> = (0..32).map(|p| Some(((p % 5) as f64, (p % 5) as f64))).collect();
    let o = oos_r2(&[a, b]).unwrap();
    assert_eq!(o.forecasts, 6);
    // errors of the forecast ybar_i + 2 (x - xbar_i): pos 29 (x = 4): +-2; pos 30 (x = 0): -+40/21; pos 31 (x = 1): -+19/22
    let sse_m = 4.0 + 4.0 + 2.0 * (40.0f64 / 21.0).powi(2) + 2.0 * (19.0f64 / 22.0).powi(2);
    // the benchmark errors y - ybar_i: pos 29: 6 and 2; pos 30: -120/21 and -40/21; pos 31: -57/22 and -19/22
    let sse_b = 36.0 + 4.0 + (120.0f64 / 21.0).powi(2) + (40.0f64 / 21.0).powi(2) + (57.0f64 / 22.0).powi(2) + (19.0f64 / 22.0).powi(2);
    near(o.r2, 1.0 - sse_m / sse_b, 1e-12);
    assert!(o.r2 > 0.0 && o.r2 < 1.0);
}

// ---- the numbers of record R1, as fixed text -----------------------------------------------------------------

/// Raw rows of the growth fixture (the CSV units: ltrate in percent), years 1900 to 1990.
fn growth_country() -> std::collections::BTreeMap<i32, Rec> {
    (1900..=1990)
        .map(|y| (y, Rec { eq_tr: Some(0.0804), eq_capgain: Some(0.0404), eq_div_rtn: Some(0.04), bill_rate: Some(0.03), ltrate: Some(5.0 + 0.1 * (y - 1900) as f64), cpi: Some(100.0 * 1.02f64.powi(y - 1900)) }))
        .collect()
}

fn r1_config() -> Config {
    Config { series_end: 1990, reps: 49, seed: SEED, sim_panels: 4, sim_k: 9 }
}

#[test]
fn r1_the_numbers_are_in_the_text() {
    let mut j = Jst::new();
    j.insert("Australia".into(), growth_country());
    j.insert("Japan".into(), growth_country());
    let t = run(j, &r1_config(), true).unwrap().text;
    // first index year: first D year 1901 + 12 = 1913; last index year 1990 - 10 = 1980
    assert!(t.contains("4. First index year of the test (R-5.2, smallest of the countries): 1913. Last index year: 1980."), "{t}");
    // Australia has 68 covered pairs (1913 to 1980)
    // Japan: R-7 removes Y = 1931 .. 1961 by the engine rule; the P1 window is shortened at the span (record R0c) and costs no pair:
    // 18 + 19 = 37 pairs are left
    assert!(t.contains("Australia    first covered pair  1913  covered pairs   68  removed by R-7 0"), "{t}");
    assert!(t.contains("Japan        first covered pair  1913  covered pairs   37  removed by R-7 31"), "{t}");
    assert!(t.contains("Pairs that R-7 removes, total: 31."), "{t}");
    // lost to the shortened P1 window: none. Pairs with fewer than 20 P1 values: Australia Y = 1913 .. 1921 (9); Japan the same 9
    // and, after the span (first D year 1950), Y = 1962 .. 1970 (9)
    assert!(t.contains("Australia    lost 0  under20 9"), "{t}");
    assert!(t.contains("Japan        lost 0  under20 18"), "{t}");
    assert!(t.contains("5. Dropped pairs of the engine"));
    assert!(t.contains("Australia    dropped 0: none"), "{t}");
    assert!(t.contains("0. Cells read: numeric 0, text 0, error (read as missing) 0, boolean 0, without a cell reference (skipped) 0."));
    assert!(t.contains("Base seed 20261121 (the data stream); panel i bootstraps with seed base + i."), "{t}");
    assert!(t.contains("2. Excluded countries (R-0): none."));
}

#[test]
fn r1_the_family_size_m_comes_from_coverage_not_from_values() {
    // Australia: series to 2020, Y = 1913 .. 2010 = 98 pairs, 9 or 10 in each phase: in the family. Belgium: series to 1990, so
    // Y = 1913 .. 1980 = 68 pairs (the later years have no outcome), at most 7 in a phase: not in the family. m = 1.
    let mut j = Jst::new();
    let long: std::collections::BTreeMap<i32, Rec> = (1900..=2020)
        .map(|y| (y, Rec { eq_tr: Some(0.0804), eq_capgain: Some(0.0404), eq_div_rtn: Some(0.04), bill_rate: Some(0.03), ltrate: Some(5.0 + 0.01 * (y - 1900) as f64), cpi: Some(100.0 * 1.02f64.powi(y - 1900)) }))
        .collect();
    j.insert("Australia".into(), long.clone());
    j.insert("Belgium".into(), growth_country());
    let mut c = r1_config();
    c.series_end = 2020;
    let t = run(j, &c, true).unwrap().text;
    assert!(t.contains("3. m, the size of the Holm family (R-8, from coverage): 1 (Australia)."), "{t}");
}

#[test]
fn r3_a_drop_is_named_in_the_text_with_its_count() {
    let mut j = Jst::new();
    let mut a = growth_country();
    for r in a.values_mut() {
        r.ltrate = Some(-50.0); // percent: rr about -0.52, the search range is empty
    }
    j.insert("Australia".into(), a);
    let t = run(j, &r1_config(), true).unwrap().text;
    assert!(t.contains("Australia    dropped 68: no_root_rate 68"), "{t}");
    // a return of -100% in the outcome window gives a named count, not a NaN
    let mut j = Jst::new();
    let mut a = growth_country();
    a.get_mut(&1950).unwrap().eq_tr = Some(-1.0);
    j.insert("Australia".into(), a);
    let t = run(j, &r1_config(), true).unwrap().text;
    assert!(t.contains("Australia    bad_return 10"), "{t}");
}

// ---- terms notice, seed per panel, accounting, counted drops (quality and risk gate) -----------------------------

fn entry_with_price(year: i32, price: f64) -> Entry {
    let inputs = Inputs { price_real: price, d_real: 1.0, g0: 0.02, rr: 0.03, p1: None, positive: true, p1_from: None };
    Entry { year, inputs: Some(inputs), outcome: Some(0.01), excluded: false, excluded_by_p1: false, bad_return: false }
}

#[test]
fn terms_notice_text_is_fixed_and_leads_each_output() {
    assert!(NOTICE.contains("CC BY-NC-SA 4.0"));
    assert!(NOTICE.contains("Jordà, Schularick and Taylor (2017), NBER Macroeconomics Annual 2016, vol. 31"));
    assert!(NOTICE.contains("Jordà, Knoll, Kuvshinov, Schularick and Taylor (2019), QJE 134(3), 1225-1298"));
    assert!(NOTICE.contains("research use; not an input of a real-money decision (CC BY-NC)"));
    for r1_only in [true, false] {
        let rep = run(invented(&["Australia", "Germany"]), &small(), r1_only).unwrap();
        assert!(rep.text.starts_with(NOTICE), "r1_only {r1_only}");
        assert_eq!(rep.text.matches("research use; not an input of a real-money decision (CC BY-NC)").count(), 1);
        // the CSV: the notice as comment lines first, then the header
        let want = notice_comment();
        assert!(rep.pairs_csv.starts_with(&want));
        assert!(want.lines().all(|l| l.starts_with("# ")) && want.lines().count() == NOTICE.lines().count());
        assert_eq!(rep.pairs_csv[want.len()..].lines().next().unwrap(), "country,year,premium_engine,premium_p1,premium_gordon,outcome,status");
        // every other line is data: no comment line after the header
        assert!(rep.pairs_csv[want.len()..].lines().all(|l| !l.starts_with('#')));
    }
}

#[test]
fn r1_text_itself_starts_with_the_notice() {
    let mut j = Jst::new();
    j.insert("Australia".into(), growth_country());
    let cfg = r1_config();
    let conv = convention_check(&j).unwrap();
    to_decimals(&mut j, conv.bill_scale);
    let names = vec!["Australia".to_string()];
    let c = prepare(&j, &names);
    let v = variant(&c, 1, true, &cfg).unwrap();
    let full = variant(&c, 1, false, &cfg).unwrap();
    let t = r1_text(&conv, &ReadStats::default(), &[], &v, &names, &full, &cfg);
    assert!(t.starts_with(NOTICE));
}

#[test]
fn r0b_15_size_simulation_gives_each_panel_its_own_seed() {
    // three identical panels: the data are equal, so only the seed makes the bootstrap differ
    let p = noisy_panel();
    let all = vec![p.clone(), p.clone(), p.clone()];
    let res = panel_boots(&all, 199, SEED);
    for (i, r) in res.iter().enumerate() {
        assert_eq!(*r, bootstrap(&p, BLOCK, 199, panel_seed(SEED, i + 1)), "panel {}", i + 1);
    }
    assert!(res[0] != res[1] || res[1] != res[2], "all panels drew the same blocks: a shared seed");
    // the seed of the first panel is base + 1, not the base (the data stream uses the base)
    assert_eq!(res[0], bootstrap(&p, BLOCK, 199, SEED + 1));
}

#[test]
fn r3_a_not_finite_pair_is_a_named_drop_and_the_accounting_stops_a_silent_one() {
    // price 0: the Gordon premium is not finite; it is covered, has no premium, and must be a named drop
    let es = vec![entry_with_price(1950, 1.0), entry_with_price(1951, 0.0), entry_with_price(1952, 0.0)];
    assert_eq!(drop_counts(&es, Kind::Gordon), vec![("not_finite", 2)]);
    let panel = panel_of(std::slice::from_ref(&es), Kind::Gordon);
    assert_eq!(count_pairs(&panel[0]), 1);
    let names = vec!["Australia".to_string()];
    assert!(check_accounting(&names, std::slice::from_ref(&es), &panel, Kind::Gordon).is_ok());
    // a covered pair with no premium and no named drop stops the run
    let lost: Panel = vec![vec![None, None, None]];
    let e = check_accounting(&names, std::slice::from_ref(&es), &lost, Kind::Gordon).unwrap_err();
    assert!(e.0.contains("Australia: 3 covered pairs, 0 premiums and 2 named drops"), "{}", e.0);
}

#[test]
fn r9_a_panel_without_a_slope_is_counted_and_printed() {
    let ok = Boot { b_hat: 0.5, p: 0.01 };
    let s = sim_from_boots(vec![Some(ok), None, Some(Boot { b_hat: 0.1, p: 0.5 }), None, None]).unwrap();
    assert_eq!((s.panels, s.no_slope), (2, 3));
    near(s.rejection_rate, 0.5, 1e-12);
    assert_eq!(sim_from_boots(vec![None, None]), None);
    // a real mask with one pair in each phase has no slope in any panel: no simulation, nothing silently kept
    let mask = vec![vec![true; 10]];
    assert_eq!(size_simulation(&mask, 3, 9, SEED), None);
    // the text prints the count
    let t = run(invented(&["Australia", "Germany"]), &small(), false).unwrap().text;
    assert!(t.contains("panels without a slope (dropped, counted): 0"), "{t}");
}

#[test]
fn r1_each_country_prints_lost_and_under20_and_the_simulation_label() {
    let mut j = Jst::new();
    j.insert("Australia".into(), growth_country());
    j.insert("Germany".into(), growth_country());
    j.insert("Japan".into(), growth_country());
    let t = run(j, &r1_config(), true).unwrap().text;
    for n in ["Australia", "Germany", "Japan"] {
        let l = t.lines().find(|l| l.trim_start().starts_with(n) && l.contains("lost ") && l.contains("under20 ")).unwrap_or_else(|| panic!("{n}\n{t}"));
        assert!(l.contains("lost ") && l.contains("  under20 "), "{l}");
    }
    assert!(t.contains("Simulation constants (conventions, not fitted to JST):"), "{t}");
    assert!(t.contains("AR(1) coefficient 0.9") && t.contains("-0.7") && t.contains("burn-in 100"), "{t}");
}

#[test]
fn r3_run_stops_on_a_silent_drop_of_an_engine_premium() {
    let names = ["Australia", "Germany", "Japan", "UK"];
    assert!(run(invented(&names), &small(), true).is_ok());
    test_seam::SILENT_DROP.with(|f| f.set(true));
    let r = run(invented(&names), &small(), true);
    test_seam::SILENT_DROP.with(|f| f.set(false));
    let e = r.err().expect("the accounting check must stop the run");
    assert!(e.0.contains("premiums") && e.0.contains("named drops"), "{}", e.0);
}

fn state_line(t: &str, country: &str) -> String {
    let i = t.find("7. State of each country").expect("item 7");
    t[i..].lines().find(|l| l.trim_start().starts_with(country)).unwrap_or_else(|| panic!("no state line for {country}\n{t}")).trim().to_string()
}

#[test]
fn r1_item7_every_country_of_the_file_has_one_state_with_its_reason() {
    let mut j = Jst::new();
    j.insert("Australia".into(), growth_country());
    // passes R-0 (all years agree) but has no covered pair: ltrate has no value in any year
    let mut no_lt = growth_country();
    no_lt.values_mut().for_each(|r| r.ltrate = None);
    j.insert("Belgium".into(), no_lt);
    // R-0 checks 0 years: eq_div_rtn has no value; no covered pair
    let mut no_dv = growth_country();
    no_dv.values_mut().for_each(|r| r.eq_div_rtn = None);
    j.insert("Denmark".into(), no_dv);
    // fails R-0
    let mut bad = growth_country();
    bad.values_mut().for_each(|r| r.eq_tr = Some(0.5));
    j.insert("Finland".into(), bad);
    // in the file, not in the 15
    j.insert("USA".into(), growth_country());
    // in the file, not in the 15, no equity column and no bill rate (as Canada and Ireland in JST R6)
    let mut no_eq = growth_country();
    no_eq.values_mut().for_each(|r| {
        r.eq_tr = None;
        r.eq_capgain = None;
        r.eq_div_rtn = None;
        r.bill_rate = None;
    });
    j.insert("Canada".into(), no_eq);
    let t = run(j, &r1_config(), true).unwrap().text;
    assert!(t.starts_with(NOTICE));
    assert_eq!(state_line(&t, "Australia"), "Australia    in the primary: 68 covered pairs");
    let b = state_line(&t, "Belgium");
    assert!(b.contains("no covered pair: missing input ltrate"), "{b}");
    assert!(!b.contains("eq_tr") && !b.contains("cpi"), "{b}");
    let d = state_line(&t, "Denmark");
    assert!(d.contains("no covered pair: missing input eq_div_rtn") && d.contains("R-0 checked 0 years, no value in any year of eq_div_rtn"), "{d}");
    assert_eq!(state_line(&t, "Finland"), "Finland      out by R-0: 91 of 91 checked years fail");
    assert!(state_line(&t, "USA").contains("not in the design list (R0 item 11"), "{t}");
    // item 1 (R-0): a country with 0 years checked is not shown as a pass; a country outside the 15 is "in (R-0 only)"
    let item1 = |c: &str| t.lines().find(|l| l.trim_start().starts_with(c) && l.contains(" checked ")).unwrap_or_else(|| panic!("no R-0 line for {c}")).to_string();
    assert!(item1("Canada").ends_with("no year checked (0 of 0)"), "{}", item1("Canada"));
    assert!(item1("Denmark").ends_with("no year checked (0 of 0)"), "{}", item1("Denmark"));
    assert!(item1("USA").ends_with("in (R-0 only)"), "{}", item1("USA"));
    assert!(item1("Australia").ends_with("  in"), "{}", item1("Australia"));
    let c = state_line(&t, "Canada");
    assert!(c.contains("not in the design list (the 15 countries of design section 2); missing input") && !c.contains("USA"), "{c}");
    assert!(c.contains("eq_tr") && c.contains("eq_div_rtn") && c.contains("bill_rate"), "{c}");
    assert!(state_line(&t, "UK").ends_with("absent from the file"));
    assert!(!t.contains("COUNTRY ACCOUNTING FAILED"));
}

#[test]
fn r1_country_accounting_stops_a_country_without_a_state() {
    let mut j = Jst::new();
    j.insert("Australia".into(), growth_country());
    let conv = convention_check(&j).unwrap();
    let st = vec![("Australia".to_string(), "in the primary: 1 covered pairs".to_string())];
    // every design country is neither in the file nor listed absent: the check names the first one that has no state
    let e = check_country_states(&conv, &[], &st).unwrap_err();
    assert!(e.0.contains("Belgium: 0 country states"), "{}", e.0);
    let absent: Vec<&str> = COUNTRIES.iter().copied().filter(|c| *c != "Australia").collect();
    assert!(check_country_states(&conv, &absent, &country_states(&conv, &absent, &["Australia".to_string()], &variant(&prepare(&j, &["Australia".to_string()]), 1, true, &r1_config()).unwrap())).is_ok());
}

#[test]
fn r1_run_stops_when_a_country_has_no_state() {
    let names = ["Australia", "Germany", "Japan", "UK"];
    assert!(run(invented(&names), &small(), true).is_ok());
    test_seam::DROP_STATE.with(|f| f.set(true));
    let r = run(invented(&names), &small(), true);
    test_seam::DROP_STATE.with(|f| f.set(false));
    assert!(r.is_err(), "the country accounting must stop the run");
}
