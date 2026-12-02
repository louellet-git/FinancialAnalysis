Validation note (2026-12-02, Quality and Risk, PASS-WITH-NOTES on the numbers, VALIDATED; text added, numbers not regenerated; a validator ran the page again and every power row, critical value, 80% strength, calibration value and size check was byte-identical):
- Reading: the M2 test of record (S&P 500, 7 cuts) had about 7.5% power to detect an effect of the measured size (a rank correlation of 0.03), and it reaches 80% power only at about 0.13. So it could not detect an effect of that size: its FAIL is not evidence that the model has no edge, nor that it has one. With about 1,500 to 2,500 names and 7 to 11 cuts, V1 alone reaches 80% at about 0.04 to 0.07 (a size scenario on inputs matched to survivors, not a forecast of M1 or M3).
- MAJ-1: in the synthetic cells the rivals are drawn once for each panel, the printed rival Spearman is that of the first panel (cell 340 x 7: free cash flow yield 0.086 against a target of 0.007), and the calibration check covers V1 only. The V3 and V1+V2+V3 columns of the synthetic cells (for example 0.098 and 0.070) use one rival draw for each panel and are not calibrated against the real points: read them as rough. The real-points rows use the real rivals and are not affected.
- MIN-1: the calibration check tests that the two Wilson 95% intervals (cell 340 x 7 and real points, V1, variant b) overlap; it is not "inside the binomial interval". The weakest point is strength 0.03: the cell runs high at 0.02 to 0.05, so the cell power is slightly high at weak strengths.
- MIN-2: the factor_share row uses 6 cuts (not "6 cut pairs"); the rank_persist row uses the cuts 2017 to 2022 (not 2017 to 2023).
- MIN-3: "weight a" is the weight of the normal score of the return rank in the synthetic signal `a z + sqrt(1 - a^2) e`, set so that the mean realised Spearman equals the strength (`docs/models/walkforward-power.md`, item 1).
- The cells with 2,500 names are a size scenario only: their inputs are matched to S&P 500 survivors of 2017 to 2023, not to the M3 cuts (2001 to 2008 and 2014 to 2016, with the 2008 crash and a lower presence).
- At strength 0 the rivals often win (V3 earnings yield 14% to 22%, book to price 38% to 47% in cell 340 x 7) because the rivals correlate negatively with the return, not because of a size error.
- Real points: 2,388 in 7 cuts (the record counts); 2,018 of them have a 3-year return.
- Paths: the store path and the output path of the command line were replaced by neutral text (also in the .log); nothing else in the run output was changed.

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

Links: the plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`; the record page `analysis/priors/walkforward_record_2026-12-01.md`; the design (version 5, frozen) `analysis/priors/walk_forward_design_2026-11-30.md`.

# Power of the walk-forward test

Command: `fa dcf walkforward-power --real-cuts 2017..2023 --cache <store at 5db94b0> --tickers-file rust/mapcheck/universe/sp500.txt --panel-synth --names 340,1500,2500 --cuts 3,7,11 --source-note store 5db94b0 (the store commit of the run of record); code b9acb85 (main after PR 416); universe sp500.txt --out walkforward_power_2026-12-02.md`.

## Inputs

- Simulations for each strength and cell: 200; placebo runs for each critical value: 500 in-cut (reused, once for each variant) and 500 persistent (own for each strength, pooled over 10 signal draws).
- Size check: STOP only if the Wilson 95% interval of the strength-0 V1 pass share lies wholly outside 1% to 9%; otherwise the share and its interval are printed and the page continues.
- Amendments: the plan was amended before any run on the real points (plan section 7) after a demo on a synthetic panel that is not a cell of the plan. The demo is the cause of the amendments, not a result.
- Strengths (Spearman with the 3-year excess return inside each cut): [0.0, 0.02, 0.03, 0.05, 0.08, 0.1, 0.15]; then, in variant b of the cell 340 x 7 only, 4 strengths evenly spaced between the two grid strengths that bracket 80% power of V1 (used only for the 80% strength).
- Variant a: new noise in each cut. Variant b: the noise of a company keeps the persistence 0.810 (Spearman between adjacent cuts; measured on the real points: the mean Spearman of P50 / price for the same companies between adjacent cuts). Variant b decides.
- Synthetic panel inputs (each with its source): common factor share of the return variance of a cut 0.049 (matched to the real points, see the calibration section); persistence of the return ranks of a company 0.638 (matched to the real points, see the calibration section); window 3.0 years, cuts 1.0 years apart, so the windows overlap by 67% (source: store 5db94b0 (the store commit of the run of record); code b9acb85 (main after PR 416); universe sp500.txt); share of companies present in adjacent cuts 0.979 (matched to the real points, see the calibration section); rival Spearman with the 3-year excess 0.005, -0.048, -0.062 for the free cash flow yield, earnings yield and book to price (matched to the real points, see the calibration section).
- Real points: 2388 points in 7 cuts, read from the store with the public functions of `fa dcf walkforward`. The real P50 / price is read only for its persistence statistic.
- Store commit: 5db94b045b9d380943da145ffe02970a70f41fb8 (store, clean).
- Code commit: b9acb85db4c532950c88acaafc177688660a57e4 (code, clean).
- Measured persistence of the real P50 / price between adjacent cuts: 0.8103; persistence used for variant b: 0.8103.
- Counts for each cut (to compare with the record page): 2017: 323 with a model, 323 with a 1-year return, 323 with a 3-year return; 2018: 334 with a model, 334 with a 1-year return, 334 with a 3-year return; 2019: 341 with a model, 341 with a 1-year return, 341 with a 3-year return; 2020: 338 with a model, 338 with a 1-year return, 338 with a 3-year return; 2021: 346 with a model, 346 with a 1-year return, 346 with a 3-year return; 2022: 349 with a model, 349 with a 1-year return, 336 with a 3-year return; 2023: 357 with a model, 357 with a 1-year return, 0 with a 3-year return.
- Counts of the cells: see each cell (source: store 5db94b0 (the store commit of the run of record); code b9acb85 (main after PR 416); universe sp500.txt).
- Tie rule: the synthetic signal is continuous (no ties in the score); the returns and the rivals are ranked with the average rank for equal values, as in the frozen test. The reuse of the in-cut critical values is exact only with no ties; it holds here (the real points are not used as a score: the score is always the synthetic signal).
- Pass rules: the frozen rules of design version 5 (`evaluate`, `v1_pass`, `v2_pass`, `v3_beaten`); S and B are not about the signal and are not simulated. A condition that cannot be computed reads "not computable"; no rule is changed to make it compute.

## Calibration of the synthetic panel by matching (plan section 7, amendment 6)

Done once, before any power number. Each statistic is computed by the same code on the real points (the V1 sample: points with a 3-year excess return; cuts 2017 to 2023) and on the synthetic panel of 340 names x 7 cuts (6 with 3-year returns): the mean over 20 panels with the seeds 1 to 20. Each input is searched by bisection in its range, in the order presence, date factor, rank persistence, rivals, then one second pass in the same order. A match is accepted at an absolute residual (synthetic less real) of at most 0.005. No statistic reads the real P50 / price. The matched inputs are used for all synthetic cells; only the counts (names, cuts, cuts with 3-year returns) of a cell change. Filing month: `YYYY-MM` of `Pt::day`, the same function for real and synthetic points (a synthetic point has the day number of a date in its filing month).

| Input | Definition of the statistic | Real value | Synthetic value | Input set | Residual | Result | Source cuts (parts used) | Default replaced |
|---|---|---|---|---|---|---|---|---|
| presence | mean over adjacent cut pairs of (companies with a point in cut c and in cut c + 1) / (companies with a point in cut c) | 0.9789 | 0.9786 | 0.9785 | -0.0002 | matched | cuts 2017 to 2023: 6 cut pairs / cuts | 0.850 |
| factor_share | inside each cut, the share of the variance of the 3-year excess return that the means of the filing-month groups explain (between-group variance / total variance), mean over the cuts | 0.0374 | 0.0376 | 0.0492 | +0.0002 | matched | cuts 2017 to 2023: 6 cut pairs / cuts | 0.200 |
| rank_persist | mean Spearman correlation of the 3-year excess return of the same companies between adjacent cuts | 0.6387 | 0.6387 | 0.6383 | -0.0000 | matched | cuts 2017 to 2023: 5 cut pairs / cuts | 0.300 |
| rival_rho (free cash flow yield) | mean over the cuts of the Spearman correlation of the rival with the 3-year excess return | 0.0073 | 0.0074 | 0.0055 | +0.0001 | matched | cuts 2017 to 2023: 6 cuts | 0.020 |
| rival_rho (earnings yield) | mean over the cuts of the Spearman correlation of the rival with the 3-year excess return | -0.0378 | -0.0376 | -0.0477 | +0.0002 | matched | cuts 2017 to 2023: 6 cuts | 0.020 |
| rival_rho (book to price) | mean over the cuts of the Spearman correlation of the rival with the 3-year excess return | -0.0658 | -0.0660 | -0.0617 | -0.0002 | matched | cuts 2017 to 2023: 6 cuts | 0.020 |

Date factor: the filing months of one cut share most of their 3-year window, so this statistic is small even for a large factor; t11 recovers 0.232 for a true 0.3.


## Calibration check (read first)

Calibration check: the V1 power of the cell 340 names x 7 cuts is inside the binomial interval of the V1 power on the real points at all 7 common strengths (variant b).

## Real points (2388 points, 7 cuts, 6 with 3-year returns; run time 14 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.5% [0.5, 4.3] (3/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.5% [0.5, 4.3] (3/200) | 3.0% [1.4, 6.4] (6/200) | 0.0% [0.0, 1.9] (0/200) | 2.0% [0.8, 5.0] (4/200) | 3.0% [1.4, 6.4] (6/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0005 | -0.0002 | 0.007, -0.038, -0.066 | -0.001 |
| 0.020 | 0.019 | 10.0% [6.6, 14.9] (20/200) | 5.0% [2.7, 9.0] (10/200) | 0.5% [0.1, 2.8] (1/200) | 3.0% [1.4, 6.4] (6/200) | 3.5% [1.7, 7.0] (7/200) | 0.5% [0.1, 2.8] (1/200) | 0.0% [0.0, 1.9] (0/200) | 0.0177 | 0.0110 | 0.007, -0.038, -0.066 | -0.001 |
| 0.030 | 0.029 | 18.0% [13.3, 23.9] (36/200) | 7.0% [4.2, 11.4] (14/200) | 1.5% [0.5, 4.3] (3/200) | 3.0% [1.4, 6.4] (6/200) | 7.0% [4.2, 11.4] (14/200) | 1.5% [0.5, 4.3] (3/200) | 0.0% [0.0, 1.9] (0/200) | 0.0276 | 0.0171 | 0.007, -0.038, -0.066 | -0.001 |
| 0.050 | 0.050 | 45.5% [38.7, 52.4] (91/200) | 15.5% [11.1, 21.2] (31/200) | 6.5% [3.8, 10.8] (13/200) | 6.5% [3.8, 10.8] (13/200) | 13.5% [9.4, 18.9] (27/200) | 5.0% [2.7, 9.0] (10/200) | 1.0% [0.3, 3.6] (2/200) | 0.0475 | 0.0293 | 0.007, -0.038, -0.066 | 0.000 |
| 0.080 | 0.082 | 76.0% [69.6, 81.4] (152/200) | 34.5% [28.3, 41.3] (69/200) | 15.5% [11.1, 21.2] (31/200) | 20.0% [15.0, 26.1] (40/200) | 29.0% [23.2, 35.6] (58/200) | 13.5% [9.4, 18.9] (27/200) | 3.5% [1.7, 7.0] (7/200) | 0.0775 | 0.0477 | 0.007, -0.038, -0.066 | 0.003 |
| 0.100 | 0.103 | 91.0% [86.2, 94.2] (182/200) | 43.5% [36.8, 50.4] (87/200) | 28.0% [22.2, 34.6] (56/200) | 39.5% [33.0, 46.4] (79/200) | 43.5% [36.8, 50.4] (87/200) | 28.0% [22.2, 34.6] (56/200) | 14.5% [10.3, 20.0] (29/200) | 0.0975 | 0.0601 | 0.007, -0.038, -0.066 | 0.005 |
| 0.150 | 0.155 | 99.5% [97.2, 99.9] (199/200) | 74.0% [67.5, 79.6] (148/200) | 82.0% [76.1, 86.7] (164/200) | 78.5% [72.3, 83.6] (157/200) | 85.0% [79.4, 89.3] (170/200) | 77.0% [70.7, 82.3] (154/200) | 58.5% [51.6, 65.1] (117/200) | 0.1476 | 0.0908 | 0.007, -0.038, -0.066 | 0.013 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.085; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.036 / 0.038 / 0.038 | 3.013 / 3.348 / 3.348 | 1.792 / 2.038 / 2.038 | 2.424 / 2.257 / 2.424 | 3.134 / 3.431 / 3.431 | 3.963 / 3.311 / 3.963 | 3.591 / 3.990 / 3.990 |
| 0.020 | 0.036 / 0.038 / 0.038 | 3.013 / 3.407 / 3.407 | 1.792 / 2.056 / 2.056 | 2.424 / 2.355 / 2.424 | 3.285 / 3.374 / 3.374 | 3.841 / 3.333 / 3.841 | 3.660 / 4.010 / 4.010 |
| 0.030 | 0.036 / 0.038 / 0.038 | 3.013 / 3.342 / 3.342 | 1.792 / 2.073 / 2.073 | 2.424 / 2.432 / 2.432 | 3.250 / 3.386 / 3.386 | 3.760 / 3.288 / 3.760 | 3.714 / 3.960 / 3.960 |
| 0.050 | 0.036 / 0.038 / 0.038 | 3.013 / 3.346 / 3.346 | 1.792 / 2.090 / 2.090 | 2.424 / 2.413 / 2.424 | 3.117 / 3.478 / 3.478 | 3.842 / 3.303 / 3.842 | 3.632 / 4.027 / 4.027 |
| 0.080 | 0.036 / 0.038 / 0.038 | 3.013 / 3.426 / 3.426 | 1.792 / 1.991 / 1.991 | 2.424 / 2.366 / 2.424 | 3.207 / 3.513 / 3.513 | 3.704 / 3.174 / 3.704 | 3.608 / 3.846 / 3.846 |
| 0.100 | 0.036 / 0.038 / 0.038 | 3.013 / 3.543 / 3.543 | 1.792 / 1.926 / 1.926 | 2.424 / 2.321 / 2.424 | 3.192 / 3.619 / 3.619 | 3.459 / 3.399 / 3.459 | 3.685 / 3.880 / 3.880 |
| 0.150 | 0.036 / 0.038 / 0.038 | 3.013 / 3.496 / 3.496 | 1.792 / 1.991 / 1.991 | 2.424 / 2.428 / 2.428 | 3.017 / 3.527 / 3.527 | 3.290 / 3.671 / 3.671 | 3.766 / 3.886 / 3.886 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 3.0% [1.4, 6.4] (6/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 3.0% [1.4, 6.4] (6/200) | 3.0% [1.4, 6.4] (6/200) | 0.0% [0.0, 1.9] (0/200) | 1.5% [0.5, 4.3] (3/200) | 4.5% [2.4, 8.3] (9/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0017 | -0.0008 | 0.007, -0.038, -0.066 | 0.807 |
| 0.020 | 0.020 | 5.5% [3.1, 9.6] (11/200) | 9.0% [5.8, 13.8] (18/200) | 0.5% [0.1, 2.8] (1/200) | 3.5% [1.7, 7.0] (7/200) | 6.5% [3.8, 10.8] (13/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0173 | 0.0109 | 0.007, -0.038, -0.066 | 0.807 |
| 0.030 | 0.030 | 7.5% [4.6, 12.0] (15/200) | 10.5% [7.0, 15.5] (21/200) | 2.0% [0.8, 5.0] (4/200) | 4.5% [2.4, 8.3] (9/200) | 7.0% [4.2, 11.4] (14/200) | 1.5% [0.5, 4.3] (3/200) | 0.5% [0.1, 2.8] (1/200) | 0.0274 | 0.0171 | 0.007, -0.038, -0.066 | 0.807 |
| 0.050 | 0.051 | 22.5% [17.3, 28.8] (45/200) | 19.5% [14.6, 25.5] (39/200) | 4.0% [2.0, 7.7] (8/200) | 6.5% [3.8, 10.8] (13/200) | 12.5% [8.6, 17.8] (25/200) | 3.5% [1.7, 7.0] (7/200) | 0.5% [0.1, 2.8] (1/200) | 0.0474 | 0.0294 | 0.007, -0.038, -0.066 | 0.807 |
| 0.080 | 0.083 | 46.0% [39.2, 52.9] (92/200) | 30.0% [24.1, 36.7] (60/200) | 13.0% [9.0, 18.4] (26/200) | 15.0% [10.7, 20.6] (30/200) | 20.0% [15.0, 26.1] (40/200) | 11.0% [7.4, 16.1] (22/200) | 2.5% [1.1, 5.7] (5/200) | 0.0775 | 0.0479 | 0.007, -0.038, -0.066 | 0.806 |
| 0.100 | 0.104 | 67.0% [60.2, 73.1] (134/200) | 43.0% [36.3, 49.9] (86/200) | 18.5% [13.7, 24.5] (37/200) | 19.5% [14.6, 25.5] (39/200) | 26.0% [20.4, 32.5] (52/200) | 16.5% [12.0, 22.3] (33/200) | 7.5% [4.6, 12.0] (15/200) | 0.0976 | 0.0602 | 0.007, -0.038, -0.066 | 0.805 |
| 0.150 | 0.156 | 91.5% [86.8, 94.6] (183/200) | 66.5% [59.7, 72.7] (133/200) | 47.5% [40.7, 54.4] (95/200) | 40.5% [33.9, 47.4] (81/200) | 55.0% [48.1, 61.7] (110/200) | 40.0% [33.5, 46.9] (80/200) | 30.0% [24.1, 36.7] (60/200) | 0.1477 | 0.0909 | 0.007, -0.038, -0.066 | 0.803 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.127; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.037 / 0.060 / 0.060 | 3.417 / 5.087 / 5.087 | 2.075 / 1.782 / 2.075 | 2.462 / 2.290 / 2.462 | 3.426 / 4.847 / 4.847 | 3.269 / 5.200 / 5.200 | 3.430 / 4.548 / 4.548 |
| 0.020 | 0.037 / 0.060 / 0.060 | 3.417 / 5.069 / 5.069 | 2.075 / 1.794 / 2.075 | 2.462 / 2.316 / 2.462 | 3.447 / 4.844 / 4.844 | 3.291 / 5.051 / 5.051 | 3.398 / 4.707 / 4.707 |
| 0.030 | 0.037 / 0.060 / 0.060 | 3.417 / 5.167 / 5.167 | 2.075 / 1.802 / 2.075 | 2.462 / 2.380 / 2.462 | 3.434 / 4.728 / 4.728 | 3.156 / 4.962 / 4.962 | 3.374 / 4.609 / 4.609 |
| 0.050 | 0.037 / 0.060 / 0.060 | 3.417 / 5.225 / 5.225 | 2.075 / 1.812 / 2.075 | 2.462 / 2.335 / 2.462 | 3.443 / 4.737 / 4.737 | 3.225 / 5.191 / 5.191 | 3.427 / 4.661 / 4.661 |
| 0.080 | 0.037 / 0.059 / 0.059 | 3.417 / 5.119 / 5.119 | 2.075 / 1.814 / 2.075 | 2.462 / 2.272 / 2.462 | 3.266 / 4.822 / 4.822 | 3.058 / 4.973 / 4.973 | 3.346 / 4.856 / 4.856 |
| 0.100 | 0.037 / 0.058 / 0.058 | 3.417 / 5.041 / 5.041 | 2.075 / 1.768 / 2.075 | 2.462 / 2.300 / 2.462 | 3.391 / 5.018 / 5.018 | 3.072 / 5.042 / 5.042 | 3.322 / 4.829 / 4.829 |
| 0.150 | 0.037 / 0.057 / 0.057 | 3.417 / 4.846 / 4.846 | 2.075 / 1.735 / 2.075 | 2.462 / 2.278 / 2.462 | 3.683 / 4.881 / 4.881 | 3.231 / 4.952 / 4.952 | 3.386 / 4.723 / 4.723 |

## Cell 340 names x 7 cuts: 2380 points, 7 cuts (the size of the seen table), 6 with 3-year returns (run time 16 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 2.5% [1.1, 5.7] (5/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.5% [1.1, 5.7] (5/200) | 5.5% [3.1, 9.6] (11/200) | 0.0% [0.0, 1.9] (0/200) | 14.0% [9.9, 19.5] (28/200) | 46.5% [39.7, 53.4] (93/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0002 | 0.0008 | 0.086, -0.032, -0.063 | 0.002 |
| 0.020 | 0.022 | 11.0% [7.4, 16.1] (22/200) | 11.0% [7.4, 16.1] (22/200) | 0.0% [0.0, 1.9] (0/200) | 37.0% [30.6, 43.9] (74/200) | 67.0% [60.2, 73.1] (134/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0210 | 0.0136 | 0.086, -0.032, -0.063 | 0.002 |
| 0.030 | 0.032 | 20.5% [15.5, 26.6] (41/200) | 15.5% [11.1, 21.2] (31/200) | 0.0% [0.0, 1.9] (0/200) | 50.0% [43.1, 56.9] (100/200) | 71.5% [64.9, 77.3] (143/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0310 | 0.0197 | 0.086, -0.032, -0.063 | 0.003 |
| 0.050 | 0.053 | 53.5% [46.6, 60.3] (107/200) | 29.0% [23.2, 35.6] (58/200) | 0.0% [0.0, 1.9] (0/200) | 69.0% [62.3, 75.0] (138/200) | 85.0% [79.4, 89.3] (170/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0509 | 0.0319 | 0.086, -0.032, -0.063 | 0.004 |
| 0.080 | 0.084 | 89.0% [83.9, 92.6] (178/200) | 46.0% [39.2, 52.9] (92/200) | 1.0% [0.3, 3.6] (2/200) | 91.0% [86.2, 94.2] (182/200) | 95.5% [91.7, 97.6] (191/200) | 1.0% [0.3, 3.6] (2/200) | 1.0% [0.3, 3.6] (2/200) | 0.0809 | 0.0503 | 0.086, -0.032, -0.063 | 0.006 |
| 0.100 | 0.105 | 96.0% [92.3, 98.0] (192/200) | 59.0% [52.1, 65.6] (118/200) | 6.0% [3.5, 10.2] (12/200) | 96.0% [92.3, 98.0] (192/200) | 99.0% [96.4, 99.7] (198/200) | 6.0% [3.5, 10.2] (12/200) | 4.5% [2.4, 8.3] (9/200) | 0.1009 | 0.0625 | 0.086, -0.032, -0.063 | 0.008 |
| 0.150 | 0.157 | 100.0% [98.1, 100.0] (200/200) | 87.5% [82.2, 91.4] (175/200) | 56.5% [49.6, 63.2] (113/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 56.5% [49.6, 63.2] (113/200) | 50.5% [43.6, 57.4] (101/200) | 0.1506 | 0.0930 | 0.086, -0.032, -0.063 | 0.016 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.072; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.033 / 0.036 / 0.036 | 3.028 / 3.340 / 3.340 | 1.837 / 1.975 / 1.975 | 2.407 / 2.141 / 2.407 | 2.970 / 3.994 / 3.994 | 2.704 / 4.527 / 4.527 | 2.918 / 4.122 / 4.122 |
| 0.020 | 0.033 / 0.036 / 0.036 | 3.028 / 3.360 / 3.360 | 1.837 / 2.000 / 2.000 | 2.407 / 2.181 / 2.407 | 2.935 / 3.876 / 3.876 | 2.664 / 4.580 / 4.580 | 2.916 / 4.148 / 4.148 |
| 0.030 | 0.033 / 0.036 / 0.036 | 3.028 / 3.378 / 3.378 | 1.837 / 1.994 / 1.994 | 2.407 / 2.229 / 2.407 | 2.888 / 3.902 / 3.902 | 2.733 / 4.697 / 4.697 | 2.899 / 4.142 / 4.142 |
| 0.050 | 0.033 / 0.037 / 0.037 | 3.028 / 3.317 / 3.317 | 1.837 / 1.951 / 1.951 | 2.407 / 2.247 / 2.407 | 2.950 / 3.930 / 3.930 | 2.698 / 4.618 / 4.618 | 2.947 / 4.088 / 4.088 |
| 0.080 | 0.033 / 0.037 / 0.037 | 3.028 / 3.529 / 3.529 | 1.837 / 2.003 / 2.003 | 2.407 / 2.362 / 2.407 | 2.874 / 3.974 / 3.974 | 2.664 / 4.372 / 4.372 | 3.053 / 4.046 / 4.046 |
| 0.100 | 0.033 / 0.036 / 0.036 | 3.028 / 3.642 / 3.642 | 1.837 / 1.988 / 1.988 | 2.407 / 2.382 / 2.407 | 2.866 / 4.026 / 4.026 | 2.673 / 4.398 / 4.398 | 3.033 / 4.077 / 4.077 |
| 0.150 | 0.033 / 0.036 / 0.036 | 3.028 / 3.673 / 3.673 | 1.837 / 2.026 / 2.026 | 2.407 / 2.333 / 2.407 | 2.892 / 4.126 / 4.126 | 2.608 / 4.554 / 4.554 | 3.104 / 4.263 / 4.263 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 2.5% [1.1, 5.7] (5/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.5% [1.1, 5.7] (5/200) | 7.5% [4.6, 12.0] (15/200) | 0.0% [0.0, 1.9] (0/200) | 22.0% [16.8, 28.2] (44/200) | 38.0% [31.6, 44.9] (76/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0014 | -0.0006 | 0.086, -0.032, -0.063 | 0.810 |
| 0.020 | 0.024 | 8.5% [5.4, 13.2] (17/200) | 12.5% [8.6, 17.8] (25/200) | 0.0% [0.0, 1.9] (0/200) | 34.0% [27.8, 40.8] (68/200) | 52.5% [45.6, 59.3] (105/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0241 | 0.0133 | 0.086, -0.032, -0.063 | 0.810 |
| 0.030 | 0.034 | 13.5% [9.4, 18.9] (27/200) | 14.0% [9.9, 19.5] (28/200) | 0.0% [0.0, 1.9] (0/200) | 40.0% [33.5, 46.9] (80/200) | 55.0% [48.1, 61.7] (110/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0341 | 0.0194 | 0.086, -0.032, -0.063 | 0.810 |
| 0.050 | 0.055 | 25.5% [20.0, 32.0] (51/200) | 27.0% [21.3, 33.5] (54/200) | 0.0% [0.0, 1.9] (0/200) | 55.0% [48.1, 61.7] (110/200) | 65.5% [58.7, 71.7] (131/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0542 | 0.0317 | 0.086, -0.032, -0.063 | 0.809 |
| 0.080 | 0.087 | 49.0% [42.2, 55.9] (98/200) | 40.0% [33.5, 46.9] (80/200) | 2.5% [1.1, 5.7] (5/200) | 71.5% [64.9, 77.3] (143/200) | 85.0% [79.4, 89.3] (170/200) | 2.5% [1.1, 5.7] (5/200) | 2.5% [1.1, 5.7] (5/200) | 0.0839 | 0.0499 | 0.086, -0.032, -0.063 | 0.808 |
| 0.100 | 0.108 | 66.5% [59.7, 72.7] (133/200) | 54.5% [47.6, 61.3] (109/200) | 6.5% [3.8, 10.8] (13/200) | 84.0% [78.3, 88.4] (168/200) | 89.5% [84.5, 93.0] (179/200) | 6.5% [3.8, 10.8] (13/200) | 6.0% [3.5, 10.2] (12/200) | 0.1037 | 0.0621 | 0.086, -0.032, -0.063 | 0.807 |
| 0.110 (fine grid) | 0.118 | 73.0% [66.5, 78.7] (146/200) | 60.0% [53.1, 66.5] (120/200) | 12.0% [8.2, 17.2] (24/200) | 86.0% [80.5, 90.1] (172/200) | 91.0% [86.2, 94.2] (182/200) | 12.0% [8.2, 17.2] (24/200) | 11.0% [7.4, 16.1] (22/200) | 0.1137 | 0.0682 | 0.086, -0.032, -0.063 | 0.806 |
| 0.120 (fine grid) | 0.128 | 78.0% [71.8, 83.2] (156/200) | 65.0% [58.2, 71.3] (130/200) | 16.5% [12.0, 22.3] (33/200) | 87.5% [82.2, 91.4] (175/200) | 93.5% [89.2, 96.2] (187/200) | 16.5% [12.0, 22.3] (33/200) | 16.0% [11.6, 21.7] (32/200) | 0.1236 | 0.0742 | 0.086, -0.032, -0.063 | 0.806 |
| 0.130 (fine grid) | 0.139 | 82.0% [76.1, 86.7] (164/200) | 71.5% [64.9, 77.3] (143/200) | 22.0% [16.8, 28.2] (44/200) | 90.5% [85.6, 93.8] (181/200) | 94.0% [89.8, 96.5] (188/200) | 22.0% [16.8, 28.2] (44/200) | 20.5% [15.5, 26.6] (41/200) | 0.1335 | 0.0803 | 0.086, -0.032, -0.063 | 0.805 |
| 0.140 (fine grid) | 0.149 | 87.0% [81.6, 91.0] (174/200) | 76.5% [70.2, 81.8] (153/200) | 28.0% [22.2, 34.6] (56/200) | 92.5% [88.0, 95.4] (185/200) | 96.5% [93.0, 98.3] (193/200) | 28.0% [22.2, 34.6] (56/200) | 26.0% [20.4, 32.5] (52/200) | 0.1434 | 0.0863 | 0.086, -0.032, -0.063 | 0.804 |
| 0.150 | 0.160 | 89.5% [84.5, 93.0] (179/200) | 80.0% [73.9, 85.0] (160/200) | 32.0% [25.9, 38.8] (64/200) | 95.0% [91.0, 97.3] (190/200) | 97.5% [94.3, 98.9] (195/200) | 32.0% [25.9, 38.8] (64/200) | 29.5% [23.6, 36.2] (59/200) | 0.1533 | 0.0924 | 0.086, -0.032, -0.063 | 0.804 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.129; V1+V2+V3 not reached.
80% strength of V1 interpolated on the grid strengths 0.100 and 0.150 and the 4 strengths between them (200 simulations each; used only for this number): 0.125.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.033 / 0.056 / 0.056 | 2.753 / 5.753 / 5.753 | 1.581 / 1.828 / 1.828 | 2.252 / 2.696 / 2.696 | 3.442 / 5.303 / 5.303 | 2.902 / 4.972 / 4.972 | 3.118 / 4.998 / 4.998 |
| 0.020 | 0.033 / 0.057 / 0.057 | 2.753 / 5.862 / 5.862 | 1.581 / 1.827 / 1.827 | 2.252 / 2.882 / 2.882 | 3.458 / 5.275 / 5.275 | 2.912 / 4.921 / 4.921 | 3.088 / 5.063 / 5.063 |
| 0.030 | 0.033 / 0.057 / 0.057 | 2.753 / 6.039 / 6.039 | 1.581 / 1.815 / 1.815 | 2.252 / 2.853 / 2.853 | 3.513 / 5.322 / 5.322 | 2.958 / 5.069 / 5.069 | 3.164 / 5.113 / 5.113 |
| 0.050 | 0.033 / 0.057 / 0.057 | 2.753 / 6.170 / 6.170 | 1.581 / 1.840 / 1.840 | 2.252 / 2.649 / 2.649 | 3.471 / 5.315 / 5.315 | 3.039 / 5.259 / 5.259 | 3.376 / 5.186 / 5.186 |
| 0.080 | 0.033 / 0.057 / 0.057 | 2.753 / 6.059 / 6.059 | 1.581 / 1.825 / 1.825 | 2.252 / 2.773 / 2.773 | 3.359 / 5.498 / 5.498 | 3.032 / 5.355 / 5.355 | 3.314 / 4.825 / 4.825 |
| 0.100 | 0.033 / 0.058 / 0.058 | 2.753 / 6.031 / 6.031 | 1.581 / 1.794 / 1.794 | 2.252 / 2.783 / 2.783 | 3.321 / 5.626 / 5.626 | 3.085 / 5.286 / 5.286 | 3.336 / 4.945 / 4.945 |
| 0.110 | 0.033 / 0.058 / 0.058 | 2.753 / 6.008 / 6.008 | 1.581 / 1.792 / 1.792 | 2.252 / 2.804 / 2.804 | 3.354 / 5.770 / 5.770 | 3.084 / 5.338 / 5.338 | 3.241 / 4.934 / 4.934 |
| 0.120 | 0.033 / 0.058 / 0.058 | 2.753 / 6.045 / 6.045 | 1.581 / 1.781 / 1.781 | 2.252 / 2.807 / 2.807 | 3.353 / 5.838 / 5.838 | 3.031 / 5.353 / 5.353 | 3.233 / 4.985 / 4.985 |
| 0.130 | 0.033 / 0.059 / 0.059 | 2.753 / 6.036 / 6.036 | 1.581 / 1.790 / 1.790 | 2.252 / 2.701 / 2.701 | 3.352 / 5.849 / 5.849 | 3.035 / 5.352 / 5.352 | 3.194 / 5.036 / 5.036 |
| 0.140 | 0.033 / 0.059 / 0.059 | 2.753 / 5.995 / 5.995 | 1.581 / 1.809 / 1.809 | 2.252 / 2.723 / 2.723 | 3.402 / 5.996 / 5.996 | 2.952 / 5.468 / 5.468 | 3.173 / 4.990 / 4.990 |
| 0.150 | 0.033 / 0.059 / 0.059 | 2.753 / 5.866 / 5.866 | 1.581 / 1.814 / 1.814 | 2.252 / 2.764 / 2.764 | 3.479 / 6.105 / 6.105 | 2.957 / 5.428 / 5.428 | 3.150 / 5.021 / 5.021 |

## Cell 340 names x 3 cuts: 1020 points, 3 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 2 with 3-year returns (run time 1 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

## Cell 340 names x 11 cuts: 3740 points, 11 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 10 with 3-year returns (run time 25 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 2.0% [0.8, 5.0] (4/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.0% [0.8, 5.0] (4/200) | 4.0% [2.0, 7.7] (8/200) | 0.0% [0.0, 1.9] (0/200) | 49.5% [42.6, 56.4] (99/200) | 77.0% [70.7, 82.3] (154/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0001 | 0.0009 | 0.021, -0.039, -0.094 | 0.001 |
| 0.020 | 0.022 | 17.5% [12.9, 23.4] (35/200) | 9.5% [6.2, 14.4] (19/200) | 0.0% [0.0, 1.9] (0/200) | 78.5% [72.3, 83.6] (157/200) | 92.0% [87.4, 95.0] (184/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0215 | 0.0134 | 0.021, -0.039, -0.094 | 0.002 |
| 0.030 | 0.033 | 34.5% [28.3, 41.3] (69/200) | 12.5% [8.6, 17.8] (25/200) | 1.5% [0.5, 4.3] (3/200) | 87.5% [82.2, 91.4] (175/200) | 93.5% [89.2, 96.2] (187/200) | 1.5% [0.5, 4.3] (3/200) | 0.5% [0.1, 2.8] (1/200) | 0.0315 | 0.0192 | 0.021, -0.039, -0.094 | 0.002 |
| 0.050 | 0.054 | 74.5% [68.0, 80.0] (149/200) | 34.0% [27.8, 40.8] (68/200) | 9.5% [6.2, 14.4] (19/200) | 97.0% [93.6, 98.6] (194/200) | 97.5% [94.3, 98.9] (195/200) | 9.5% [6.2, 14.4] (19/200) | 4.5% [2.4, 8.3] (9/200) | 0.0515 | 0.0309 | 0.021, -0.039, -0.094 | 0.003 |
| 0.080 | 0.085 | 99.0% [96.4, 99.7] (198/200) | 67.0% [60.2, 73.1] (134/200) | 40.0% [33.5, 46.9] (80/200) | 99.5% [97.2, 99.9] (199/200) | 100.0% [98.1, 100.0] (200/200) | 40.0% [33.5, 46.9] (80/200) | 27.0% [21.3, 33.5] (54/200) | 0.0816 | 0.0485 | 0.021, -0.039, -0.094 | 0.005 |
| 0.100 | 0.106 | 100.0% [98.1, 100.0] (200/200) | 85.5% [80.0, 89.7] (171/200) | 67.0% [60.2, 73.1] (134/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 67.0% [60.2, 73.1] (134/200) | 60.0% [53.1, 66.5] (120/200) | 0.1016 | 0.0602 | 0.021, -0.039, -0.094 | 0.008 |
| 0.150 | 0.158 | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 98.0% [95.0, 99.2] (196/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 96.0% [92.3, 98.0] (192/200) | 0.1515 | 0.0893 | 0.021, -0.039, -0.094 | 0.016 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.057; V1+V2+V3 0.128.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.028 / 0.034 / 0.034 | 2.432 / 2.726 / 2.726 | 1.884 / 2.019 / 2.019 | 1.877 / 1.862 / 1.877 | 2.766 / 3.774 / 3.774 | 2.369 / 3.053 / 3.053 | 2.442 / 3.431 / 3.431 |
| 0.020 | 0.028 / 0.034 / 0.034 | 2.432 / 2.720 / 2.720 | 1.884 / 2.063 / 2.063 | 1.877 / 1.919 / 1.919 | 2.796 / 3.713 / 3.713 | 2.374 / 3.038 / 3.038 | 2.482 / 3.300 / 3.300 |
| 0.030 | 0.028 / 0.034 / 0.034 | 2.432 / 2.722 / 2.722 | 1.884 / 2.085 / 2.085 | 1.877 / 2.022 / 2.022 | 2.831 / 3.697 / 3.697 | 2.369 / 3.022 / 3.022 | 2.510 / 3.347 / 3.347 |
| 0.050 | 0.028 / 0.033 / 0.033 | 2.432 / 2.725 / 2.725 | 1.884 / 2.026 / 2.026 | 1.877 / 2.036 / 2.036 | 2.843 / 3.739 / 3.739 | 2.427 / 3.123 / 3.123 | 2.520 / 3.493 / 3.493 |
| 0.080 | 0.028 / 0.033 / 0.033 | 2.432 / 2.737 / 2.737 | 1.884 / 1.948 / 1.948 | 1.877 / 2.034 / 2.034 | 2.846 / 4.029 / 4.029 | 2.457 / 3.215 / 3.215 | 2.506 / 3.476 / 3.476 |
| 0.100 | 0.028 / 0.033 / 0.033 | 2.432 / 2.700 / 2.700 | 1.884 / 1.893 / 1.893 | 1.877 / 2.004 / 2.004 | 2.857 / 3.934 / 3.934 | 2.439 / 3.205 / 3.205 | 2.471 / 3.636 / 3.636 |
| 0.150 | 0.028 / 0.033 / 0.033 | 2.432 / 2.694 / 2.694 | 1.884 / 1.929 / 1.929 | 1.877 / 1.972 / 1.972 | 2.823 / 4.005 / 4.005 | 2.376 / 3.267 / 3.267 | 2.513 / 3.516 / 3.516 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 1.5% [0.5, 4.3] (3/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.5% [0.5, 4.3] (3/200) | 7.0% [4.2, 11.4] (14/200) | 0.0% [0.0, 1.9] (0/200) | 32.5% [26.4, 39.3] (65/200) | 49.0% [42.2, 55.9] (98/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0006 | 0.0014 | 0.021, -0.039, -0.094 | 0.811 |
| 0.020 | 0.023 | 10.0% [6.6, 14.9] (20/200) | 16.5% [12.0, 22.3] (33/200) | 3.5% [1.7, 7.0] (7/200) | 52.5% [45.6, 59.3] (105/200) | 68.5% [61.8, 74.5] (137/200) | 3.5% [1.7, 7.0] (7/200) | 1.0% [0.3, 3.6] (2/200) | 0.0225 | 0.0142 | 0.021, -0.039, -0.094 | 0.810 |
| 0.030 | 0.034 | 16.5% [12.0, 22.3] (33/200) | 24.0% [18.6, 30.4] (48/200) | 6.0% [3.5, 10.2] (12/200) | 61.5% [54.6, 68.0] (123/200) | 75.5% [69.1, 80.9] (151/200) | 6.0% [3.5, 10.2] (12/200) | 3.5% [1.7, 7.0] (7/200) | 0.0324 | 0.0200 | 0.021, -0.039, -0.094 | 0.810 |
| 0.050 | 0.054 | 34.5% [28.3, 41.3] (69/200) | 33.0% [26.9, 39.8] (66/200) | 17.0% [12.4, 22.8] (34/200) | 79.0% [72.8, 84.1] (158/200) | 83.5% [77.7, 88.0] (167/200) | 17.0% [12.4, 22.8] (34/200) | 8.5% [5.4, 13.2] (17/200) | 0.0523 | 0.0315 | 0.021, -0.039, -0.094 | 0.810 |
| 0.080 | 0.086 | 68.0% [61.2, 74.1] (136/200) | 53.5% [46.6, 60.3] (107/200) | 37.0% [30.6, 43.9] (74/200) | 92.5% [88.0, 95.4] (185/200) | 94.0% [89.8, 96.5] (188/200) | 37.0% [30.6, 43.9] (74/200) | 27.5% [21.8, 34.1] (55/200) | 0.0821 | 0.0490 | 0.021, -0.039, -0.094 | 0.809 |
| 0.100 | 0.107 | 81.0% [75.0, 85.8] (162/200) | 67.5% [60.7, 73.6] (135/200) | 54.0% [47.1, 60.8] (108/200) | 96.0% [92.3, 98.0] (192/200) | 97.5% [94.3, 98.9] (195/200) | 54.0% [47.1, 60.8] (108/200) | 44.5% [37.8, 51.4] (89/200) | 0.1020 | 0.0605 | 0.021, -0.039, -0.094 | 0.808 |
| 0.150 | 0.159 | 97.5% [94.3, 98.9] (195/200) | 89.0% [83.9, 92.6] (178/200) | 86.0% [80.5, 90.1] (172/200) | 99.0% [96.4, 99.7] (198/200) | 100.0% [98.1, 100.0] (200/200) | 86.0% [80.5, 90.1] (172/200) | 79.5% [73.4, 84.5] (159/200) | 0.1517 | 0.0895 | 0.021, -0.039, -0.094 | 0.805 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.098; V1+V2+V3 not reached.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.029 / 0.053 / 0.053 | 2.704 / 4.150 / 4.150 | 1.990 / 1.897 / 1.990 | 1.903 / 2.165 / 2.165 | 2.622 / 3.934 / 3.934 | 2.153 / 3.683 / 3.683 | 2.435 / 4.075 / 4.075 |
| 0.020 | 0.029 / 0.052 / 0.052 | 2.704 / 4.107 / 4.107 | 1.990 / 1.910 / 1.990 | 1.903 / 2.329 / 2.329 | 2.611 / 3.908 / 3.908 | 2.162 / 3.652 / 3.652 | 2.501 / 4.025 / 4.025 |
| 0.030 | 0.029 / 0.052 / 0.052 | 2.704 / 4.089 / 4.089 | 1.990 / 1.903 / 1.990 | 1.903 / 2.211 / 2.211 | 2.600 / 3.917 / 3.917 | 2.146 / 3.765 / 3.765 | 2.511 / 4.015 / 4.015 |
| 0.050 | 0.029 / 0.053 / 0.053 | 2.704 / 4.197 / 4.197 | 1.990 / 1.909 / 1.990 | 1.903 / 2.304 / 2.304 | 2.580 / 3.967 / 3.967 | 2.157 / 3.779 / 3.779 | 2.534 / 3.903 / 3.903 |
| 0.080 | 0.029 / 0.053 / 0.053 | 2.704 / 4.039 / 4.039 | 1.990 / 1.913 / 1.990 | 1.903 / 2.360 / 2.360 | 2.569 / 4.005 / 4.005 | 2.089 / 3.806 / 3.806 | 2.579 / 3.858 / 3.858 |
| 0.100 | 0.029 / 0.053 / 0.053 | 2.704 / 4.010 / 4.010 | 1.990 / 1.900 / 1.990 | 1.903 / 2.311 / 2.311 | 2.643 / 4.000 / 4.000 | 2.082 / 3.912 / 3.912 | 2.568 / 3.840 / 3.840 |
| 0.150 | 0.029 / 0.054 / 0.054 | 2.704 / 4.122 / 4.122 | 1.990 / 1.872 / 1.990 | 1.903 / 2.270 / 2.270 | 2.649 / 4.124 / 4.124 | 2.128 / 3.754 / 3.754 | 2.617 / 4.056 / 4.056 |

## Cell 1500 names x 3 cuts: 4500 points, 3 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 2 with 3-year returns (run time 4 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

## Cell 1500 names x 7 cuts: 10500 points, 7 cuts (the size of the seen table), 6 with 3-year returns (run time 71 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 0.5% [0.1, 2.8] (1/200); its Wilson 95% interval overlaps 1% to 9% (the share itself is outside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 0.5% [0.1, 2.8] (1/200) | 2.5% [1.1, 5.7] (5/200) | 0.0% [0.0, 1.9] (0/200) | 81.5% [75.5, 86.3] (163/200) | 68.5% [61.8, 74.5] (137/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0003 | -0.0011 | 0.022, -0.043, -0.050 | 0.000 |
| 0.020 | 0.019 | 27.0% [21.3, 33.5] (54/200) | 17.0% [12.4, 22.8] (34/200) | 1.0% [0.3, 3.6] (2/200) | 99.5% [97.2, 99.9] (199/200) | 88.5% [83.3, 92.2] (177/200) | 1.0% [0.3, 3.6] (2/200) | 0.5% [0.1, 2.8] (1/200) | 0.0181 | 0.0105 | 0.022, -0.043, -0.050 | 0.000 |
| 0.030 | 0.030 | 60.5% [53.6, 67.0] (121/200) | 27.5% [21.8, 34.1] (55/200) | 3.0% [1.4, 6.4] (6/200) | 100.0% [98.1, 100.0] (200/200) | 96.0% [92.3, 98.0] (192/200) | 3.0% [1.4, 6.4] (6/200) | 1.5% [0.5, 4.3] (3/200) | 0.0281 | 0.0168 | 0.022, -0.043, -0.050 | 0.001 |
| 0.050 | 0.051 | 96.0% [92.3, 98.0] (192/200) | 54.5% [47.6, 61.3] (109/200) | 21.0% [15.9, 27.2] (42/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 21.0% [15.9, 27.2] (42/200) | 13.5% [9.4, 18.9] (27/200) | 0.0480 | 0.0295 | 0.022, -0.043, -0.050 | 0.002 |
| 0.080 | 0.082 | 100.0% [98.1, 100.0] (200/200) | 92.0% [87.4, 95.0] (184/200) | 71.5% [64.9, 77.3] (143/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 71.5% [64.9, 77.3] (143/200) | 66.5% [59.7, 72.7] (133/200) | 0.0780 | 0.0484 | 0.022, -0.043, -0.050 | 0.004 |
| 0.100 | 0.103 | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 88.5% [83.3, 92.2] (177/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 88.5% [83.3, 92.2] (177/200) | 87.0% [81.6, 91.0] (174/200) | 0.0981 | 0.0611 | 0.022, -0.043, -0.050 | 0.006 |
| 0.150 | 0.155 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1481 | 0.0927 | 0.022, -0.043, -0.050 | 0.014 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.041; V1+V2+V3 0.093.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.018 / 0.018 / 0.018 | 3.415 / 3.450 / 3.450 | 2.229 / 1.977 / 2.229 | 2.525 / 2.388 / 2.525 | 3.051 / 4.351 / 4.351 | 3.001 / 3.979 / 3.979 | 3.358 / 4.288 / 4.288 |
| 0.020 | 0.018 / 0.018 / 0.018 | 3.415 / 3.469 / 3.469 | 2.229 / 1.985 / 2.229 | 2.525 / 2.384 / 2.525 | 3.111 / 4.293 / 4.293 | 3.050 / 3.974 / 3.974 | 3.296 / 4.245 / 4.245 |
| 0.030 | 0.018 / 0.017 / 0.018 | 3.415 / 3.496 / 3.496 | 2.229 / 1.983 / 2.229 | 2.525 / 2.320 / 2.525 | 3.140 / 4.293 / 4.293 | 3.068 / 3.968 / 3.968 | 3.235 / 4.227 / 4.227 |
| 0.050 | 0.018 / 0.017 / 0.018 | 3.415 / 3.472 / 3.472 | 2.229 / 1.973 / 2.229 | 2.525 / 2.232 / 2.525 | 3.124 / 4.271 / 4.271 | 3.074 / 3.949 / 3.949 | 3.170 / 4.136 / 4.136 |
| 0.080 | 0.018 / 0.017 / 0.018 | 3.415 / 3.477 / 3.477 | 2.229 / 1.949 / 2.229 | 2.525 / 2.375 / 2.525 | 3.122 / 4.380 / 4.380 | 3.087 / 3.961 / 3.961 | 3.188 / 3.921 / 3.921 |
| 0.100 | 0.018 / 0.017 / 0.018 | 3.415 / 3.458 / 3.458 | 2.229 / 1.966 / 2.229 | 2.525 / 2.242 / 2.525 | 3.112 / 4.484 / 4.484 | 3.128 / 3.960 / 3.960 | 3.157 / 3.979 / 3.979 |
| 0.150 | 0.018 / 0.018 / 0.018 | 3.415 / 3.479 / 3.479 | 2.229 / 2.120 / 2.229 | 2.525 / 2.276 / 2.525 | 3.090 / 4.345 / 4.345 | 3.329 / 3.930 / 3.930 | 3.219 / 4.026 / 4.026 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 2.0% [0.8, 5.0] (4/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.0% [0.8, 5.0] (4/200) | 4.0% [2.0, 7.7] (8/200) | 0.5% [0.1, 2.8] (1/200) | 61.0% [54.1, 67.5] (122/200) | 49.5% [42.6, 56.4] (99/200) | 0.5% [0.1, 2.8] (1/200) | 0.5% [0.1, 2.8] (1/200) | -0.0010 | -0.0007 | 0.022, -0.043, -0.050 | 0.810 |
| 0.020 | 0.018 | 6.5% [3.8, 10.8] (13/200) | 13.5% [9.4, 18.9] (27/200) | 1.5% [0.5, 4.3] (3/200) | 84.0% [78.3, 88.4] (168/200) | 74.0% [67.5, 79.6] (148/200) | 1.5% [0.5, 4.3] (3/200) | 0.5% [0.1, 2.8] (1/200) | 0.0166 | 0.0104 | 0.022, -0.043, -0.050 | 0.809 |
| 0.030 | 0.029 | 19.5% [14.6, 25.5] (39/200) | 21.0% [15.9, 27.2] (42/200) | 4.5% [2.4, 8.3] (9/200) | 89.5% [84.5, 93.0] (179/200) | 86.0% [80.5, 90.1] (172/200) | 4.5% [2.4, 8.3] (9/200) | 1.0% [0.3, 3.6] (2/200) | 0.0268 | 0.0168 | 0.022, -0.043, -0.050 | 0.809 |
| 0.050 | 0.050 | 59.5% [52.6, 66.1] (119/200) | 41.0% [34.4, 47.9] (82/200) | 21.0% [15.9, 27.2] (42/200) | 95.5% [91.7, 97.6] (191/200) | 94.5% [90.4, 96.9] (189/200) | 21.0% [15.9, 27.2] (42/200) | 12.0% [8.2, 17.2] (24/200) | 0.0467 | 0.0295 | 0.022, -0.043, -0.050 | 0.809 |
| 0.080 | 0.081 | 86.0% [80.5, 90.1] (172/200) | 81.0% [75.0, 85.8] (162/200) | 64.0% [57.1, 70.3] (128/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 64.0% [57.1, 70.3] (128/200) | 52.0% [45.1, 58.8] (104/200) | 0.0768 | 0.0484 | 0.022, -0.043, -0.050 | 0.808 |
| 0.100 | 0.102 | 93.5% [89.2, 96.2] (187/200) | 96.5% [93.0, 98.3] (193/200) | 88.5% [83.3, 92.2] (177/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 88.5% [83.3, 92.2] (177/200) | 83.0% [77.2, 87.6] (166/200) | 0.0968 | 0.0611 | 0.022, -0.043, -0.050 | 0.807 |
| 0.150 | 0.154 | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 0.1469 | 0.0927 | 0.022, -0.043, -0.050 | 0.804 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.073; V1+V2+V3 0.098.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.017 / 0.028 / 0.028 | 3.984 / 6.327 / 6.327 | 2.270 / 1.901 / 2.270 | 2.511 / 2.906 / 2.906 | 3.853 / 4.671 / 4.671 | 3.441 / 5.477 / 5.477 | 3.382 / 5.117 / 5.117 |
| 0.020 | 0.017 / 0.028 / 0.028 | 3.984 / 6.509 / 6.509 | 2.270 / 1.906 / 2.270 | 2.511 / 2.874 / 2.874 | 3.845 / 4.449 / 4.449 | 3.554 / 5.461 / 5.461 | 3.420 / 5.166 / 5.166 |
| 0.030 | 0.017 / 0.028 / 0.028 | 3.984 / 6.623 / 6.623 | 2.270 / 1.915 / 2.270 | 2.511 / 2.927 / 2.927 | 3.814 / 4.653 / 4.653 | 3.456 / 5.483 / 5.483 | 3.384 / 5.030 / 5.030 |
| 0.050 | 0.017 / 0.028 / 0.028 | 3.984 / 6.569 / 6.569 | 2.270 / 1.912 / 2.270 | 2.511 / 2.895 / 2.895 | 3.704 / 4.627 / 4.627 | 3.475 / 5.499 / 5.499 | 3.352 / 4.981 / 4.981 |
| 0.080 | 0.017 / 0.028 / 0.028 | 3.984 / 7.012 / 7.012 | 2.270 / 1.915 / 2.270 | 2.511 / 2.837 / 2.837 | 3.755 / 4.493 / 4.493 | 3.397 / 5.521 / 5.521 | 3.426 / 4.969 / 4.969 |
| 0.100 | 0.017 / 0.028 / 0.028 | 3.984 / 7.049 / 7.049 | 2.270 / 1.898 / 2.270 | 2.511 / 2.522 / 2.522 | 3.744 / 4.494 / 4.494 | 3.426 / 5.442 / 5.442 | 3.339 / 5.033 / 5.033 |
| 0.150 | 0.017 / 0.028 / 0.028 | 3.984 / 6.633 / 6.633 | 2.270 / 1.886 / 2.270 | 2.511 / 2.973 / 2.973 | 3.611 / 4.581 / 4.581 | 3.489 / 5.221 / 5.221 | 3.309 / 5.215 / 5.215 |

## Cell 1500 names x 11 cuts: 16500 points, 11 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 10 with 3-year returns (run time 123 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 3.0% [1.4, 6.4] (6/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 3.0% [1.4, 6.4] (6/200) | 6.5% [3.8, 10.8] (13/200) | 0.0% [0.0, 1.9] (0/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0002 | -0.0003 | 0.021, -0.056, -0.076 | -0.000 |
| 0.020 | 0.022 | 53.5% [46.6, 60.3] (107/200) | 32.5% [26.4, 39.3] (65/200) | 0.5% [0.1, 2.8] (1/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.5% [0.1, 2.8] (1/200) | 0.0% [0.0, 1.9] (0/200) | 0.0209 | 0.0125 | 0.021, -0.056, -0.076 | -0.000 |
| 0.030 | 0.033 | 86.5% [81.1, 90.6] (173/200) | 54.5% [47.6, 61.3] (109/200) | 6.5% [3.8, 10.8] (13/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 6.5% [3.8, 10.8] (13/200) | 5.0% [2.7, 9.0] (10/200) | 0.0309 | 0.0185 | 0.021, -0.056, -0.076 | 0.000 |
| 0.050 | 0.053 | 100.0% [98.1, 100.0] (200/200) | 83.0% [77.2, 87.6] (166/200) | 62.0% [55.1, 68.4] (124/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 62.0% [55.1, 68.4] (124/200) | 54.0% [47.1, 60.8] (108/200) | 0.0509 | 0.0306 | 0.021, -0.056, -0.076 | 0.001 |
| 0.080 | 0.085 | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 99.5% [97.2, 99.9] (199/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 97.5% [94.3, 98.9] (195/200) | 0.0809 | 0.0487 | 0.021, -0.056, -0.076 | 0.004 |
| 0.100 | 0.106 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1009 | 0.0608 | 0.021, -0.056, -0.076 | 0.006 |
| 0.150 | 0.158 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1510 | 0.0910 | 0.021, -0.056, -0.076 | 0.014 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.028; V1+V2+V3 0.068.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.013 / 0.016 / 0.016 | 2.288 / 2.917 / 2.917 | 1.898 / 1.882 / 1.898 | 1.944 / 2.155 / 2.155 | 2.578 / 3.087 / 3.087 | 2.611 / 2.995 / 2.995 | 2.345 / 3.170 / 3.170 |
| 0.020 | 0.013 / 0.016 / 0.016 | 2.288 / 2.964 / 2.964 | 1.898 / 1.860 / 1.898 | 1.944 / 2.114 / 2.114 | 2.543 / 3.111 / 3.111 | 2.663 / 3.123 / 3.123 | 2.338 / 3.123 / 3.123 |
| 0.030 | 0.013 / 0.016 / 0.016 | 2.288 / 2.973 / 2.973 | 1.898 / 1.864 / 1.898 | 1.944 / 2.060 / 2.060 | 2.532 / 3.042 / 3.042 | 2.691 / 3.118 / 3.118 | 2.352 / 3.169 / 3.169 |
| 0.050 | 0.013 / 0.016 / 0.016 | 2.288 / 2.979 / 2.979 | 1.898 / 1.858 / 1.898 | 1.944 / 2.102 / 2.102 | 2.450 / 3.078 / 3.078 | 2.692 / 3.164 / 3.164 | 2.340 / 3.290 / 3.290 |
| 0.080 | 0.013 / 0.016 / 0.016 | 2.288 / 2.969 / 2.969 | 1.898 / 1.879 / 1.898 | 1.944 / 2.372 / 2.372 | 2.513 / 3.116 / 3.116 | 2.734 / 3.118 / 3.118 | 2.348 / 3.421 / 3.421 |
| 0.100 | 0.013 / 0.016 / 0.016 | 2.288 / 2.977 / 2.977 | 1.898 / 1.895 / 1.898 | 1.944 / 2.184 / 2.184 | 2.551 / 3.155 / 3.155 | 2.804 / 3.137 / 3.137 | 2.328 / 3.462 / 3.462 |
| 0.150 | 0.013 / 0.016 / 0.016 | 2.288 / 2.991 / 2.991 | 1.898 / 1.890 / 1.898 | 1.944 / 2.212 / 2.212 | 2.599 / 3.195 / 3.195 | 2.873 / 3.281 / 3.281 | 2.376 / 3.658 / 3.658 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 1.0% [0.3, 3.6] (2/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.0% [0.3, 3.6] (2/200) | 4.5% [2.4, 8.3] (9/200) | 0.0% [0.0, 1.9] (0/200) | 86.5% [81.1, 90.6] (173/200) | 98.0% [95.0, 99.2] (196/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0012 | -0.0012 | 0.021, -0.056, -0.076 | 0.810 |
| 0.020 | 0.022 | 28.0% [22.2, 34.6] (56/200) | 19.0% [14.2, 25.0] (38/200) | 2.0% [0.8, 5.0] (4/200) | 98.5% [95.7, 99.5] (197/200) | 99.5% [97.2, 99.9] (199/200) | 2.0% [0.8, 5.0] (4/200) | 0.5% [0.1, 2.8] (1/200) | 0.0195 | 0.0113 | 0.021, -0.056, -0.076 | 0.810 |
| 0.030 | 0.032 | 49.5% [42.6, 56.4] (99/200) | 34.5% [28.3, 41.3] (69/200) | 7.0% [4.2, 11.4] (14/200) | 99.0% [96.4, 99.7] (198/200) | 100.0% [98.1, 100.0] (200/200) | 7.0% [4.2, 11.4] (14/200) | 4.5% [2.4, 8.3] (9/200) | 0.0295 | 0.0173 | 0.021, -0.056, -0.076 | 0.809 |
| 0.050 | 0.053 | 84.5% [78.8, 88.9] (169/200) | 68.5% [61.8, 74.5] (137/200) | 37.5% [31.1, 44.4] (75/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 37.5% [31.1, 44.4] (75/200) | 29.5% [23.6, 36.2] (59/200) | 0.0495 | 0.0294 | 0.021, -0.056, -0.076 | 0.809 |
| 0.080 | 0.084 | 99.5% [97.2, 99.9] (199/200) | 98.5% [95.7, 99.5] (197/200) | 84.5% [78.8, 88.9] (169/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 84.5% [78.8, 88.9] (169/200) | 84.0% [78.3, 88.4] (168/200) | 0.0795 | 0.0476 | 0.021, -0.056, -0.076 | 0.808 |
| 0.100 | 0.105 | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 95.5% [91.7, 97.6] (191/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 95.5% [91.7, 97.6] (191/200) | 95.0% [91.0, 97.3] (190/200) | 0.0995 | 0.0596 | 0.021, -0.056, -0.076 | 0.807 |
| 0.150 | 0.158 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1496 | 0.0899 | 0.021, -0.056, -0.076 | 0.804 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.047; V1+V2+V3 0.078.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.012 / 0.023 / 0.023 | 2.285 / 4.016 / 4.016 | 1.794 / 1.607 / 1.794 | 2.142 / 2.436 / 2.436 | 2.891 / 3.840 / 3.840 | 2.672 / 4.111 / 4.111 | 2.465 / 3.969 / 3.969 |
| 0.020 | 0.012 / 0.023 / 0.023 | 2.285 / 4.008 / 4.008 | 1.794 / 1.611 / 1.794 | 2.142 / 2.452 / 2.452 | 2.837 / 3.802 / 3.802 | 2.588 / 4.025 / 4.025 | 2.446 / 4.023 / 4.023 |
| 0.030 | 0.012 / 0.023 / 0.023 | 2.285 / 3.955 / 3.955 | 1.794 / 1.609 / 1.794 | 2.142 / 2.292 / 2.292 | 2.854 / 3.804 / 3.804 | 2.570 / 4.028 / 4.028 | 2.464 / 4.098 / 4.098 |
| 0.050 | 0.012 / 0.023 / 0.023 | 2.285 / 3.983 / 3.983 | 1.794 / 1.601 / 1.794 | 2.142 / 2.367 / 2.367 | 2.834 / 3.781 / 3.781 | 2.530 / 4.062 / 4.062 | 2.492 / 3.947 / 3.947 |
| 0.080 | 0.012 / 0.023 / 0.023 | 2.285 / 4.147 / 4.147 | 1.794 / 1.648 / 1.794 | 2.142 / 2.378 / 2.378 | 2.855 / 3.945 / 3.945 | 2.456 / 3.931 / 3.931 | 2.521 / 4.133 / 4.133 |
| 0.100 | 0.012 / 0.023 / 0.023 | 2.285 / 4.104 / 4.104 | 1.794 / 1.691 / 1.794 | 2.142 / 2.505 / 2.505 | 2.856 / 4.003 / 4.003 | 2.473 / 3.937 / 3.937 | 2.543 / 4.153 / 4.153 |
| 0.150 | 0.012 / 0.023 / 0.023 | 2.285 / 4.150 / 4.150 | 1.794 / 1.740 / 1.794 | 2.142 / 2.328 / 2.328 | 2.778 / 4.205 / 4.205 | 2.459 / 3.788 / 3.788 | 2.534 / 4.076 / 4.076 |

## Cell 2500 names x 3 cuts: 7500 points, 3 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 2 with 3-year returns (run time 8 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check: not computable (a V1 condition cannot be computed on this set: V1 Newey-West t, V3 t (free cash flow yield), V3 t (earnings yield), V3 t (book to price)). No power curve.

## Cell 2500 names x 7 cuts: 17500 points, 7 cuts (the size of the seen table), 6 with 3-year returns (run time 87 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 2.5% [1.1, 5.7] (5/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.5% [1.1, 5.7] (5/200) | 3.0% [1.4, 6.4] (6/200) | 0.5% [0.1, 2.8] (1/200) | 24.5% [19.1, 30.9] (49/200) | 99.5% [97.2, 99.9] (199/200) | 0.5% [0.1, 2.8] (1/200) | 0.0% [0.0, 1.9] (0/200) | 0.0005 | -0.0001 | 0.005, -0.018, -0.065 | 0.000 |
| 0.020 | 0.021 | 51.5% [44.6, 58.3] (103/200) | 25.5% [20.0, 32.0] (51/200) | 25.0% [19.5, 31.4] (50/200) | 72.0% [65.4, 77.8] (144/200) | 100.0% [98.1, 100.0] (200/200) | 25.0% [19.5, 31.4] (50/200) | 11.0% [7.4, 16.1] (22/200) | 0.0205 | 0.0126 | 0.005, -0.018, -0.065 | 0.000 |
| 0.030 | 0.031 | 85.0% [79.4, 89.3] (170/200) | 43.0% [36.3, 49.9] (86/200) | 52.0% [45.1, 58.8] (104/200) | 93.5% [89.2, 96.2] (187/200) | 100.0% [98.1, 100.0] (200/200) | 52.0% [45.1, 58.8] (104/200) | 27.0% [21.3, 33.5] (54/200) | 0.0306 | 0.0189 | 0.005, -0.018, -0.065 | 0.001 |
| 0.050 | 0.052 | 99.5% [97.2, 99.9] (199/200) | 84.0% [78.3, 88.4] (168/200) | 92.0% [87.4, 95.0] (184/200) | 99.5% [97.2, 99.9] (199/200) | 100.0% [98.1, 100.0] (200/200) | 92.0% [87.4, 95.0] (184/200) | 77.0% [70.7, 82.3] (154/200) | 0.0506 | 0.0316 | 0.005, -0.018, -0.065 | 0.002 |
| 0.080 | 0.084 | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 99.5% [97.2, 99.9] (199/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 99.0% [96.4, 99.7] (198/200) | 0.0806 | 0.0506 | 0.005, -0.018, -0.065 | 0.004 |
| 0.100 | 0.105 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1006 | 0.0632 | 0.005, -0.018, -0.065 | 0.007 |
| 0.150 | 0.157 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1506 | 0.0948 | 0.005, -0.018, -0.065 | 0.015 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.029; V1+V2+V3 0.054.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.014 / 0.016 / 0.016 | 3.330 / 3.578 / 3.578 | 1.867 / 2.084 / 2.084 | 2.366 / 2.755 / 2.755 | 3.357 / 5.139 / 5.139 | 3.329 / 4.535 / 4.535 | 3.095 / 4.117 / 4.117 |
| 0.020 | 0.014 / 0.016 / 0.016 | 3.330 / 3.576 / 3.576 | 1.867 / 2.061 / 2.061 | 2.366 / 2.525 / 2.525 | 3.294 / 5.052 / 5.052 | 3.369 / 4.450 / 4.450 | 3.257 / 4.202 / 4.202 |
| 0.030 | 0.014 / 0.016 / 0.016 | 3.330 / 3.558 / 3.558 | 1.867 / 2.032 / 2.032 | 2.366 / 2.325 / 2.366 | 3.239 / 4.968 / 4.968 | 3.391 / 4.366 / 4.366 | 3.227 / 4.303 / 4.303 |
| 0.050 | 0.014 / 0.016 / 0.016 | 3.330 / 3.506 / 3.506 | 1.867 / 2.063 / 2.063 | 2.366 / 2.378 / 2.378 | 3.325 / 4.867 / 4.867 | 3.334 / 4.271 / 4.271 | 3.207 / 4.307 / 4.307 |
| 0.080 | 0.014 / 0.015 / 0.015 | 3.330 / 3.429 / 3.429 | 1.867 / 2.148 / 2.148 | 2.366 / 2.327 / 2.366 | 3.296 / 4.803 / 4.803 | 3.281 / 4.231 / 4.231 | 3.181 / 4.288 / 4.288 |
| 0.100 | 0.014 / 0.015 / 0.015 | 3.330 / 3.481 / 3.481 | 1.867 / 2.165 / 2.165 | 2.366 / 2.490 / 2.490 | 3.278 / 4.812 / 4.812 | 3.318 / 4.137 / 4.137 | 3.158 / 4.355 / 4.355 |
| 0.150 | 0.014 / 0.015 / 0.015 | 3.330 / 3.460 / 3.460 | 1.867 / 2.141 / 2.141 | 2.366 / 2.294 / 2.366 | 3.239 / 4.778 / 4.778 | 3.188 / 4.116 / 4.116 | 3.093 / 4.514 / 4.514 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 3.5% [1.7, 7.0] (7/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 3.5% [1.7, 7.0] (7/200) | 5.5% [3.1, 9.6] (11/200) | 3.5% [1.7, 7.0] (7/200) | 20.0% [15.0, 26.1] (40/200) | 97.0% [93.6, 98.6] (194/200) | 3.5% [1.7, 7.0] (7/200) | 1.0% [0.3, 3.6] (2/200) | 0.0011 | 0.0006 | 0.005, -0.018, -0.065 | 0.810 |
| 0.020 | 0.021 | 22.5% [17.3, 28.8] (45/200) | 13.0% [9.0, 18.4] (26/200) | 21.5% [16.4, 27.7] (43/200) | 53.0% [46.1, 59.8] (106/200) | 100.0% [98.1, 100.0] (200/200) | 21.5% [16.4, 27.7] (43/200) | 6.0% [3.5, 10.2] (12/200) | 0.0208 | 0.0131 | 0.005, -0.018, -0.065 | 0.810 |
| 0.030 | 0.031 | 46.0% [39.2, 52.9] (92/200) | 31.0% [25.0, 37.7] (62/200) | 42.0% [35.4, 48.9] (84/200) | 69.5% [62.8, 75.5] (139/200) | 100.0% [98.1, 100.0] (200/200) | 42.0% [35.4, 48.9] (84/200) | 20.0% [15.0, 26.1] (40/200) | 0.0308 | 0.0194 | 0.005, -0.018, -0.065 | 0.810 |
| 0.050 | 0.052 | 87.0% [81.6, 91.0] (174/200) | 61.0% [54.1, 67.5] (122/200) | 82.0% [76.1, 86.7] (164/200) | 92.5% [88.0, 95.4] (185/200) | 100.0% [98.1, 100.0] (200/200) | 82.0% [76.1, 86.7] (164/200) | 52.0% [45.1, 58.8] (104/200) | 0.0508 | 0.0321 | 0.005, -0.018, -0.065 | 0.810 |
| 0.080 | 0.084 | 98.5% [95.7, 99.5] (197/200) | 95.0% [91.0, 97.3] (190/200) | 97.0% [93.6, 98.6] (194/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 97.0% [93.6, 98.6] (194/200) | 92.5% [88.0, 95.4] (185/200) | 0.0809 | 0.0511 | 0.005, -0.018, -0.065 | 0.809 |
| 0.100 | 0.104 | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 98.0% [95.0, 99.2] (196/200) | 0.1009 | 0.0638 | 0.005, -0.018, -0.065 | 0.808 |
| 0.150 | 0.157 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1511 | 0.0955 | 0.005, -0.018, -0.065 | 0.805 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.047; V1+V2+V3 0.071.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.013 / 0.022 / 0.022 | 3.731 / 5.718 / 5.718 | 2.301 / 1.807 / 2.301 | 2.208 / 3.263 / 3.263 | 3.604 / 5.620 / 5.620 | 3.334 / 5.724 / 5.724 | 3.015 / 5.073 / 5.073 |
| 0.020 | 0.013 / 0.022 / 0.022 | 3.731 / 5.942 / 5.942 | 2.301 / 1.818 / 2.301 | 2.208 / 3.592 / 3.592 | 3.656 / 5.722 / 5.722 | 3.255 / 5.775 / 5.775 | 3.042 / 4.907 / 4.907 |
| 0.030 | 0.013 / 0.022 / 0.022 | 3.731 / 5.939 / 5.939 | 2.301 / 1.828 / 2.301 | 2.208 / 3.363 / 3.363 | 3.655 / 5.789 / 5.789 | 3.202 / 5.923 / 5.923 | 3.062 / 4.920 / 4.920 |
| 0.050 | 0.013 / 0.022 / 0.022 | 3.731 / 5.945 / 5.945 | 2.301 / 1.826 / 2.301 | 2.208 / 3.205 / 3.205 | 3.691 / 5.870 / 5.870 | 3.080 / 5.858 / 5.858 | 3.063 / 5.311 / 5.311 |
| 0.080 | 0.013 / 0.022 / 0.022 | 3.731 / 5.904 / 5.904 | 2.301 / 1.858 / 2.301 | 2.208 / 3.106 / 3.106 | 3.642 / 5.912 / 5.912 | 2.941 / 5.887 / 5.887 | 3.033 / 5.370 / 5.370 |
| 0.100 | 0.013 / 0.022 / 0.022 | 3.731 / 5.976 / 5.976 | 2.301 / 1.869 / 2.301 | 2.208 / 3.196 / 3.196 | 3.632 / 5.921 / 5.921 | 2.902 / 5.768 / 5.768 | 3.023 / 5.224 / 5.224 |
| 0.150 | 0.013 / 0.022 / 0.022 | 3.731 / 5.943 / 5.943 | 2.301 / 1.827 / 2.301 | 2.208 / 3.251 / 3.251 | 3.713 / 5.972 / 5.972 | 2.840 / 5.702 / 5.702 | 3.134 / 5.340 / 5.340 |

## Cell 2500 names x 11 cuts: 27500 points, 11 cuts (a table of that size: a size scenario, not the cuts 2014 to 2016, which are not blind), 10 with 3-year returns (run time 243 s)

#### Variant a: new noise in each cut (persistence of the noise, Spearman: 0.000)

Size check at strength 0: V1 pass share 1.5% [0.5, 4.3] (3/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 1.5% [0.5, 4.3] (3/200) | 4.5% [2.4, 8.3] (9/200) | 0.0% [0.0, 1.9] (0/200) | 92.0% [87.4, 95.0] (184/200) | 100.0% [98.1, 100.0] (200/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | -0.0001 | -0.0000 | 0.012, -0.049, -0.069 | -0.000 |
| 0.020 | 0.020 | 78.0% [71.8, 83.2] (156/200) | 37.5% [31.1, 44.4] (75/200) | 2.0% [0.8, 5.0] (4/200) | 99.0% [96.4, 99.7] (198/200) | 100.0% [98.1, 100.0] (200/200) | 2.0% [0.8, 5.0] (4/200) | 1.5% [0.5, 4.3] (3/200) | 0.0194 | 0.0119 | 0.012, -0.049, -0.069 | 0.000 |
| 0.030 | 0.031 | 99.5% [97.2, 99.9] (199/200) | 65.5% [58.7, 71.7] (131/200) | 14.0% [9.9, 19.5] (28/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 14.0% [9.9, 19.5] (28/200) | 12.0% [8.2, 17.2] (24/200) | 0.0294 | 0.0180 | 0.012, -0.049, -0.069 | 0.000 |
| 0.050 | 0.052 | 100.0% [98.1, 100.0] (200/200) | 93.0% [88.6, 95.8] (186/200) | 83.0% [77.2, 87.6] (166/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 83.0% [77.2, 87.6] (166/200) | 77.5% [71.2, 82.7] (155/200) | 0.0493 | 0.0302 | 0.012, -0.049, -0.069 | 0.001 |
| 0.080 | 0.083 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.0794 | 0.0486 | 0.012, -0.049, -0.069 | 0.004 |
| 0.100 | 0.104 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.0993 | 0.0608 | 0.012, -0.049, -0.069 | 0.006 |
| 0.150 | 0.156 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1493 | 0.0914 | 0.012, -0.049, -0.069 | 0.015 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.021; V1+V2+V3 0.053.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.009 / 0.012 / 0.012 | 2.526 / 2.563 / 2.563 | 1.691 / 1.752 / 1.752 | 1.978 / 2.046 / 2.046 | 2.541 / 3.625 / 3.625 | 2.771 / 3.387 / 3.387 | 2.448 / 3.128 / 3.128 |
| 0.020 | 0.009 / 0.012 / 0.012 | 2.526 / 2.553 / 2.553 | 1.691 / 1.744 / 1.744 | 1.978 / 2.050 / 2.050 | 2.501 / 3.692 / 3.692 | 2.785 / 3.514 / 3.514 | 2.493 / 3.210 / 3.210 |
| 0.030 | 0.009 / 0.012 / 0.012 | 2.526 / 2.541 / 2.541 | 1.691 / 1.742 / 1.742 | 1.978 / 1.991 / 1.991 | 2.472 / 3.676 / 3.676 | 2.792 / 3.577 / 3.577 | 2.471 / 3.209 / 3.209 |
| 0.050 | 0.009 / 0.012 / 0.012 | 2.526 / 2.546 / 2.546 | 1.691 / 1.728 / 1.728 | 1.978 / 2.040 / 2.040 | 2.480 / 3.684 / 3.684 | 2.760 / 3.554 / 3.554 | 2.543 / 3.254 / 3.254 |
| 0.080 | 0.009 / 0.012 / 0.012 | 2.526 / 2.508 / 2.526 | 1.691 / 1.737 / 1.737 | 1.978 / 1.976 / 1.978 | 2.497 / 3.741 / 3.741 | 2.708 / 3.476 / 3.476 | 2.531 / 3.488 / 3.488 |
| 0.100 | 0.009 / 0.012 / 0.012 | 2.526 / 2.476 / 2.526 | 1.691 / 1.753 / 1.753 | 1.978 / 2.044 / 2.044 | 2.484 / 3.771 / 3.771 | 2.668 / 3.533 / 3.533 | 2.487 / 3.506 / 3.506 |
| 0.150 | 0.009 / 0.012 / 0.012 | 2.526 / 2.418 / 2.526 | 1.691 / 1.738 / 1.738 | 1.978 / 1.999 / 1.999 | 2.559 / 3.724 / 3.724 | 2.654 / 3.569 / 3.569 | 2.596 / 3.552 / 3.552 |

#### Variant b: the noise of a company persists (persistence of the noise, Spearman: 0.810)

Size check at strength 0: V1 pass share 2.0% [0.8, 5.0] (4/200); its Wilson 95% interval overlaps 1% to 9% (the share is inside 1% to 9%): continue.
Critical values: the in-cut placebo rows of V1 and V2 (a shuffle of the score inside each cut: the null does not depend on the score values when there are no ties) are reused from the set at strength 0, once. The in-cut rows of the V3 swap (it reads the score against the returns, so its null depends on the strength), the persistent V1 values and the persistent V3 swap values are the OWN values of each strength, from placebo runs pooled over 10 independent signal draws of that strength (distinct seeds for each draw). The pooled critical values come from 10 draws: checked on a synthetic cell 340 x 7, 60 simulations: own / pooled critical values 0.88 to 1.09, no systematic bias; not measured on the real points or the other cells.

| Strength | weight a | V1 | V2 | V3 FCF yield | V3 earnings yield | V3 book/price | V3 all three | V1+V2+V3 | Spearman 3y (V1 sample) | Spearman 1y (V2 sample) | rival Spearman 3y (FCF, earn., book) | persistence of the score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.000 | 0.000 | 2.0% [0.8, 5.0] (4/200) | 3.5% [1.7, 7.0] (7/200) | 0.0% [0.0, 1.9] (0/200) | 71.0% [64.4, 76.8] (142/200) | 98.5% [95.7, 99.5] (197/200) | 0.0% [0.0, 1.9] (0/200) | 0.0% [0.0, 1.9] (0/200) | 0.0003 | 0.0002 | 0.012, -0.049, -0.069 | 0.810 |
| 0.020 | 0.020 | 32.0% [25.9, 38.8] (64/200) | 35.5% [29.2, 42.3] (71/200) | 2.5% [1.1, 5.7] (5/200) | 93.5% [89.2, 96.2] (187/200) | 100.0% [98.1, 100.0] (200/200) | 2.5% [1.1, 5.7] (5/200) | 1.5% [0.5, 4.3] (3/200) | 0.0194 | 0.0119 | 0.012, -0.049, -0.069 | 0.810 |
| 0.030 | 0.031 | 64.0% [57.1, 70.3] (128/200) | 58.5% [51.6, 65.1] (117/200) | 9.5% [6.2, 14.4] (19/200) | 97.5% [94.3, 98.9] (195/200) | 100.0% [98.1, 100.0] (200/200) | 9.5% [6.2, 14.4] (19/200) | 7.5% [4.6, 12.0] (15/200) | 0.0294 | 0.0180 | 0.012, -0.049, -0.069 | 0.810 |
| 0.050 | 0.051 | 95.0% [91.0, 97.3] (190/200) | 91.5% [86.8, 94.6] (183/200) | 52.0% [45.1, 58.8] (104/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 52.0% [45.1, 58.8] (104/200) | 49.5% [42.6, 56.4] (99/200) | 0.0494 | 0.0303 | 0.012, -0.049, -0.069 | 0.810 |
| 0.080 | 0.083 | 100.0% [98.1, 100.0] (200/200) | 99.5% [97.2, 99.9] (199/200) | 95.5% [91.7, 97.6] (191/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 95.5% [91.7, 97.6] (191/200) | 95.0% [91.0, 97.3] (190/200) | 0.0795 | 0.0487 | 0.012, -0.049, -0.069 | 0.809 |
| 0.100 | 0.104 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.0995 | 0.0609 | 0.012, -0.049, -0.069 | 0.808 |
| 0.150 | 0.156 | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 100.0% [98.1, 100.0] (200/200) | 0.1496 | 0.0915 | 0.012, -0.049, -0.069 | 0.805 |

Simulations for each row: 200. Intervals: Wilson 95%.

80% strength by linear interpolation between the grid points: V1 0.040; V1+V2+V3 0.070.

Critical values used (for each strength and condition: in-cut 95th percentile / persistent 95th percentile / critical value):

| Strength | V1 mean | V1 Newey-West t | V1 cluster t | V2 Newey-West t | V3 t (free cash flow yield) | V3 t (earnings yield) | V3 t (book to price) |
|---|---|---|---|---|---|---|---|
| 0.000 | 0.010 / 0.018 / 0.018 | 2.282 / 4.036 / 4.036 | 1.555 / 1.756 / 1.756 | 2.010 / 2.130 / 2.130 | 2.491 / 4.547 / 4.547 | 2.847 / 3.928 / 3.928 | 2.632 / 3.702 / 3.702 |
| 0.020 | 0.010 / 0.018 / 0.018 | 2.282 / 4.122 / 4.122 | 1.555 / 1.739 / 1.739 | 2.010 / 2.150 / 2.150 | 2.476 / 4.608 / 4.608 | 2.903 / 4.059 / 4.059 | 2.670 / 3.751 / 3.751 |
| 0.030 | 0.010 / 0.018 / 0.018 | 2.282 / 4.111 / 4.111 | 1.555 / 1.733 / 1.733 | 2.010 / 2.185 / 2.185 | 2.470 / 4.628 / 4.628 | 2.921 / 4.089 / 4.089 | 2.662 / 3.717 / 3.717 |
| 0.050 | 0.010 / 0.018 / 0.018 | 2.282 / 4.082 / 4.082 | 1.555 / 1.706 / 1.706 | 2.010 / 2.056 / 2.056 | 2.492 / 4.653 / 4.653 | 3.057 / 4.020 / 4.020 | 2.575 / 3.742 / 3.742 |
| 0.080 | 0.010 / 0.018 / 0.018 | 2.282 / 4.030 / 4.030 | 1.555 / 1.677 / 1.677 | 2.010 / 2.198 / 2.198 | 2.498 / 4.706 / 4.706 | 2.979 / 4.026 / 4.026 | 2.545 / 3.775 / 3.775 |
| 0.100 | 0.010 / 0.018 / 0.018 | 2.282 / 4.009 / 4.009 | 1.555 / 1.648 / 1.648 | 2.010 / 2.175 / 2.175 | 2.522 / 4.638 / 4.638 | 2.983 / 4.054 / 4.054 | 2.567 / 3.797 / 3.797 |
| 0.150 | 0.010 / 0.018 / 0.018 | 2.282 / 3.954 / 3.954 | 1.555 / 1.621 / 1.621 | 2.010 / 2.209 / 2.209 | 2.565 / 4.602 / 4.602 | 3.012 / 4.290 / 4.290 | 2.563 / 4.016 / 4.016 |

## Limits

The power is for the signal model stated above (a Gaussian copula with the return of the cut); it is not the power for any real signal. The panel inputs are conventions unless a source is printed. No rule was changed.

Total run time: 702 s.
