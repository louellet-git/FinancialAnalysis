Status: NOT VALIDATED (Quality and Risk gate G-A). Code: d32f7ac (branch claude/v6-harness; the later commits do not change this code path). Store: fa-data 773b91e (the filing lists of every candidate and the 200 sampled 10-K documents, docs/DATA-SOURCES.md).

# Match of the rank persistence (version 6, amendment 1)

Command: `fa dcf walkforward-power --panel-synth --names 1132 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --match-rank-persist 0.003 --out match.md`.

Statistic: the Spearman of the excess return (less the equal-weight mean of the start-month group; a month under 30 points joins its quarter) of the same companies between adjacent cuts, the mean over the pairs; synthetic: the mean over 20 panels (seeds 1 to 20) of 1132 names x 4 cuts, window 1.0 years, cuts 1.0 years apart; search: bisection on [0, 0.95], tolerance 0.005.

| | value |
|---|---|
| real value (given with --match-rank-persist) | 0.0030 |
| matched synthetic value | 0.0071 |
| rank-persistence input | 0.0000 |
| residual (synthetic less real) | +0.0041 |
| matched (absolute residual at most 0.005) | yes |
