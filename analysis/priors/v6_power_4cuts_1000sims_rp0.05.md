Binary: release build of main 05116ef (built 2026-12-03 02:50 UTC); the command of the 1,283-name run with --sims 1000 only (rule 2 of Quality and Risk). Not reproduced by Quality and Risk (rank persistence 0.05 does not govern; rp 0.3 passes).

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

Links: the plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`; the record page `analysis/priors/walkforward_record_2026-12-01.md`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.

# Power of the walk-forward test

Command: `fa dcf walkforward-power --panel-synth --names 1000,1283 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.05 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --strengths 0.03,0.04,0.05,0.06,0.072,0.075,0.09,0.12 --sims 1000 --source-note amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags --out /tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/power1y/power_4c_1000sims_rp0.05.md`.

## Inputs

- Simulations for each strength and cell: 1000; placebo runs for each critical value: 500 in-cut (reused, once for each variant) and 500 persistent (own for each strength, pooled over 10 signal draws).
- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.
- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.
- Strengths (Spearman with the 3-year excess return inside each cut): [0.0, 0.03, 0.04, 0.05, 0.06, 0.072, 0.075, 0.09, 0.12]; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).
- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence 0.700 (Spearman between adjacent cuts; default for a test, not measured). Variant b decides.
- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut 0.049 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags); persistence of the return ranks of a company 0.050 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags); window 1.0 years, cuts 1.0 years apart, so the windows overlap by 0% (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags); share of companies present in adjacent cuts 0.979 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags); rival Spearman with the 3-year excess 0.005, -0.048, -0.062 for the free cash flow yield, earnings yield and book to price (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags).
- Counts of the cells: see each cell (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.05; V1 3 lags).
- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).
- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads "not computable"; no rule is changed to make it compute.

## Calibration check (read first)

Not run: no real points given. The cell 340 x 7 is printed first.

## Cell 1000 names x 4 cuts: 4000 points, 4 cuts, 4 with 3-year returns (run time 70 s)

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

## Cell 1283 names x 4 cuts: 5132 points, 4 cuts, 4 with 3-year returns (run time 94 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.6% [1.0, 2.6] (16/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.6% [1.0, 2.6] (16/1000) | 5.2% [4.0, 6.8] (52/1000) | 0.4% [0.2, 1.0] (4/1000) | 55.9% [52.8, 58.9] (559/1000) | 13.9% [11.9, 16.2] (139/1000) | 0.4% [0.2, 1.0] (4/1000) | 0.0% [0.0, 0.4] (0/1000) | -0.0003 | -0.0000 | 0.004, -0.050, -0.024 | -0.000 |
| 0.030 | 0.033 | 37.5% [34.6, 40.5] (375/1000) | 19.3% [17.0, 21.9] (193/1000) | 15.2% [13.1, 17.6] (152/1000) | 92.2% [90.4, 93.7] (922/1000) | 58.0% [54.9, 61.0] (580/1000) | 15.2% [13.1, 17.6] (152/1000) | 3.1% [2.2, 4.4] (31/1000) | 0.0309 | 0.0183 | 0.004, -0.050, -0.024 | -0.000 |
| 0.040 | 0.043 | 56.9% [53.8, 59.9] (569/1000) | 27.5% [24.8, 30.3] (275/1000) | 31.6% [28.8, 34.5] (316/1000) | 96.2% [94.8, 97.2] (962/1000) | 69.2% [66.3, 72.0] (692/1000) | 31.6% [28.8, 34.5] (316/1000) | 9.6% [7.9, 11.6] (96/1000) | 0.0409 | 0.0242 | 0.004, -0.050, -0.024 | -0.000 |
| 0.050 | 0.054 | 74.8% [72.0, 77.4] (748/1000) | 34.8% [31.9, 37.8] (348/1000) | 49.4% [46.3, 52.5] (494/1000) | 98.5% [97.5, 99.1] (985/1000) | 78.4% [75.7, 80.8] (784/1000) | 49.4% [46.3, 52.5] (494/1000) | 18.3% [16.0, 20.8] (183/1000) | 0.0508 | 0.0301 | 0.004, -0.050, -0.024 | -0.000 |
| 0.060 | 0.064 | 87.5% [85.3, 89.4] (875/1000) | 42.7% [39.7, 45.8] (427/1000) | 62.5% [59.5, 65.4] (625/1000) | 99.5% [98.8, 99.8] (995/1000) | 86.0% [83.7, 88.0] (860/1000) | 62.5% [59.5, 65.4] (625/1000) | 28.6% [25.9, 31.5] (286/1000) | 0.0608 | 0.0359 | 0.004, -0.050, -0.024 | -0.000 |
| 0.072 | 0.077 | 93.7% [92.0, 95.0] (937/1000) | 52.6% [49.5, 55.7] (526/1000) | 77.1% [74.4, 79.6] (771/1000) | 100.0% [99.6, 100.0] (1000/1000) | 91.5% [89.6, 93.1] (915/1000) | 77.1% [74.4, 79.6] (771/1000) | 42.6% [39.6, 45.7] (426/1000) | 0.0728 | 0.0430 | 0.004, -0.050, -0.024 | -0.000 |
| 0.075 | 0.080 | 95.2% [93.7, 96.4] (952/1000) | 54.9% [51.8, 58.0] (549/1000) | 80.1% [77.5, 82.5] (801/1000) | 100.0% [99.6, 100.0] (1000/1000) | 92.9% [91.1, 94.3] (929/1000) | 80.1% [77.5, 82.5] (801/1000) | 46.2% [43.1, 49.3] (462/1000) | 0.0758 | 0.0447 | 0.004, -0.050, -0.024 | -0.000 |
| 0.090 | 0.095 | 99.0% [98.2, 99.5] (990/1000) | 64.1% [61.1, 67.0] (641/1000) | 88.7% [86.6, 90.5] (887/1000) | 100.0% [99.6, 100.0] (1000/1000) | 96.8% [95.5, 97.7] (968/1000) | 88.7% [86.6, 90.5] (887/1000) | 58.9% [55.8, 61.9] (589/1000) | 0.0908 | 0.0536 | 0.004, -0.050, -0.024 | -0.000 |
| 0.120 | 0.127 | 99.9% [99.4, 100.0] (999/1000) | 79.9% [77.3, 82.3] (799/1000) | 98.7% [97.8, 99.2] (987/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.9% [99.4, 100.0] (999/1000) | 98.7% [97.8, 99.2] (987/1000) | 79.3% [76.7, 81.7] (793/1000) | 0.1208 | 0.0712 | 0.004, -0.050, -0.024 | 0.000 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.054; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.065; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.030: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.040: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.050: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.060: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.072: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.075: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.090: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).
Strength 0.120: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.024 / 0.022 / 0.024 | 4.782 / 4.328 / 4.782 | 2.447 / 2.305 / 2.447 | 3.365 / 3.211 / 3.365 | 4.934 / 4.392 / 4.934 | 5.016 / 4.877 / 5.016 | 5.242 / 5.233 / 5.242 |
| 0.030 | 0.024 / 0.022 / 0.024 | 4.782 / 4.262 / 4.782 | 2.447 / 2.192 / 2.447 | 3.365 / 3.176 / 3.365 | 4.874 / 4.515 / 4.874 | 5.051 / 4.837 / 5.051 | 5.211 / 5.271 / 5.271 |
| 0.040 | 0.024 / 0.022 / 0.024 | 4.782 / 4.252 / 4.782 | 2.447 / 2.197 / 2.447 | 3.365 / 3.077 / 3.365 | 4.714 / 4.521 / 4.714 | 5.047 / 4.839 / 5.047 | 5.420 / 5.293 / 5.420 |
| 0.050 | 0.024 / 0.022 / 0.024 | 4.782 / 4.246 / 4.782 | 2.447 / 2.219 / 2.447 | 3.365 / 2.980 / 3.365 | 4.725 / 4.630 / 4.725 | 5.023 / 4.888 / 5.023 | 5.355 / 5.259 / 5.355 |
| 0.060 | 0.024 / 0.022 / 0.024 | 4.782 / 4.255 / 4.782 | 2.447 / 2.264 / 2.447 | 3.365 / 3.189 / 3.365 | 4.902 / 4.817 / 4.902 | 4.869 / 4.917 / 4.917 | 5.170 / 5.243 / 5.243 |
| 0.072 | 0.024 / 0.022 / 0.024 | 4.782 / 4.275 / 4.782 | 2.447 / 2.299 / 2.447 | 3.365 / 3.148 / 3.365 | 5.018 / 4.783 / 5.018 | 4.829 / 4.911 / 4.911 | 5.054 / 5.280 / 5.280 |
| 0.075 | 0.024 / 0.022 / 0.024 | 4.782 / 4.288 / 4.782 | 2.447 / 2.303 / 2.447 | 3.365 / 3.199 / 3.365 | 5.054 / 4.796 / 5.054 | 4.730 / 4.894 / 4.894 | 5.045 / 5.328 / 5.328 |
| 0.090 | 0.024 / 0.022 / 0.024 | 4.782 / 4.220 / 4.782 | 2.447 / 2.270 / 2.447 | 3.365 / 3.011 / 3.365 | 5.269 / 4.746 / 5.269 | 4.676 / 5.030 / 5.030 | 5.045 / 5.431 / 5.431 |
| 0.120 | 0.024 / 0.022 / 0.024 | 4.782 / 4.160 / 4.782 | 2.447 / 2.269 / 2.447 | 3.365 / 2.962 / 3.365 | 5.323 / 4.451 / 5.323 | 4.672 / 5.170 / 5.170 | 5.108 / 5.464 / 5.464 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 2.0% [1.3, 3.1] (20/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.0% [1.3, 3.1] (20/1000) | 3.7% [2.7, 5.1] (37/1000) | 0.5% [0.2, 1.2] (5/1000) | 42.9% [39.9, 46.0] (429/1000) | 15.3% [13.2, 17.7] (153/1000) | 0.5% [0.2, 1.2] (5/1000) | 0.0% [0.0, 0.4] (0/1000) | 0.0005 | 0.0007 | 0.004, -0.050, -0.024 | 0.699 |
| 0.030 | 0.031 | 38.7% [35.7, 41.8] (387/1000) | 13.7% [11.7, 16.0] (137/1000) | 12.6% [10.7, 14.8] (126/1000) | 83.8% [81.4, 86.0] (838/1000) | 52.6% [49.5, 55.7] (526/1000) | 12.6% [10.7, 14.8] (126/1000) | 2.2% [1.5, 3.3] (22/1000) | 0.0302 | 0.0182 | 0.004, -0.050, -0.024 | 0.699 |
| 0.040 | 0.042 | 59.4% [56.3, 62.4] (594/1000) | 21.7% [19.3, 24.4] (217/1000) | 24.1% [21.6, 26.8] (241/1000) | 91.7% [89.8, 93.3] (917/1000) | 64.8% [61.8, 67.7] (648/1000) | 24.1% [21.6, 26.8] (241/1000) | 6.5% [5.1, 8.2] (65/1000) | 0.0401 | 0.0240 | 0.004, -0.050, -0.024 | 0.698 |
| 0.050 | 0.052 | 77.9% [75.2, 80.4] (779/1000) | 30.2% [27.4, 33.1] (302/1000) | 37.8% [34.8, 40.8] (378/1000) | 96.3% [94.9, 97.3] (963/1000) | 75.5% [72.7, 78.1] (755/1000) | 37.8% [34.8, 40.8] (378/1000) | 14.3% [12.3, 16.6] (143/1000) | 0.0501 | 0.0299 | 0.004, -0.050, -0.024 | 0.697 |
| 0.060 | 0.062 | 88.1% [85.9, 90.0] (881/1000) | 39.3% [36.3, 42.4] (393/1000) | 53.5% [50.4, 56.6] (535/1000) | 98.6% [97.7, 99.2] (986/1000) | 83.8% [81.4, 86.0] (838/1000) | 53.5% [50.4, 56.6] (535/1000) | 24.1% [21.6, 26.8] (241/1000) | 0.0601 | 0.0358 | 0.004, -0.050, -0.024 | 0.697 |
| 0.072 | 0.075 | 96.1% [94.7, 97.1] (961/1000) | 47.1% [44.0, 50.2] (471/1000) | 71.6% [68.7, 74.3] (716/1000) | 99.4% [98.7, 99.7] (994/1000) | 91.5% [89.6, 93.1] (915/1000) | 71.6% [68.7, 74.3] (716/1000) | 35.4% [32.5, 38.4] (354/1000) | 0.0721 | 0.0428 | 0.004, -0.050, -0.024 | 0.695 |
| 0.075 | 0.078 | 97.3% [96.1, 98.1] (973/1000) | 47.5% [44.4, 50.6] (475/1000) | 74.6% [71.8, 77.2] (746/1000) | 99.5% [98.8, 99.8] (995/1000) | 92.3% [90.5, 93.8] (923/1000) | 74.6% [71.8, 77.2] (746/1000) | 37.3% [34.4, 40.3] (373/1000) | 0.0750 | 0.0445 | 0.004, -0.050, -0.024 | 0.695 |
| 0.090 | 0.094 | 99.3% [98.6, 99.7] (993/1000) | 57.4% [54.3, 60.4] (574/1000) | 88.3% [86.2, 90.1] (883/1000) | 99.9% [99.4, 100.0] (999/1000) | 97.2% [96.0, 98.1] (972/1000) | 88.3% [86.2, 90.1] (883/1000) | 52.2% [49.1, 55.3] (522/1000) | 0.0900 | 0.0533 | 0.004, -0.050, -0.024 | 0.693 |
| 0.120 | 0.125 | 100.0% [99.6, 100.0] (1000/1000) | 79.3% [76.7, 81.7] (793/1000) | 98.4% [97.4, 99.0] (984/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.8% [99.3, 99.9] (998/1000) | 98.4% [97.4, 99.0] (984/1000) | 78.4% [75.7, 80.8] (784/1000) | 0.1199 | 0.0709 | 0.004, -0.050, -0.024 | 0.689 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.052; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.063; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.024 / 0.023 / 0.024 | 4.518 / 4.401 / 4.518 | 2.364 / 2.069 / 2.364 | 3.492 / 3.505 / 3.505 | 5.049 / 4.078 / 5.049 | 4.815 / 5.937 / 5.937 | 5.523 / 5.086 / 5.523 |
| 0.030 | 0.024 / 0.023 / 0.024 | 4.518 / 4.378 / 4.518 | 2.364 / 2.071 / 2.364 | 3.492 / 3.671 / 3.671 | 5.323 / 4.125 / 5.323 | 4.812 / 5.881 / 5.881 | 5.458 / 5.175 / 5.458 |
| 0.040 | 0.024 / 0.023 / 0.024 | 4.518 / 4.397 / 4.518 | 2.364 / 2.055 / 2.364 | 3.492 / 3.574 / 3.574 | 5.354 / 4.131 / 5.354 | 4.898 / 5.866 / 5.866 | 5.402 / 5.231 / 5.402 |
| 0.050 | 0.024 / 0.023 / 0.024 | 4.518 / 4.376 / 4.518 | 2.364 / 2.049 / 2.364 | 3.492 / 3.452 / 3.492 | 5.361 / 4.251 / 5.361 | 4.839 / 5.752 / 5.752 | 5.464 / 5.214 / 5.464 |
| 0.060 | 0.024 / 0.023 / 0.024 | 4.518 / 4.340 / 4.518 | 2.364 / 2.056 / 2.364 | 3.492 / 3.484 / 3.492 | 5.309 / 4.351 / 5.309 | 4.766 / 5.684 / 5.684 | 5.518 / 5.182 / 5.518 |
| 0.072 | 0.024 / 0.023 / 0.024 | 4.518 / 4.325 / 4.518 | 2.364 / 2.072 / 2.364 | 3.492 / 3.592 / 3.592 | 5.332 / 4.361 / 5.332 | 4.794 / 5.836 / 5.836 | 5.464 / 5.201 / 5.464 |
| 0.075 | 0.024 / 0.023 / 0.024 | 4.518 / 4.323 / 4.518 | 2.364 / 2.078 / 2.364 | 3.492 / 3.681 / 3.681 | 5.364 / 4.409 / 5.364 | 4.831 / 5.878 / 5.878 | 5.461 / 5.202 / 5.461 |
| 0.090 | 0.024 / 0.023 / 0.024 | 4.518 / 4.322 / 4.518 | 2.364 / 2.082 / 2.364 | 3.492 / 3.721 / 3.721 | 5.439 / 4.462 / 5.439 | 4.773 / 5.846 / 5.846 | 5.394 / 5.191 / 5.394 |
| 0.120 | 0.024 / 0.023 / 0.024 | 4.518 / 4.330 / 4.518 | 2.364 / 2.058 / 2.364 | 3.492 / 3.494 / 3.494 | 5.547 / 4.434 / 5.547 | 4.739 / 6.208 / 6.208 | 5.314 / 4.833 / 5.314 |

## Limits

The power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.

Total run time: 164 s.
