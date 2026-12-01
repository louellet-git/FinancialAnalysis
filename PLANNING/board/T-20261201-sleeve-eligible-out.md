---
id: T-20261201-sleeve-eligible-out
title: Write the list of the eligible names of the DCF sleeve (rule 6 benchmark) to a file
area: trading
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: S3
order: 0.027
branch: claude/sleeve-eligible-out
created: 2026-12-01
acceptance: `fa dcf sleeve ... --eligible-out FILE` writes `rebalance_date,ticker` for each name that passes rule 1 (a) to (e), in alphabetical order, with no price; a test with a fixed answer; on 2024-08-20, 2025-11-20, 2026-08-20 and 2026-11-23 (store 48f0b33) the targets of main are the same as the targets of b6109ad, and the eligible list of main is the same as the list of b6109ad with the same print added.
---
Asked by the Head of Quant Research for the scorecard of the paper sleeve: the benchmark of rule 6 is the equal weight of
all eligible names on the same dates, so the scorecard needs the list. A new output of the same computation: the
ranking, the 20 names and the rule do not change (not a change of rule 6). The list is written before the `--exclude`
filter, because `--exclude` removes a name from the choice only, not from the benchmark.
