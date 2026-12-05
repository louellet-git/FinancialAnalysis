---
id: T-20261201-s3-dcf-sleeve-orders
title: S3, the orders of the DCF stock sleeve (dcf-stocks) on paper
area: trading
status: in-progress
owner: louellet-git
head: quant
story: E4.S5
order: 1
branch: claude/quant-s3-targets-2026-12-07
created: 2026-12-01
requested_by: louellet-git
acceptance: An order task for the rule trading/hypotheses/dcf-sleeve-paper-v1.toml is in trading/algo/order-tasks.toml and admitted by code through the gate of Quality and Risk ("Order code (paper only)"); a dry run with no --send is clean; then the first build with --send after Quality reads the journal lines. The scorecard does not score the build days; the forward test and the date-matched equal-weight benchmark start at the close of the day the build is complete.
---
Chain row S3 (`PLANNING/board/EPICS.md`). A forward test on paper, not a sleeve with a proven edge: S3b is a description on survivors (an upper value), V5 is a total fail, and the M2 run of record is not done.
Parts (Quality and Risk, 2026-12-01): a lock between the order processes (one at a time on the account); the cash check by sleeve; the sleeve-history scorecard (T-20261130-scorecard-sleeve-history), then SLEEVE_OWN_VALUE_STOPS turns true; the targets file (committed, read from origin/main, one file for each rebalance date, no price, no broker id); the strategy "targets" (sells first, whole shares, the skip above 7.5% of the sleeve if Fundamental Research adds it to the rule file).
The list comes from `fa dcf sleeve` built from the commit of the rule file (b6109ad), not from the newest main.
