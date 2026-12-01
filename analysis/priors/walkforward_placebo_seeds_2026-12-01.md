# Placebo of the walk-forward test for 500 seeds (report only)

*A measurement for the design owner. It changes no verdict and no rule. It holds no value of the real score.*

## Question
H reads one placebo draw (seed 7). How often does a correct harness give a t of 2.0 or more in size?

## Data and command
- Command: `fa dcf walkforward --cuts 2017..2023 --cache <store> --tickers-file rust/mapcheck/universe/sp500.txt --placebo-seeds 500 --placebo-csv analysis/priors/walkforward_placebo_seeds_2026-12-01.csv --out <page>`
- Store commit: 7b43b81e (clean). Code commit: 08aaf7d (the branch before the change), with the change of this commit (the option `--placebo-csv` and the V2 and V3 columns).
- Design: version 4 (merge b772095 of PR 384, file commit aae6e99). The cuts are "design changed after a seen result; not blind".
- Seeds 1 to 500. Only the shuffle changes. The models run once; the rows are reused.
- The file: `analysis/priors/walkforward_placebo_seeds_2026-12-01.csv`, one row for each seed.

## Columns
| Column | Meaning |
|---|---|
| seed | the seed of the shuffle (seed 7 is the placebo of part H) |
| mean_rank_corr | mean over the 6 cuts that have a 3-year return of the rank correlation of the shuffled P50 / price with the 3-year excess return (shuffle inside each cut) |
| nw_t_lag3, nw_t_lag0 | Newey-West t of that mean, with 3 and with 0 lags (3 lags is the rule of H) |
| plain_t | plain t of the mean over the cuts (n - 1) |
| cluster_t | two-way cluster t (cut and company) of the pooled slope of the z-ranks |
| v2_share_positive, v2_mean_excess, v2_nw_t | V2 form at 1 year: share of cuts where the top quintile of the shuffled score beats the equal weight, the mean excess, its Newey-West t (1 lag) |
| v3_fcf_*, v3_earnings_*, v3_book_* | V3 form against each rival: the mean paired difference (rank correlation of the shuffled score less that of the rival) and its Newey-West t (3 lags) |

For V2 and V3 the P50 / price is shuffled inside each cut over all its points. The rival is NOT shuffled. So the V3 difference
is not centred on 0: it is the placebo score against a real rival, and it follows the rank correlation of the rival itself.
An empty cell means that the t has no value (no variance).

## Summary (500 seeds)
Mean rank correlation: 5th percentile -0.037, median +0.001, 95th percentile +0.035. Seed 7: mean -0.041, Newey-West t -2.76.

| Form of t | t at 5th, 50th, 95th percentile | Share with abs t of 2.0 or more | Share with t of 2.0 or more |
|---|---|---|---|
| Newey-West, 3 lags (the rule of H) | -3.73, 0.06, 3.55 | 27.6% | 13.4% |
| Newey-West, 0 lags | -2.26, 0.03, 2.11 | 15.4% | 7.2% |
| Plain t over the cuts | -2.06, 0.03, 1.93 | 10.6% | 4.6% |
| Two-way cluster t | -2.22, 0.05, 2.06 | 12.8% | 6.0% |
| V2 Newey-West t (1 lag) | -2.60, -0.05, 2.32 | 17.8% | 7.2% |

V2 mean excess: 5th percentile -2.1%, median 0.0%, 95th percentile +2.2%.
V3 mean difference (5th, 50th, 95th percentile): free cash flow yield -0.041, -0.007, +0.030 (share with abs t of 2.0 or more 2.2%);
earnings yield +0.004, +0.038, +0.075 (7.0%); book to price +0.032, +0.066, +0.103 (24.8%).

## Reading
- A correct harness gives abs t of 2.0 or more in 27.6% of the seeds with the rule of H, against about 5% for a normal t. The t is too wide with 6 cuts.
- With 0 lags the share is 15.4%, with the plain t 10.6%. The t distribution with 5 degrees of freedom has about 10% of its mass beyond 2.0 in size, so the plain t is near its theory.
- The seed of H (7) is in the tail of the means (about 1.9 standard deviations below 0).
- The Newey-West t of V2 has the same width problem (17.8%).

## Limits
Six cuts, one store, the list of today (SURVIVOR BIAS). The seeds are 500 draws of one design; a percentile has a sampling error of about 1 point.
