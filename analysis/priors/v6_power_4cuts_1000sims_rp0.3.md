Binary: release build of main 05116ef (built 2026-12-03 02:50 UTC); the command of the 1,283-name run with --sims 1000 only (rule 2 of Quality and Risk). VALIDATED by Quality and Risk 2026-12-03 (reproduced exactly on 05116ef); rank persistence 0.3 is the worse one and governs. Floor reading: 90.7% at 0.072 [88.7, 92.3] at 1,283 names, at or above 90%, a SMALL margin.

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

Links: the plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`; the record page `analysis/priors/walkforward_record_2026-12-01.md`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.

# Power of the walk-forward test

Command: `fa dcf walkforward-power --panel-synth --names 1000,1283 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.3 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --strengths 0.03,0.04,0.05,0.06,0.072,0.075,0.09,0.12 --sims 1000 --source-note amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags --out /tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/power1y/power_4c_1000sims_rp0.3.md`.

## Inputs

- Simulations for each strength and cell: 1000; placebo runs for each critical value: 500 in-cut (reused, once for each variant) and 500 persistent (own for each strength, pooled over 10 signal draws).
- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.
- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.
- Strengths (Spearman with the 3-year excess return inside each cut): [0.0, 0.03, 0.04, 0.05, 0.06, 0.072, 0.075, 0.09, 0.12]; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).
- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence 0.700 (Spearman between adjacent cuts; default for a test, not measured). Variant b decides.
- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut 0.049 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags); persistence of the return ranks of a company 0.300 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags); window 1.0 years, cuts 1.0 years apart, so the windows overlap by 0% (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags); share of companies present in adjacent cuts 0.979 (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags); rival Spearman with the 3-year excess 0.005, -0.048, -0.062 for the free cash flow yield, earnings yield and book to price (option or default; source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags).
- Counts of the cells: see each cell (source: amendment 1 (4 cuts, 2012-2015); 1,000 and 1,283 names; the command of the 1,283 run with --sims 1000 only (QA rule 2, 2026-12-03); rank persistence 0.3; V1 3 lags).
- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).
- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads "not computable"; no rule is changed to make it compute.

## Calibration check (read first)

Not run: no real points given. The cell 340 x 7 is printed first.

## Cell 1000 names x 4 cuts: 4000 points, 4 cuts, 4 with 3-year returns (run time 33 s)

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

## Cell 1283 names x 4 cuts: 5132 points, 4 cuts, 4 with 3-year returns (run time 68 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 0.9% [0.5, 1.7] (9/1000); its Wilson 95% interval overlaps 1% to 9% (the share itself is outside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 0.9% [0.5, 1.7] (9/1000) | 4.7% [3.6, 6.2] (47/1000) | 0.2% [0.1, 0.7] (2/1000) | 49.6% [46.5, 52.7] (496/1000) | 3.1% [2.2, 4.4] (31/1000) | 0.2% [0.1, 0.7] (2/1000) | 0.0% [0.0, 0.4] (0/1000) | -0.0003 | -0.0000 | 0.008, -0.051, -0.011 | -0.000 |
| 0.030 | 0.033 | 31.8% [29.0, 34.8] (318/1000) | 17.1% [14.9, 19.6] (171/1000) | 12.8% [10.9, 15.0] (128/1000) | 84.4% [82.0, 86.5] (844/1000) | 34.8% [31.9, 37.8] (348/1000) | 12.8% [10.9, 15.0] (128/1000) | 2.4% [1.6, 3.5] (24/1000) | 0.0313 | 0.0186 | 0.008, -0.051, -0.011 | -0.000 |
| 0.040 | 0.044 | 50.0% [46.9, 53.1] (500/1000) | 23.3% [20.8, 26.0] (233/1000) | 23.8% [21.3, 26.5] (238/1000) | 90.1% [88.1, 91.8] (901/1000) | 49.2% [46.1, 52.3] (492/1000) | 23.7% [21.2, 26.4] (237/1000) | 6.0% [4.7, 7.6] (60/1000) | 0.0413 | 0.0244 | 0.008, -0.051, -0.011 | 0.000 |
| 0.050 | 0.054 | 64.7% [61.7, 67.6] (647/1000) | 30.8% [28.0, 33.7] (308/1000) | 41.6% [38.6, 44.7] (416/1000) | 94.4% [92.8, 95.7] (944/1000) | 62.9% [59.9, 65.8] (629/1000) | 41.5% [38.5, 44.6] (415/1000) | 13.7% [11.7, 16.0] (137/1000) | 0.0513 | 0.0303 | 0.008, -0.051, -0.011 | 0.000 |
| 0.060 | 0.064 | 80.4% [77.8, 82.7] (804/1000) | 39.2% [36.2, 42.3] (392/1000) | 59.7% [56.6, 62.7] (597/1000) | 96.6% [95.3, 97.6] (966/1000) | 74.6% [71.8, 77.2] (746/1000) | 59.7% [56.6, 62.7] (597/1000) | 25.5% [22.9, 28.3] (255/1000) | 0.0612 | 0.0361 | 0.008, -0.051, -0.011 | 0.001 |
| 0.072 | 0.077 | 90.4% [88.4, 92.1] (904/1000) | 47.2% [44.1, 50.3] (472/1000) | 73.2% [70.4, 75.9] (732/1000) | 99.2% [98.4, 99.6] (992/1000) | 82.6% [80.1, 84.8] (826/1000) | 73.0% [70.2, 75.7] (730/1000) | 37.1% [34.2, 40.1] (371/1000) | 0.0732 | 0.0432 | 0.008, -0.051, -0.011 | 0.001 |
| 0.075 | 0.080 | 91.9% [90.0, 93.4] (919/1000) | 49.3% [46.2, 52.4] (493/1000) | 76.5% [73.8, 79.0] (765/1000) | 99.3% [98.6, 99.7] (993/1000) | 85.1% [82.8, 87.2] (851/1000) | 76.3% [73.6, 78.8] (763/1000) | 39.9% [36.9, 43.0] (399/1000) | 0.0762 | 0.0450 | 0.008, -0.051, -0.011 | 0.001 |
| 0.090 | 0.096 | 97.1% [95.9, 98.0] (971/1000) | 58.7% [55.6, 61.7] (587/1000) | 90.2% [88.2, 91.9] (902/1000) | 100.0% [99.6, 100.0] (1000/1000) | 91.8% [89.9, 93.3] (918/1000) | 89.5% [87.4, 91.3] (895/1000) | 54.1% [51.0, 57.2] (541/1000) | 0.0912 | 0.0538 | 0.008, -0.051, -0.011 | 0.002 |
| 0.120 | 0.127 | 100.0% [99.6, 100.0] (1000/1000) | 74.5% [71.7, 77.1] (745/1000) | 98.9% [98.0, 99.4] (989/1000) | 100.0% [99.6, 100.0] (1000/1000) | 98.5% [97.5, 99.1] (985/1000) | 98.5% [97.5, 99.1] (985/1000) | 73.6% [70.8, 76.2] (736/1000) | 0.1212 | 0.0713 | 0.008, -0.051, -0.011 | 0.004 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.060; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.072; V1+V2+V3 not reached.
Strength 0.000: V1 cluster t could not be computed in 1 of 1000 simulations (counted as no pass).

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.025 / 0.021 / 0.025 | 5.661 / 4.190 / 5.661 | 2.677 / 2.226 / 2.677 | 3.674 / 3.089 / 3.674 | 4.672 / 4.902 / 4.902 | 4.513 / 5.830 / 5.830 | 5.071 / 5.620 / 5.620 |
| 0.030 | 0.025 / 0.022 / 0.025 | 5.661 / 4.158 / 5.661 | 2.677 / 2.244 / 2.677 | 3.674 / 3.182 / 3.674 | 4.697 / 4.884 / 4.884 | 4.806 / 6.067 / 6.067 | 4.988 / 5.833 / 5.833 |
| 0.040 | 0.025 / 0.022 / 0.025 | 5.661 / 4.086 / 5.661 | 2.677 / 2.237 / 2.677 | 3.674 / 3.449 / 3.674 | 4.682 / 5.000 / 5.000 | 4.753 / 6.148 / 6.148 | 5.015 / 5.880 / 5.880 |
| 0.050 | 0.025 / 0.022 / 0.025 | 5.661 / 4.097 / 5.661 | 2.677 / 2.278 / 2.677 | 3.674 / 3.309 / 3.674 | 4.684 / 4.964 / 4.964 | 4.695 / 6.256 / 6.256 | 5.034 / 5.794 / 5.794 |
| 0.060 | 0.025 / 0.022 / 0.025 | 5.661 / 4.067 / 5.661 | 2.677 / 2.286 / 2.677 | 3.674 / 3.248 / 3.674 | 4.670 / 5.024 / 5.024 | 4.735 / 6.293 / 6.293 | 5.027 / 5.784 / 5.784 |
| 0.072 | 0.025 / 0.022 / 0.025 | 5.661 / 4.071 / 5.661 | 2.677 / 2.253 / 2.677 | 3.674 / 3.129 / 3.674 | 4.731 / 5.033 / 5.033 | 4.883 / 6.157 / 6.157 | 5.047 / 5.891 / 5.891 |
| 0.075 | 0.025 / 0.022 / 0.025 | 5.661 / 4.087 / 5.661 | 2.677 / 2.253 / 2.677 | 3.674 / 3.259 / 3.674 | 4.754 / 5.045 / 5.045 | 4.862 / 6.170 / 6.170 | 5.049 / 5.873 / 5.873 |
| 0.090 | 0.025 / 0.021 / 0.025 | 5.661 / 4.086 / 5.661 | 2.677 / 2.224 / 2.677 | 3.674 / 3.316 / 3.674 | 4.772 / 4.987 / 4.987 | 4.738 / 6.238 / 6.238 | 5.065 / 6.044 / 6.044 |
| 0.120 | 0.025 / 0.021 / 0.025 | 5.661 / 4.219 / 5.661 | 2.677 / 2.216 / 2.677 | 3.674 / 2.927 / 3.674 | 4.767 / 5.077 / 5.077 | 4.586 / 6.070 / 6.070 | 5.174 / 5.898 / 5.898 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.700)

Size check at strength 0: V1 pass share 1.3% [0.8, 2.2] (13/1000); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.3% [0.8, 2.2] (13/1000) | 3.8% [2.8, 5.2] (38/1000) | 0.8% [0.4, 1.6] (8/1000) | 42.7% [39.7, 45.8] (427/1000) | 7.2% [5.8, 9.0] (72/1000) | 0.8% [0.4, 1.6] (8/1000) | 0.1% [0.0, 0.6] (1/1000) | 0.0005 | 0.0007 | 0.008, -0.051, -0.011 | 0.699 |
| 0.030 | 0.032 | 31.6% [28.8, 34.5] (316/1000) | 13.7% [11.7, 16.0] (137/1000) | 15.2% [13.1, 17.6] (152/1000) | 76.6% [73.9, 79.1] (766/1000) | 35.4% [32.5, 38.4] (354/1000) | 15.2% [13.1, 17.6] (152/1000) | 3.2% [2.3, 4.5] (32/1000) | 0.0307 | 0.0185 | 0.008, -0.051, -0.011 | 0.699 |
| 0.040 | 0.042 | 49.8% [46.7, 52.9] (498/1000) | 17.9% [15.6, 20.4] (179/1000) | 23.8% [21.3, 26.5] (238/1000) | 85.0% [82.7, 87.1] (850/1000) | 48.9% [45.8, 52.0] (489/1000) | 23.8% [21.3, 26.5] (238/1000) | 5.9% [4.6, 7.5] (59/1000) | 0.0404 | 0.0242 | 0.008, -0.051, -0.011 | 0.699 |
| 0.050 | 0.052 | 67.3% [64.3, 70.1] (673/1000) | 24.4% [21.8, 27.2] (244/1000) | 37.2% [34.3, 40.2] (372/1000) | 89.0% [86.9, 90.8] (890/1000) | 63.2% [60.2, 66.1] (632/1000) | 37.2% [34.3, 40.2] (372/1000) | 11.1% [9.3, 13.2] (111/1000) | 0.0504 | 0.0301 | 0.008, -0.051, -0.011 | 0.698 |
| 0.060 | 0.063 | 81.8% [79.3, 84.1] (818/1000) | 34.1% [31.2, 37.1] (341/1000) | 53.5% [50.4, 56.6] (535/1000) | 93.2% [91.5, 94.6] (932/1000) | 73.2% [70.4, 75.9] (732/1000) | 53.5% [50.4, 56.6] (535/1000) | 21.0% [18.6, 23.6] (210/1000) | 0.0604 | 0.0360 | 0.008, -0.051, -0.011 | 0.698 |
| 0.072 | 0.075 | 90.7% [88.7, 92.3] (907/1000) | 40.5% [37.5, 43.6] (405/1000) | 69.8% [66.9, 72.6] (698/1000) | 96.6% [95.3, 97.6] (966/1000) | 85.7% [83.4, 87.7] (857/1000) | 69.8% [66.9, 72.6] (698/1000) | 30.0% [27.2, 32.9] (300/1000) | 0.0724 | 0.0430 | 0.008, -0.051, -0.011 | 0.697 |
| 0.075 | 0.079 | 92.6% [90.8, 94.1] (926/1000) | 46.9% [43.8, 50.0] (469/1000) | 73.5% [70.7, 76.1] (735/1000) | 97.4% [96.2, 98.2] (974/1000) | 87.5% [85.3, 89.4] (875/1000) | 73.5% [70.7, 76.1] (735/1000) | 36.1% [33.2, 39.1] (361/1000) | 0.0754 | 0.0448 | 0.008, -0.051, -0.011 | 0.697 |
| 0.090 | 0.094 | 98.0% [96.9, 98.7] (980/1000) | 48.5% [45.4, 51.6] (485/1000) | 87.3% [85.1, 89.2] (873/1000) | 99.0% [98.2, 99.5] (990/1000) | 93.4% [91.7, 94.8] (934/1000) | 87.3% [85.1, 89.2] (873/1000) | 43.8% [40.8, 46.9] (438/1000) | 0.0905 | 0.0536 | 0.008, -0.051, -0.011 | 0.696 |
| 0.120 | 0.126 | 99.8% [99.3, 99.9] (998/1000) | 76.1% [73.4, 78.6] (761/1000) | 98.4% [97.4, 99.0] (984/1000) | 99.7% [99.1, 99.9] (997/1000) | 99.3% [98.6, 99.7] (993/1000) | 98.4% [97.4, 99.0] (984/1000) | 75.6% [72.8, 78.2] (756/1000) | 0.1204 | 0.0712 | 0.008, -0.051, -0.011 | 0.693 |

Simulations for each row: 1000. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.059; V1+V2+V3 not reached.
90% strength by linear interpolation between the grid points: V1 0.071; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.024 / 0.027 / 0.027 | 5.119 / 5.206 / 5.206 | 2.561 / 1.914 / 2.561 | 3.550 / 3.457 / 3.550 | 5.191 / 4.974 / 5.191 | 4.794 / 6.413 / 6.413 | 5.876 / 5.684 / 5.876 |
| 0.030 | 0.024 / 0.027 / 0.027 | 5.119 / 5.164 / 5.164 | 2.561 / 1.949 / 2.561 | 3.550 / 3.793 / 3.793 | 5.095 / 5.048 / 5.095 | 4.645 / 6.811 / 6.811 | 5.821 / 5.559 / 5.821 |
| 0.040 | 0.024 / 0.027 / 0.027 | 5.119 / 5.183 / 5.183 | 2.561 / 1.943 / 2.561 | 3.550 / 4.101 / 4.101 | 5.222 / 4.962 / 5.222 | 4.691 / 6.879 / 6.879 | 5.687 / 5.568 / 5.687 |
| 0.050 | 0.024 / 0.027 / 0.027 | 5.119 / 5.213 / 5.213 | 2.561 / 1.937 / 2.561 | 3.550 / 4.080 / 4.080 | 5.176 / 4.989 / 5.176 | 4.728 / 7.102 / 7.102 | 5.577 / 5.610 / 5.610 |
| 0.060 | 0.024 / 0.027 / 0.027 | 5.119 / 5.233 / 5.233 | 2.561 / 1.921 / 2.561 | 3.550 / 3.808 / 3.808 | 5.114 / 5.080 / 5.114 | 4.628 / 7.002 / 7.002 | 5.404 / 5.596 / 5.596 |
| 0.072 | 0.024 / 0.027 / 0.027 | 5.119 / 5.255 / 5.255 | 2.561 / 1.913 / 2.561 | 3.550 / 3.997 / 3.997 | 5.041 / 5.164 / 5.164 | 4.614 / 7.073 / 7.073 | 5.423 / 5.518 / 5.518 |
| 0.075 | 0.024 / 0.027 / 0.027 | 5.119 / 5.245 / 5.245 | 2.561 / 1.912 / 2.561 | 3.550 / 3.767 / 3.767 | 4.999 / 5.197 / 5.197 | 4.574 / 7.096 / 7.096 | 5.415 / 5.544 / 5.544 |
| 0.090 | 0.024 / 0.026 / 0.026 | 5.119 / 5.235 / 5.235 | 2.561 / 1.903 / 2.561 | 3.550 / 4.378 / 4.378 | 5.037 / 5.206 / 5.206 | 4.631 / 7.140 / 7.140 | 5.473 / 5.670 / 5.670 |
| 0.120 | 0.024 / 0.026 / 0.026 | 5.119 / 5.294 / 5.294 | 2.561 / 1.875 / 2.561 | 3.550 / 3.780 / 3.780 | 5.193 / 5.317 / 5.317 | 4.645 / 7.222 / 7.222 | 5.319 / 5.665 / 5.665 |

## Limits

The power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.

Total run time: 101 s.
