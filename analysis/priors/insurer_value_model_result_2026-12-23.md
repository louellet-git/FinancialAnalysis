# Insurer value model: the result of the test (2026-12-23)

Head of Fundamental Research. Ticket `T-20261119-evaluator-insurer`. Design: `insurer_value_model_design_2026-12-23.md`. Simulation of record: `insurer_value_model_simulation_2026-12-23.txt`.

## 1. How to read the score (written before the score)

- **A fail is weak evidence against the model.** At the limits of the test, a correct model passes in 65.2% of the simulations. So about 1 of 3 correct models fails. If the common part of a year is 2 times
  the estimate, a correct model passes in only 39.0%.
- **A pass tells the four wrong models apart.** A band 1.5 times too wide or too narrow, or a median 0.3 standard deviations too high or too low, passes in 0.0% to 0.3% of the simulations.
- **WEAK EVIDENCE in each case:** P1 and P2 have one common draw for each year; P3 and P4 use windows of 3 years that overlap (about 3 independent periods); the lists hold the names of today.
- P2 and P4 use equity without AOCI. They cannot show the loss of a rate rise. This is the largest risk of an insurer.
- Runs of the simulation: 4 started, 3 complete. One run stopped at 02:03 UTC with an error, before a simulation, and made no output. Two complete runs used the cuts from 2014 and are not used.
- One score run, with the program of the simulation of record. No code change between the two.

## 2. The result: FAIL

One score run, 2026-12-23 04:31:58 to 04:32:34 UTC, with the program of the simulation of record (SHA-256 f5e1412e...), store 385e6c48e, after the pass of Quality and Risk on the record.
Full output: `insurer_value_model_score_2026-12-23.txt`.

| Cell | Company-years | Inside P10 to P90 | Below P10 | Above P90 | Below P50 | Result |
|---|---|---|---|---|---|---|
| P1 ROE, 1 year | 388 | 71.1% (75 to 85) | 12.1% | **16.8%** (5 to 15) | 44.8% | FAIL |
| P2 book value and payouts, 1 year | 388 | 70.9% (75 to 85) | 12.4% | **16.8%** (5 to 15) | 48.7% | FAIL |
| P3 ROE, 3 years | 289 | 72.3% (74.39 to 85.13) | 10.0% | **17.6%** (4.49 to 16.98) | 40.1% | FAIL |
| P4 book value and payouts, 3 years | 288 | 75.0% (73.61 to 86.12) | 10.4% | 14.6% | 44.4% | pass |

| C5: mean absolute error of the ROE, points | Model | Last ROE | Class median | Result |
|---|---|---|---|---|
| 1 year | 6.85 | 7.67 | 7.60 | pass |
| 3 years | 7.53 | 9.30 | 7.39 | FAIL |

**The consequence, written before the score:** the model is a labelled screen, not for a decision, and off by default (`--rules insurer_model=1`).

## 3. What the numbers show (a description, not a test)

- **The band is too narrow, mostly at the high side.** More real values are above P90 than the model expects. The low side is inside the limits in each cell.
- **Is it chance? (Written after the score.)** At the estimated common part of a year (0.1157), P1, P2 and P3 are below the central 90% range of a correct model (lower ends 76.5, 76.3 and 74.4%). The record does not print this range
  for 2 times the common part. A one-time script outside the repo made it (4,000 simulations, seed 7, normal shocks, the counts of each cut):

  | Inside share | Lower end, program, 1x | Lower end, script, 1x | Lower end, script, 2x | Score | Below the range at 2x? |
  |---|---|---|---|---|---|
  | ROE, 1 year (P1) | 76.5% | 75.8% | 74.2% | 71.1% | yes, by 3.1 points |
  | ROE, 3 years (P3) | 74.4% | 75.1% | 73.0% | 72.3% | not clear: the difference of 0.7 is as large as the error of the script |

  The script does not simulate the book value cells. P2 (70.9%) has the same company-years as P1 and almost the same range at 1x.
  So chance is not a good explanation of the 1-year miss, also at 2 times the common part. For 3 years, this is true at the estimated common part only.
- **The years move together.** The share below P50 in one year goes from 19.0% (cut 2020) to 81.0% (cut 2019).
- Property insurers have 67.9% inside for 1 year and life insurers 72.7%. These groups were read after the run.
- **The rate risk is not in the band.** With all of AOCI in the equity, only 46.9% (1 year) and 48.6% (3 years) are inside. In 2022, the median equity with AOCI fell 19.6%, and the base of the model rose 2.0%.
- After 3 years, the model is not better than the class median. The own history of an insurer adds nothing at that horizon in this test.

## 4. What this means for use

- Do not use the value for a decision, for a list of names or in the implied premium. Each output says that the test failed.
- `fa dcf auto` still gives an insurer no value by default.
- **No second try on these years.** The cut years 2016 to 2024 are now seen. A version 2 needs a new design with a reason that does not come from this table, and its test on these years is not blind.

## 5. Limits

The limits of the score output apply: names of today, SIC codes of today, and 3-year windows that overlap. The 2023 change of the accounting for long contracts moved the base of 16 of 56 companies by more than 2%.
A smoke test on two companies (TRV and MET) ran after the score. It shows only that the command works.
