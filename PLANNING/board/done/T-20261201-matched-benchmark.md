---
id: T-20261201-matched-benchmark
title: Backtest headline benchmark = equal weight of the names scored on each date (date-matched)
area: trading
status: done
merged: PR 390
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/matched-benchmark
created: 2026-12-01
acceptance: "`fa portfolio backtest` prints a date-matched equal-weight line (all names scored on each date, same engine, calendar, costs and hold) and uses it for the headline excess and the GATE line; the old line stays as ew-scored (all names ever scored); the gap is printed as the cost of the model filters; a fixture test with a random score and N = all names gives excess exactly 0; the 50-seed zero-cost placebo mean is near 0 against the new headline."
---
Cause found 2026-11-30 (placebo drag, question of the Head of Staff): the zero-cost placebo lagged the scored equal weight by
-1.75%/yr (50 seeds, sd 1.11). The benchmark held all 405 names scored at any date; the strategy can choose only among
the names scored on each date (313 to 372). The date-matched equal weight gives 13.90%/yr against 15.75%: the model filters
(P50 > 0, filing age, fresh close) cost about 1.85 points a year in 2018-2026. Against the matched line the placebo is
+0.09 (standard error 0.16).
