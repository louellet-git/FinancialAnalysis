---
id: T-20261223-state-no-premium
title: fa macro state - never print a premium that was made with run-time closes; an option that prints "no permitted source" for the premium with no red run
area: cli
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S3
branch: econ/state-no-premium
created: 2026-12-23
acceptance: `fa macro state` skips a premium run that used run-time closes (`live_closes` = yes in its row, or `--live-closes` in its run record). `fa macro state --no-premium` prints the three premium rows empty with the source text "no permitted source of closes for the premium (hold of 2026-12-23)" and exit code 0. Tests for both, both test suites pass, the code review of Technology and the gate of Quality and Risk pass. The real command on the store prints no value of the run d704b4994a13.
---
Hold of the Head of Staff, 2026-12-23 05:43 UTC: no new number that derives from Alpaca data on a page of the repo or in the store, until
Quality and Risk rules. The weekly premium point is now made with Alpaca closes that are read at run time. The state file goes into the
store each Saturday, so the command must not copy that value. The Head of Staff asks for a plain "no permitted source" line in place of a
red run from 2027-01-02.
