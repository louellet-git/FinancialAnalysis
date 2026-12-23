//! The tests of `walkforward.rs`.

use super::*;

#[test]
fn the_cut_table_of_the_repository_is_found_and_the_all_years_table_is_not() {
    // MIN-B of the V5 validation: a run on the cut-2016 table must not print "fitted on all years"
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tables = cut_table_hashes(&repo);
    let cut = sha256_hex(&std::fs::read(repo.join("trading/hypotheses/data/process_priors_cut2016.toml")).unwrap());
    let all = sha256_hex(&std::fs::read(repo.join("analysis/priors/process_priors_2026-11-19.toml")).unwrap());
    assert!(tables.contains(&(cut.clone(), 2016)), "the cut-2016 table is a cut table with the year 2016");
    assert!(!tables.iter().any(|(h, _)| *h == all), "the table of all years is not");
    // the window: fiscal year 2016 is filed in 2017, so a window from 2018 is out of the sample and one from 2017 is not
    assert!(!table_in_sample(&tables, &cut, "2018-01-01"));
    assert!(table_in_sample(&tables, &cut, "2017-06-01"));
    assert!(table_in_sample(&tables, &all, "2018-01-01"), "the table of all years is in sample");
    assert!(table_in_sample(&tables, &cut, ""), "no start: in sample");
    // both forms of the option
    assert_eq!(cut_year("command = \"fa dcf calibrate --cut 2016 --out x\""), Some(2016));
    assert_eq!(cut_year("command = \"fa dcf calibrate --cut=2024\""), Some(2024));
    assert_eq!(cut_year("command = \"fa dcf calibrate --out x\""), None);
}
