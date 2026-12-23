---
id: T-20261223-earnings-second-8k
title: "The calculated earnings date does not take a second 8-K of a quarter as a report, and it does not jump a quarter"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 3
story: E5.S1
branch:
created: 2026-12-23
acceptance: "`estimate_next` leaves out an earlier second 8-K item 2.02 of a quarter and handles an overdue report; the rules are in a commit before the run; the 90th percentile and the share 'more than 3 days earlier' are not worse than today on reports before 2024; the page says that the reports from 2024 were seen before; `fa report` uses the calculated date with its range."
---
From `docs/research/earnings-date-error-2026-12-23.md`:
1. A second 8-K item 2.02 early in the quarter (ABBV, TSLA, FANG, REGN, EQT, OXY, RVTY) gives a date about 4 weeks too early, and then the 90% range is wrong.
2. When a company reports later than a year before + 364 days, the date jumps to the next quarter.
3. `mapcheck::sec::earnings_filings` reads only the recent part of the SEC list (BAC, BLK, C, GS, JPM, MS, WFC; XOM has a new registrant number).
4. `fa report` reads its earnings date only from the old `yf_earnings.json`.
