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
   (`v1_pass`, `v2_pass`, `v3_beaten`). The critical values come from `evaluate` (500 in-cut and 500 persistent placebo
   runs), once for each variant, on the set at strength 0. They are reused for all strengths.
4. The reuse check recomputes the critical values with their own 500 + 500 runs on K simulations (default 10), at strength 0
   and at the 80% strength. It passes only if each reused persistent V1 value, each V3 swap value and each V3 critical value is
   inside the spread (minimum to maximum) of the new values. If not, each strength gets its own critical values.
5. The size check comes first: at strength 0 the V1 pass share must be in 1% to 9%. If not, the page says STOP and gives
   no power curve for that variant.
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
- The real points come from a points file (`--points-csv`). `fa dcf walkforward` does not write it yet.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/wf_power.rs` (reuses `rust/src/dcf/walkforward.rs`) |
| Command | `fa dcf walkforward-power --panel-synth --names 340,1500,2500 --cuts 3,7,11 --source-note TEXT --out PAGE` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked wf_power` |
