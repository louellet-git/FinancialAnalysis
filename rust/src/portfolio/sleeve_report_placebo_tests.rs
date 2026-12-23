//! The tests of `sleeve_report.rs`.

use super::*;

#[test]
fn the_placebo_text_says_centred_or_names_the_drag() {
    let t = placebo_text(&[0.01, -0.01, 0.02, -0.02], 0.08);
    assert!(t.contains("the placebo is centred"), "{t}");
    assert!(t.contains("is above 4 of 4 seeds"), "{t}");
    let d = placebo_text(&[-0.03, -0.031, -0.029, -0.030], 0.08);
    assert!(d.contains("NOT centred: a drag of -3.00%"), "{d}");
    assert_eq!(placebo_text(&[], 0.08), "");
}

fn cand(t: &str, p50: f64, close: f64) -> Candidate {
    Candidate { ticker: t.into(), p50: Some(p50), base_revenue: 1e9, close: Some(close), dollar_volume: Some(20e6) }
}

#[test]
fn the_placebo_permutes_the_ratios_of_the_eligible_names_only_and_keeps_the_eligible_set() {
    let mut c: Vec<Candidate> = (0..30).map(|i| cand(&format!("T{i:02}"), 10.0 + i as f64, 10.0)).collect();
    // two names that are not eligible: a close below 5, and no dollar volume
    c.push(cand("LOW", 50.0, 4.0));
    c.push(Candidate { dollar_volume: None, ..cand("NOVOL", 60.0, 10.0) });
    let before: Vec<String> = c.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.ticker.clone()).collect();
    let mut ratios_before: Vec<f64> = c.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.p50.unwrap() / x.close.unwrap()).collect();
    let mut s = c.clone();
    shuffle_candidates(&mut s, 7, 20000);
    let after: Vec<String> = s.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.ticker.clone()).collect();
    assert_eq!(before, after, "the eligible set does not change");
    let mut ratios_after: Vec<f64> = s.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.p50.unwrap() / x.close.unwrap()).collect();
    assert_ne!(ratios_before, ratios_after, "the order changes");
    ratios_before.sort_by(f64::total_cmp);
    ratios_after.sort_by(f64::total_cmp);
    for (a, b) in ratios_before.iter().zip(&ratios_after) {
        assert!((a - b).abs() < 1e-12, "the same ratios, permuted");
    }
    // the names that are not eligible keep their values; the same seed and day give the same permutation
    assert_eq!(s.iter().find(|x| x.ticker == "LOW").unwrap().p50, Some(50.0));
    let mut s2 = c.clone();
    shuffle_candidates(&mut s2, 7, 20000);
    assert_eq!(s, s2);
    // another seed gives another permutation (the seed is used)
    let mut s8 = c.clone();
    shuffle_candidates(&mut s8, 8, 20000);
    assert_ne!(s.iter().map(|x| x.p50).collect::<Vec<_>>(), s8.iter().map(|x| x.p50).collect::<Vec<_>>(), "seeds 7 and 8 give different permutations");
}
