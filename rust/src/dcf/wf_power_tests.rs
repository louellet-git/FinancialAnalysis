//! The tests of `wf_power.rs`.

use super::*;

fn small_cfg(sims: usize, runs: usize) -> Cfg {
    Cfg { strengths: vec![0.0, 0.1, 0.15], sims, runs, cal_sims: 40, rho_p: 0.7, seed: 0 }
}

fn panel(names: usize, cuts: usize) -> (Vec<Pt>, Vec<i32>) {
    synth_panel(&SynthSpec::test_default(names, cuts), 1)
}

/// The realised mean Spearman of the signal with the 3-year excess over the cuts and `sims` simulations.
fn realised(prep: &Prep, ar: f64, a: f64, sims: u64) -> f64 {
    let v: Vec<f64> = (1..=sims).map(|k| mean_rho_of(&signal_points(prep, &noise(prep, ar, SIM_SEED + k), a), &prep.cuts, &|p| Some(p.ratio), &|p| p.r3)).collect();
    v.iter().sum::<f64>() / v.len() as f64
}

#[test]
fn wilson_and_the_closed_forms_have_fixed_answers() {
    let (lo, hi) = wilson(50, 100);
    assert!((lo - 0.4038).abs() < 5e-4 && (hi - 0.5962).abs() < 5e-4, "{lo} {hi}");
    let (lo0, hi0) = wilson(0, 200);
    assert!(lo0.abs() < 1e-12 && (hi0 - 0.0188).abs() < 5e-4, "{hi0}");
    assert!((ar_coef(0.8) - 0.81347).abs() < 1e-4);
    // linear interpolation between the grid points
    let rows = [(0.0, 0.05), (0.05, 0.5), (0.08, 0.9), (0.10, 0.95)];
    assert!((strength_at(&rows, 0.8).unwrap() - 0.0725).abs() < 1e-12);
    assert_eq!(strength_at(&[(0.0, 0.05), (0.15, 0.7)], 0.8), None);
    assert_eq!(bracket(&rows, 0.8), Some((0.05, 0.08)));
    assert_eq!(bracket(&[(0.0, 0.05), (0.15, 0.7)], 0.8), None);
    let four = four_between(0.05, 0.08);
    for (x, y) in four.iter().zip([0.056, 0.062, 0.068, 0.074]) {
        assert!((x - y).abs() < 1e-12);
    }
}

#[test]
fn t1_the_copula_calibration_gives_the_target_spearman_within_0_005() {
    let (pts, cuts) = panel(400, 6);
    let prep = Prep::new(&pts, &cuts);
    for target in [0.05, 0.10, 0.15] {
        let a = calibrate_a(&prep, 0.0, target, 100);
        let m = realised(&prep, 0.0, a, 100);
        assert!((m - target).abs() < 0.005, "target {target}: realised {m}, a {a}");
    }
    // with the persistent noise as well
    let ar = ar_coef(0.8);
    let a = calibrate_a(&prep, ar, 0.08, 100);
    assert!((realised(&prep, ar, a, 100) - 0.08).abs() < 0.005);
}

#[test]
fn the_synthetic_signal_has_no_ties() {
    let (pts, cuts) = panel(200, 4);
    let prep = Prep::new(&pts, &cuts);
    let sig = signal_points(&prep, &noise(&prep, 0.0, 3), 0.2);
    for c in &cuts {
        let mut v: Vec<f64> = sig.iter().filter(|p| p.cut == *c).map(|p| p.ratio).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        assert!(v.windows(2).all(|w| w[0] < w[1]));
    }
}

#[test]
fn t2_strength_0_gives_a_v1_pass_share_inside_1_to_9_percent_in_200_simulations() {
    // a plain null set: no common factor, no persistence of the returns, all names in all cuts
    let sp = SynthSpec { factor_share: 0.0, rank_persist: 0.0, presence: 1.0, ..SynthSpec::test_default(150, 6) };
    let (pts, cuts) = synth_panel(&sp, 1);
    let prep = Prep::new(&pts, &cuts);
    let cfg = small_cfg(200, 200);
    let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
    let row = power_at(&prep, 0.0, 0.0, 0.0, &cfg, &crit);
    let rate = row.v1 as f64 / row.sims as f64;
    assert_eq!(row.sims, 200);
    assert!((SIZE_LOW..=SIZE_HIGH).contains(&rate), "{} of 200", row.v1);
}

#[test]
fn t3_variant_b_with_rho_p_0_8_has_a_measured_persistence_near_0_8_and_variant_a_near_0() {
    let spec = SynthSpec { presence: 1.0, ..SynthSpec::test_default(300, 5) };
    let (pts, cuts) = synth_panel(&spec, 2);
    let prep = Prep::new(&pts, &cuts);
    let b = measure_rho_p(&signal_points(&prep, &noise(&prep, ar_coef(0.8), 1), 0.0), &cuts).unwrap();
    assert!((b - 0.8).abs() < 0.05, "{b}");
    let a = measure_rho_p(&signal_points(&prep, &noise(&prep, 0.0, 1), 0.0), &cuts).unwrap();
    assert!(a.abs() < 0.05, "{a}");
}

#[test]
fn t4_a_strength_of_0_3_gives_a_v1_power_above_90_percent() {
    let (pts, cuts) = panel(400, 6);
    let prep = Prep::new(&pts, &cuts);
    let cfg = small_cfg(40, 100);
    let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
    let a = calibrate_a(&prep, 0.0, 0.3, 40);
    let row = power_at(&prep, 0.0, 0.3, a, &cfg, &crit);
    assert!(row.v1 as f64 / row.sims as f64 > 0.9, "{} of {}", row.v1, row.sims);
}

#[test]
fn t5_the_critical_values_of_a_strength_are_own_pooled_persistent_runs_and_the_assembly_equals_evaluate() {
    let (pts, cuts) = panel(100, 5);
    let prep = Prep::new(&pts, &cuts);
    // the assembly of the statistic rows from placebo rows equals the frozen `evaluate`
    let sig = signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.05);
    let e = evaluate(&sig, &cuts, 40);
    let mine = stat_rows(&e.cut_rows, &e.cut_rows, &e.pers_rows);
    for (i, m) in mine.iter().enumerate() {
        assert_eq!(m.crit.to_bits(), e.stats[i].crit.to_bits(), "{i}");
        assert_eq!(m.pers_q.map(f64::to_bits), e.stats[i].pers_q.map(f64::to_bits));
    }
    // the pooled persistent runs: 10 draws of runs / 10 each, and a strength with another weight gives other values
    let p0 = pooled_persistent(&prep, 0.0, 0.0, 50, 0);
    let p1 = pooled_persistent(&prep, 0.0, 0.3, 50, 0);
    assert_eq!((p0.len(), p1.len()), (50, 50));
    assert_ne!(format!("{:?}", p0[0]), format!("{:?}", p1[0]));
    let incut = incut_rows(&prep, 0.0, 50, 0);
    let (c0, c1) = (stat_rows(&incut, &incut, &p0), stat_rows(&incut, &incut, &p1));
    // the in-cut part is the same object for both strengths, the persistent part is own
    assert_eq!(c0[0].cut_q.map(f64::to_bits), c1[0].cut_q.map(f64::to_bits));
    assert_ne!(c0[1].pers_q[2].to_bits(), c1[1].pers_q[2].to_bits());
    assert!(c0.iter().all(|r| r.crit.is_finite()));
}

#[test]
fn the_size_check_stops_only_when_the_interval_is_wholly_outside_1_to_9_percent() {
    // 0 of 200: point estimate 0% (below 1%), the Wilson interval [0, 1.9%] overlaps 1%: continue
    assert!(!size_stop(0, 200));
    assert!(!size_stop(2, 200));
    assert!(!size_stop(18, 200));
    // 0 of 1000: interval [0, 0.38%] is wholly below 1%: stop
    assert!(size_stop(0, 1000));
    // 40 of 200 (20%): interval [15%, 26%] is wholly above 9%: stop
    assert!(size_stop(40, 200));
}

#[test]
fn a_variant_with_a_point_estimate_below_1_percent_and_an_overlapping_interval_continues() {
    let (pts, cuts) = panel(120, 6);
    let prep = Prep::new(&pts, &cuts);
    let cfg = Cfg { strengths: vec![0.0, 0.15], sims: 200, runs: 100, cal_sims: 40, rho_p: 0.7, seed: 0 };
    let v = run_variant(&prep, &cfg, "a", 0.0, false);
    let z = &v.rows[0];
    assert!(!v.stop && !v.not_computable, "stop {} nc {} v1 {} missing {:?}", v.stop, v.not_computable, z.v1, z.missing);
    assert!(z.v1 as f64 / 200.0 <= 0.09);
    assert_eq!(v.rows.len(), 2);
    let mut o = String::new();
    render_variant(&mut o, &v, 200);
    assert!(o.contains("Wilson 95% interval overlaps 1% to 9%"), "{o}");
    // a variant that stops prints STOP and no curve
    let mut stopped = v.clone();
    stopped.stop = true;
    stopped.rows.truncate(1);
    let mut o = String::new();
    render_variant(&mut o, &stopped, 200);
    assert!(o.contains("STOP") && !o.contains("| Strength |"));
}

#[test]
fn the_real_ratio_is_read_only_for_the_persistence_statistic() {
    let (pts, cuts) = panel(120, 5);
    // a fixture with a real-like persistent score
    let pts: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (p.company as f64 * 1.3).sin() + 0.5 * (i as f64 * 0.77).sin(), ..p.clone() }).collect();
    let cfg = small_cfg(12, 30);
    // a fixture loaded from rows
    let loaded = read_points_csv(&points_csv(&pts)).unwrap();
    let (m, used, cell) = run_real(loaded.clone(), &cuts, &cfg, None);
    assert!(m.unwrap() > 0.3);
    assert_eq!(Some(used), m);
    // the same rows with the ratio replaced by NaN (after the persistence is known): the same table when the persistence is given
    let nan: Vec<Pt> = loaded.iter().map(|p| Pt { ratio: f64::NAN, ..p.clone() }).collect();
    let (_m2, used2, cell2) = run_real(nan, &cuts, &cfg, m);
    assert_eq!(used, used2);
    let table = |c: &CellResult| format!("{:?}", c.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>());
    assert_eq!(table(&cell), table(&cell2));
    // the persistence statistic does read it
    assert_ne!(format!("{:?}", measure_rho_p(&loaded, &cuts)), format!("{:?}", measure_rho_p(&loaded.iter().map(|p| Pt { ratio: (p.company as f64 * 0.7).sin(), ..p.clone() }).collect::<Vec<_>>(), &cuts)));
}

#[test]
fn t8_the_critical_values_of_a_strength_are_own_and_equal_the_assembly_from_the_pooled_runs() {
    let (pts, cuts) = panel(100, 5);
    let prep = Prep::new(&pts, &cuts);
    let cfg = Cfg { strengths: vec![0.0], sims: 4, runs: 40, cal_sims: 20, rho_p: 0.7, seed: 0 };
    let ar = ar_coef(0.7);
    let ctx = Ctx { prep: &prep, ar, cfg: &cfg, a_cache: RefCell::new(HashMap::new()), incut: incut_rows(&prep, ar, cfg.runs, cfg.seed), warnings: RefCell::new(vec![]) };
    let (c0, c1) = (ctx.crit(0.0), ctx.crit(0.15));
    for (s, c) in [(0.0, &c0), (0.15, &c1)] {
        let a = ctx.a(s);
        let want = stat_rows(&ctx.incut, &pooled_incut(&prep, ar, a, cfg.runs, cfg.seed), &pooled_persistent(&prep, ar, a, cfg.runs, cfg.seed));
        for i in 0..CONDITIONS {
            assert_eq!((c[i].crit.to_bits(), c[i].cut_q.map(f64::to_bits), c[i].pers_q.map(f64::to_bits)), (want[i].crit.to_bits(), want[i].cut_q.map(f64::to_bits), want[i].pers_q.map(f64::to_bits)), "strength {s} condition {i}");
        }
    }
    // the persistent values and the in-cut V3 swap values are not those of strength 0; the in-cut V1 and V2 values are
    for i in 0..CONDITIONS {
        assert_ne!(c0[i].pers_q[2].to_bits(), c1[i].pers_q[2].to_bits(), "persistent value {i} reused");
    }
    for i in 4..CONDITIONS {
        assert_ne!(c0[i].cut_q[2].to_bits(), c1[i].cut_q[2].to_bits(), "in-cut V3 swap value {i} reused");
    }
    for i in 0..4 {
        assert_eq!(c0[i].cut_q.map(f64::to_bits), c1[i].cut_q.map(f64::to_bits), "in-cut V1/V2 value {i} recomputed");
    }
}

#[test]
fn the_pooled_runs_use_distinct_seeds_for_each_draw() {
    let (pts, cuts) = panel(100, 5);
    let prep = Prep::new(&pts, &cuts);
    let rows = pooled_persistent(&prep, 0.0, 0.1, 50, 0);
    let seeds: Vec<u64> = rows.iter().map(|r| r.seed).collect();
    assert_eq!(seeds, (1..=50).collect::<Vec<u64>>());
    let rows = pooled_incut(&prep, 0.0, 0.1, 50, 0);
    assert_eq!(rows.iter().map(|r| r.seed).collect::<Vec<u64>>(), (1..=50).collect::<Vec<u64>>());
    // the frozen function is the case first_seed = 1
    let sig = signal_points(&prep, &noise(&prep, 0.0, 3), 0.1);
    assert_eq!(placebo_rows(&sig, &cuts, 6, true), placebo_rows_from(&sig, &cuts, 1, 6, true));
    assert_eq!(placebo_rows_from(&sig, &cuts, 4, 3, false).iter().map(|r| r.seed).collect::<Vec<u64>>(), vec![4, 5, 6]);
}

#[test]
fn run_cell_gives_variant_a_no_persistence_and_variant_b_the_persistence_of_the_config() {
    // gate cycle 2 (survivor g): the wiring of rho_p in run_cell
    let (pts, cuts) = synth_panel(&SynthSpec::test_default(80, 4), 11);
    let cfg = Cfg { strengths: vec![0.0], sims: 4, runs: 20, cal_sims: 20, rho_p: 0.63, seed: 0 };
    let cell = run_cell("wiring", &pts, &cuts, &cfg, false);
    assert_eq!(cell.variants.len(), 2);
    assert_eq!(cell.variants[0].rho_p, 0.0, "variant a has no persistence");
    assert_eq!(cell.variants[1].rho_p, cfg.rho_p, "variant b takes the persistence of the config");
}

#[test]
fn t9_the_extra_strengths_lie_strictly_between_the_bracket_and_a_row_is_recovered_at_its_strength() {
    let spec = SynthSpec { presence: 1.0, ..SynthSpec::test_default(400, 6) };
    let (pts, cuts) = synth_panel(&spec, 3);
    let prep = Prep::new(&pts, &cuts);
    let cfg = Cfg { strengths: vec![0.0, 0.05, 0.3], sims: 120, runs: 50, cal_sims: 120, rho_p: 0.7, seed: 0 };
    let b = run_variant(&prep, &cfg, "b", 0.7, true);
    assert!(!b.stop && !b.not_computable);
    let (lo, hi) = b.bracket.expect("V1 power crosses 80% between 0.05 and 0.3");
    assert_eq!((lo, hi), (0.05, 0.3));
    assert_eq!(b.fine.len(), 4);
    let mut last = lo;
    for r in &b.fine {
        assert!(r.strength > last && r.strength < hi, "{} not strictly between {lo} and {hi}", r.strength);
        last = r.strength;
    }
    assert!(b.fine80_v1.is_some_and(|x| x > lo && x < hi));
    // the realised Spearman of each row is within 0.005 of its strength
    for r in b.rows.iter().chain(&b.fine).filter(|r| r.strength > 0.0) {
        assert!((r.real_v1 - r.strength).abs() < 0.005, "strength {}: realised {}", r.strength, r.real_v1);
    }
    // variant b keeps the persistence of its noise and differs from variant a
    let a = run_variant(&prep, &cfg, "a", 0.0, false);
    assert!((b.rows[0].persist - 0.7).abs() < 0.05, "{}", b.rows[0].persist);
    assert!(a.rows[0].persist.abs() < 0.05, "{}", a.rows[0].persist);
    assert!(b.rows[0].persist - a.rows[0].persist > 0.5);
}

#[test]
fn a_condition_that_cannot_be_computed_in_any_simulation_counts_and_a_calibration_that_fails_warns() {
    // 3 cuts, 2 of them with 3-year returns: the Newey-West t cannot be computed in any simulation
    let sp = SynthSpec { with_3y: 2, ..SynthSpec::test_default(100, 3) };
    let (pts, cuts) = synth_panel(&sp, 1);
    let prep = Prep::new(&pts, &cuts);
    let cfg = small_cfg(6, 20);
    let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, 1), 0.0), &cuts, 20);
    let row = power_at(&prep, 0.0, 0.0, 0.0, &cfg, &crit);
    assert!(row.missing[1] && row.missing_sims[1] == 6 && !row.v1_computable());
    // the flag of convergence: a target above what the model can reach does not converge
    let (pts, cuts) = panel(60, 4);
    let prep = Prep::new(&pts, &cuts);
    assert!(calibrate_a_report(&prep, 0.0, 0.05, 20).1);
    assert!(!calibrate_a_report(&prep, 0.0, 1.5, 20).1);
}

/// The counts of each cut on the real store against the record page. It needs the real store: run it with
/// `FA_STORE=/path/to/data/raw cargo test --manifest-path rust/Cargo.toml --locked -j 2 --release -- --ignored the_counts_of_the_cuts_equal_the_record_page`
/// (the tickers file is `rust/mapcheck/universe/sp500.txt`; `FA_TICKERS` replaces it).
#[test]
#[ignore]
fn the_counts_of_the_cuts_equal_the_record_page() {
    let store = std::env::var("FA_STORE").expect("set FA_STORE to the data store (data/raw)");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let tickers = std::env::var("FA_TICKERS").unwrap_or_else(|_| repo.join("rust/mapcheck/universe/sp500.txt").to_string_lossy().to_string());
    let cuts: Vec<i32> = (2017..=2023).collect();
    let set = real_points(&repo, Path::new(&store), Some(&tickers), &cuts, 0).unwrap();
    assert_eq!(set.cuts, cuts);
    let model: Vec<usize> = set.counts.iter().map(|c| c.1).collect();
    let three: Vec<usize> = set.counts.iter().map(|c| c.3).collect();
    eprintln!("counts (cut, model, 1-year, 3-year): {:?}", set.counts);
    assert_eq!(model, vec![323, 334, 341, 338, 346, 349, 357]);
    assert_eq!(three, vec![323, 334, 341, 338, 346, 336, 0]);
    let one: Vec<usize> = set.counts.iter().map(|c| c.2).collect();
    assert_eq!(one, model, "the 1-year counts equal the model counts");
}

#[test]
fn t6_a_planted_strength_is_recovered_inside_its_interval() {
    let (pts, cuts) = panel(300, 6);
    let prep = Prep::new(&pts, &cuts);
    let cfg = small_cfg(100, 60);
    let crit = crit_for(&signal_points(&prep, &noise(&prep, 0.0, CRIT_SEED), 0.0), &cuts, cfg.runs);
    for target in [0.05, 0.10] {
        let a = calibrate_a(&prep, 0.0, target, cfg.cal_sims.max(100));
        let row = power_at(&prep, 0.0, target, a, &cfg, &crit);
        let half = 2.0 * row.real_v1_sd * (1.0 / row.sims as f64 + 1.0 / 100.0).sqrt();
        assert!((row.real_v1 - target).abs() <= half, "target {target}: {} +- {half}", row.real_v1);
    }
}

#[test]
fn t7_two_point_sets_that_differ_only_in_ratio_give_the_same_power_table() {
    let (pts, cuts) = panel(120, 5);
    let pts2: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (i as f64 * 0.37).sin() + p.cut as f64, ..p.clone() }).collect();
    assert!(pts.iter().zip(&pts2).any(|(a, b)| a.ratio != b.ratio));
    // the measured persistence differs (it reads the real ratio), the power table does not
    assert_ne!(format!("{:?}", measure_rho_p(&pts, &cuts)), format!("{:?}", measure_rho_p(&pts2, &cuts)));
    let cfg = small_cfg(12, 30);
    let (p1, p2) = (Prep::new(&pts, &cuts), Prep::new(&pts2, &cuts));
    let (c1, c2) = (crit_for(&signal_points(&p1, &noise(&p1, 0.5, CRIT_SEED), 0.1), &cuts, 30), crit_for(&signal_points(&p2, &noise(&p2, 0.5, CRIT_SEED), 0.1), &cuts, 30));
    assert_eq!(format!("{c1:?}"), format!("{c2:?}"));
    for s in [0.0, 0.2] {
        assert_eq!(format!("{:?}", power_at(&p1, 0.5, s, s, &cfg, &c1)), format!("{:?}", power_at(&p2, 0.5, s, s, &cfg, &c2)));
    }
    let (r1, r2) = (run_cell("x", &pts, &cuts, &cfg, true), run_cell("x", &pts2, &cuts, &cfg, true));
    assert_eq!(format!("{:?}", r1.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>()), format!("{:?}", r2.variants.iter().map(|v| (&v.rows, &v.fine, v.size_rate)).collect::<Vec<_>>()));
}

#[test]
fn the_passes_with_given_critical_values_equal_the_frozen_evaluate() {
    let (pts, cuts) = panel(150, 6);
    let prep = Prep::new(&pts, &cuts);
    let sig = signal_points(&prep, &noise(&prep, 0.0, 5), 0.25);
    let e = evaluate(&sig, &cuts, 60);
    let v = verdict(&sig, &cuts, &crit_of(&e));
    assert_eq!((v.v1_pass(), v.v2_pass(), v.v3_beaten(), v.v3_pass()), (e.v1_pass(), e.v2_pass(), e.v3_beaten(), e.v3_pass()));
    for i in 0..CONDITIONS {
        assert_eq!(v.stats[i].real, e.stats[i].real, "{i}");
        assert_eq!(v.stats[i].crit.to_bits(), e.stats[i].crit.to_bits());
    }
    // the first seven rows of evaluate are the seven conditions of the passes
    assert_eq!(e.stats.iter().take(CONDITIONS).filter(|s| s.condition).count(), CONDITIONS);
}

#[test]
fn a_cell_with_too_few_cuts_reads_not_computable_and_the_rule_is_not_changed() {
    let sp = SynthSpec { with_3y: 2, ..SynthSpec::test_default(120, 3) };
    let (pts, cuts) = synth_panel(&sp, 1);
    let cell = run_cell("120 names x 3 cuts", &pts, &cuts, &small_cfg(10, 30), false);
    assert!(cell.variants.iter().all(|v| v.not_computable && !v.stop));
    let inp = Inputs { args: "x".into(), spec: sp, rho_p_source: "t".into(), source_note: None, sims: 10, runs: 30, real: None, real_note: None, calibration: None, seconds: 0.0, strengths: STRENGTHS.to_vec() };
    let page = render(&inp, None, &[cell]);
    assert!(page.contains("not computable"), "{page}");
    assert!(page.contains("a table of that size"));
}

#[test]
fn the_page_starts_with_the_fixed_line_and_the_links_and_the_points_file_round_trips() {
    let (pts, cuts) = panel(60, 3);
    let inp = Inputs { args: "x".into(), spec: SynthSpec::test_default(60, 3), rho_p_source: "t".into(), source_note: Some("a note".into()), sims: 10, runs: 30, real: None, real_note: None, calibration: None, seconds: 0.0, strengths: STRENGTHS.to_vec() };
    let page = render(&inp, None, &[]);
    assert_eq!(page.lines().next().unwrap(), "A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.");
    assert!(page.contains(PLAN_FILE) && page.contains(RECORD_FILE) && page.contains("source: a note"));
    let back = read_points_csv(&points_csv(&pts)).unwrap();
    assert_eq!(back, pts);
    assert!(read_points_csv("bad\n").is_err());
    let _ = cuts;
}

#[test]
fn the_calibration_sentence_names_the_strengths_where_the_intervals_do_not_overlap() {
    let row = |s: f64, v1: usize| PowerRow { strength: s, a: s, sims: 200, v1, v2: 0, v3: [0; 3], v3_all: 0, all: 0, missing: [false; CONDITIONS], missing_sims: [0; CONDITIONS], crit_q: vec![], real_v1: s, real_v1_sd: 0.0, real_v2: 0.0, rivals: [0.0; 3], persist: 0.0 };
    let var = |rows: Vec<PowerRow>| VariantResult { name: "b".into(), rho_p: 0.7, size_rate: Some(0.05), size_ok: true, stop: false, not_computable: false, rows, fine: vec![], s80_v1: None, s80_all: None, fine80_v1: None, bracket: None, size_interval: None, warnings: vec![] };
    let cell = |rows| CellResult { label: "340 names x 7 cuts".into(), points: 0, cuts: 7, with_3y: 6, variants: vec![var(vec![]), var(rows)], seconds: 0.0 };
    let same = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 104), row(0.10, 188)]));
    assert!(same.contains("inside"), "{same}");
    let diff = calibration_sentence(&cell(vec![row(0.05, 100), row(0.10, 190)]), &cell(vec![row(0.05, 150), row(0.10, 188)]));
    assert!(diff.contains("OUTSIDE") && diff.contains("0.05") && !diff.contains("0.10"), "{diff}");
}

// ---- the calibration by matching (plan, amendment 6) ----

fn mean_stat_over(input: Input, spec: &SynthSpec, seeds: std::ops::RangeInclusive<u64>) -> f64 {
    let v: Vec<f64> = seeds.map(|k| {
        let (pts, cuts) = synth_panel(spec, k);
        stat_of(input, &pts, &cuts).value
    }).collect();
    v.iter().sum::<f64>() / v.len() as f64
}

#[test]
fn t10_each_statistic_moves_in_the_right_direction_with_its_input() {
    let base = SynthSpec { with_3y: 5, ..SynthSpec::test_default(200, 6) };
    let at = |f: &dyn Fn(&mut SynthSpec), i: Input| {
        let mut s = base.clone();
        f(&mut s);
        mean_stat_over(i, &s, 1..=4)
    };
    let (lo, hi) = (at(&|s| s.presence = 0.6, Input::Presence), at(&|s| s.presence = 0.95, Input::Presence));
    assert!((lo - 0.6).abs() < 0.03 && (hi - 0.95).abs() < 0.03 && hi > lo + 0.25, "presence {lo} {hi}");
    let (lo, hi) = (at(&|s| s.rank_persist = 0.1, Input::RankPersist), at(&|s| s.rank_persist = 0.7, Input::RankPersist));
    assert!(hi > lo + 0.2, "rank {lo} {hi}");
    let (lo, hi) = (at(&|s| s.factor_share = 0.0, Input::FactorShare), at(&|s| s.factor_share = 0.8, Input::FactorShare));
    assert!(hi > lo + 0.02, "factor {lo} {hi}");
    for k in 0..3 {
        let (lo, hi) = (at(&|s| s.rival_rho[k] = 0.0, Input::Rival(k)), at(&|s| s.rival_rho[k] = 0.1, Input::Rival(k)));
        assert!(lo.abs() < 0.02 && (hi - 0.1).abs() < 0.02, "rival {k}: {lo} {hi}");
    }
    // the other rivals do not move with this rival
    let mut s = base.clone();
    s.rival_rho[1] = 0.15;
    assert!(mean_stat_over(Input::Rival(0), &s, 1..=4).abs() < 0.04);
}

#[test]
fn the_four_statistics_have_fixed_answers_on_a_small_table() {
    // 2 cuts; companies 0..8 in cut 0 and 0..5 in cut 1 (5 of 8 stay); the day of each point is in 2020-01 or 2020-02
    let d1 = mapcheck::dates::parse("2020-01-15").unwrap();
    let d2 = mapcheck::dates::parse("2020-02-15").unwrap();
    let mk = |cut: i32, company: usize, day: i64, r3: f64| Pt { cut, company, day, ratio: 1.0, fcf_yield: Some(company as f64), earnings_yield: Some(-(company as f64)), book_to_price: Some(1.0), r1: None, r3: Some(r3) };
    let mut pts = Vec::new();
    for c in 0..8 {
        pts.push(mk(2017, c, if c < 4 { d1 } else { d2 }, c as f64));
    }
    for c in 0..5 {
        pts.push(mk(2018, c, d1, c as f64 * 2.0));
    }
    let cuts = [2017, 2018];
    assert!((stat_presence(&pts, &cuts).value - 5.0 / 8.0).abs() < 1e-12);
    assert!((stat_rank(&pts, &cuts).value - 1.0).abs() < 1e-12);
    // cut 2017: values 0..7, groups {0,1,2,3} mean 1.5 and {4..7} mean 5.5, overall 3.5: between = 4*4+4*4 = 32, total = 42
    // cut 2018 has one group: share 0 (5 points: fewer than 10: left out)
    assert!(stat_factor(&pts[..8], &[2017]).n == 0, "fewer than 10 points are left out");
    let big: Vec<Pt> = (0..20).map(|i| mk(2017, i, if i < 10 { d1 } else { d2 }, if i < 10 { 0.0 } else { 1.0 })).collect();
    assert!((stat_factor(&big, &[2017]).value - 1.0).abs() < 1e-12);
    let mixed: Vec<Pt> = (0..20).map(|i| mk(2017, i, if i < 10 { d1 } else { d2 }, (i % 10) as f64)).collect();
    assert!(stat_factor(&mixed, &[2017]).value.abs() < 1e-12);
    // rivals (20 points are the least that `cut_vecs` takes): fcf_yield = company number: rho 1 with r3; earnings yield: -1; book to price is constant: none
    let rv: Vec<Pt> = (0..20).map(|c| mk(2017, c, d1, c as f64)).collect();
    assert!((stat_rival(&rv, &[2017], 0).value - 1.0).abs() < 1e-12);
    assert!((stat_rival(&rv, &[2017], 1).value + 1.0).abs() < 1e-12);
    assert!(stat_rival(&rv, &[2017], 2).value.is_nan() && stat_rival(&rv, &[2017], 2).n == 0);
}

#[test]
fn the_filing_month_function_works_for_real_and_synthetic_points() {
    assert_eq!(month_key(mapcheck::dates::parse("2021-03-31").unwrap()), "2021-03");
    let (pts, _) = synth_core(&SynthSpec::test_default(60, 3), 1);
    let months: std::collections::BTreeSet<String> = pts.iter().filter(|p| p.cut == 2018).map(|p| month_key(p.day)).collect();
    assert_eq!(months.len(), 12);
    assert!(months.iter().all(|m| m.starts_with("2018-")));
}

#[test]
fn bisect_finds_a_root_and_stops_at_the_closest_end_without_a_bracket() {
    let f = |x: f64| 2.0 * x;
    assert!((bisect(&f, 0.0, 1.0, 0.7, 0.005) - 0.35).abs() < 0.0005);
    let g = |x: f64| -x; // decreasing
    assert!((bisect(&g, 0.0, 1.0, -0.3, 0.005) - 0.3).abs() < 0.0005);
    assert_eq!(bisect(&f, 0.5, 1.0, 5.0, 0.005), 1.0);
    assert_eq!(bisect(&f, 0.5, 1.0, -5.0, 0.005), 0.5);
}

fn truth() -> SynthSpec {
    SynthSpec { factor_share: 0.3, rank_persist: 0.4, presence: 0.9, rival_rho: [0.02, 0.04, 0.06], rho_p: 0.7, with_3y: 5, ..SynthSpec::test_default(600, 6) }
}

fn small_match() -> MatchCfg {
    MatchCfg { names: 600, cuts: 6, with_3y: 5, panels: 5 }
}

/// The matching of a synthetic "real" panel with known inputs (the same size as the search panels, seed 500, not among the seeds 1 to 5 of the search; one panel, so its statistics carry the sampling noise of one panel).
/// Made once for the two tests that read it (the matching is a fixed calculation: no clock and no free seed).
fn recovered() -> (Calibration, RealStats) {
    static RECOVERED: std::sync::OnceLock<(Calibration, RealStats)> = std::sync::OnceLock::new();
    RECOVERED
        .get_or_init(|| {
            let (pts, cuts) = synth_panel(&truth(), 500);
            let real = real_stats(&pts, &cuts);
            let base = SynthSpec { rho_p: 0.7, ..SynthSpec::test_default(0, 0) };
            (match_inputs(&real, &base, &small_match()), real)
        })
        .clone()
}

#[test]
fn t11_the_matching_recovers_the_known_inputs_and_searches_in_the_fixed_order_with_one_second_pass() {
    let (c, _) = recovered();
    let t = truth();
    let get = |i: Input| c.items.iter().find(|m| m.input == i).unwrap().clone();
    eprintln!("recovered: presence {:.3} rank {:.3} factor {:.3} rivals {:?}", c.spec.presence, c.spec.rank_persist, c.spec.factor_share, c.spec.rival_rho);
    for m in &c.items {
        eprintln!("{}: real {:.4} synth {:.4} input {:.4} residual {:+.4} matched {}", m.input.name(), m.real.value, m.synth, m.value, m.residual, m.matched);
    }
    // the tolerances (see docs/models/walkforward-power.md): presence and rivals are tight, rank persistence within 0.10, the date factor within 0.15, rivals within 0.08 (sampling noise of one panel)
    assert!((c.spec.presence - t.presence).abs() <= 0.03, "presence {}", c.spec.presence);
    assert!((c.spec.rank_persist - t.rank_persist).abs() <= TOL_RANK, "rank {}", c.spec.rank_persist);
    assert!((c.spec.factor_share - t.factor_share).abs() <= TOL_FACTOR, "factor {}", c.spec.factor_share);
    for k in 0..3 {
        assert!((c.spec.rival_rho[k] - t.rival_rho[k]).abs() <= TOL_RIVAL, "rival {k}: {}", c.spec.rival_rho[k]);
    }
    // matched ones have a residual within MATCH_TOL; the residual is at the final inputs
    for m in &c.items {
        assert_eq!(m.matched, m.residual.abs() <= MATCH_TOL);
    }
    assert!(get(Input::Presence).matched);
    // the order: presence, factor, rank, rivals 0..2, then the same again
    let one = SEARCH_ORDER.to_vec();
    assert_eq!(c.order, [one.clone(), one].concat());
    assert_eq!(c.order.len(), 12);
    // the defaults that the inputs replace
    assert_eq!(get(Input::Presence).default, 0.85);
    assert_eq!(get(Input::FactorShare).default, 0.2);
}

const TOL_RIVAL: f64 = 0.08;
const TOL_RANK: f64 = 0.10;
const TOL_FACTOR: f64 = 0.15;

#[test]
fn a_statistic_outside_what_the_range_can_produce_reads_not_matched_with_the_closest_value_inside_the_range() {
    let base = SynthSpec { with_3y: 5, ..SynthSpec::test_default(0, 0) };
    let nan = Stat { value: f64::NAN, n: 0 };
    // presence 0.3 is below the range 0.5 to 1; the date factor 0.95 is above what share 0.9 can give; the rest cannot be computed
    let real = RealStats { stats: [Stat { value: 0.3, n: 5 }, Stat { value: 0.95, n: 5 }, nan, nan, nan, nan], cuts: vec![2017, 2018] };
    let c = match_inputs(&real, &base, &small_match());
    let (p, f) = (&c.items[0], &c.items[1]);
    assert!(!p.matched && !f.matched);
    assert_eq!(p.value, 0.5, "the input stays at the closest end of its range");
    assert!(p.synth > 0.45 && p.synth < 0.55, "closest synthetic value {}", p.synth);
    assert!(f.value >= 0.0 && f.value <= 0.9 && f.synth < 0.95);
    // a statistic that cannot be computed leaves the default
    assert_eq!(c.items[3].value, 0.02);
    assert!(!c.items[3].matched);
    let page = render_calibration(&c, &[2017, 2018]);
    assert!(page.contains("not matched: closest synthetic value"), "{page}");
    assert!(page.contains("the real statistic cannot be computed"));
}

#[test]
fn the_page_prints_for_each_input_the_definition_the_values_the_final_residual_the_source_and_the_default() {
    let (c, _) = recovered();
    let page = render_calibration(&c, &[2017, 2022]);
    for m in &c.items {
        assert!(page.contains(&m.input.name()) && page.contains(m.input.definition()));
        assert!(page.contains(&format!("{:+.4}", m.residual)), "residual of {} not printed", m.input.name());
        assert!(page.contains(&format!("{:.4}", m.real.value)) && page.contains(&format!("{:.4}", m.synth)) && page.contains(&format!("{:.4}", m.value)));
        assert!(page.contains(&format!("{:.3}", m.default)));
    }
    assert!(page.contains("cuts 2017 to 2022") && page.contains("Default replaced") && page.contains("Source cuts"));
    // the weakness of the date factor is printed beside the calibration (short check of Quality and Risk, 2026-12-02)
    assert!(page.contains("so this statistic is small even for a large factor; t11 recovers 0.232 for a true 0.3"));
    let factor_matched = c.items.iter().find(|m| matches!(m.input, Input::FactorShare)).is_some_and(|m| m.matched);
    assert_eq!(page.contains("The date factor is NOT identified"), !factor_matched);
    assert!(page.contains("seeds 1 to 5") && page.contains("at most 0.005"));
    // and the page of a run carries it
    let inp = Inputs { args: "x".into(), spec: c.spec.clone(), rho_p_source: "t".into(), source_note: None, sims: 1, runs: 1, real: None, real_note: None, calibration: Some((c, vec![2017, 2022])), seconds: 0.0, strengths: STRENGTHS.to_vec() };
    assert!(render(&inp, None, &[]).contains("Calibration of the synthetic panel by matching"));
}

#[test]
fn t12_the_four_real_statistics_and_the_matched_inputs_do_not_read_the_real_ratio() {
    let (pts, cuts) = synth_panel(&truth(), 500);
    let with_ratio: Vec<Pt> = pts.iter().enumerate().map(|(i, p)| Pt { ratio: (i as f64 * 0.31).sin() * 5.0 + p.cut as f64, ..p.clone() }).collect();
    let with_nan: Vec<Pt> = pts.iter().map(|p| Pt { ratio: f64::NAN, ..p.clone() }).collect();
    let (a, b) = (real_stats(&with_ratio, &cuts), real_stats(&with_nan, &cuts));
    for (x, y) in a.stats.iter().zip(&b.stats) {
        assert_eq!(x.value.to_bits(), y.value.to_bits());
        assert_eq!(x.n, y.n);
    }
    assert!(a.stats.iter().all(|s| s.value.is_finite()));
    let base = SynthSpec::test_default(0, 0);
    let mc = MatchCfg { names: 100, cuts: 6, with_3y: 5, panels: 2 };
    let (ca, cb) = (match_inputs(&a, &base, &mc), match_inputs(&b, &base, &mc));
    assert_eq!(format!("{:?}", ca), format!("{:?}", cb));
    // the persistence statistic does read the ratio (the only place)
    assert_ne!(format!("{:?}", measure_rho_p(&with_ratio, &cuts)), format!("{:?}", measure_rho_p(&with_nan, &cuts)));
}

#[test]
fn t13_an_explicit_input_option_together_with_real_cuts_is_refused() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    for o in MATCHED_OPTIONS {
        let args = s(&["--real-cuts", "2017..2023", o, "0.1", "--cache", "/nonexistent"]);
        let e = command_inner(Path::new("/nonexistent"), &args).unwrap_err().to_string();
        assert!(e.contains(o) && e.contains("refused"), "{o}: {e}");
    }
    // without --real-cuts the options are accepted
    assert!(refuse_explicit_inputs(&s(&["--panel-synth", "--presence", "0.9", "--factor-share", "0.1"])).is_ok());
    // an option that is not matched is not refused (the refusal comes before the store is read, so a missing store is another error)
    let e = command_inner(Path::new("/nonexistent"), &s(&["--real-cuts", "2017..2023", "--sims", "5", "--cache", "/nonexistent"])).unwrap_err().to_string();
    assert!(!e.contains("refused"), "{e}");
}

/// t14: the standard deviation table, with fixed answers. Cut 2017: 1-year [0.1, 0.2, 0.3] gives 0.1; 3-year [0, 0.4] gives
/// 0.2828. Cut 2018: one 1-year value (no SD) and no 3-year value. The mean uses the cuts with a value only.
#[test]
fn t14_return_sd_table_fixed_answers() {
    let p = |cut: i32, company: usize, r1: Option<f64>, r3: Option<f64>| Pt { cut, company, day: 0, ratio: f64::NAN, fcf_yield: None, earnings_yield: None, book_to_price: None, r1, r3 };
    let pts = vec![p(2017, 0, Some(0.1), Some(0.0)), p(2017, 1, Some(0.2), Some(0.4)), p(2017, 2, Some(0.3), None), p(2018, 0, Some(0.5), None)];
    let t = return_sd_table(&pts, &[2017, 2018]);
    assert!(t.contains("| 2017 | 3 | 0.1000 | 0.3000 | 2 | 0.2828 | 0.4000 |"), "{t}");
    assert!(t.contains("| 2018 | 1 | - | 0.5000 | 0 | - | - |"), "{t}");
    assert!(t.contains("| mean over the cuts with a value | | 0.1000 (1 cuts) | | | 0.2828 (1 cuts) | |"), "{t}");
}

/// The guard of the blind table: a blind real cut is refused before any store read.
#[test]
fn t15_blind_real_cuts_are_refused() {
    let e = command_inner(Path::new("/nonexistent"), &["--real-cuts", "2012..2018", "--cache", "/nonexistent", "--return-sd"].iter().map(|x| x.to_string()).collect::<Vec<_>>()).unwrap_err().to_string();
    assert!(e.contains("blind table") && e.contains("2012") && e.contains("2013") && e.contains("2014") && !e.contains("2015"), "{e}");
}

/// --strengths: refused with --real-cuts (before any store read); a bad value is refused.
#[test]
fn t16_strengths_option() {
    let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let e = command_inner(Path::new("/nonexistent"), &a(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--strengths", "0.05,0.06"])).unwrap_err().to_string();
    assert!(e.contains("--strengths is refused with --real-cuts"), "{e}");
    let e = command_inner(Path::new("/nonexistent"), &a(&["--panel-synth", "--strengths", "0.05,x"])).unwrap_err().to_string();
    assert!(e.contains("bad --strengths"), "{e}");
    let e = command_inner(Path::new("/nonexistent"), &a(&["--panel-synth", "--strengths", "1.5"])).unwrap_err().to_string();
    assert!(e.contains("must be in [0, 1)"), "{e}");
}

/// The 90% line: interpolation at 0.9 on the same rows as the 80% line.
#[test]
fn t17_ninety_percent_strength() {
    let rows = [(0.0, 0.05), (0.05, 0.6), (0.075, 0.85), (0.09, 0.95)];
    assert!((strength_at(&rows, 0.9).unwrap() - 0.0825).abs() < 1e-12);
    assert!((strength_at(&rows, 0.8).unwrap() - 0.07).abs() < 1e-12);
}

/// The grouped statistic removes a common month mean, and the match finds an input whose synthetic value is within the tolerance.
#[test]
fn t18_rank_persist_grouped_and_matched() {
    // two cuts, 40 companies in one month: returns of cut 2 = returns of cut 1 + a constant: Spearman 1 after the group mean
    let mut pts = Vec::new();
    for c in 0..40usize {
        pts.push(Pt { cut: 2017, company: c, day: 17_350, ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: None, r3: Some(c as f64) });
        pts.push(Pt { cut: 2018, company: c, day: 17_715, ratio: 0.0, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: None, r3: Some(c as f64 + 100.0) });
    }
    assert!((stat_rank_grouped(&pts, &[2017, 2018]).value - 1.0).abs() < 1e-12);
    // the match on a small synthetic cell lands within the tolerance of a reachable target
    let spec = SynthSpec { window_years: 1.0, gap_years: 1.0, ..SynthSpec::test_default(0, 0) };
    let mc = MatchCfg { names: 300, cuts: 4, with_3y: 4, panels: 4 };
    let (input, synth) = match_rank_persist(0.15, &spec, &mc);
    assert!((0.0..=0.95).contains(&input));
    assert!((synth - 0.15).abs() <= MATCH_TOL, "{input} {synth}");
}

// ----- K panels and the search of N (amendment 2) -----

fn sargs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn tiny_cfg(strengths: Vec<f64>, sims: usize, runs: usize) -> Cfg {
    Cfg { strengths, sims, runs, cal_sims: 20, rho_p: 0.7, seed: 0 }
}

/// The new options absent: the page of the command is byte-identical to the page of the code before `--panel-seeds` (a recorded output, 40 x 4
/// fixture, 20 simulations, 50 placebo runs; the run time of the page is normalised, the output path is replaced by OUT).
#[test]
fn panel_options_absent_the_page_is_byte_identical_to_the_recorded_output() {
    let out = std::env::temp_dir().join(format!("wf_power_golden_{}.txt", std::process::id()));
    let o = out.to_string_lossy().to_string();
    let a = sargs(&["--panel-synth", "--names", "40", "--cuts", "4", "--sims", "20", "--placebo-runs", "50", "--cal-sims", "20", "--strengths", "0.05,0.10", "--out", &o]);
    command_inner(Path::new("/nonexistent"), &a).unwrap();
    let page = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let norm = |s: &str| {
        let s = s.replace(&o, "OUT");
        let mut r = String::new();
        for line in s.lines() {
            let mut l = line.to_string();
            for pat in ["run time ", "run time: "] {
                if let Some(i) = l.find(pat) {
                    let rest = &l[i + pat.len()..];
                    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
                    if digits > 0 {
                        l = format!("{}{pat}N{}", &l[..i], &rest[digits..]);
                    }
                }
            }
            r.push_str(&l);
            r.push('\n');
        }
        r
    };
    let golden = include_str!("../../tests/fixtures/wf_power/tiny_single_panel_before_panel_seeds.txt");
    assert_eq!(norm(&page), golden);
}

#[test]
fn spread_of_a_fixed_three_panel_vector_has_fixed_answers() {
    let s = spread(&[0.80, 0.90, 1.00]).unwrap();
    assert_eq!(s.k, 3);
    assert!((s.mean - 0.9).abs() < 1e-12);
    assert!((s.min - 0.8).abs() < 1e-12 && (s.max - 1.0).abs() < 1e-12);
    // sd (n - 1) = sqrt((0.01 + 0 + 0.01) / 2) = 0.1; se = 0.1 / sqrt 3
    assert!((s.sd - 0.1).abs() < 1e-12, "{}", s.sd);
    assert!((s.se - 0.1 / 3f64.sqrt()).abs() < 1e-12 && (s.se - 0.057735027).abs() < 1e-8);
    assert!(spread(&[]).is_none());
    assert!(spread(&[0.5]).unwrap().sd.is_nan());
    assert!(spread_all(&[Some(0.5), None]).is_none());
}

#[test]
fn s90_of_the_mean_curve_has_a_fixed_answer() {
    let strengths = [0.05, 0.075, 0.10];
    let panels = [[0.60, 0.80, 0.95], [0.70, 0.90, 1.00], [0.50, 0.70, 0.90]];
    let curve: Vec<(f64, f64)> = strengths.iter().enumerate().map(|(i, s)| (*s, spread(&panels.iter().map(|p| p[i]).collect::<Vec<_>>()).unwrap().mean)).collect();
    // the mean curve is 0.60, 0.80, 0.95; the 90% crossing is 0.075 + (0.9 - 0.8) / (0.95 - 0.8) x 0.025
    let s = strength_at(&curve, 0.9).unwrap();
    assert!((s - (0.075 + 0.1 / 0.15 * 0.025)).abs() < 1e-9 && (s - 0.0916667).abs() < 1e-6, "{s}");
}

#[test]
fn panel_seed_parsing_and_the_seed_derivation() {
    assert_eq!(parse_panel_seeds("1..10").unwrap(), (1..=10).collect::<Vec<u64>>());
    assert_eq!(parse_panel_seeds("3..3").unwrap(), vec![3]);
    for bad in ["0..3", "5..2", "1..21", "a..b", "7"] {
        assert!(parse_panel_seeds(bad).is_err(), "{bad}");
    }
    assert_eq!(panel_cfg_seed(0, 1), 0);
    assert_eq!(panel_cfg_seed(5, 3), 5 + 2 * PANEL_SEED_STRIDE);
}

#[test]
fn two_panel_seeds_give_different_critical_values_and_the_same_seed_twice_is_identical() {
    let sp = SynthSpec::test_default(40, 4);
    let cfg = tiny_cfg(vec![0.0, 0.10], 10, 50);
    let p = run_panels(&sp, &cfg, &[1, 2]);
    let crit = |c: &CellResult| c.variants[1].rows[0].crit_q.clone();
    assert_ne!(format!("{:?}", crit(&p[0].1)), format!("{:?}", crit(&p[1].1)));
    // each of the three V1 forms has its own value in the two panels
    for i in 0..3 {
        assert!((crit(&p[0].1)[i].2 - crit(&p[1].1)[i].2).abs() > 0.0, "form {i}");
    }
    let again = run_panels(&sp, &cfg, &[1, 2]);
    for (x, y) in p.iter().zip(&again) {
        assert_eq!(x.0, y.0);
        for (vx, vy) in x.1.variants.iter().zip(&y.1.variants) {
            assert_eq!(format!("{:?}", vx.rows), format!("{:?}", vy.rows));
        }
    }
    // panel 1 with --seed 0 is the single-panel run of before
    let (pts, cuts) = synth_panel(&sp, 1);
    let single = run_cell("x", &pts, &cuts, &cfg, false);
    assert_eq!(format!("{:?}", single.variants[1].rows), format!("{:?}", p[0].1.variants[1].rows));
}

#[test]
fn the_mean_page_has_the_labels_the_stated_inputs_and_the_critical_values() {
    let sp = SynthSpec::test_default(40, 4);
    let strengths = vec![0.0, 0.072, 0.075, 0.15];
    let cfg = tiny_cfg(strengths.clone(), 10, 50);
    let panels = run_panels(&sp, &cfg, &[1, 2]);
    let inp = PanelInputs { args: "fa dcf walkforward-power test".into(), spec: sp, seeds: vec![1, 2], sims: 10, runs: 50, base_seed: 0, strengths, seconds: 0.0 };
    let page = render_panels(&inp, &panels);
    assert!(page.contains("## Variant b: the noise of a company persists"), "{page}");
    assert!(page.contains("### V1 power of each panel and the mean (the read (amendment 2))"));
    assert!(page.contains("### V1+V2+V3 power of each panel and the mean (printed, not read)"));
    assert!(page.contains("### V1 power of each panel and the mean (a bound, not read)"));
    assert!(page.contains("### V1+V2+V3 power of each panel and the mean (a bound, not read)"));
    assert!(page.contains("s90 of the MEAN curve, V1+V2+V3 (printed, not read)"));
    assert!(!page.contains("V1+V2+V3 power of each panel and the mean (the read (amendment 2))"));
    assert!(!page.contains("s90 of the MEAN curve, V1+V2+V3 (the read (amendment 2))"));
    assert!(!page.contains("V1+V2+V3 at 0.072"));
    assert!(page.contains("V1 at 0.072 (the floor; the read (amendment 2))"));
    assert!(page.contains("V1 at 0.075 (the decision; the read (amendment 2))"));
    assert!(page.contains("s90 of the MEAN curve, V1 (the read (amendment 2))"));
    assert!(page.contains("s90 of the MEAN curve, V1 (a bound, not read)"));
    // the floor and decision lines exist for variant b only
    assert!(!page.contains("(the floor; a bound, not read)"));
    assert!(page.contains("Panel seeds: [1, 2]"));
    assert!(page.contains("50 in-cut and 50 persistent"));
    assert!(page.contains("Simulations for each strength and panel: 10."));
    assert!(page.contains("| 1 | ") && page.contains("| 2 | "));
    assert!(page.contains("V1 Newey-West t | V1 cluster t"));
}

#[test]
fn placebo_runs_n_sets_both_the_in_cut_and_the_persistent_count() {
    let (pts, cuts) = panel(40, 4);
    let prep = Prep::new(&pts, &cuts);
    assert_eq!(incut_rows(&prep, 0.0, 50, 0).len(), 50);
    assert_eq!(pooled_persistent(&prep, 0.0, 0.0, 50, 0).len(), 50);
    assert_eq!(pooled_incut(&prep, 0.0, 0.0, 50, 0).len(), 50);
}

#[test]
fn bootstrap_se_has_fixed_answers_with_seed_7() {
    // a constant sample has no spread
    assert_eq!(bootstrap_se(&[2.0; 30], 95.0, 100, BOOT_SEED), 0.0);
    assert!(bootstrap_se(&[1.0], 95.0, 100, BOOT_SEED).is_nan());
    // 1, 2, ..., 40: the recorded output of this code with seed 7 and 1,000 resamples (the same value on every run and thread count)
    let x: Vec<f64> = (1..=40).map(f64::from).collect();
    let se = bootstrap_se(&x, 95.0, BOOT_RESAMPLES, BOOT_SEED);
    assert!((se - SE_FIXED_ANSWER).abs() < 1e-9, "{se:.12}");
    // a loose range that does not depend on the pin: the 95th percentile of 1..40 (38.05) has a spread of the order of the gap of the
    // top order statistics (a few units), so its bootstrap standard error is between 1.0 and 2.5
    assert!((1.0..=2.5).contains(&se), "{se}");
    assert_eq!(se, bootstrap_se(&x, 95.0, BOOT_RESAMPLES, BOOT_SEED));
    assert_ne!(se, bootstrap_se(&x, 95.0, BOOT_RESAMPLES, 8));
}
const SE_FIXED_ANSWER: f64 = 1.698078286584;

fn prow(seed: u64, mean: f64) -> PlaceboRow {
    PlaceboRow { seed, mean, nw3: Some(mean), nw0: None, plain: None, cluster: Some(mean), v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(f64::NAN, None); 3] }
}

#[test]
fn the_prefix_rule_takes_the_first_n_runs() {
    let rows: Vec<PlaceboRow> = (1..=10u64).map(|s| prow(s, s as f64)).collect();
    assert_eq!(prefix_column(&rows, 4, |r| Some(r.mean)), vec![1.0, 2.0, 3.0, 4.0]);
    // the first N runs, then the finite values: a NaN in the prefix is dropped, a later value does not enter
    let mut with_nan = rows.clone();
    with_nan[1].mean = f64::NAN;
    assert_eq!(prefix_column(&with_nan, 3, |r| Some(r.mean)), vec![1.0, 3.0]);
    // the percentile of the table is that of the first N runs (linear interpolation: 1 + 0.95 x 3 = 3.85)
    let r = n_row(4, &rows, &rows, 50);
    assert_eq!(r.cells.len(), 6);
    assert!((r.cells[0].q - 3.85).abs() < 1e-12 && (r.cells[1].q - 3.85).abs() < 1e-12, "{:?}", r.cells[0]);
    let r10 = n_row(10, &rows, &rows, 50);
    assert!((r10.cells[0].q - 9.55).abs() < 1e-12);
}

/// The fixed values of the amendment 2 rule (item J2): the grid of N and the limit of the standard error.
#[test]
fn the_grid_and_the_se_limit_are_the_fixed_values_of_amendment_2() {
    assert_eq!(N_GRID, [500, 1_000, 2_000, 3_000, 5_000]);
    assert_eq!(SE_LIMIT, 0.02);
}

/// The N of the run does not depend on the order of the panels (item J3).
#[test]
fn the_n_search_gives_the_same_n_for_the_panels_in_either_order() {
    let ok = [0.01; 6];
    let one_over = |v: f64| [0.01, 0.01, v, 0.01, 0.01, 0.01];
    let t1: Vec<NRow> = N_GRID.iter().map(|n| fixture_row(*n, ok)).collect();
    // panel 2 needs 2,000
    let t2: Vec<NRow> = N_GRID.iter().map(|n| fixture_row(*n, if *n < 2_000 { one_over(0.03) } else { ok })).collect();
    let sp = SynthSpec::test_default(40, 4);
    let a = render_n_search("cmd", &sp, &[1, 2], 0, &N_GRID, &[(1, t1.clone()), (2, t2.clone())], 0.0);
    let b = render_n_search("cmd", &sp, &[2, 1], 0, &N_GRID, &[(2, t2), (1, t1)], 0.0);
    for page in [&a, &b] {
        assert!(page.contains("N = 2,000 (the largest N over the 2 panels)."), "{page}");
    }
    assert_eq!(n_result(&[Some(500), Some(2_000)], 5_000), n_result(&[Some(2_000), Some(500)], 5_000));
}

/// The seed stride is 10,000: a count at the stride or above is refused with --panel-seeds (item I4), below it is not.
#[test]
fn panel_seeds_refuse_sims_cal_sims_and_placebo_runs_at_the_seed_stride() {
    for key in ["--sims", "--cal-sims", "--placebo-runs"] {
        let base = ["--panel-synth", "--panel-seeds", "1..2", "--names", "40", "--cuts", "4", key];
        let refused = command_inner(Path::new("/nonexistent"), &sargs(&[&base[..], &["10000"]].concat())).unwrap_err().to_string();
        assert!(refused.contains("refused with --panel-seeds") && refused.contains(key), "{key}: {refused}");
        let above = command_inner(Path::new("/nonexistent"), &sargs(&[&base[..], &["25000"]].concat())).unwrap_err().to_string();
        assert!(above.contains("refused with --panel-seeds"), "{above}");
        // 9,999 passes this check (it may fail later, or run: a tiny cell would take too long, so only the message is checked through a bad option)
        let mut v = sargs(&[&base[..], &["9999"]].concat());
        v.extend(sargs(&["--rho-p", "x"]));
        let e = command_inner(Path::new("/nonexistent"), &v).unwrap_err().to_string();
        assert!(!e.contains("refused with --panel-seeds"), "{key}: {e}");
    }
}

fn fixture_row(n: usize, rel: [f64; 6]) -> NRow {
    NRow { n, cells: rel.iter().map(|r| NCell { form: "f".into(), kind: "in-cut", q: 2.0, se: 2.0 * r }).collect() }
}

#[test]
fn the_grid_choice_is_the_smallest_n_with_every_se_under_2_percent() {
    let ok = [0.01; 6];
    let one_over = |v: f64| [0.01, 0.01, v, 0.01, 0.01, 0.01];
    // the se crosses 2% between 1,000 and 2,000
    let rows = vec![fixture_row(500, one_over(0.03)), fixture_row(1_000, one_over(0.025)), fixture_row(2_000, one_over(0.019)), fixture_row(3_000, ok), fixture_row(5_000, ok)];
    assert_eq!(smallest_n(&rows, SE_LIMIT), Some(2_000));
    // one percentile still at 2.1% at 2,000: the next grid N is chosen
    let rows = vec![fixture_row(500, one_over(0.03)), fixture_row(1_000, one_over(0.025)), fixture_row(2_000, one_over(0.021)), fixture_row(3_000, ok), fixture_row(5_000, ok)];
    assert_eq!(smallest_n(&rows, SE_LIMIT), Some(3_000));
    // exactly 2% is not under 2%
    let rows = vec![fixture_row(500, one_over(0.02)), fixture_row(1_000, ok)];
    assert_eq!(smallest_n(&rows, SE_LIMIT), Some(1_000));
    // a percentile that is not finite never passes
    let mut nan = fixture_row(500, ok);
    nan.cells[0].q = f64::NAN;
    assert_eq!(smallest_n(&[nan], SE_LIMIT), None);
    // the largest N over the panels
    assert_eq!(n_result(&[Some(500), Some(2_000), Some(1_000)], 5_000), (2_000, false));
}

#[test]
fn the_over_5000_case_uses_5000_and_says_so() {
    let ok = [0.01; 6];
    let bad = [0.01, 0.05, 0.01, 0.01, 0.01, 0.01];
    let rows = vec![fixture_row(500, bad), fixture_row(1_000, bad), fixture_row(2_000, bad), fixture_row(3_000, bad), fixture_row(5_000, bad)];
    assert_eq!(smallest_n(&rows, SE_LIMIT), None);
    assert_eq!(n_result(&[Some(1_000), None], 5_000), (5_000, true));
    let good: Vec<NRow> = [500, 1_000, 2_000, 3_000, 5_000].iter().map(|n| fixture_row(*n, ok)).collect();
    let sp = SynthSpec::test_default(40, 4);
    let page = render_n_search("cmd", &sp, &[1, 2], 0, &N_GRID, &[(1, good), (2, rows)], 0.0);
    assert!(page.contains("N of panel 1: 500."), "{page}");
    assert!(page.contains("N of panel 2: over 5,000."));
    assert!(page.contains("N = 5,000 (the largest N over the 2 panels); at least one panel needs over 5,000"));
}

#[test]
fn the_first_n_persistent_rows_hold_n_over_draws_rows_of_each_draw() {
    let (pts, cuts) = panel(40, 4);
    let prep = Prep::new(&pts, &cuts);
    let runs = 100;
    let per = (runs / DRAWS) as u64;
    let rows = pooled_persistent_interleaved(&prep, ar_coef(0.7), 0.0, runs, 0);
    assert_eq!(rows.len(), runs);
    let draw_of = |r: &PlaceboRow| ((r.seed - 1) / per) as usize;
    for n in [10usize, 20, 50, 100] {
        let mut count = [0usize; DRAWS];
        for r in &rows[..n] {
            count[draw_of(r)] += 1;
        }
        assert_eq!(count, [n / DRAWS; DRAWS], "n {n}");
    }
    // run r is run r / DRAWS of draw r mod DRAWS, and the rows are those of `pooled` (same seeds, same values)
    let pooled_rows = pooled_persistent(&prep, ar_coef(0.7), 0.0, runs, 0);
    for (r, row) in rows.iter().enumerate() {
        assert_eq!(draw_of(row), r % DRAWS);
        let same = &pooled_rows[(r % DRAWS) * per as usize + r / DRAWS];
        assert_eq!(format!("{row:?}"), format!("{same:?}"));
    }
}

#[test]
fn the_n_search_of_a_panel_is_deterministic_and_uses_prefixes_of_one_list() {
    let (pts, cuts) = panel(40, 4);
    let prep = Prep::new(&pts, &cuts);
    let a = n_search_panel(&prep, ar_coef(0.7), 0, &[10, 20], 30);
    let b = n_search_panel(&prep, ar_coef(0.7), 0, &[10, 20], 30);
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].cells.len(), 6);
    // the row of N = 10 reads the first 10 runs of the list of 20
    let full = incut_rows(&prep, ar_coef(0.7), 20, 0);
    let q10 = percentile_of(&prefix_column(&full, 10, |r| Some(r.mean)), 95.0);
    assert_eq!(a[0].cells[0].q, q10);
    assert_eq!(a[0].cells[0].kind, "in-cut");
    assert_eq!(a[0].cells[1].kind, "persistent");
}

#[test]
fn the_new_options_are_refused_where_they_do_not_apply() {
    let e = |v: &[&str]| command_inner(Path::new("/nonexistent"), &sargs(v)).unwrap_err().to_string();
    assert!(e(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--panel-seeds", "1..2"]).contains("refused with --real-cuts"));
    assert!(e(&["--real-cuts", "2017..2023", "--cache", "/nonexistent", "--placebo-n-search", "--panel-seeds", "1..2"]).contains("refused with --real-cuts"));
    assert!(e(&["--panel-synth", "--placebo-n-search"]).contains("needs --panel-seeds"));
    assert!(e(&["--panel-synth", "--placebo-n-search", "--panel-seeds", "1..2", "--strengths", "0.1"]).contains("strength 0 only"));
    assert!(e(&["--panel-synth", "--panel-seeds", "1..2", "--names", "40,50"]).contains("one cell"));
    assert!(e(&["--panel-synth", "--panel-seeds", "0..2"]).contains("bad --panel-seeds"));
}
