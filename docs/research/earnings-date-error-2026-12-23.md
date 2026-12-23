# How wrong is the calculated next earnings date?

Measured on 2026-12-23. The calculated date is `estimate_next`: the report date of a year before + 364 days, from the SEC 8-K item 2.02 dates.

## Answer

1. **Median error: 1 day. 9 reports of 10 are within 7 days** (reports from 2024, seen 60 to 7 days before). Half of the dates are exact.
2. **The dangerous side:** the real date is more than 3 days **earlier** than the calculated date for 5% of the reports at 60 and 30 days, 5% at 14 days and 8% at 7 days (more than 1 day earlier: 7% to 11%). A few are 5 to 7 weeks earlier.
3. **No other method is better. `estimate_next` stays.** The output now says "calculated, not announced" and gives a 90% range. On the reports from 2024 the range held 91% to 96%.
4. **A calculated date is not enough for an option trade near the range.** Read the investor relations page of the company when the expiry is inside the range or up to some days before it.
5. **8 large companies are not measured** (BAC, BLK, C, GS, JPM, MS, WFC, XOM): their 8-K list in the store starts in 2026. XOM has 2 dates, so the calculated date can be missing for it.

## The result: `plus364` (the method in use), reports from 2024

Error = real date - calculated date, in days. Negative: the real date is earlier. 503 tickers, 500 companies, date of the event.

| days before | reports | no result % | median abs | p90 abs | exact % | within 1 % | within 3 % | within 7 % | earlier by >1 % | earlier by >3 % | 5% point | 95% point |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 60 | 5693 | 0.2 | 1 | 7 | 48.1 | 61.7 | 68.6 | 91.5 | 6.9 | 4.7 | -3 | 12 |
| 30 | 5707 | 0.2 | 1 | 7 | 48.6 | 62.3 | 69.2 | 92.6 | 7.1 | 4.9 | -3 | 9 |
| 14 | 5707 | 0.2 | 1 | 7 | 49.6 | 63.7 | 70.7 | 94.6 | 7.7 | 5.4 | -4 | 7 |
| 7 | 5707 | 0.3 | 0 | 7 | 50.1 | 64.5 | 71.6 | 95.7 | 10.5 | 8.3 | -7 | 7 |

## The three methods

`year-lag`: the quarter end + the lag of the same fiscal quarter one year before. `last-lag`: the quarter end + the lag of the last report.

Cells: p90 of the absolute error / share with the real date earlier by more than 3 days (%) / share with no result (%).

| days before | reports before 2024: `plus364` | `year-lag` | `last-lag` | reports from 2024: `plus364` | `year-lag` | `last-lag` |
|---|---|---|---|---|---|---|
| 60 | 7 / 5.7 / 0.6 | 7 / 6.9 / 0.7 | 16 / 21.9 / 0.0 | 7 / 4.7 / 0.2 | 6 / 5.6 / 0.3 | 14 / 21.1 / 0.0 |
| 30 | 7 / 5.9 / 0.6 | 7 / 7.0 / 1.0 | 16 / 22.5 / 0.0 | 7 / 4.9 / 0.2 | 6 / 5.7 / 0.8 | 15 / 21.9 / 0.0 |
| 14 | 7 / 6.8 / 0.6 | 7 / 8.1 / 2.0 | 14 / 24.3 / 0.0 | 7 / 5.4 / 0.2 | 7 / 6.9 / 2.3 | 14 / 24.2 / 0.0 |
| 7 | 7 / 10.2 / 0.7 | 7 / 9.5 / 1.3 | 13 / 24.8 / 0.0 | 7 / 8.3 / 0.3 | 7 / 8.8 / 1.1 | 13 / 24.7 / 0.0 |

- The choice used the reports before 2024 (9,919 at 30 days). `plus364` and `year-lag` had the same p90 (7 days). `plus364` had fewer reports with the real date more than 3 days earlier.
- On the reports from 2024, `year-lag` has a p90 of 6 days, and it is within 7 days more often (95.1% against 92.6%). But the real date is more often earlier (more than 1 day: 18.6% against 7.1%), and it is exact less often (18.8% against 48.6%).
- The run with the filing date instead of the event date gives the same choice. Its shares for reports from 2024 differ from the event date run by 1.3 points or less.

## By fiscal quarter (30 days before, reports from 2024)

Cells: p90 / earlier by more than 3 days (%) / within 7 days (%).

| quarter | reports | `plus364` | `year-lag` | `last-lag` |
|---|---|---|---|---|
| Q1 | 1424 | 7 / 4.5 / 93.5 | 6 / 4.8 / 96.1 | 21 / 67.6 / 60.3 |
| Q2 | 1428 | 7 / 4.4 / 93.6 | 6 / 4.8 / 95.8 | 7 / 9.0 / 96.5 |
| Q3 | 1438 | 7 / 4.7 / 93.6 | 6 / 5.9 / 95.7 | 7 / 7.8 / 95.1 |
| Q4 | 1417 | 8 / 6.0 / 89.5 | 7 / 7.4 / 92.7 | 21 / 3.5 / 58.4 |

The fourth quarter is the least certain. `last-lag` fails for Q1 and Q4, because the annual report comes later than a quarterly report.

## The 10 companies with the largest mean error (`plus364`, 30 days, reports from 2024)

The causes were read from the 8-K lists and the quarter ends of the store after the run.

| ticker | reports | mean abs, days | largest errors | cause |
|---|---|---|---|---|
| ABBV | 12 | 26.9 | +30, +29, +29 | a second 8-K 2.02 in the first days of each quarter; the method takes it as a report |
| TSLA | 12 | 22.8 | +29, +27, +23 | the same: an 8-K 2.02 on the 2nd day of each quarter |
| FANG | 12 | 18.8 | +27, +27, +26 | the same, about the 10th day of the quarter |
| FERG | 6 | 17.8 | -36, -29, -28 | the fiscal year changed (10-KT for 2025-12-31). **The dangerous side** |
| REGN | 12 | 16.7 | +29, +28, +25 | a second 8-K 2.02 early in some quarters |
| EQT | 12 | 13.1 | +21, +19, +19 | a second 8-K 2.02 early in the quarter |
| OXY | 11 | 11.6 | +28, +28, +27 | a second 8-K 2.02 about the 10th day of the quarter |
| FDX | 11 | 10.1 | -50, +28, +16 | the fiscal year changed (quarter end 2026-09-30 after 2026-05-31). **The dangerous side** |
| RVTY | 12 | 9.9 | +24, +24, +22 | a second 8-K 2.02 in early January |
| ADM | 12 | 9.7 | -42, +27, +18 | the report of 2024-03-12 came late; then the method jumped to the next quarter |

Two behaviours of `estimate_next` make these errors:
- It reads each 8-K 2.02, also a second one of the same quarter. Then the calculated date is about 4 weeks too early.
- When a company reports later than a year before + 364 days, that date is in the past. The method then gives the date of the **next** quarter.

Example on 2026-12-23: the output for ABBV is `2027-01-06`, range 2027-01-01 to 2027-01-13. It comes from the second 8-K of January 2026. The report of a year before was 2026-02-04. **For a company of this type the range is wrong.** A clean input list would be a new method and needs its own test.

## The 90% range in the output

`fa earnings calendar`, `fa earnings dates` and `fa estimates show` print: `calculated, not announced; 90% range A to B`. The range is the 5% and 95% points of the reports before 2024:

| days from today to the date | range (days from the date) | reports from 2024 inside | earlier than the range | later |
|---|---|---|---|---|
| up to 10 | -8 to +7 | 96.0% | 4.0% | 0.0% |
| 11 to 22 | -5 to +7 | 92.2% | 3.9% | 3.9% |
| 23 to 45 | -5 to +10 | 92.2% | 3.4% | 4.4% |
| 46 and more | -4 to +12 | 91.2% | 4.1% | 4.7% |

The measurement counts the days to the **real** date; the output can only count the days to the **calculated** date. The range does not start before today.

## Rules

The full text is the module text of `rust/src/market/earnings_dates.rs` (`date_error`). It was written before the first run.

- Walk forward: 60, 30, 14 and 7 days before each report. A method gets only filings with a filing date before that day.
- Event date: the `report_date` of the 8-K when it is 0 to 4 days before the filing date, else the filing date.
- Quarter ends: the latest end of `Assets` in each 10-Q or 10-K of the company facts.
- Cleaning (to find the reports that are scored): one report for each quarter, the last 8-K 2.02 up to 100 days after the quarter end and up to 1 day after the 10-Q or 10-K. `plus364` gets the lists **not** cleaned, as the program runs.

What the cleaning removed (all years, event date):

| Step | Count |
|---|---|
| 8-K item 2.02 read | 18,739 |
| before the first quarter end of the company facts | 72 |
| outside a quarter window (an extra 8-K) | 139 |
| a second 8-K of one quarter (the earlier one) | 916 |
| reports of a quarter | 17,612 |
| not scored: less than 330 days of history | 1,972 |
| not scored: no report in the 200 days before | 14 |
| scored | 15,626 (54 of them after one missing quarter) |
| not scored at 60 days only: the report before was not out | 48 |

105 quarters between the first and the last report of a company have no 8-K 2.02.

## Limits

- **Survivor list:** the universe is the S&P 500 members of today. Companies that left the index, often after bad years and late reports, are missing. The real error is probably larger.
- **No scored report:** BAC, BLK, C, GS, JPM, MS, WFC (their 8-K list starts in 2026; `mapcheck` reads only the recent part of the SEC filing list, and that part is short for a big filer, see `docs/HIDDEN-ASSUMPTIONS.md` #298 and #301), XOM (a new registrant number, CIK 2115436; the filings of the earlier number 34088 are not read) and FDXF, HONA, VYLR (new companies). "No result 0.2%" does not include them.
- A scored report has a year of history. A company in its first year is not in the numbers.
- Only SEC dates. The program also adds past dates of the Nasdaq surprise table when the cache has them.
- The cleaning rules decide what a report is. A rule error gives a wrong "real date" for some reports.
- A pre-announcement is also news before an expiry. This test does not score it.
- The reports from 2024 are now read. A new method needs new reports, or it must say that it saw these.
- The rules were in the module before the first run, but they were **not in a commit** before the run.

## How to run it again

```bash
cargo build --release --manifest-path rust/Cargo.toml --locked
rust/target/release/fa earnings date-error --cache <store> --tickers-file rust/mapcheck/universe/sp500.txt --to 2023      # choice
rust/target/release/fa earnings date-error --cache <store> --tickers-file rust/mapcheck/universe/sp500.txt --from 2024    # report
```

Store: `louellet-git/fa-data` at commit `2b3d5f1b24eb94675b13b3c55bdbcaff0ed62070`, read only, no request. Each command ran one time on the store, on 2026-12-23 at 01:23 UTC, with the same program (the run took 13 seconds). One earlier start of the first command failed in the shell before the program ran.

Record of the two runs: program sha256 `f6f40e73e67b73d86fe193fe0bcee50613a6ebc617667d9fb34dc53ee448b729`, `earnings_dates.rs` sha256 `e0bd5b2453b668d9e91f55e5dfe082be7f8019ebe785e880b7c87bedbfc024ff`. After the runs, only the range constants, the words of the output and one test were added; the study module did not change.

## 2026-12-23: a test of new rules for `estimate_next` (failed)

**The new rules failed the pass condition. `estimate_next` has its old rule.** The range constants do not change.

The rules and the pass condition were in commit `f7c2a3c9` before the run: the commit was pushed at 05:31:04 UTC on 2026-12-23, and the two runs of the new rules wrote their results at 05:53:42 and 05:53:54 UTC (the times of the push log and of the output files on the machine). The old rule ran after them, at 05:58 UTC. The text is in the ticket `T-20261223-earnings-second-8k`. In short: the later of two 8-K at most 45 days apart is kept, and an overdue report gives today for at most 45 days.

**The reports from 2024 were seen before this test** (the sections above). They are shown here and they decided nothing.

Method `plus364`, date of the event. Cells: p90 of the absolute error (days) / real date more than 3 days earlier (%) / within 7 days (%).

| days before | before 2024: old | before 2024: new | pass | from 2024: old | from 2024: new |
|---|---|---|---|---|---|
| 60 | 7 / 5.7 / 91.0 | 7 / 6.6 / 93.0 | no | 7 / 4.7 / 91.6 | 7 / 5.4 / 94.3 |
| 30 | 7 / 5.9 / 91.6 | 7 / 6.9 / 93.7 | no | 7 / 4.9 / 92.6 | 7 / 5.6 / 94.7 |
| 14 | 7 / 6.8 / 93.6 | 7 / 7.2 / 93.7 | no | 7 / 5.4 / 94.6 | 7 / 5.8 / 94.8 |
| 7 | 7 / 10.2 / 94.6 | 7 / 7.8 / 97.2 | yes | 7 / 8.3 / 95.7 | 7 / 6.3 / 97.8 |

- The new rules made more dates within 7 days. At 7 days before, they made fewer early reports. At 60, 30 and 14 days before, they made more early reports, and this is the dangerous side. The cause was not measured.
- No result: 0.3% to 0.7% before 2024 with the new rules (old: 0.6% to 0.7%).
- From 2024, ABBV, TSLA, FANG and REGN were not in the list of the 10 largest mean errors with the new rules. With the old rule they are in it.
- No second rule was tried. A later test must say that it saw these results too.

Store: `louellet-git/fa-data` at commit `81bb7ac2`. The old rule on this store gives the same p90 and shares as the first run (store `2b3d5f1`), with one report more.

| program | sha256 of the program | sha256 of `earnings_dates.rs` |
|---|---|---|
| new rules (commit `f7c2a3c9`) | `05491dfaac551898d0cba5b9d750675d2e5f4f43decf2f3ad005cd69eab2d128` | `860bfeaed31918c21cd2000707a6f7b1c30e6337006206a547e3d1f5e94e705a` |
| old rule | `f180ef7aa3573fde6b31b738d8d61edcba0437d75e7c795a21aee44b25745952` | `14ce7dbce2d6f31916a8e43c264d31a9663a464269d262d8abc7a60eae4d6a16` |

`fa report` now uses the announced date of the cache, else the calculated date with its 90% range. It does not read `yf_earnings.json` for this date.

