---
id: T-20261222-net-issues-entry
title: Low net share issues against the market, from the entry to a verdict or a stop
area: trading
status: done
owner: louellet-git
head: fundamental
story: E4.S7
order: 2
branch: claude/f-net-issues-stop-1223
created: 2026-12-22
requested_by: louellet-git
acceptance: The entry `trading/hypotheses/low-net-issues-french-v1.toml` is on main and Quality and Risk accepts it. Step 1 gives the tracking error on the months up to 2008. If it is above 4.3% a year, the test stops and the queue row says so. If not, one run on the months from 2009 gives a verdict.
merged: pull request of the branch claude/f-net-issues-stop-1223
---
Step 1 does not start before the window guard of Technology is on main (Head of Staff, 2026-12-22), and it needs one file of the French library
in the store (Technology).

Result 2026-12-23: **stopped at step 1.** Tracking error 4.75% a year, limit 4.3%. The power at the target of 2% a year is 0.43.
How to make it again: store a2efa97d0, `macro/french/Portfolios_Formed_on_NI_CSV_2026-12-23.zip`, first table (value weight, monthly), column `< 0`; less `Mkt-RF` + `RF` of the five-factor file;
months 1963-07 to 2008-12; the standard deviation of the monthly difference x the square root of 12. A one-time script read the months in order and stopped at 2008-12.
