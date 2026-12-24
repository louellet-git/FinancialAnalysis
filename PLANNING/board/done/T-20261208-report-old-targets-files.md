---
id: T-20261208-report-old-targets-files
title: The risk report shows only the targets files that the sleeve used
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 4
merged: pull request 679
created: 2026-12-08
requested_by: louellet-git
acceptance: `fa algo report` and the scorecard do not show a targets file that had no order day (the files of 2026-12-04 and 2026-12-07, which no firing used) as a build with "names not filled". A test with one unused file and one used file. Quality and Risk agree on the rule (unused file: show it once as "not used", or not at all).
---
`fa algo report --date 2026-12-08` lists "first build 2026-12-04" (days 0 to 2), "rebalance 2026-12-07" (days 0 and 1) and "rebalance 2026-12-08" (day 0). Only the file of 2026-12-08 had orders. The order code reads only the newest file, so no order changes. The risk is a false scorecard row. Check that the scorecard counts the build from the first file that had an order day.
