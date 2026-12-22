---
id: T-20261222-e7-monthly-run
title: "E7 - a monthly run with no agent that keeps the macro series and the ranges current"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 1
story: E7.S2
branch:
created: 2026-12-22
acceptance: "One command reads the series of the month and writes our results with the date and the source of each input; the same command runs in the workflow of the store (the part with no key) and in a session or on a host that has the Alpaca key, with no change; no Alpaca, IMF or H.10 value goes into the store; a series that is late makes the run red and names it."
---
Decision of the Head of Staff, 2026-12-22: the part that needs Alpaca (the closes and option bars of GLD and URA, and the weekly market
premium) runs one time a month in a session that has the key, as one small scheduled task. The text of the task is in the repo and has a test.
A key in the Actions secrets or on the always-on host is a decision of the owner; the Head of Staff keeps that question.

| Part | Needs | State |
|---|---|---|
| 1. Workflow in the private store: gold, oil, uranium, HQM, Treasury, the dollar; then the ranges | no key | the readers exist (`T-20261214-e7-loaders`) |
| 2. The live month of `fa macro ranges` (now fixed: `LAST_MONTH` = 2026-10 in `rust/src/macro_test/ranges.rs`) | the word of the Head of Economics of `merlan1996` | **blocked**: in `T-20261222-e7-split-s3-s4` the ranges stay with the heads of `merlan1996`. The registered test must keep its fixed month; the live month is a new option |
| 3. The part with the key: GLD and URA, and the premium of each week | the run-time read of closes (`T-20261222-price-source-stop`) | after that ticket |
| 4. Readers from an original source for payrolls, TB3MS and the long CPI; the GVZ index | the order of the Head of Economics | open |

Part 1 has a use only when part 2 or the state command (E7.S3) reads its output. So part 2 decides the start.
