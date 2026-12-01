---
id: T-20261201-sleeve-eligible-out
title: Write the list of the eligible names of the DCF sleeve (rule 6 benchmark) to a file, with the engine of v1
area: trading
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: S3
order: 0.027
branch: claude/sleeve-v1-eligible-out
created: 2026-12-01
acceptance: A build of b6109ad plus only the option `--eligible-out FILE` (branch `claude/sleeve-v1-eligible-out`, commit 7451e59, not merged into main) writes `rebalance_date,ticker` for each name of rule 1 (a) to (e), in alphabetical order, with no price; a test with a fixed answer; on 2024-08-20, 2025-11-20, 2026-08-20 and 2026-11-23 (store 48f0b33) its targets, its log and its stderr line are the same as plain b6109ad, and the count of the list is the count of the stderr line; Quality and Risk accepts the build for the scorecard.
---
Asked by the Head of Quant Research for the scorecard of the paper sleeve: the benchmark of rule 6 is the equal weight of
all eligible names on the same dates, so the scorecard needs the list. A new output of the same computation: the
ranking, the 20 names and the rule do not change (not a change of rule 6). The list is written before the `--exclude`
filter, because `--exclude` removes a name from the choice only, not from the benchmark.

**Why not main.** Rule 2 fixes the engine of the commit of the rule file; a later engine is a new id. Main is a later
engine: since PR 333 (b23fadc) the regulated utilities have the template `utility`, and `fa dcf sleeve` keeps only the
template `standard`. On the four dates above main has 10 to 12 fewer eligible names than b6109ad (AEP, ED, ETR, EVRG, FE,
NFG, PEG, PPL, SO, SWX, UGI, WEC and others), and on 2024-08-20 one of the 20 targets differs (b6109ad: UGI at rank 12;
main: BJ at rank 20). So the list for v1 comes from the engine of b6109ad, and `fa dcf sleeve` of main is not the v1
rule. The S3b backtest report (PR 401) states this limit.
