# Match of the rank persistence (version 6, amendment 1)

Command: `fa dcf walkforward-power --panel-synth --names 1283 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --match-rank-persist 0.064 --out v6_match_rank_persist_2026-12-03.md`.

Statistic: the Spearman of the excess return (less the equal-weight mean of the start-month group; a month under 30 points joins its quarter) of the same companies between adjacent cuts, the mean over the pairs; synthetic: the mean over 20 panels (seeds 1 to 20) of 1283 names x 4 cuts, window 1.0 years, cuts 1.0 years apart; search: bisection on [0, 0.95], tolerance 0.005.

| | value |
|---|---|
| real value (given with --match-rank-persist) | 0.0640 |
| matched synthetic value | 0.0644 |
| rank-persistence input | 0.0612 |
| residual (synthetic less real) | +0.0004 |
| matched (absolute residual at most 0.005) | yes |

## Reading

- The real value 0.064 is the mean of the 6 pairs on the harness points of the seen start years 2017 to 2023, two upper float thirds (`analysis/priors/v6_seen_counts_2026-12-03.md`, branch `claude/v6-harness`). It replaces the earlier input 0.152 (all companies of the store), which was not the decision population (finding F2 of Quality and Risk).
- The matched input is 0.0612. The calibration rule: an input above 0.05 and up to 0.3 reads the 0.3 cell. So the power of record is the validated 1,000-simulation cell at rank persistence 0.3 (`analysis/priors/v6_power_4cuts_1000sims_rp0.3.md`), not a new cell.
- The four forms of the seen statistic on the seen page (two upper thirds 0.064, all that stay 0.058, diagnostic A 0.067, diagnostic B 0.059) all give a mean between 0.05 and 0.3. The pairs are not stable: the standard deviation of the pairs is 0.13 to 0.17, and the sign of the pairs 2019-2020 and 2020-2021 changes with the month groups. The reading of the cell does not change.
