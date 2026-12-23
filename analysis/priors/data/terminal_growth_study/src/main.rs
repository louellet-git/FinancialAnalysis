//! The study of the weight w (design `analysis/priors/terminal_growth_limit_design_2026-12-23.md`, sections 3 and 5).
//! `wstudy --store DIR --table FILE` runs step 1 and stops. `--step2` runs step 2.
mod data;
mod est;
mod study;
#[cfg(test)]
mod e2e;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let store = opt("--store").expect("--store DIR");
    let t = data::tables(&opt("--table").expect("--table FILE"));
    let mut run = study::step1(&store, &t, est::BOOT_REPS);
    if args.iter().any(|a| a == "--step2") {
        run = run.and_then(|a| study::step2(&store, &t, est::BOOT_REPS).map(|b| a + &b));
    }
    match run {
        Ok(text) => print!("{text}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
