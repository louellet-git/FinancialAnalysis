---
id: T-20261206-e7-design-page
title: Write the design page of the macro model (E7.S1) for gold and uranium, with its tests fixed before the build
area: docs
status: done
owner: merlan1996
requested_by: merlan1996
head: economics
order: 1
story: E7.S1
branch: claude/e7-design-page
merged: PR 512 (2026-12-06)
created: 2026-12-06
acceptance: The design page is on main with a PASS of the Head of Quality and Risk (merlan1996) and the approval of the Head of Staff (merlan1996), and it fixes the questions, the series, the 1-month ranges, the two signals and the pass and fail rule of each test before any build.
---
Word of merlan1996, 2026-12-06 (`chiefs/merlan1996/staff/RECORD.md`): build epic E7. The heads of
`merlan1996` build it; the word of merlan1996 has the same weight as the word of the owner for this
epic. Time of the person: 1 to 2 hours a week. The Head of Staff approves the page (the person gave
this approval to the Head of Staff).

What the page fixes, before any code:

1. The questions: what moves the price of gold and of uranium, and which range to expect for the
   next month. The series: gold (World Bank, monthly, in the store), uranium (IMF, read at each run,
   no copy), the funds GLD and URA. The drivers: from the variables of E7.S1 (growth, inflation,
   policy rate, real yields, dollar, credit spread, energy) and the parts that exist
   (`fa macro fund-drivers`, `fa rates`, X1 to X4).
2. The ranges: horizon 1 month. What "calibrated" means (for example, the share of later months
   inside the 80% range). The test on data that the calibration did not use, with its power.
3. Signal A, range against the option market: compare the 1-month range of the engine with the
   range that the option price gives (implied volatility) for GLD and URA. Rule: build signal A only
   if the ranges of the engine are better than the range of the option market on the test data.
4. Signal B, direction (long or flat) on GLD and URA: its own blind test, fixed in the page. If it
   fails, remove it; the engine then claims no direction (the limit of E7 after JST and M6).
5. For each signal, the fields of the entry form of chain row A1: why an edge can exist and who
   pays for it, the target edge, the power on the data that we have, the cost of the test. Thus the
   page does not wait for A1.
6. The order of the build after the page, and which head does each part: Economics (engine and
   ranges), Quant (the signals and their backtests), Technology (a loader; a new stored series goes
   to the Head of Technology of `louellet-git` as one ticket), Quality (the gate).

Limits: paper orders only, on the own Alpaca paper account of merlan1996 (`docs/QUALITY-STANDARDS.md`,
section 8). No live order. Data terms of `docs/DATA-SOURCES.md` (no FRED copy, JST local only).
Budget: the E7 work uses at most about 50% of the weekly limit of merlan1996.
