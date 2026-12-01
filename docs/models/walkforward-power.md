# Model: power of the walk-forward test

Updated: 2026-12-01 (design version 5; power plan 2026-12-01). Commit: set by the orchestrator at the merge.

## Purpose
`fa dcf walkforward-power` answers one question: what strength of signal can the walk-forward test see? It is a
description of the power of the test. It is not a trial, it has no pass rule, it is not a variant, and it does not
change the record. The plan is `analysis/priors/walk_forward_power_plan_2026-12-01.md`. The rules of the test are
those of `analysis/priors/walk_forward_design_2026-11-30.md`, version 5 (frozen). `fa dcf walkforward` does not change.

## Method (short)
1. The score (`ratio`, P50 / price) of each point is replaced by a synthetic signal. The signal has a known Spearman
   correlation (the strength) with the 3-year excess return inside each cut: a Gaussian copula on the ranks,
   `signal = a z + sqrt(1 - a^2) e`. `z` is the normal score of the rank of the return. `e` is Gaussian noise.
   `a` is set (`calibrate_a`) on separate calibration simulations until the mean realised Spearman is within 0.0002 of
   the strength. Points with no 3-year return use their 1-year return. The signal is continuous: it has no ties.
2. Two variants of the noise: (a) new noise in each cut; (b) the noise of a company is an AR(1) chain over its cuts, with a
   cut-to-cut Spearman correlation `rho_p`. `rho_p` is an input. On real points it is measured as the mean Spearman of
   `ratio` between adjacent cuts (`measure_rho_p`). This is the only place where the real P50 / price is read.
   Variant (b) decides.
3. For each simulation the frozen code gives the passes: `v1`, `v2`, `v3` and the conditions of `Evaluation`
   (`v1_pass`, `v2_pass`, `v3_beaten`). The critical values use the frozen rule (500 in-cut and 500 persistent placebo runs).
   The in-cut rows of V1 and V2 are a shuffle of the score inside each cut: their null does not depend on the score values
   when there are no ties. They run once for each variant (from the set at strength 0) and are reused. The in-cut rows of
   the V3 swap read the score against the returns, so their null depends on the strength: they are own for each strength.
   The persistent V1 values and the persistent V3 swap values are own for each strength as well. The own rows of a strength
   are pooled over 10 independent signal draws of that strength (`pooled_incut`, `pooled_persistent`, `stat_rows`); draw `d`
   uses the seeds `d * per + 1` to `(d + 1) * per`, so no two runs share a permutation or a swap coin
   (`placebo_rows_from`; `placebo_rows` is its case `first_seed` = 1). The page prints the in-cut 95th percentile, the
   persistent 95th percentile and the critical value for each strength and condition. The pooled critical values come from
   10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.
4. The size check comes first: at strength 0 the page prints the V1 pass share with its Wilson 95% interval. It says STOP
   (and gives no power curve for that variant) only if the interval lies wholly outside 1% to 9% (`size_stop`).
5. The page prints the run time of each cell and the total.
6. Each power has its simulation count and a Wilson 95% interval. The 80% strength is found by linear interpolation. In
   variant (b) of the cell 340 x 7, 4 more strengths are added, evenly spaced between the two grid strengths that bracket
   80% power of V1. They are used only for this number. If 80% is not reached, the page says so.
7. A condition that cannot be computed (no real value, or a critical value that is not finite) reads "not computable".
   No rule changes to make it compute.

## The synthetic panel
`synth_panel`: names, cuts, and cuts with 3-year returns are options. Each cut holds the excess return
`sqrt(s) F + sqrt(1 - s) e`. `F` is a common factor of the date: the sum of monthly Gaussian numbers over the window of the
return, so the windows of adjacent cuts overlap. `e` is the AR(1) chain of the company. A company stays in the next cut with
the probability `presence`. The calibration inputs (factor share, persistence of the return ranks, window, gap between cuts,
presence, persistence of the signal, correlation of the rivals) are options. The page prints each with its source
(`--source-note`) or says that the value is a default for a test. The critical values of a panel come from its own placebo runs.
The cell 340 names x 7 cuts is the calibration check: its V1 power at each grid strength (variant b) is compared with the V1
power on the real points; if the Wilson intervals do not overlap, the page says so first. The panel is not fitted again after that.

## Limits
- The power is for this signal model. It is not the power for a real signal.
- The panel inputs are conventions until a source is given.
- The real points come from the store: `real_points` calls the public functions of `fa dcf walkforward` (`load_company`, `tables_of`,
  `compute`, `points`). The page prints the store commit, the code commit and the counts of each cut. The real P50 / price is read only
  by `measure_rho_p` in `run_real`; after that, `ratio` is set to NaN. There is no points file input.
- `walkforward.rs` has three functions made `pub` (`git`, `price_file`, `stat_row`) and one new function, `placebo_rows_from` (`placebo_rows` calls it with the first seed 1, so its behaviour is the same).
- A condition that cannot be computed in every simulation reads "not computable". A condition that fails in some simulations is counted as no pass, and the page prints the count. A calibration of the weight `a` that does not converge in 12 steps prints a warning.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/wf_power.rs` (reuses `rust/src/dcf/walkforward.rs`) |
| Command | `fa dcf walkforward-power --real-cuts 2017..2023 --cache DIR --tickers-file F --panel-synth --names 340,1500,2500 --cuts 3,7,11 --source-note TEXT --out PAGE` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked wf_power`; the counts against the record page need the store: `FA_STORE=DIR cargo test --manifest-path rust/Cargo.toml --locked --release -- --ignored the_counts_of_the_cuts_equal_the_record_page` |
