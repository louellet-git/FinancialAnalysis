---
id: T-20261130-sleeve-backtest-report
title: Write the backtest report of the DCF sleeve rule on the signal panel, with no tuning (chain row S3b)
area: trading
status: done
merged: PR 395 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: S3b
order: 0.023
branch: claude/sleeve-backtest-report
created: 2026-11-30
acceptance: A command runs the rule of trading/hypotheses/dcf-sleeve-paper-v1.toml (rules 1 to 4, 6 and 7) on the panel of fa-panel v2 (sleeve calendar) from 2018 to 2026, and the report with the sleeve, its benchmark (the equal weight of the eligible names) and SPY is on main; no rule is changed.
---
Chain row S3b (`PLANNING/board/EPICS.md`), with Technology (the panel columns of `fa-panel v2`: the sleeve calendar,
base_revenue, the median dollar volume of 20 days, P50; branch claude/panel-ratios-shuffle). This head writes the
strategy on the panel, the data check of rule 7 at each past date (the code of `fa dcf sleeve`) and the report.

The rule is fixed (dcf-sleeve-paper-v1); this report changes nothing in it. The years 2018 to 2026 were seen when the
rule was chosen (the file says NOT BLIND), and the table of the rule is fitted on all years: the report describes the
rule; it is not a test. The test is the paper record after the first order (Quality and Risk, evaluation rule).

Closed 2026-12-01: chain row S3b done, PR 381 (413433f), after the validation of Quality and Risk; a description in sample, not a test.
