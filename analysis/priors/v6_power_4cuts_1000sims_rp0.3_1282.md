Status: NOT VALIDATED. Recount after the F7 fix (the smallest blind count 1,283 -> 1,282). Binary: release build of 05116ef, the binary of the validated cells. The command of record with only --names 1000,1283 changed to 1000,1282 (and the --source-note text). The 1,000-name cell is identical to the earlier page.

Noise of the critical value (Quality and Risk, 2026-12-03): one name changes the V1 Newey-West critical value of variant b (the persistent 95th percentile from 500 placebo runs) from 5.255 (1,283 names) to 6.368 (1,282 names); the in-cut value is 5.119 against 4.489. The power of variant b moves from 90.7% / 92.6% to 85.0% / 87.3% at 0.072 / 0.075, and that of variant a from 90.4% / 91.9% to 96.1% / 97.1%. The Wilson intervals cover the 1,000 simulations only, not the noise of the panel and of the critical value. This single-panel cell and the 1,283 cell are noise and are not read (amendment 2 of the design, PR 454).

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

Links: the plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`; the record page `analysis/priors/walkforward_record_2026-12-01.md`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.

# Power of the walk-forward test

Command: `fa dcf walkforward-power --panel-synth --names 1000,1282 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.3 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --strengths 0.03,0.04,0.05,0.06,0.072,0.075,0.09,0.12 --sims 1000 --source-note amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags --out power_4c_1000sims_rp0.3_1282.md`.

## Inputs

- Simulations for each strength and cell: 1000; placebo runs for each critical value: 500 in-cut (reused, once for each variant) and 500 persistent (own for each strength, pooled over 10 signal draws).
- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.
- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.
- Strengths (Spearman with the 3-year excess return inside each cut): [0.0, 0.03, 0.04, 0.05, 0.06, 0.072, 0.075, 0.09, 0.12]; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).
- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence 0.700 (Spearman between adjacent cuts; default for a test, not measured). Variant b decides.
- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut 0.049 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags); persistence of the return ranks of a company 0.300 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags); window 1.0 years, cuts 1.0 years apart, so the windows overlap by 0% (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags); share of companies present in adjacent cuts 0.979 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags); rival Spearman with the 3-year excess 0.005, -0.048, -0.062 for the free cash flow yield, earnings yield and book to price (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags).
- Counts of the cells: see each cell (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,282 names; recount after the F7 scale-filter fix (smallest blind count 1,283 -> 1,282; only --names changed); rank persistence 0.3; V1 3 lags).
- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).
- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads "not computable"; no rule is changed to make it compute.

## Calibration check (read first)

Not run: no real points given. The cell 340 x 7 is printed first.

## Cell 1000 names x 4 cuts: 4000 points, 4 cuts, 4 with 3-year returns (run time 56 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 2.1% [1.4, 3.2] (21/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.1% [1.4, 3.2] (21/1000) | 5.6% [4.3, 7.2] (56/1000) | 1.1% [0.6, 2.0] (11/1000) | 79.0% [76.4, 81.4] (790/1000) | 42.4% [39.4, 45.5] (424/1000) | 1.1% [0.6, 2.0] (11/1000) | 0.0% [0.0, 0.4] (0/1000) | 0.0009 | 0.0009 | 0.007, -0.070, -0.092 | -0.001 |
| 0.030 | 0.031 | 31.3% [28.5, 34.2] (313/1000) | 14.5% [12.5, 16.8] (145/1000) | 15.5% [13.4, 17.9] (155/1000) | 95.4% [93.9, 96.5] (954/1000) | 68.8% [65.9, 71.6] (688/1000) | 14.4% [12.4, 16.7] (144/1000) | 3.1% [2.2, 4.4] (31/1000) | 0.0309 | 0.0178 | 0.007, -0.070, -0.092 | -0.000 |
| 0.040 | 0.042 | 50.3% [47.2, 53.4] (503/1000) | 19.7% [17.4, 22.3] (197/1000) | 30.7% [27.9, 33.6] (307/1000) | 97.7% [96.6, 98.5] (977/1000) | 77.1% [74.4, 79.6] (771/1000) | 29.5% [26.8, 32.4] (295/1000) | 7.0% [5.6, 8.8] (70/1000) | 0.0409 | 0.0234 | 0.007, -0.070, -0.092 | -0.000 |
| 0.050 | 0.052 | 67.4% [64.4, 70.2] (674/1000) | 24.9% [22.3, 27.7] (249/1000) | 49.3% [46.2, 52.4] (493/1000) | 98.3% [97.3, 98.9] (983/1000) | 82.8% [80.3, 85.0] (828/1000) | 47.6% [44.5, 50.7] (476/1000) | 13.9% [11.9, 16.2] (139/1000) | 0.0509 | 0.0290 | 0.007, -0.070, -0.092 | 0.000 |
| 0.060 | 0.063 | 80.6% [78.0, 82.9] (806/1000) | 30.7% [27.9, 33.6] (307/1000) | 69.7% [66.8, 72.5] (697/1000) | 99.0% [98.2, 99.5] (990/1000) | 87.4% [85.2, 89.3] (874/1000) | 66.6% [63.6, 69.5] (666/1000) | 22.8% [20.3, 25.5] (228/1000) | 0.0609 | 0.0346 | 0.007, -0.070, -0.092 | 0.001 |
| 0.072 | 0.075 | 90.2% [88.2, 91.9] (902/1000) | 38.0% [35.0, 41.0] (380/1000) | 85.1% [82.8, 87.2] (851/1000) | 99.7% [99.1, 99.9] (997/1000) | 92.9% [91.1, 94.3] (929/1000) | 82.2% [79.7, 84.4] (822/1000) | 33.1% [30.3, 36.1] (331/1000) | 0.0729 | 0.0414 | 0.007, -0.070, -0.092 | 0.001 |
| 0.075 | 0.079 | 91.7% [89.8, 93.3] (917/1000) | 40.7% [37.7, 43.8] (407/1000) | 87.6% [85.4, 89.5] (876/1000) | 99.9% [99.4, 100.0] (999/1000) | 94.3% [92.7, 95.6] (943/1000) | 85.7% [83.4, 87.7] (857/1000) | 36.4% [33.5, 39.4] (364/1000) | 0.0759 | 0.0430 | 0.007, -0.070, -0.092 | 0.001 |
| 0.090 | 0.094 | 96.5% [95.2, 97.5] (965/1000) | 51.6% [48.5, 54.7] (516/1000) | 95.3% [93.8, 96.4] (953/1000) | 99.9% [99.4, 100.0] (999/1000) | 97.5% [96.3, 98.3] (975/1000) | 94.2% [92.6, 95.5] (942/1000) | 49.5% [46.4, 52.6] (495/1000) | 0.0909 | 0.0515 | 0.007, -0.070, -0.092 | 0.002 |
| 0.120 | 0.126 | 99.4% [98.7, 99.7] (994/1000) | 69.2% [66.3, 72.0] (692/1000) | 99.9% [99.4, 100.0] (999/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.3% [98.6, 99.7] (993/1000) | 99.2% [98.4, 99.6] (992/1000) | 68.3% [65.4, 71.1] (683/1000) | 0.1209 | 0.0683 | 0.007, -0.070, -0.092 | 0.004 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.060; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.072; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 2 of 1000 simulations (counted as no pass).
Strength 0.030: V1 cluster t could not be computed in 2 of 1000 simulations (counted as no pass).
Strength 0.040: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.050: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.060: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.072: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.075: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.090: V1 cluster t could not be computed in 4 of 1000 simulations (counted as no pass).
Strength 0.120: V1 cluster t could not be computed in 4 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.025 / 0.026 / 0.026 | 4.932 / 3.980 / 4.932 | 2.541 / 2.018 / 2.541 | 3.487 / 3.582 / 3.582 | 5.070 / 3.831 / 5.070 | 4.135 / 6.246 / 6.246 | 4.442 / 5.520 / 5.520 |
| 0.030 | 0.025 / 0.028 / 0.028 | 4.932 / 4.027 / 4.932 | 2.541 / 2.022 / 2.541 | 3.487 / 3.224 / 3.487 | 4.994 / 3.781 / 4.994 | 4.136 / 6.177 / 6.177 | 4.387 / 5.689 / 5.689 |
| 0.040 | 0.025 / 0.027 / 0.027 | 4.932 / 4.034 / 4.932 | 2.541 / 2.014 / 2.541 | 3.487 / 3.214 / 3.487 | 4.827 / 3.668 / 4.827 | 4.225 / 6.120 / 6.120 | 4.383 / 5.675 / 5.675 |
| 0.050 | 0.025 / 0.027 / 0.027 | 4.932 / 4.085 / 4.932 | 2.541 / 2.026 / 2.541 | 3.487 / 3.281 / 3.487 | 4.627 / 3.679 / 4.627 | 4.316 / 6.228 / 6.228 | 4.332 / 5.711 / 5.711 |
| 0.060 | 0.025 / 0.027 / 0.027 | 4.932 / 4.080 / 4.932 | 2.541 / 2.035 / 2.541 | 3.487 / 3.188 / 3.487 | 4.504 / 3.752 / 4.504 | 4.359 / 6.270 / 6.270 | 4.340 / 5.800 / 5.800 |
| 0.072 | 0.025 / 0.027 / 0.027 | 4.932 / 4.088 / 4.932 | 2.541 / 2.037 / 2.541 | 3.487 / 3.433 / 3.487 | 4.422 / 3.792 / 4.422 | 4.381 / 6.307 / 6.307 | 4.259 / 5.689 / 5.689 |
| 0.075 | 0.025 / 0.027 / 0.027 | 4.932 / 4.107 / 4.932 | 2.541 / 2.045 / 2.541 | 3.487 / 3.379 / 3.487 | 4.397 / 3.785 / 4.397 | 4.385 / 6.331 / 6.331 | 4.283 / 5.658 / 5.658 |
| 0.090 | 0.025 / 0.027 / 0.027 | 4.932 / 4.103 / 4.932 | 2.541 / 2.055 / 2.541 | 3.487 / 3.197 / 3.487 | 4.404 / 3.805 / 4.404 | 4.460 / 6.273 / 6.273 | 4.314 / 5.590 / 5.590 |
| 0.120 | 0.025 / 0.027 / 0.027 | 4.932 / 4.234 / 4.932 | 2.541 / 2.047 / 2.541 | 3.487 / 3.587 / 3.587 | 4.459 / 4.231 / 4.459 | 4.570 / 6.238 / 6.238 | 4.346 / 5.779 / 5.779 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 1.2% [0.7, 2.1] (12/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.2% [0.7, 2.1] (12/1000) | 4.5% [3.4, 6.0] (45/1000) | 1.6% [1.0, 2.6] (16/1000) | 80.9% [78.3, 83.2] (809/1000) | 37.2% [34.3, 40.2] (372/1000) | 1.4% [0.8, 2.3] (14/1000) | 0.3% [0.1, 0.9] (3/1000) | 0.0005 | 0.0006 | 0.007, -0.070, -0.092 | 0.699 |
| 0.030 | 0.032 | 22.3% [19.8, 25.0] (223/1000) | 13.2% [11.2, 15.4] (132/1000) | 20.5% [18.1, 23.1] (205/1000) | 95.7% [94.3, 96.8] (957/1000) | 66.0% [63.0, 68.9] (660/1000) | 19.5% [17.2, 22.1] (195/1000) | 4.1% [3.0, 5.5] (41/1000) | 0.0312 | 0.0178 | 0.007, -0.070, -0.092 | 0.699 |
| 0.040 | 0.043 | 39.4% [36.4, 42.5] (394/1000) | 18.8% [16.5, 21.3] (188/1000) | 32.2% [29.4, 35.2] (322/1000) | 97.8% [96.7, 98.5] (978/1000) | 73.9% [71.1, 76.5] (739/1000) | 30.5% [27.7, 33.4] (305/1000) | 8.2% [6.7, 10.1] (82/1000) | 0.0412 | 0.0234 | 0.007, -0.070, -0.092 | 0.698 |
| 0.050 | 0.053 | 54.3% [51.2, 57.4] (543/1000) | 25.1% [22.5, 27.9] (251/1000) | 47.8% [44.7, 50.9] (478/1000) | 98.9% [98.0, 99.4] (989/1000) | 82.5% [80.0, 84.7] (825/1000) | 45.3% [42.2, 48.4] (453/1000) | 13.7% [11.7, 16.0] (137/1000) | 0.0511 | 0.0290 | 0.007, -0.070, -0.092 | 0.698 |
| 0.060 | 0.063 | 67.2% [64.2, 70.0] (672/1000) | 30.6% [27.8, 33.5] (306/1000) | 64.5% [61.5, 67.4] (645/1000) | 99.4% [98.7, 99.7] (994/1000) | 88.9% [86.8, 90.7] (889/1000) | 62.4% [59.4, 65.3] (624/1000) | 21.5% [19.1, 24.2] (215/1000) | 0.0611 | 0.0346 | 0.007, -0.070, -0.092 | 0.697 |
| 0.072 | 0.076 | 82.5% [80.0, 84.7] (825/1000) | 37.4% [34.5, 40.4] (374/1000) | 80.4% [77.8, 82.7] (804/1000) | 99.8% [99.3, 99.9] (998/1000) | 93.5% [91.8, 94.9] (935/1000) | 78.2% [75.5, 80.6] (782/1000) | 31.5% [28.7, 34.4] (315/1000) | 0.0731 | 0.0414 | 0.007, -0.070, -0.092 | 0.697 |
| 0.075 | 0.079 | 85.3% [83.0, 87.4] (853/1000) | 39.2% [36.2, 42.3] (392/1000) | 82.5% [80.0, 84.7] (825/1000) | 99.8% [99.3, 99.9] (998/1000) | 94.4% [92.8, 95.7] (944/1000) | 80.8% [78.2, 83.1] (808/1000) | 34.1% [31.2, 37.1] (341/1000) | 0.0761 | 0.0431 | 0.007, -0.070, -0.092 | 0.696 |
| 0.090 | 0.095 | 94.1% [92.5, 95.4] (941/1000) | 49.5% [46.4, 52.6] (495/1000) | 93.5% [91.8, 94.9] (935/1000) | 99.9% [99.4, 100.0] (999/1000) | 96.7% [95.4, 97.6] (967/1000) | 91.9% [90.0, 93.4] (919/1000) | 46.4% [43.3, 49.5] (464/1000) | 0.0911 | 0.0515 | 0.007, -0.070, -0.092 | 0.695 |
| 0.120 | 0.126 | 99.5% [98.8, 99.8] (995/1000) | 67.1% [64.1, 69.9] (671/1000) | 99.3% [98.6, 99.7] (993/1000) | 100.0% [99.6, 100.0] (1000/1000) | 98.9% [98.0, 99.4] (989/1000) | 98.4% [97.4, 99.0] (984/1000) | 66.2% [63.2, 69.1] (662/1000) | 0.1210 | 0.0682 | 0.007, -0.070, -0.092 | 0.693 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.070; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.083; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.026 / 0.031 / 0.031 | 5.474 / 5.472 / 5.474 | 2.731 / 1.938 / 2.731 | 3.706 / 3.570 / 3.706 | 4.656 / 4.354 / 4.656 | 4.739 / 5.835 / 5.835 | 4.216 / 5.972 / 5.972 |
| 0.030 | 0.026 / 0.031 / 0.031 | 5.474 / 5.314 / 5.474 | 2.731 / 1.959 / 2.731 | 3.706 / 3.786 / 3.786 | 4.633 / 4.323 / 4.633 | 4.617 / 5.902 / 5.902 | 4.141 / 5.831 / 5.831 |
| 0.040 | 0.026 / 0.031 / 0.031 | 5.474 / 5.309 / 5.474 | 2.731 / 1.959 / 2.731 | 3.706 / 3.626 / 3.706 | 4.664 / 4.423 / 4.664 | 4.516 / 5.932 / 5.932 | 4.167 / 5.790 / 5.790 |
| 0.050 | 0.026 / 0.031 / 0.031 | 5.474 / 5.498 / 5.498 | 2.731 / 1.959 / 2.731 | 3.706 / 3.624 / 3.706 | 4.700 / 4.503 / 4.700 | 4.453 / 5.915 / 5.915 | 4.275 / 5.689 / 5.689 |
| 0.060 | 0.026 / 0.031 / 0.031 | 5.474 / 5.827 / 5.827 | 2.731 / 1.958 / 2.731 | 3.706 / 3.601 / 3.706 | 4.699 / 4.576 / 4.699 | 4.428 / 5.868 / 5.868 | 4.265 / 5.640 / 5.640 |
| 0.072 | 0.026 / 0.031 / 0.031 | 5.474 / 5.800 / 5.800 | 2.731 / 1.949 / 2.731 | 3.706 / 3.525 / 3.706 | 4.705 / 4.624 / 4.705 | 4.452 / 5.834 / 5.834 | 4.384 / 5.648 / 5.648 |
| 0.075 | 0.026 / 0.031 / 0.031 | 5.474 / 5.766 / 5.766 | 2.731 / 1.962 / 2.731 | 3.706 / 3.426 / 3.706 | 4.728 / 4.628 / 4.728 | 4.471 / 5.839 / 5.839 | 4.384 / 5.675 / 5.675 |
| 0.090 | 0.026 / 0.031 / 0.031 | 5.474 / 5.727 / 5.727 | 2.731 / 1.957 / 2.731 | 3.706 / 3.229 / 3.706 | 4.773 / 4.702 / 4.773 | 4.528 / 5.966 / 5.966 | 4.451 / 5.811 / 5.811 |
| 0.120 | 0.026 / 0.031 / 0.031 | 5.474 / 5.399 / 5.474 | 2.731 / 1.956 / 2.731 | 3.706 / 3.498 / 3.706 | 4.699 / 4.787 / 4.787 | 4.504 / 6.193 / 6.193 | 4.630 / 6.079 / 6.079 |

## Cell 1282 names x 4 cuts: 5128 points, 4 cuts, 4 with 3-year returns (run time 64 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.5% [0.9, 2.5] (15/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.5% [0.9, 2.5] (15/1000) | 4.5% [3.4, 6.0] (45/1000) | 0.7% [0.3, 1.4] (7/1000) | 45.2% [42.1, 48.3] (452/1000) | 29.3% [26.6, 32.2] (293/1000) | 0.7% [0.3, 1.4] (7/1000) | 0.0% [0.0, 0.4] (0/1000) | -0.0000 | -0.0003 | 0.012, -0.040, -0.030 | 0.000 |
| 0.030 | 0.031 | 37.1% [34.2, 40.1] (371/1000) | 18.2% [15.9, 20.7] (182/1000) | 19.0% [16.7, 21.5] (190/1000) | 83.0% [80.5, 85.2] (830/1000) | 66.4% [63.4, 69.3] (664/1000) | 16.5% [14.3, 18.9] (165/1000) | 5.0% [3.8, 6.5] (50/1000) | 0.0297 | 0.0170 | 0.012, -0.040, -0.030 | 0.001 |
| 0.040 | 0.042 | 56.8% [53.7, 59.8] (568/1000) | 21.6% [19.2, 24.3] (216/1000) | 34.0% [31.1, 37.0] (340/1000) | 91.7% [89.8, 93.3] (917/1000) | 77.3% [74.6, 79.8] (773/1000) | 31.2% [28.4, 34.1] (312/1000) | 9.5% [7.8, 11.5] (95/1000) | 0.0397 | 0.0228 | 0.012, -0.040, -0.030 | 0.001 |
| 0.050 | 0.052 | 77.2% [74.5, 79.7] (772/1000) | 28.2% [25.5, 31.1] (282/1000) | 53.5% [50.4, 56.6] (535/1000) | 95.5% [94.0, 96.6] (955/1000) | 83.9% [81.5, 86.0] (839/1000) | 49.8% [46.7, 52.9] (498/1000) | 17.8% [15.6, 20.3] (178/1000) | 0.0497 | 0.0286 | 0.012, -0.040, -0.030 | 0.001 |
| 0.060 | 0.062 | 88.9% [86.8, 90.7] (889/1000) | 30.2% [27.4, 33.1] (302/1000) | 68.4% [65.5, 71.2] (684/1000) | 97.9% [96.8, 98.6] (979/1000) | 89.5% [87.4, 91.3] (895/1000) | 64.7% [61.7, 67.6] (647/1000) | 22.0% [19.5, 24.7] (220/1000) | 0.0597 | 0.0344 | 0.012, -0.040, -0.030 | 0.001 |
| 0.072 | 0.075 | 96.1% [94.7, 97.1] (961/1000) | 42.3% [39.3, 45.4] (423/1000) | 84.8% [82.4, 86.9] (848/1000) | 99.4% [98.7, 99.7] (994/1000) | 95.2% [93.7, 96.4] (952/1000) | 82.4% [79.9, 84.6] (824/1000) | 36.6% [33.7, 39.6] (366/1000) | 0.0717 | 0.0414 | 0.012, -0.040, -0.030 | 0.002 |
| 0.075 | 0.078 | 97.1% [95.9, 98.0] (971/1000) | 43.1% [40.1, 46.2] (431/1000) | 88.2% [86.1, 90.1] (882/1000) | 99.5% [98.8, 99.8] (995/1000) | 96.4% [95.1, 97.4] (964/1000) | 86.5% [84.2, 88.5] (865/1000) | 38.6% [35.6, 41.7] (386/1000) | 0.0747 | 0.0431 | 0.012, -0.040, -0.030 | 0.002 |
| 0.090 | 0.094 | 99.2% [98.4, 99.6] (992/1000) | 53.1% [50.0, 56.2] (531/1000) | 96.2% [94.8, 97.2] (962/1000) | 99.9% [99.4, 100.0] (999/1000) | 98.9% [98.0, 99.4] (989/1000) | 95.6% [94.1, 96.7] (956/1000) | 51.4% [48.3, 54.5] (514/1000) | 0.0897 | 0.0518 | 0.012, -0.040, -0.030 | 0.003 |
| 0.120 | 0.125 | 99.7% [99.1, 99.9] (997/1000) | 78.5% [75.8, 80.9] (785/1000) | 99.9% [99.4, 100.0] (999/1000) | 100.0% [99.6, 100.0] (1000/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.9% [99.4, 100.0] (999/1000) | 78.2% [75.5, 80.6] (782/1000) | 0.1197 | 0.0692 | 0.012, -0.040, -0.030 | 0.005 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.052; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.062; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.030: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.040: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.050: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.060: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.072: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.075: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.090: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).
Strength 0.120: V1 cluster t could not be computed in 3 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.022 / 0.025 / 0.025 | 4.605 / 4.778 / 4.778 | 2.212 / 2.421 / 2.421 | 3.228 / 3.673 / 3.673 | 3.723 / 5.175 / 5.175 | 5.144 / 5.112 / 5.144 | 3.916 / 5.019 / 5.019 |
| 0.030 | 0.022 / 0.025 / 0.025 | 4.605 / 4.780 / 4.780 | 2.212 / 2.423 / 2.423 | 3.228 / 3.530 / 3.530 | 3.918 / 4.976 / 4.976 | 5.127 / 5.184 / 5.184 | 3.971 / 5.053 / 5.053 |
| 0.040 | 0.022 / 0.025 / 0.025 | 4.605 / 4.688 / 4.688 | 2.212 / 2.406 / 2.406 | 3.228 / 3.806 / 3.806 | 3.923 / 4.954 / 4.954 | 5.075 / 5.090 / 5.090 | 3.944 / 5.109 / 5.109 |
| 0.050 | 0.022 / 0.025 / 0.025 | 4.605 / 4.721 / 4.721 | 2.212 / 2.356 / 2.356 | 3.228 / 3.662 / 3.662 | 4.063 / 4.951 / 4.951 | 4.990 / 5.118 / 5.118 | 4.007 / 5.135 / 5.135 |
| 0.060 | 0.022 / 0.024 / 0.024 | 4.605 / 4.734 / 4.734 | 2.212 / 2.380 / 2.380 | 3.228 / 4.148 / 4.148 | 4.016 / 4.932 / 4.932 | 5.047 / 5.120 / 5.120 | 4.029 / 5.176 / 5.176 |
| 0.072 | 0.022 / 0.024 / 0.024 | 4.605 / 4.770 / 4.770 | 2.212 / 2.374 / 2.374 | 3.228 / 3.825 / 3.825 | 3.981 / 4.944 / 4.944 | 4.933 / 5.180 / 5.180 | 3.999 / 5.131 / 5.131 |
| 0.075 | 0.022 / 0.024 / 0.024 | 4.605 / 4.793 / 4.793 | 2.212 / 2.378 / 2.378 | 3.228 / 3.842 / 3.842 | 3.978 / 4.942 / 4.942 | 4.927 / 5.234 / 5.234 | 3.997 / 5.109 / 5.109 |
| 0.090 | 0.022 / 0.025 / 0.025 | 4.605 / 4.699 / 4.699 | 2.212 / 2.350 / 2.350 | 3.228 / 4.002 / 4.002 | 3.976 / 4.933 / 4.933 | 4.832 / 5.422 / 5.422 | 4.001 / 5.183 / 5.183 |
| 0.120 | 0.022 / 0.025 / 0.025 | 4.605 / 4.670 / 4.670 | 2.212 / 2.390 / 2.390 | 3.228 / 3.712 / 3.712 | 4.041 / 4.927 / 4.927 | 4.827 / 5.668 / 5.668 | 4.062 / 5.070 / 5.070 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 1.8% [1.1, 2.8] (18/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.8% [1.1, 2.8] (18/1000) | 3.4% [2.4, 4.7] (34/1000) | 1.4% [0.8, 2.3] (14/1000) | 47.7% [44.6, 50.8] (477/1000) | 24.5% [21.9, 27.3] (245/1000) | 0.8% [0.4, 1.6] (8/1000) | 0.1% [0.0, 0.6] (1/1000) | 0.0009 | 0.0003 | 0.012, -0.040, -0.030 | 0.700 |
| 0.030 | 0.031 | 26.9% [24.2, 29.7] (269/1000) | 15.1% [13.0, 17.5] (151/1000) | 17.2% [15.0, 19.7] (172/1000) | 85.9% [83.6, 87.9] (859/1000) | 61.3% [58.2, 64.3] (613/1000) | 13.3% [11.3, 15.5] (133/1000) | 2.7% [1.9, 3.9] (27/1000) | 0.0309 | 0.0178 | 0.012, -0.040, -0.030 | 0.699 |
| 0.040 | 0.042 | 45.5% [42.4, 48.6] (455/1000) | 20.6% [18.2, 23.2] (206/1000) | 29.4% [26.7, 32.3] (294/1000) | 91.5% [89.6, 93.1] (915/1000) | 70.2% [67.3, 73.0] (702/1000) | 24.6% [22.0, 27.4] (246/1000) | 6.9% [5.5, 8.6] (69/1000) | 0.0409 | 0.0236 | 0.012, -0.040, -0.030 | 0.699 |
| 0.050 | 0.052 | 62.5% [59.5, 65.4] (625/1000) | 27.3% [24.6, 30.1] (273/1000) | 45.6% [42.5, 48.7] (456/1000) | 94.8% [93.2, 96.0] (948/1000) | 80.7% [78.1, 83.0] (807/1000) | 42.3% [39.3, 45.4] (423/1000) | 14.1% [12.1, 16.4] (141/1000) | 0.0509 | 0.0294 | 0.012, -0.040, -0.030 | 0.699 |
| 0.060 | 0.063 | 75.1% [72.3, 77.7] (751/1000) | 34.7% [31.8, 37.7] (347/1000) | 61.1% [58.0, 64.1] (611/1000) | 97.9% [96.8, 98.6] (979/1000) | 87.2% [85.0, 89.1] (872/1000) | 57.7% [54.6, 60.7] (577/1000) | 23.1% [20.6, 25.8] (231/1000) | 0.0609 | 0.0352 | 0.012, -0.040, -0.030 | 0.698 |
| 0.072 | 0.075 | 85.0% [82.7, 87.1] (850/1000) | 41.8% [38.8, 44.9] (418/1000) | 74.8% [72.0, 77.4] (748/1000) | 98.9% [98.0, 99.4] (989/1000) | 92.8% [91.0, 94.2] (928/1000) | 73.1% [70.3, 75.8] (731/1000) | 32.7% [29.9, 35.7] (327/1000) | 0.0729 | 0.0421 | 0.012, -0.040, -0.030 | 0.697 |
| 0.075 | 0.079 | 87.3% [85.1, 89.2] (873/1000) | 44.0% [41.0, 47.1] (440/1000) | 77.8% [75.1, 80.3] (778/1000) | 99.1% [98.3, 99.5] (991/1000) | 93.2% [91.5, 94.6] (932/1000) | 75.6% [72.8, 78.2] (756/1000) | 35.3% [32.4, 38.3] (353/1000) | 0.0759 | 0.0439 | 0.012, -0.040, -0.030 | 0.697 |
| 0.090 | 0.094 | 94.7% [93.1, 95.9] (947/1000) | 53.5% [50.4, 56.6] (535/1000) | 89.1% [87.0, 90.9] (891/1000) | 99.4% [98.7, 99.7] (994/1000) | 96.8% [95.5, 97.7] (968/1000) | 87.4% [85.2, 89.3] (874/1000) | 48.1% [45.0, 51.2] (481/1000) | 0.0909 | 0.0526 | 0.012, -0.040, -0.030 | 0.696 |
| 0.120 | 0.126 | 99.2% [98.4, 99.6] (992/1000) | 70.1% [67.2, 72.9] (701/1000) | 98.7% [97.8, 99.2] (987/1000) | 100.0% [99.6, 100.0] (1000/1000) | 99.9% [99.4, 100.0] (999/1000) | 98.6% [97.7, 99.2] (986/1000) | 69.3% [66.4, 72.1] (693/1000) | 0.1209 | 0.0700 | 0.012, -0.040, -0.030 | 0.693 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.066; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.080; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.023 / 0.029 / 0.029 | 4.489 / 6.422 / 6.422 | 2.375 / 2.301 / 2.375 | 3.496 / 4.139 / 4.139 | 4.632 / 5.975 / 5.975 | 4.896 / 5.105 / 5.105 | 4.030 / 5.606 / 5.606 |
| 0.030 | 0.023 / 0.030 / 0.030 | 4.489 / 6.435 / 6.435 | 2.375 / 2.226 / 2.375 | 3.496 / 3.838 / 3.838 | 4.383 / 5.963 / 5.963 | 4.804 / 4.947 / 4.947 | 4.067 / 5.558 / 5.558 |
| 0.040 | 0.023 / 0.030 / 0.030 | 4.489 / 6.448 / 6.448 | 2.375 / 2.216 / 2.375 | 3.496 / 3.940 / 3.940 | 4.393 / 5.972 / 5.972 | 4.741 / 4.932 / 4.932 | 4.092 / 5.602 / 5.602 |
| 0.050 | 0.023 / 0.030 / 0.030 | 4.489 / 6.397 / 6.397 | 2.375 / 2.212 / 2.375 | 3.496 / 3.907 / 3.907 | 4.400 / 5.857 / 5.857 | 4.683 / 5.031 / 5.031 | 4.126 / 5.594 / 5.594 |
| 0.060 | 0.023 / 0.030 / 0.030 | 4.489 / 6.423 / 6.423 | 2.375 / 2.183 / 2.375 | 3.496 / 3.933 / 3.933 | 4.340 / 5.813 / 5.813 | 4.673 / 5.008 / 5.008 | 4.107 / 5.521 / 5.521 |
| 0.072 | 0.023 / 0.030 / 0.030 | 4.489 / 6.368 / 6.368 | 2.375 / 2.154 / 2.375 | 3.496 / 4.051 / 4.051 | 4.360 / 5.900 / 5.900 | 4.629 / 5.106 / 5.106 | 4.161 / 5.512 / 5.512 |
| 0.075 | 0.023 / 0.030 / 0.030 | 4.489 / 6.360 / 6.360 | 2.375 / 2.146 / 2.375 | 3.496 / 3.982 / 3.982 | 4.328 / 5.916 / 5.916 | 4.607 / 5.153 / 5.153 | 4.160 / 5.546 / 5.546 |
| 0.090 | 0.023 / 0.030 / 0.030 | 4.489 / 6.343 / 6.343 | 2.375 / 2.130 / 2.375 | 3.496 / 4.074 / 4.074 | 4.293 / 5.877 / 5.877 | 4.593 / 5.214 / 5.214 | 4.245 / 5.500 / 5.500 |
| 0.120 | 0.023 / 0.030 / 0.030 | 4.489 / 6.315 / 6.315 | 2.375 / 2.135 / 2.375 | 3.496 / 4.279 / 4.279 | 4.368 / 5.929 / 5.929 | 4.597 / 5.276 / 5.276 | 4.278 / 5.473 / 5.473 |

## Limits

The power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.

Total run time: 121 s.
