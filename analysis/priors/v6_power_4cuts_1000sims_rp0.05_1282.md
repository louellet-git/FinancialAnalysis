Status: NOT VALIDATED. Recount after the F7 fix (the smallest blind count 1,283 -> 1,282). Binary: release build of 05116ef, the binary of the validated cells. The command of record with only --names 1000,1283 changed to 1000,1282 (and the --source-note text). The 1,000-name cell is identical to the earlier page.

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

Links: the plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`; the record page `analysis/priors/walkforward_record_2026-12-01.md`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.

# Power of the walk-forward test

Command: `fa dcf walkforward-power --panel-synth --names 1000,1282 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.05 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --strengths 0.03,0.04,0.05,0.06,0.072,0.075,0.09,0.12 --sims 1000 --source-note amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags --out power_4c_1000sims_rp0.05_1282.md`.

## Inputs

- Simulations for each strength and cell: 1000; placebo runs for each critical value: 500 in-cut (reused, once for each variant) and 500 persistent (own for each strength, pooled over 10 signal draws).
- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.
- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.
- Strengths (Spearman with the 3-year excess return inside each cut): [0.0, 0.03, 0.04, 0.05, 0.06, 0.072, 0.075, 0.09, 0.12]; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).
- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence 0.700 (Spearman between adjacent cuts; default for a test, not measured). Variant b decides.
- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut 0.049 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags); persistence of the return ranks of a company 0.050 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags); window 1.0 years, cuts 1.0 years apart, so the windows overlap by 0% (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags); share of companies present in adjacent cuts 0.979 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags); rival Spearman with the 3-year excess 0.005, -0.048, -0.062 for the free cash flow yield, earnings yield and book to price (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags).
- Counts of the cells: see each cell (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.05; V1 3 lags).
- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).
- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads "not computable"; no rule is changed to make it compute.

## Calibration check (read first)

Not run: no real points given. The cell 340 x 7 is printed first.

## Cell 1000 names x 4 cuts: 4000 points, 4 cuts, 4 with 3-year returns (run time 45 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.7% [1.1, 2.7] (17/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.7% [1.1, 2.7] (17/1000) | 5.7% [4.4, 7.3] (57/1000) | 1.3% [0.8, 2.2] (13/1000) | 83.1% [80.7, 85.3] (831/1000) | 68.9% [66.0, 71.7] (689/1000) | 1.3% [0.8, 2.2] (13/1000) | 0.1% [0.0, 0.6] (1/1000) | 0.0009 | 0.0009 | 0.004, -0.070, -0.093 | -0.001 |
| 0.030 | 0.031 | 27.4% [24.7, 30.2] (274/1000) | 14.7% [12.6, 17.0] (147/1000) | 18.8% [16.5, 21.3] (188/1000) | 96.2% [94.8, 97.2] (962/1000) | 89.0% [86.9, 90.8] (890/1000) | 18.8% [16.5, 21.3] (188/1000) | 3.4% [2.4, 4.7] (34/1000) | 0.0309 | 0.0176 | 0.004, -0.070, -0.093 | -0.001 |
| 0.040 | 0.042 | 48.2% [45.1, 51.3] (482/1000) | 18.4% [16.1, 20.9] (184/1000) | 35.5% [32.6, 38.5] (355/1000) | 97.9% [96.8, 98.6] (979/1000) | 92.3% [90.5, 93.8] (923/1000) | 35.5% [32.6, 38.5] (355/1000) | 7.0% [5.6, 8.8] (70/1000) | 0.0408 | 0.0232 | 0.004, -0.070, -0.093 | -0.001 |
| 0.050 | 0.052 | 63.5% [60.5, 66.4] (635/1000) | 26.1% [23.5, 28.9] (261/1000) | 50.5% [47.4, 53.6] (505/1000) | 98.7% [97.8, 99.2] (987/1000) | 94.9% [93.4, 96.1] (949/1000) | 50.5% [47.4, 53.6] (505/1000) | 15.2% [13.1, 17.6] (152/1000) | 0.0508 | 0.0287 | 0.004, -0.070, -0.093 | -0.000 |
| 0.060 | 0.063 | 76.5% [73.8, 79.0] (765/1000) | 31.4% [28.6, 34.3] (314/1000) | 67.9% [64.9, 70.7] (679/1000) | 99.4% [98.7, 99.7] (994/1000) | 97.4% [96.2, 98.2] (974/1000) | 67.9% [64.9, 70.7] (679/1000) | 23.3% [20.8, 26.0] (233/1000) | 0.0609 | 0.0343 | 0.004, -0.070, -0.093 | -0.000 |
| 0.072 | 0.075 | 86.7% [84.5, 88.7] (867/1000) | 39.6% [36.6, 42.7] (396/1000) | 83.5% [81.1, 85.7] (835/1000) | 99.8% [99.3, 99.9] (998/1000) | 98.7% [97.8, 99.2] (987/1000) | 83.5% [81.1, 85.7] (835/1000) | 34.5% [31.6, 37.5] (345/1000) | 0.0729 | 0.0410 | 0.004, -0.070, -0.093 | -0.000 |
| 0.075 | 0.079 | 88.3% [86.2, 90.1] (883/1000) | 42.2% [39.2, 45.3] (422/1000) | 85.7% [83.4, 87.7] (857/1000) | 99.9% [99.4, 100.0] (999/1000) | 98.7% [97.8, 99.2] (987/1000) | 85.7% [83.4, 87.7] (857/1000) | 37.3% [34.4, 40.3] (373/1000) | 0.0759 | 0.0427 | 0.004, -0.070, -0.093 | -0.000 |
| 0.090 | 0.094 | 95.7% [94.3, 96.8] (957/1000) | 52.8% [49.7, 55.9] (528/1000) | 93.9% [92.2, 95.2] (939/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.5% [98.8, 99.8] (995/1000) | 93.9% [92.2, 95.2] (939/1000) | 51.1% [48.0, 54.2] (511/1000) | 0.0909 | 0.0510 | 0.004, -0.070, -0.093 | -0.000 |
| 0.120 | 0.126 | 99.4% [98.7, 99.7] (994/1000) | 72.6% [69.8, 75.3] (726/1000) | 99.4% [98.7, 99.7] (994/1000) | 100.0% [99.6, 100.0] (1000/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.4% [98.7, 99.7] (994/1000) | 72.1% [69.2, 74.8] (721/1000) | 0.1208 | 0.0677 | 0.004, -0.070, -0.093 | 0.000 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.064; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.078; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).
Strength 0.030: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).
Strength 0.040: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).
Strength 0.050: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.024 / 0.027 / 0.027 | 5.356 / 4.246 / 5.356 | 2.665 / 1.999 / 2.665 | 3.375 / 3.542 / 3.542 | 4.858 / 3.532 / 4.858 | 4.483 / 5.625 / 5.625 | 3.848 / 4.521 / 4.521 |
| 0.030 | 0.024 / 0.028 / 0.028 | 5.356 / 4.276 / 5.356 | 2.665 / 2.069 / 2.665 | 3.375 / 3.543 / 3.543 | 4.753 / 3.583 / 4.753 | 4.568 / 5.848 / 5.848 | 3.982 / 4.692 / 4.692 |
| 0.040 | 0.024 / 0.028 / 0.028 | 5.356 / 4.391 / 5.356 | 2.665 / 2.091 / 2.665 | 3.375 / 3.598 / 3.598 | 4.716 / 3.587 / 4.716 | 4.653 / 5.876 / 5.876 | 4.037 / 4.805 / 4.805 |
| 0.050 | 0.024 / 0.028 / 0.028 | 5.356 / 4.306 / 5.356 | 2.665 / 2.121 / 2.665 | 3.375 / 3.106 / 3.375 | 4.774 / 3.594 / 4.774 | 4.897 / 5.906 / 5.906 | 4.105 / 4.905 / 4.905 |
| 0.060 | 0.024 / 0.028 / 0.028 | 5.356 / 4.405 / 5.356 | 2.665 / 2.229 / 2.665 | 3.375 / 3.235 / 3.375 | 4.724 / 3.604 / 4.724 | 5.019 / 5.882 / 5.882 | 4.124 / 4.824 / 4.824 |
| 0.072 | 0.024 / 0.028 / 0.028 | 5.356 / 4.386 / 5.356 | 2.665 / 2.085 / 2.665 | 3.375 / 3.323 / 3.375 | 4.700 / 3.608 / 4.700 | 5.027 / 5.753 / 5.753 | 4.128 / 4.822 / 4.822 |
| 0.075 | 0.024 / 0.028 / 0.028 | 5.356 / 4.430 / 5.356 | 2.665 / 2.084 / 2.665 | 3.375 / 3.339 / 3.375 | 4.750 / 3.630 / 4.750 | 4.996 / 5.756 / 5.756 | 4.126 / 4.846 / 4.846 |
| 0.090 | 0.024 / 0.028 / 0.028 | 5.356 / 4.372 / 5.356 | 2.665 / 2.098 / 2.665 | 3.375 / 3.177 / 3.375 | 4.746 / 3.686 / 4.746 | 4.826 / 5.734 / 5.734 | 4.122 / 4.911 / 4.911 |
| 0.120 | 0.024 / 0.028 / 0.028 | 5.356 / 4.377 / 5.356 | 2.665 / 2.126 / 2.665 | 3.375 / 3.387 / 3.387 | 4.790 / 3.782 / 4.790 | 4.837 / 5.636 / 5.636 | 4.197 / 5.110 / 5.110 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 1.7% [1.1, 2.7] (17/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.7% [1.1, 2.7] (17/1000) | 4.9% [3.7, 6.4] (49/1000) | 1.0% [0.5, 1.8] (10/1000) | 87.1% [84.9, 89.0] (871/1000) | 58.0% [54.9, 61.0] (580/1000) | 1.0% [0.5, 1.8] (10/1000) | 0.1% [0.0, 0.6] (1/1000) | 0.0004 | 0.0005 | 0.004, -0.070, -0.093 | 0.699 |
| 0.030 | 0.032 | 31.3% [28.5, 34.2] (313/1000) | 13.6% [11.6, 15.9] (136/1000) | 14.8% [12.7, 17.1] (148/1000) | 98.6% [97.7, 99.2] (986/1000) | 87.8% [85.6, 89.7] (878/1000) | 14.8% [12.7, 17.1] (148/1000) | 2.6% [1.8, 3.8] (26/1000) | 0.0307 | 0.0174 | 0.004, -0.070, -0.093 | 0.698 |
| 0.040 | 0.042 | 46.8% [43.7, 49.9] (468/1000) | 18.4% [16.1, 20.9] (184/1000) | 26.3% [23.7, 29.1] (263/1000) | 99.3% [98.6, 99.7] (993/1000) | 93.1% [91.4, 94.5] (931/1000) | 26.3% [23.7, 29.1] (263/1000) | 5.9% [4.6, 7.5] (59/1000) | 0.0407 | 0.0229 | 0.004, -0.070, -0.093 | 0.698 |
| 0.050 | 0.053 | 63.4% [60.4, 66.3] (634/1000) | 24.8% [22.2, 27.6] (248/1000) | 40.7% [37.7, 43.8] (407/1000) | 99.5% [98.8, 99.8] (995/1000) | 96.2% [94.8, 97.2] (962/1000) | 40.7% [37.7, 43.8] (407/1000) | 11.7% [9.9, 13.8] (117/1000) | 0.0506 | 0.0285 | 0.004, -0.070, -0.093 | 0.697 |
| 0.060 | 0.063 | 77.9% [75.2, 80.4] (779/1000) | 31.3% [28.5, 34.2] (313/1000) | 55.0% [51.9, 58.1] (550/1000) | 99.8% [99.3, 99.9] (998/1000) | 97.0% [95.7, 97.9] (970/1000) | 55.0% [51.9, 58.1] (550/1000) | 19.6% [17.3, 22.2] (196/1000) | 0.0606 | 0.0341 | 0.004, -0.070, -0.093 | 0.696 |
| 0.072 | 0.075 | 88.6% [86.5, 90.4] (886/1000) | 38.4% [35.4, 41.5] (384/1000) | 74.4% [71.6, 77.0] (744/1000) | 99.9% [99.4, 100.0] (999/1000) | 98.0% [96.9, 98.7] (980/1000) | 74.4% [71.6, 77.0] (744/1000) | 31.0% [28.2, 33.9] (310/1000) | 0.0724 | 0.0406 | 0.004, -0.070, -0.093 | 0.695 |
| 0.075 | 0.079 | 91.6% [89.7, 93.2] (916/1000) | 38.5% [35.5, 41.6] (385/1000) | 81.2% [78.7, 83.5] (812/1000) | 100.0% [99.6, 100.0] (1000/1000) | 98.2% [97.2, 98.9] (982/1000) | 81.2% [78.7, 83.5] (812/1000) | 33.4% [30.5, 36.4] (334/1000) | 0.0754 | 0.0423 | 0.004, -0.070, -0.093 | 0.695 |
| 0.090 | 0.094 | 96.7% [95.4, 97.6] (967/1000) | 49.0% [45.9, 52.1] (490/1000) | 91.0% [89.1, 92.6] (910/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.0% [98.2, 99.5] (990/1000) | 91.0% [89.1, 92.6] (910/1000) | 46.1% [43.0, 49.2] (461/1000) | 0.0904 | 0.0506 | 0.004, -0.070, -0.093 | 0.693 |
| 0.120 | 0.126 | 99.7% [99.1, 99.9] (997/1000) | 67.5% [64.5, 70.3] (675/1000) | 99.0% [98.2, 99.5] (990/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.8% [99.3, 99.9] (998/1000) | 99.0% [98.2, 99.5] (990/1000) | 67.2% [64.2, 70.0] (672/1000) | 0.1204 | 0.0673 | 0.004, -0.070, -0.093 | 0.689 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.062; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.073; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.026 / 0.028 / 0.028 | 5.079 / 4.702 / 5.079 | 2.509 / 2.157 / 2.509 | 3.680 / 3.537 / 3.680 | 5.390 / 3.732 / 5.390 | 4.897 / 5.166 / 5.166 | 4.138 / 4.995 / 4.995 |
| 0.030 | 0.026 / 0.027 / 0.027 | 5.079 / 4.771 / 5.079 | 2.509 / 2.209 / 2.509 | 3.680 / 3.809 / 3.809 | 5.365 / 3.662 / 5.365 | 4.809 / 5.159 / 5.159 | 4.061 / 4.837 / 4.837 |
| 0.040 | 0.026 / 0.027 / 0.027 | 5.079 / 4.741 / 5.079 | 2.509 / 2.213 / 2.509 | 3.680 / 3.455 / 3.680 | 5.290 / 3.653 / 5.290 | 4.808 / 5.177 / 5.177 | 3.980 / 4.820 / 4.820 |
| 0.050 | 0.026 / 0.027 / 0.027 | 5.079 / 4.767 / 5.079 | 2.509 / 2.207 / 2.509 | 3.680 / 3.527 / 3.680 | 5.248 / 3.749 / 5.248 | 4.898 / 5.210 / 5.210 | 3.928 / 4.840 / 4.840 |
| 0.060 | 0.026 / 0.027 / 0.027 | 5.079 / 4.782 / 5.079 | 2.509 / 2.220 / 2.509 | 3.680 / 3.449 / 3.680 | 5.397 / 3.756 / 5.397 | 5.005 / 5.233 / 5.233 | 3.888 / 4.982 / 4.982 |
| 0.072 | 0.026 / 0.027 / 0.027 | 5.079 / 4.869 / 5.079 | 2.509 / 2.211 / 2.509 | 3.680 / 3.302 / 3.680 | 5.302 / 3.778 / 5.302 | 5.032 / 5.250 / 5.250 | 3.940 / 5.033 / 5.033 |
| 0.075 | 0.026 / 0.027 / 0.027 | 5.079 / 4.886 / 5.079 | 2.509 / 2.216 / 2.509 | 3.680 / 3.238 / 3.680 | 5.120 / 3.799 / 5.120 | 5.034 / 5.232 / 5.232 | 3.964 / 5.048 / 5.048 |
| 0.090 | 0.026 / 0.027 / 0.027 | 5.079 / 4.800 / 5.079 | 2.509 / 2.239 / 2.509 | 3.680 / 3.084 / 3.680 | 5.279 / 3.841 / 5.279 | 4.914 / 5.342 / 5.342 | 4.012 / 5.199 / 5.199 |
| 0.120 | 0.026 / 0.027 / 0.027 | 5.079 / 4.843 / 5.079 | 2.509 / 2.232 / 2.509 | 3.680 / 3.189 / 3.680 | 5.276 / 3.801 / 5.276 | 5.010 / 5.493 / 5.493 | 3.935 / 5.364 / 5.364 |

## Cell 1282 names x 4 cuts: 5128 points, 4 cuts, 4 with 3-year returns (run time 71 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.5% [0.9, 2.5] (15/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.5% [0.9, 2.5] (15/1000) | 4.8% [3.6, 6.3] (48/1000) | 0.8% [0.4, 1.6] (8/1000) | 46.3% [43.2, 49.4] (463/1000) | 49.3% [46.2, 52.4] (493/1000) | 0.8% [0.4, 1.6] (8/1000) | 0.0% [0.0, 0.4] (0/1000) | -0.0000 | -0.0003 | 0.010, -0.039, -0.039 | 0.000 |
| 0.030 | 0.031 | 34.6% [31.7, 37.6] (346/1000) | 16.2% [14.0, 18.6] (162/1000) | 23.9% [21.4, 26.6] (239/1000) | 83.4% [81.0, 85.6] (834/1000) | 83.7% [81.3, 85.9] (837/1000) | 23.9% [21.4, 26.6] (239/1000) | 5.9% [4.6, 7.5] (59/1000) | 0.0300 | 0.0171 | 0.010, -0.039, -0.039 | 0.000 |
| 0.040 | 0.042 | 56.2% [53.1, 59.2] (562/1000) | 19.3% [17.0, 21.9] (193/1000) | 41.8% [38.8, 44.9] (418/1000) | 92.4% [90.6, 93.9] (924/1000) | 88.8% [86.7, 90.6] (888/1000) | 41.8% [38.8, 44.9] (418/1000) | 10.3% [8.6, 12.3] (103/1000) | 0.0400 | 0.0229 | 0.010, -0.039, -0.039 | 0.000 |
| 0.050 | 0.052 | 72.4% [69.5, 75.1] (724/1000) | 23.5% [21.0, 26.2] (235/1000) | 60.9% [57.8, 63.9] (609/1000) | 96.3% [94.9, 97.3] (963/1000) | 93.6% [91.9, 95.0] (936/1000) | 60.9% [57.8, 63.9] (609/1000) | 16.7% [14.5, 19.1] (167/1000) | 0.0500 | 0.0287 | 0.010, -0.039, -0.039 | 0.000 |
| 0.060 | 0.063 | 86.2% [83.9, 88.2] (862/1000) | 31.1% [28.3, 34.0] (311/1000) | 76.6% [73.9, 79.1] (766/1000) | 98.5% [97.5, 99.1] (985/1000) | 97.1% [95.9, 98.0] (971/1000) | 76.6% [73.9, 79.1] (766/1000) | 25.3% [22.7, 28.1] (253/1000) | 0.0600 | 0.0345 | 0.010, -0.039, -0.039 | 0.001 |
| 0.072 | 0.075 | 93.9% [92.2, 95.2] (939/1000) | 36.6% [33.7, 39.6] (366/1000) | 89.0% [86.9, 90.8] (890/1000) | 99.3% [98.6, 99.7] (993/1000) | 99.0% [98.2, 99.5] (990/1000) | 89.0% [86.9, 90.8] (890/1000) | 33.7% [30.8, 36.7] (337/1000) | 0.0720 | 0.0415 | 0.010, -0.039, -0.039 | 0.001 |
| 0.075 | 0.079 | 95.6% [94.1, 96.7] (956/1000) | 40.0% [37.0, 43.1] (400/1000) | 91.8% [89.9, 93.3] (918/1000) | 99.5% [98.8, 99.8] (995/1000) | 99.6% [99.0, 99.8] (996/1000) | 91.8% [89.9, 93.3] (918/1000) | 37.6% [34.7, 40.6] (376/1000) | 0.0750 | 0.0432 | 0.010, -0.039, -0.039 | 0.001 |
| 0.090 | 0.094 | 98.4% [97.4, 99.0] (984/1000) | 55.4% [52.3, 58.5] (554/1000) | 98.5% [97.5, 99.1] (985/1000) | 99.9% [99.4, 100.0] (999/1000) | 100.0% [99.6, 100.0] (1000/1000) | 98.5% [97.5, 99.1] (985/1000) | 54.9% [51.8, 58.0] (549/1000) | 0.0900 | 0.0519 | 0.010, -0.039, -0.039 | 0.001 |
| 0.120 | 0.125 | 99.7% [99.1, 99.9] (997/1000) | 72.3% [69.4, 75.0] (723/1000) | 99.9% [99.4, 100.0] (999/1000) | 100.0% [99.6, 100.0] (1000/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.9% [99.4, 100.0] (999/1000) | 72.0% [69.1, 74.7] (720/1000) | 0.1198 | 0.0692 | 0.010, -0.039, -0.039 | 0.001 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.056; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.066; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 4 of 1000 simulations (counted as no pass).
Strength 0.030: V1 cluster t could not be computed in 4 of 1000 simulations (counted as no pass).
Strength 0.040: V1 cluster t could not be computed in 4 of 1000 simulations (counted as no pass).
Strength 0.050: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.060: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.072: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.075: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.090: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.120: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.022 / 0.026 / 0.026 | 4.586 / 5.012 / 5.012 | 2.282 / 2.513 / 2.513 | 3.144 / 3.598 / 3.598 | 4.368 / 4.981 / 4.981 | 4.774 / 4.647 / 4.774 | 4.044 / 4.336 / 4.336 |
| 0.030 | 0.022 / 0.026 / 0.026 | 4.586 / 5.077 / 5.077 | 2.282 / 2.408 / 2.408 | 3.144 / 3.753 / 3.753 | 4.376 / 4.877 / 4.877 | 4.967 / 4.802 / 4.967 | 3.898 / 4.472 / 4.472 |
| 0.040 | 0.022 / 0.026 / 0.026 | 4.586 / 4.982 / 4.982 | 2.282 / 2.379 / 2.379 | 3.144 / 4.197 / 4.197 | 4.387 / 4.804 / 4.804 | 4.770 / 4.808 / 4.808 | 3.867 / 4.581 / 4.581 |
| 0.050 | 0.022 / 0.025 / 0.025 | 4.586 / 5.106 / 5.106 | 2.282 / 2.394 / 2.394 | 3.144 / 4.167 / 4.167 | 4.366 / 4.803 / 4.803 | 4.770 / 4.823 / 4.823 | 3.947 / 4.621 / 4.621 |
| 0.060 | 0.022 / 0.025 / 0.025 | 4.586 / 4.996 / 4.996 | 2.282 / 2.425 / 2.425 | 3.144 / 4.140 / 4.140 | 4.398 / 4.783 / 4.783 | 4.929 / 4.900 / 4.929 | 4.009 / 4.579 / 4.579 |
| 0.072 | 0.022 / 0.025 / 0.025 | 4.586 / 5.188 / 5.188 | 2.282 / 2.385 / 2.385 | 3.144 / 4.293 / 4.293 | 4.407 / 4.836 / 4.836 | 4.842 / 4.895 / 4.895 | 4.093 / 4.522 / 4.522 |
| 0.075 | 0.022 / 0.025 / 0.025 | 4.586 / 5.202 / 5.202 | 2.282 / 2.311 / 2.311 | 3.144 / 4.139 / 4.139 | 4.436 / 4.814 / 4.814 | 4.792 / 4.841 / 4.841 | 4.108 / 4.509 / 4.509 |
| 0.090 | 0.022 / 0.026 / 0.026 | 4.586 / 5.267 / 5.267 | 2.282 / 2.316 / 2.316 | 3.144 / 3.864 / 3.864 | 4.297 / 4.788 / 4.788 | 4.750 / 4.838 / 4.838 | 4.147 / 4.416 / 4.416 |
| 0.120 | 0.022 / 0.026 / 0.026 | 4.586 / 5.031 / 5.031 | 2.282 / 2.461 / 2.461 | 3.144 / 4.054 / 4.054 | 4.370 / 4.745 / 4.745 | 4.707 / 4.639 / 4.707 | 4.121 / 4.329 / 4.329 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 1.9% [1.2, 2.9] (19/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.9% [1.2, 2.9] (19/1000) | 3.8% [2.8, 5.2] (38/1000) | 2.0% [1.3, 3.1] (20/1000) | 41.5% [38.5, 44.6] (415/1000) | 45.7% [42.6, 48.8] (457/1000) | 2.0% [1.3, 3.1] (20/1000) | 0.0% [0.0, 0.4] (0/1000) | 0.0008 | 0.0003 | 0.010, -0.039, -0.039 | 0.700 |
| 0.030 | 0.031 | 33.0% [30.2, 36.0] (330/1000) | 15.1% [13.0, 17.5] (151/1000) | 23.8% [21.3, 26.5] (238/1000) | 81.8% [79.3, 84.1] (818/1000) | 80.2% [77.6, 82.6] (802/1000) | 23.8% [21.3, 26.5] (238/1000) | 4.6% [3.5, 6.1] (46/1000) | 0.0308 | 0.0177 | 0.010, -0.039, -0.039 | 0.699 |
| 0.040 | 0.042 | 52.5% [49.4, 55.6] (525/1000) | 19.9% [17.5, 22.5] (199/1000) | 42.0% [39.0, 45.1] (420/1000) | 88.6% [86.5, 90.4] (886/1000) | 88.3% [86.2, 90.1] (883/1000) | 42.0% [39.0, 45.1] (420/1000) | 10.2% [8.5, 12.2] (102/1000) | 0.0408 | 0.0235 | 0.010, -0.039, -0.039 | 0.698 |
| 0.050 | 0.052 | 68.4% [65.5, 71.2] (684/1000) | 25.2% [22.6, 28.0] (252/1000) | 57.2% [54.1, 60.2] (572/1000) | 93.1% [91.4, 94.5] (931/1000) | 93.0% [91.2, 94.4] (930/1000) | 57.2% [54.1, 60.2] (572/1000) | 16.2% [14.0, 18.6] (162/1000) | 0.0508 | 0.0293 | 0.010, -0.039, -0.039 | 0.698 |
| 0.060 | 0.063 | 80.0% [77.4, 82.4] (800/1000) | 34.7% [31.8, 37.7] (347/1000) | 72.7% [69.9, 75.4] (727/1000) | 95.8% [94.4, 96.9] (958/1000) | 95.7% [94.3, 96.8] (957/1000) | 72.7% [69.9, 75.4] (727/1000) | 27.6% [24.9, 30.5] (276/1000) | 0.0608 | 0.0351 | 0.010, -0.039, -0.039 | 0.697 |
| 0.072 | 0.075 | 90.4% [88.4, 92.1] (904/1000) | 42.5% [39.5, 45.6] (425/1000) | 85.9% [83.6, 87.9] (859/1000) | 98.7% [97.8, 99.2] (987/1000) | 98.7% [97.8, 99.2] (987/1000) | 85.9% [83.6, 87.9] (859/1000) | 37.6% [34.7, 40.6] (376/1000) | 0.0728 | 0.0420 | 0.010, -0.039, -0.039 | 0.696 |
| 0.075 | 0.079 | 92.3% [90.5, 93.8] (923/1000) | 45.0% [41.9, 48.1] (450/1000) | 87.4% [85.2, 89.3] (874/1000) | 98.9% [98.0, 99.4] (989/1000) | 99.5% [98.8, 99.8] (995/1000) | 87.4% [85.2, 89.3] (874/1000) | 40.4% [37.4, 43.5] (404/1000) | 0.0758 | 0.0437 | 0.010, -0.039, -0.039 | 0.695 |
| 0.090 | 0.094 | 97.9% [96.8, 98.6] (979/1000) | 51.3% [48.2, 54.4] (513/1000) | 96.1% [94.7, 97.1] (961/1000) | 99.6% [99.0, 99.8] (996/1000) | 99.9% [99.4, 100.0] (999/1000) | 96.1% [94.7, 97.1] (961/1000) | 49.6% [46.5, 52.7] (496/1000) | 0.0908 | 0.0524 | 0.010, -0.039, -0.039 | 0.694 |
| 0.120 | 0.126 | 99.9% [99.4, 100.0] (999/1000) | 71.4% [68.5, 74.1] (714/1000) | 99.6% [99.0, 99.8] (996/1000) | 100.0% [99.6, 100.0] (1000/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.6% [99.0, 99.8] (996/1000) | 71.3% [68.4, 74.0] (713/1000) | 0.1208 | 0.0698 | 0.010, -0.039, -0.039 | 0.689 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.060; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.072; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.022 / 0.025 / 0.025 | 4.444 / 5.661 / 5.661 | 2.325 / 2.617 / 2.617 | 3.224 / 3.668 / 3.668 | 4.822 / 5.012 / 5.012 | 4.695 / 5.383 / 5.383 | 4.020 / 4.602 / 4.602 |
| 0.030 | 0.022 / 0.026 / 0.026 | 4.444 / 5.548 / 5.548 | 2.325 / 2.635 / 2.635 | 3.224 / 3.734 / 3.734 | 4.780 / 5.106 / 5.106 | 4.742 / 5.308 / 5.308 | 4.036 / 4.784 / 4.784 |
| 0.040 | 0.022 / 0.026 / 0.026 | 4.444 / 5.507 / 5.507 | 2.325 / 2.673 / 2.673 | 3.224 / 3.894 / 3.894 | 4.793 / 5.087 / 5.087 | 4.696 / 5.250 / 5.250 | 4.051 / 4.786 / 4.786 |
| 0.050 | 0.022 / 0.026 / 0.026 | 4.444 / 5.423 / 5.423 | 2.325 / 2.775 / 2.775 | 3.224 / 3.990 / 3.990 | 4.771 / 5.145 / 5.145 | 4.706 / 5.168 / 5.168 | 4.084 / 4.777 / 4.777 |
| 0.060 | 0.022 / 0.026 / 0.026 | 4.444 / 5.364 / 5.364 | 2.325 / 2.730 / 2.730 | 3.224 / 3.888 / 3.888 | 4.670 / 5.185 / 5.185 | 4.659 / 5.087 / 5.087 | 4.129 / 4.843 / 4.843 |
| 0.072 | 0.022 / 0.026 / 0.026 | 4.444 / 5.374 / 5.374 | 2.325 / 2.723 / 2.723 | 3.224 / 3.878 / 3.878 | 4.597 / 5.122 / 5.122 | 4.658 / 4.994 / 4.994 | 4.195 / 4.800 / 4.800 |
| 0.075 | 0.022 / 0.026 / 0.026 | 4.444 / 5.413 / 5.413 | 2.325 / 2.705 / 2.705 | 3.224 / 3.806 / 3.806 | 4.614 / 5.122 / 5.122 | 4.639 / 4.981 / 4.981 | 4.200 / 4.738 / 4.738 |
| 0.090 | 0.022 / 0.026 / 0.026 | 4.444 / 5.505 / 5.505 | 2.325 / 2.654 / 2.654 | 3.224 / 4.061 / 4.061 | 4.619 / 5.004 / 5.004 | 4.579 / 5.015 / 5.015 | 4.274 / 4.712 / 4.712 |
| 0.120 | 0.022 / 0.026 / 0.026 | 4.444 / 5.511 / 5.511 | 2.325 / 2.569 / 2.569 | 3.224 / 4.172 / 4.172 | 4.737 / 4.947 / 4.947 | 4.593 / 4.887 / 4.887 | 4.316 / 4.666 / 4.666 |

## Limits

The power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.

Total run time: 117 s.
