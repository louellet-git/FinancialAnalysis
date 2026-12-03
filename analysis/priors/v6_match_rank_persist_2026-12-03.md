# Match of the rank persistence (version 6, amendment 1)

Command: `fa dcf walkforward-power --panel-synth --names 1283 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --match-rank-persist 0.152 --out v6_match_rank_persist_2026-12-03.md`.

Statistic: the Spearman of the excess return (less the equal-weight mean of the start-month group; a month under 30 points joins its quarter) of the same companies between adjacent cuts, the mean over the pairs; synthetic: the mean over 20 panels (seeds 1 to 20) of 1283 names x 4 cuts, window 1.0 years, cuts 1.0 years apart; search: bisection on [0, 0.95], tolerance 0.005.

| | value |
|---|---|
| real value (given; `fa dcf float-proxy persistence`) | 0.1520 |
| matched synthetic value | 0.1518 |
| rank-persistence input | 0.1494 |
| residual (synthetic less real) | -0.0002 |
| matched (absolute residual at most 0.005) | yes |
