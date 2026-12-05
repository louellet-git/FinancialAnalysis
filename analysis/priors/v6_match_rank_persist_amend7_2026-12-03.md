Status: NOT VALIDATED (Quality and Risk, amendment 7 item 3, step 3). Binary of code c34151b (wf_power unchanged since 52973bf). Run 2026-12-03 20:05:52 UTC, about 1 s. The real value -0.005 is the mean over the pairs of the seen rank persistence of the two upper float thirds under rule 1 (`v6_seen_counts_amend7_2026-12-03.md`); n = 790 = floor(878 x 0.9000) (the smallest blind count of the two upper float thirds, `v6_counts_amend7_2026-12-03.md`, times the lowest seen usable share). The `--out` path below was a scratch file. Result: the matched input is 0.0000, at or under 0.05, so the power cell is the 0.05 cell (variant b), as before rule 1.

# Match of the rank persistence (version 6, amendment 1)

Command: `fa dcf walkforward-power --panel-synth --names 790 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --match-rank-persist -0.005 --out /tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/s2/match790.md`.

Statistic: the Spearman of the excess return (less the equal-weight mean of the start-month group; a month under 30 points joins its quarter) of the same companies between adjacent cuts, the mean over the pairs; synthetic: the mean over 20 panels (seeds 1 to 20) of 790 names x 4 cuts, window 1.0 years, cuts 1.0 years apart; search: bisection on [0, 0.95], tolerance 0.005.

| | value |
|---|---|
| real value (given with --match-rank-persist) | -0.0050 |
| matched synthetic value | -0.0031 |
| rank-persistence input | 0.0000 |
| residual (synthetic less real) | +0.0019 |
| matched (absolute residual at most 0.005) | yes |
