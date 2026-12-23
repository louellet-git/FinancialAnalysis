---
id: T-20261223-earnings-second-8k
title: "The calculated earnings date does not take a second 8-K of a quarter as a report, and it does not jump a quarter"
area: importer
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
story: E5.S1
branch: claude/earnings-second-8k
created: 2026-12-23
acceptance: "`estimate_next` leaves out an earlier second 8-K item 2.02 of a quarter and handles an overdue report; the rules are in a commit before the run; the 90th percentile and the share 'more than 3 days earlier' are not worse than today on reports before 2024; the page says that the reports from 2024 were seen before; `fa report` uses the calculated date with its range."
---
From `docs/research/earnings-date-error-2026-12-23.md`:
1. A second 8-K item 2.02 early in the quarter (ABBV, TSLA, FANG, REGN, EQT, OXY, RVTY) gives a date about 4 weeks too early, and then the 90% range is wrong.
2. When a company reports later than a year before + 364 days, the date jumps to the next quarter.
3. `mapcheck::sec::earnings_filings` reads only the recent part of the SEC list (BAC, BLK, C, GS, JPM, MS, WFC; XOM has a new registrant number).
4. `fa report` reads its earnings date only from the old `yf_earnings.json`.

## Rules of `estimate_next` (fixed before the run)

1. Leave out a release when a later release is at most 45 days after it. Thus the later one of two is kept.
2. Each kept release gives an expected date: its date + 364 days.
3. The report of an expected date is out when any release is at most 10 days before it, or later.
4. The result is the first expected date whose report is not out. If that date is past, the result is today (overdue).
5. Overdue holds for at most 45 days. Then the next expected date counts. More than 100 days ahead: no date (as before).

Parameters, none fitted:
- 45 days (`HALF_QUARTER_DAYS`): one report for each fiscal quarter of 91 days. Two dates nearer than half a quarter are one quarter. Rules 1 and 5 use it.
- 10 days (`SAME_EVENT_DAYS`): the constant that the module has for "the same event". A second release weeks before the report does not close the quarter.
- 364 and 100 days: as before.

Known limit (from filing dates before 2024 only): in 665 pairs at most 45 days apart, the later one was the report in 408, the earlier one in 88, not clear in 169. Rule 1 is wrong for the 88.

## Measure and pass condition (fixed before the run)

- Command: `fa earnings date-error`, method `plus364`, date kind `event`, reports before 2024, leads 60, 30, 14 and 7.
- Pass: at each lead, the 90th percentile and the share "more than 3 days earlier" are not larger than today (7 / 5.7, 7 / 5.9, 7 / 6.8, 7 / 10.2), and "no result" is at most 5%.
- The range table (`ESTIMATE_RANGE`) is calculated again from reports before 2024 only.
- The reports from 2024 were seen before. They are reported and they decide nothing.
- If the condition fails, the old rule stays. No second rule.

## Point 3, not built (`mapcheck::sec::earnings_filings`)

- Change: when `filings.recent` starts less than 2 years ago, get the older pages `filings.files[].name` (`pre2009::older_pages`) and add their 8-K item 2.02 rows. The older pages have the columns at the top level.
- Requests: now 1 for each ticker. Then 1 more for each older page. The page count of BAC, BLK, C, GS, JPM, MS and WFC: no data (the store does not keep the list).
- XOM needs the old CIK 34088 also: 1 more request, plus its older pages.

## Result (2026-12-23)

- **Points 1 and 2: the pass condition failed.** Rules in commit `f7c2a3c9`, then one run. "More than 3 days earlier" before 2024: 6.6 / 6.9 / 7.2 / 7.8% at 60 / 30 / 14 / 7 days (old: 5.7 / 5.9 / 6.8 / 10.2). The p90 stayed 7. The old rule of `estimate_next` is back. No second rule. The range constants do not change.
- **Point 3: not built.**
- **Point 4: done.** `fa report` uses `resolve_next` and says when the date is calculated.
- Numbers: `docs/research/earnings-date-error-2026-12-23.md`, last section.
- Open: points 1, 2 and 3.

