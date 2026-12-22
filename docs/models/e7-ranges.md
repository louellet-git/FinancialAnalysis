# Model: E7 range engine (1-month ranges of gold, uranium, GLD and URA)

Updated: 2026-12-14. Commit: cb0cfe81.

This document does not change the design. The design page, R1 and R2 are frozen. If the two disagree, the design is
correct (`analysis/macro/2026-12-06-e7-macro-model-design.md`, "Records"; R1 section 8; R2 section 3).

## Purpose
The engine makes a 1-month range for the log return of gold, uranium, GLD and URA. It tests whether the range is
calibrated (design page, section 2, Q2). It is a test of a range. It gives no forecast, no price target and no order
(`ranges.rs`, header). The user is the E7 work of the Head of Economics.

## Inputs
| Input | Source | Note |
|---|---|---|
| Gold | World Bank Pink Sheet, newest file in the cache (`commodity::newest`) | USD per troy ounce, monthly average. The source changes in 2025-06 (`GOLD_BREAK_MONTH`; page, Table 1) |
| Uranium | IMF PCPS `G001.PURAN.USD.M`, read at run time (`market::imf_pcps::read_logged`) | No copy. The run prints the read date and a SHA-256 of a canonical text of the parsed (month, value) pairs; a hash of the raw bytes is only a read stamp (R2, section 2; condition C-R2). Cache-only mode stops the read |
| GLD and URA closes | Store, `GLD/prices.json` and `URA/prices.json` in `data/raw` (R1, Table 1) | Daily, Nasdaq, split-adjusted. Both start 2016-11 |

## Method (short)
1. Centre of the range: zero. No drift (page, section 2; page record of 2026-12-14).
2. Scale: an exponentially weighted variance. Funds: daily returns, times the square root of 21. Gold and uranium:
   monthly returns (A-233). The variance starts at the first squared return (R2, C1).
3. Shape: the empirical quantiles of the return divided by the scale of the month before. The sample expands in
   time and holds earlier months only. Below 24 standardised returns the normal quantiles apply (R1, item 9; R2, C6).
4. Ranges: 80% (10% to 90%) and 50% (25% to 75%) (page, section 2).
5. Static benchmark: the quantiles of the raw returns of the calibration months, fixed over the test (R2, C8).
6. Coverage test: the share of test months inside each range. The band is the nominal value +/- 1.96 standard errors.
7. Score: the pinball loss, mean over 9 deciles, in log-return units (R2, C9).
8. Rule 4 of the page: "calibrated" needs both coverages in the band and a primary loss below the static loss. The
   paired block bootstrap gives the one-sided p, which must be below 0.10 (R1, section 5, item 3; R2, C4).
9. Bootstrap: circular blocks of 3, 10,000 draws, seed 20261206. The mean of d is centred to 0 for the null (R2, C4).
10. Gold has a second run to 2025-05, before the source change (`GOLD_CHECK`).

## Outputs
The command prints text (no file). For each series: the real count of calibration months beside the page count
(R2, C10), the first range month, the coverage on the calibration months, and the flat months for uranium.
A full run also prints N of the test, both coverages with band and power limit, the mean losses, mean d, p, and the
verdict "calibrated" or "not calibrated / not shown". `--calibration-only` prints no test month and no verdict.

## Assumptions
Each choice has one record in `docs/assumptions/`. The A-230 to A-232 values belong to the power arithmetic of the
page (signals A and B). The range code does not use them. The code constants are in `ranges.rs`.

| Record | Name | Value | One line |
|---|---|---|---|
| A-230 | s of the paired loss difference | 0.20, assumed | Power of signal A and its trigger (page, sections 4 and 8) |
| A-231 | Correlation of signal B | 0.8, assumed | Power of signal B (page, section 5) |
| A-232 | Sharpe ratio S of signal B | 0.5, assumed | Power of signal B (page, section 5) |
| A-233 | EWMA weights | 0.94 daily, 0.97 monthly, fixed | `LAMBDA_DAILY`, `LAMBDA_MONTHLY` (page, section 2) |

The ten code choices C1 to C10 are in R2, section 1. They have no separate record here. R2 fixes them.
Other values fixed by the page and R1 (no record in this step): the windows (`CASES`), `MIN_EMPIRICAL` 24,
`WARMUP_DAILY` 60, `MONTHLY_WARMUP` 12, `BLOCK` 3, `DRAWS` 10,000, `SEED`, `P_PASS` 0.10.

## Limits
- Gold and uranium are monthly averages. The range is for an average, and neighbour months link (page, Table 11).
- The gold source changes in 2025-06. The run gives the result as published and the result to 2025-05 (page, Table 11).
- Uranium spot is thin. The run counts the flat months (page, Table 3, Table 11). IMF values can change (page, Table 11).
- The coverage test is weak. It finds a miscoverage of about 8 to 17 points: gold 7.9 and 9.9, uranium 8.7 and 10.9,
  GLD 12.4 and 15.5, URA 13.4 and 16.7 (80% and 50%; page, Table 4). R1, section 2, states the GLD and URA values.
- The static benchmark of GLD comes from 34 calm months (2017 to 2019). A pass against it is easy (page record of
  2026-12-14, "Limit").
- The calibration windows of the funds are short: GLD 34 months, URA 46 months (R1, Table 2). Uranium has 239 months,
  not 252 (R2, C2).
- On the calibration months all four series cover a little less than the nominal value. Uranium is below its band
  (R2, section 2). This is a fact of the calibration and not a verdict.
- The history is seen. The heads know the path of gold (page, Table 11).
- Not in this step: the challenger, the driver test, signal A, the option range (`ranges.rs`, header).
- Signal B is a different command (`fa macro signal-b`). Its registered test failed on GLD and URA on 2026-12-22 (low power,
  `analysis/macro/2026-12-22-e7-signal-b-results.md`), so the engine gives no direction for them.
- The tests are 25 on the page. One false result in 25 at 10% is not rare (page, Table 11).

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/macro_test/ranges.rs` (module `macro_test`, dispatch in `rust/src/macro_test/mod.rs`) |
| Model or parameter file | None. The values are constants in `ranges.rs` (`CASES`, `LAMBDA_DAILY`, `LAMBDA_MONTHLY`, `SEED`, `BLOCK`, `DRAWS`) |
| Command | `fa macro ranges [--cache DIR] [--calibration-only]` |
| Safe mode before the run of record | `fa macro ranges --calibration-only` cuts each series at the calibration end (R2, "Proof of order"). Condition C-R1 adds the test that proves it for the monthly and the fund paths |
| Tests | `cargo test --manifest-path rust/Cargo.toml macro_test::ranges` (unit tests in `ranges.rs`: hand cases, window counts of R1, cut of the data after the calibration end, expanding shape) |
| Design and records | `analysis/macro/2026-12-06-e7-macro-model-design.md`, `analysis/macro/2026-12-06-e7-r1.md`, `analysis/macro/2026-12-14-e7-r2.md` |

## Review status
Gate of Quality and Risk (merlan1996) 2026-12-14, PASS-WITH-NOTES with conditions C-R1 to C-R3 before the run of
record; run of record not done. C-R1: a poison test and a causality test for the monthly and the fund paths. C-R2: the
uranium SHA-256 over the parsed (month, value) pairs. C-R3: an error, not NaN, for a zero or non-finite scale. The
verdict is in the pull request of the code (ticket `T-20261214-e7-range-engine`). For the earlier
gate of the design page (PASS-WITH-NOTES, condition C-Q1), see `chiefs/merlan1996/quality/ledger.md`, rows 3 and 4.
