# Walk-forward test of the automatic model (M2, phase 1)
Validation note (2026-12-01, Quality and Risk, PASS-WITH-NOTES on the numbers; text added, numbers not regenerated): TOTAL of the seen cuts 2017-2023 only; no blind cut in this run; not blind (design changed after a seen result). Run 1 is the record of design version 3 (TOTAL FAIL); this run is the record of design version 5 (TOTAL FAIL); both stay. The group rows of the design (index members and others, size, sector; the companies that left, by reason) come with the M1 universe. The V1 critical value of the mean is 0.055 (the table below prints 0.06 by rounding).
Store commit: 5db94b045b9d380943da145ffe02970a70f41fb8 (store, clean). Code commit: 8ba49d3ea34ea733beb5949751b0e82a13257c75 (clean).
SURVIVOR BIAS: the universe is sp500.txt (tickers of today). The companies that failed or were bought are not in it. S = FAIL, so the total cannot pass. The universe of each date with the companies that left needs ticket M1 (no data yet).
DESIGN VERSION 5: third change after a seen result (version 5). Run 1 (design version 3) is the record. Version 4 changed H, the shuffle group and the return measure after run 1 (run 1 shuffled inside each filing date, which kept the timing; the excess return is the return less the equal weight of the scored names of the same cut over the same window); its run stopped at H (seed 7, Newey-West t -2.76). Version 5 changes the rule of H (the centre of 500 placebo runs) and the critical value of each t condition (the larger of the 95th percentiles of the same statistic over 500 placebo runs of the cut and 500 persistent placebo runs; V3 with a paired swap null). The cuts below are "design changed after a seen result; not blind" and cannot make a PASS of record. The rows of run 1 and of version 4 are in the pass table.
Disclosure (2026-12-01): a test run of the first v5 build (commit bc3d7b5, with the wrong shuffle group: all points of the cut) on the seen cuts 2017-2023 reported its TOTAL line: FAIL on S, B and the V rows; no V value was reported. H passed in it (mean of the placebo means +0.0003, se 0.0010). The design was frozen after that (Quality and Risk, RECORD.md 6afed2f).
Years of data: facts filed from 2009; prices 2016-11-18 to 2026-11-25 (SPY file); cuts 2017 to 2023 (filings of 2018 to 2024). Returns are price returns (no dividends): the store has no dividends.
Counts for each base year (cut Y: the 10-K filings of Y + 1; the table uses the facts filed by 31 December of Y):
| cut | blind | universe | table companies | 10-K filings | with a price | with a model | with 1-year return | with 3-year return | left (by reason) |
|---|---|---|---|---|---|---|---|---|---|
| 2017 | design changed after a seen result; not blind | 448 | 442 | 453 | 449 | 323 | 323 | 323 | not available until M1 |
| 2018 | design changed after a seen result; not blind | 459 | 450 | 466 | 463 | 334 | 334 | 334 | not available until M1 |
| 2019 | design changed after a seen result; not blind | 469 | 466 | 471 | 468 | 341 | 341 | 341 | not available until M1 |
| 2020 | design changed after a seen result; not blind | 474 | 471 | 478 | 476 | 338 | 338 | 338 | not available until M1 |
| 2021 | design changed after a seen result; not blind | 479 | 478 | 483 | 481 | 346 | 346 | 346 | not available until M1 |
| 2022 | design changed after a seen result; not blind | 486 | 483 | 486 | 486 | 349 | 349 | 336 | not available until M1 |
| 2023 | design changed after a seen result; not blind | 488 | 485 | 491 | 491 | 357 | 357 | 0 | not available until M1 |
Share of the 10-K filings that the model can value, by class (all cuts). A class other than standard has no model in this test; the utility and the bank have their own models outside it. A miner has no template of its own: it is in the class standard.
| class | filings | valued | cannot value | share valued | main reason of the refusals |
|---|---|---|---|---|---|
| standard | 2682 | 2388 | 294 | 89% | the model refuses the company (258) |
| bank | 154 | 0 | 154 | 0% | class has no model in this test (154) |
| insurer | 124 | 0 | 124 | 0% | class has no model in this test (124) |
| utility | 191 | 0 | 191 | 0% | class has no model in this test (191) |
| real estate | 177 | 0 | 177 | 0% | class has no model in this test (177) |
| miner | 0 | 0 | 0 | n/a | - |
| fund | 0 | 0 | 0 | n/a | - |
| other | 0 | 0 | 0 | n/a | - |
Run time: 166 s (both runs: the test and the poison run; the placebo runs are included). Token cost: 0 (a scheduled run has no agent). Variants of the family: 3 (design version 3 run 1, version 4, and this run of version 5; the deflated measures use 3; this run: the default model, 1000 value paths, 2000 band paths, seed 7; a changed option is a new variant; the ladder L1 to L4 of phase 2 is not run).
WARNING: the beta was dropped in 383 model(s) of this run (fewer than 104 weekly returns with SPY, the first two years of the data or a short price history): the default beta is used there.

## Pass table
Design: `analysis/priors/walk_forward_design_2026-11-30.md`, design e954025 (merge of PR 394), file commit 878d3b4. The pass rules are those of its section 4 (version 5) and are not tuned in this run. A PASS is "consistent with" an edge, not a proof. The cuts are labelled "design changed after a seen result; not blind": their scored years are before 2026-11-30.
Command: `fa dcf walkforward --cuts 2017..2023 --cache fa-data --tickers-file sp500.txt --out m2_record_2026-12-01.md`
| part | rule (design section 4, version 5) | result | verdict |
|---|---|---|---|
| S survivorship | every cut has the universe of its date with the companies that left | SURVIVOR BIAS (names of today) | FAIL |
| P point in time | the poison run gives the same rows | 3328 rows and 7 tables compared, 0 differences | PASS |
| H placebo | the mean of the 500 placebo means (shuffle inside each cut, seeds 1 to 500) is inside 2 standard errors of 0 | mean +0.0008, standard deviation 0.0223, standard error 0.0010 (2 se = 0.0020); seed 7: mean -0.041, Newey-West t -2.76 (a report row) | PASS |
| B bands | the T1 rule (inside 75% to 85%, each tail 5% to 15%) in at least 80% of the cells | 11 of 36 cells (31%) | FAIL |
| V1 rank | the mean rank correlation is above 0 and above the 95th percentile of the placebo means; the Newey-West t and the two-way cluster t are each above the 95th percentile of the same t over the placebo runs (the larger of the two placebos) | mean +0.030; V1 mean rank correlation 0.030 against 0.06 (cut 0.03, persistent 0.06); V1 Newey-West t (3 lags) 1.418 against 5.70 (cut 3.55, persistent 5.70); V1 two-way cluster t 0.849 against 2.05 (cut 2.05, persistent 1.88) | FAIL |
| V2 spread | the top quintile beats the equal weight in 60% of the cuts at 1 year, the mean excess is above 0, and its Newey-West t is above the 95th percentile of the same t over the placebo runs | positive in 43% of 7 cuts, mean excess -0.3%; V2 Newey-West t (1 lag) -0.216 against 2.47 (cut 2.32, persistent 2.47) | FAIL |
| V3 rivals | P50 / price beats each rival: the mean paired difference is above 0 and its t is above the 95th percentile of the paired t over the placebo runs (swap null) | free cash flow yield +0.022 (V3 paired Newey-West t, free cash flow yield 2.880 against 5.11 (cut 4.09, persistent 5.11); not beaten); earnings yield +0.067 (V3 paired Newey-West t, earnings yield 3.187 against 5.47 (cut 3.82, persistent 5.47); not beaten); book to price +0.095 (V3 paired Newey-West t, book to price 4.157 against 6.83 (cut 3.65, persistent 6.83); not beaten) | FAIL |
| TOTAL | S, P, H, B, V1, V2 and V3 all pass | S FAIL, P PASS, H PASS, B FAIL, V1 FAIL, V2 FAIL, V3 FAIL | FAIL |

Run 1 (design version 3, the record), as that page printed it:
| part | run 1 result | run 1 verdict |
|---|---|---|
| S | SURVIVOR BIAS (names of today) | FAIL |
| P | 3328 rows and 7 tables compared, 0 differences | PASS |
| H | mean rank correlation +0.035, Newey-West t 2.59 | FAIL |
| B | 11 of 36 cells (31%) | FAIL |
| V1 | mean +0.044, Newey-West t 2.36, cluster t 1.16, 95th percentile +0.045 | FAIL |
| V2 | positive in 43% of 7 cuts, mean excess +0.1%, t 0.08 | FAIL |
| V3 | free cash flow yield t 4.44; earnings yield t 3.49; book to price t 4.06 | PASS |
| TOTAL | S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 PASS | FAIL |

Version 4 run (stopped at H), as that page printed it:
| part | version 4 result | version 4 verdict |
|---|---|---|
| S | SURVIVOR BIAS (names of today) | FAIL |
| P | 3328 rows and 7 tables compared, 0 differences | PASS |
| H | mean rank correlation -0.041, Newey-West t -2.76 (seed 7) | FAIL |
| B | 11 of 36 cells (31%) | FAIL |
| V1 | not read: H failed first | FAIL (not read) |
| V2 | not read: H failed first | FAIL (not read) |
| V3 | not read: H failed first | FAIL (not read) |
| TOTAL | S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 FAIL | FAIL |
TOTAL = FAIL: SURVIVOR BIAS. The rows of the other parts show what the engine does on the names of today; they cannot pass the total.

### Placebo distributions (500 runs of the placebo of the cut and 500 of the persistent placebo; seeds 1 to 500)
Shuffle group: version 4 permuted P50 / price inside each cut over the points with a 3-year return (the sample of V1). Version 5 as first committed (bc3d7b5) permuted over all points of the cut: that was a deviation from the design, whose shuffle group is the points that enter the statistic, as in version 4. Version 5 now permutes over the points of the sample of the statistic that it tests: the points with a 3-year return for V1 and H, with a 1-year return for V2, and the points of the pair for V3 (the swap). The persistent placebo keeps one permutation of the company identities for all cuts, and a name outside the sample of a cut drops out of that cut.
H: mean of the placebo means +0.0008, standard deviation 0.0223, standard error 0.0010. The critical value is the larger of the two 95th percentiles.
| statistic | real | cut: 5th, 50th, 95th | persistent: 5th, 50th, 95th | critical value |
|---|---|---|---|---|
| V1 mean rank correlation | 0.030 | -0.037, 0.001, 0.035 | -0.056, 0.001, 0.055 | 0.055 |
| V1 Newey-West t (3 lags) | 1.418 | -3.726, 0.064, 3.552 | -4.676, 0.050, 5.696 | 5.696 |
| V1 two-way cluster t | 0.849 | -2.221, 0.051, 2.055 | -1.763, 0.029, 1.884 | 2.055 |
| V2 Newey-West t (1 lag) | -0.216 | -2.599, -0.046, 2.322 | -2.582, 0.069, 2.471 | 2.471 |
| V3 paired Newey-West t, free cash flow yield | 2.880 | -3.021, 0.002, 4.086 | -5.394, -0.045, 5.109 | 5.109 |
| V3 paired Newey-West t, earnings yield | 3.187 | -3.296, 0.120, 3.816 | -4.783, -0.162, 5.467 | 5.467 |
| V3 paired Newey-West t, book to price | 4.157 | -3.371, 0.025, 3.648 | -6.453, -0.027, 6.831 | 6.831 |
| V1 Newey-West t (0 lags), a report | not read | -2.257, 0.034, 2.114 | -3.669, 0.053, 4.349 | 4.349 (a report) |
| V1 plain t over the cuts, a report | not read | -2.061, 0.031, 1.930 | -3.349, 0.048, 3.970 | 3.970 (a report) |

### Cells of part B (revenue and free cash flow, row of record, T+1 to T+3)
| cut | series | horizon | n | below P10 | inside | above P90 | rule |
|---|---|---|---|---|---|---|---|
| 2017 | revenue | T+1 | 334 | 5.7% | 88.0% | 6.3% | FAILS |
| 2017 | revenue | T+2 | 334 | 6.9% | 85.6% | 7.5% | FAILS |
| 2017 | revenue | T+3 | 334 | 12.6% | 78.4% | 9.0% | ok |
| 2017 | free cash flow | T+1 | 334 | 17.7% | 74.6% | 7.8% | FAILS |
| 2017 | free cash flow | T+2 | 333 | 13.5% | 77.5% | 9.0% | ok |
| 2017 | free cash flow | T+3 | 331 | 12.7% | 73.4% | 13.9% | FAILS |
| 2018 | revenue | T+1 | 341 | 13.5% | 82.1% | 4.4% | FAILS |
| 2018 | revenue | T+2 | 341 | 22.9% | 69.8% | 7.3% | FAILS |
| 2018 | revenue | T+3 | 341 | 9.7% | 75.4% | 15.0% | ok |
| 2018 | free cash flow | T+1 | 340 | 14.7% | 79.4% | 5.9% | ok |
| 2018 | free cash flow | T+2 | 338 | 12.7% | 75.1% | 12.1% | ok |
| 2018 | free cash flow | T+3 | 338 | 17.5% | 69.8% | 12.7% | FAILS |
| 2019 | revenue | T+1 | 349 | 25.2% | 61.6% | 13.2% | FAILS |
| 2019 | revenue | T+2 | 349 | 10.6% | 68.2% | 21.2% | FAILS |
| 2019 | revenue | T+3 | 349 | 7.4% | 76.5% | 16.0% | FAILS |
| 2019 | free cash flow | T+1 | 347 | 15.6% | 67.7% | 16.7% | FAILS |
| 2019 | free cash flow | T+2 | 347 | 18.4% | 66.0% | 15.6% | FAILS |
| 2019 | free cash flow | T+3 | 347 | 19.3% | 64.0% | 16.7% | FAILS |
| 2020 | revenue | T+1 | 363 | 3.9% | 64.5% | 31.7% | FAILS |
| 2020 | revenue | T+2 | 363 | 6.1% | 64.7% | 29.2% | FAILS |
| 2020 | revenue | T+3 | 363 | 6.3% | 71.6% | 22.0% | FAILS |
| 2020 | free cash flow | T+1 | 363 | 22.0% | 64.5% | 13.5% | FAILS |
| 2020 | free cash flow | T+2 | 363 | 20.9% | 65.8% | 13.2% | FAILS |
| 2020 | free cash flow | T+3 | 362 | 13.0% | 74.0% | 13.0% | FAILS |
| 2021 | revenue | T+1 | 369 | 8.9% | 81.8% | 9.2% | ok |
| 2021 | revenue | T+2 | 369 | 12.7% | 79.7% | 7.6% | ok |
| 2021 | revenue | T+3 | 369 | 8.9% | 84.8% | 6.2% | ok |
| 2021 | free cash flow | T+1 | 369 | 22.0% | 71.0% | 7.0% | FAILS |
| 2021 | free cash flow | T+2 | 368 | 16.0% | 76.9% | 7.1% | FAILS |
| 2021 | free cash flow | T+3 | 368 | 15.2% | 77.2% | 7.6% | FAILS |
| 2022 | revenue | T+1 | 355 | 15.2% | 80.6% | 4.2% | FAILS |
| 2022 | revenue | T+2 | 355 | 12.7% | 82.0% | 5.4% | ok |
| 2022 | revenue | T+3 | 355 | 8.7% | 85.4% | 5.9% | FAILS |
| 2022 | free cash flow | T+1 | 353 | 14.4% | 78.8% | 6.8% | ok |
| 2022 | free cash flow | T+2 | 353 | 15.3% | 79.3% | 5.4% | FAILS |
| 2022 | free cash flow | T+3 | 351 | 11.4% | 81.2% | 7.4% | ok |
A cut has band rows only when the three fiscal years after its base year are filed. A cell with fewer than 20 rows is not listed.

### Rank correlation of each cut (P50 / price with the 3-year excess return)
- cut 2017 (design changed after a seen result; not blind): n 323, rank correlation -0.043
- cut 2018 (design changed after a seen result; not blind): n 334, rank correlation -0.049
- cut 2019 (design changed after a seen result; not blind): n 341, rank correlation +0.122
- cut 2020 (design changed after a seen result; not blind): n 338, rank correlation +0.071
- cut 2021 (design changed after a seen result; not blind): n 346, rank correlation +0.042
- cut 2022 (design changed after a seen result; not blind): n 336, rank correlation +0.034

## Reported with no pass rule
A subset of the cuts has no critical value of its own: these rows are statistics only, with no verdict.
### All cuts, excess return
- V1 (3-year return): mean rank correlation +0.030 over 6 cuts; Newey-West t 1.42; two-way cluster t 0.85.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation +0.033 over 6 cuts; Newey-West t 1.31.
- V1 at 1 year: mean rank correlation -0.024 over 7 cuts; Newey-West t -0.63.
- V2 (top quintile less equal weight, 1 year): positive in 3 of 7 cuts; mean excess -0.3%; Newey-West t -0.22. At 3 years: mean excess +10.1%, t 2.68.
- V3 against free cash flow yield: mean difference of the rank correlations +0.022 over 6 cuts; Newey-West t 2.88.
- V3 against earnings yield: mean difference of the rank correlations +0.067 over 6 cuts; Newey-West t 3.19.
- V3 against book to price: mean difference of the rank correlations +0.095 over 6 cuts; Newey-West t 4.16.
### Without the scored years 2020 to 2022 (cuts 2017, 2018, 2022, 2023), excess return
- V1 (3-year return): mean rank correlation -0.019 over 3 cuts; Newey-West t -1.21; two-way cluster t -0.60.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation -0.026 over 3 cuts; Newey-West t -1.26.
- V1 at 1 year: mean rank correlation -0.083 over 4 cuts; Newey-West t -9.94.
- V2 (top quintile less equal weight, 1 year): positive in 1 of 4 cuts; mean excess -1.7%; Newey-West t -1.30. At 3 years: mean excess +8.8%, t 1.56.
- V3 against free cash flow yield: mean difference of the rank correlations +0.031 over 3 cuts; Newey-West t 3.67.
- V3 against earnings yield: mean difference of the rank correlations +0.076 over 3 cuts; Newey-West t 2.95.
- V3 against book to price: mean difference of the rank correlations +0.098 over 3 cuts; Newey-West t 2.58.
### Only the scored years 2020 to 2022 (cuts 2019, 2020, 2021), excess return
- V1 (3-year return): mean rank correlation +0.078 over 3 cuts; Newey-West t 5.09; two-way cluster t 2.12.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation +0.092 over 3 cuts; Newey-West t 4.47.
- V1 at 1 year: mean rank correlation +0.055 over 3 cuts; Newey-West t 1.30.
- V2 (top quintile less equal weight, 1 year): positive in 2 of 3 cuts; mean excess +1.6%; Newey-West t 1.55. At 3 years: mean excess +11.4%, t 2.77.
- V3 against free cash flow yield: mean difference of the rank correlations +0.014 over 3 cuts; Newey-West t 1.61.
- V3 against earnings yield: mean difference of the rank correlations +0.059 over 3 cuts; Newey-West t 5.76.
- V3 against book to price: mean difference of the rank correlations +0.093 over 3 cuts; Newey-West t 38.74.
### All cuts, raw total price return
- V1 (3-year return): mean rank correlation +0.044 over 6 cuts; Newey-West t 2.36; two-way cluster t 1.16.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation +0.037 over 6 cuts; Newey-West t 1.45.
- V1 at 1 year: mean rank correlation -0.016 over 7 cuts; Newey-West t -0.40.
- V2 (top quintile less equal weight, 1 year): positive in 3 of 7 cuts; mean excess +0.1%; Newey-West t 0.08. At 3 years: mean excess +10.9%, t 3.24.
- V3 against free cash flow yield: mean difference of the rank correlations +0.027 over 6 cuts; Newey-West t 4.44.
- V3 against earnings yield: mean difference of the rank correlations +0.072 over 6 cuts; Newey-West t 3.49.
- V3 against book to price: mean difference of the rank correlations +0.108 over 6 cuts; Newey-West t 4.06.
### Without the scored years 2020 to 2022 (cuts 2017, 2018, 2022, 2023), raw total price return
- V1 (3-year return): mean rank correlation -0.002 over 3 cuts; Newey-West t -0.12; two-way cluster t -0.05.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation -0.023 over 3 cuts; Newey-West t -1.11.
- V1 at 1 year: mean rank correlation -0.082 over 4 cuts; Newey-West t -4.65.
- V2 (top quintile less equal weight, 1 year): positive in 1 of 4 cuts; mean excess -2.0%; Newey-West t -1.32. At 3 years: mean excess +9.6%, t 1.77.
- V3 against free cash flow yield: mean difference of the rank correlations +0.028 over 3 cuts; Newey-West t 5.89.
- V3 against earnings yield: mean difference of the rank correlations +0.078 over 3 cuts; Newey-West t 3.35.
- V3 against book to price: mean difference of the rank correlations +0.111 over 3 cuts; Newey-West t 2.98.
### Only the scored years 2020 to 2022 (cuts 2019, 2020, 2021), raw total price return
- V1 (3-year return): mean rank correlation +0.090 over 3 cuts; Newey-West t 3.25; two-way cluster t 1.77.
- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation +0.097 over 3 cuts; Newey-West t 4.08.
- V1 at 1 year: mean rank correlation +0.072 over 3 cuts; Newey-West t 2.32.
- V2 (top quintile less equal weight, 1 year): positive in 2 of 3 cuts; mean excess +3.0%; Newey-West t 2.09. At 3 years: mean excess +12.2%, t 2.29.
- V3 against free cash flow yield: mean difference of the rank correlations +0.026 over 3 cuts; Newey-West t 2.35.
- V3 against earnings yield: mean difference of the rank correlations +0.067 over 3 cuts; Newey-West t 3.85.
- V3 against book to price: mean difference of the rank correlations +0.104 over 3 cuts; Newey-West t 7.08.
### Exit rows (design step 7)
- V1, V2, V3 with performance exits at the last price, then -30% (the primary rule): not available until M1 (no exit data, no number).
- V1, V2, V3 with performance exits at -42% (severe): not available until M1 (no exit data, no number).
- V1, V2, V3 with performance exits at -100% (the worst bound): not available until M1 (no exit data, no number).
- V1, V2, V3 with all exits at the last price only (the old rule): not available until M1 (no exit data, no number).

## Limits
- The universe is the list of today: companies that failed, were bought or left the index are missing (SURVIVOR BIAS). The cut tables are estimated on the same list.
- The returns are price returns with no dividends. A company with no price 1 or 3 years after the date has no return at that horizon.
- The facts are the SEC company facts of the store: the vintage of a filing day has the facts filed on or before that day, so a restatement filed later does not enter. The filing date of a fact can come from a later filing (trap 4 of `docs/HIDDEN-ASSUMPTIONS.md`): the cut is safe, not exact.
- The price is the close of the first trading day after the filing. The cuts are overlapping 3-year windows: the Newey-West lags are the horizon in years (3 lags at 3 years). A cut has 20 or more points to count.
- The placebo of the cut permutes P50 / price inside each cut; the persistent placebo uses one permutation of the company identities for all cuts (a name with no partner in a cut drops out of it); the paired null of V3 swaps the score and the rival of each company with probability 1/2 (inside each cut, and with one coin for each company in the persistent placebo). The returns are excess returns: the company return less the equal weight of the scored names of the cut over the same window; the raw returns are report rows.
- Phase 2 of the design (calibration change, failure rows, factor exposure, ladder) is not in this page.
