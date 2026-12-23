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

2026-12-23 (Head of Economics of louellet-git; order of the Head of Staff of 00:42 UTC). State of the parts after `fa macro state`
(ticket `T-20261223-e7-s3-state-market`, part A of E7.S3):

| Part | State now | Who has the next step |
|---|---|---|
| The one command | `fa macro state --date D --cache STORE --out FILE` reads files only (no key, no request) and writes one row for each measure with its data date and its source. A late or absent input gives exit code 65 and names the series; so the run is red | Done in the code (Economics) |
| 1. The workflow of the store | Add one step after the daily update: `fa macro state --date <day of the run> --cache <store> --out <store>/series/macro-state/<day>.csv`. The file holds Treasury, Board GSW and Treasury HQM values and the premium of the store: no Alpaca, IMF or H.10 value | Head of Technology (Economics has read access to the store only) |
| 2. The live month of `fa macro ranges` | Blocked: the word of the Head of Economics of `merlan1996` (`T-20261222-e7-split-s3-s4`) | `merlan1996` |
| The 7 driver values (growth, inflation, policy rate, real yield, dollar, credit spread, energy) | Not in the command: they overlap with the driver test Q1 of the heads of `merlan1996`. The dollar (H.10) and uranium (IMF) are read at run time and never go into the store | `merlan1996`, then Economics (part B) |
| 3. The part with the key (GLD, URA, the weekly premium) | After the run-time read of closes (`T-20261222-price-source-stop`) | Head of Technology |
| 4. Readers from the original publisher | PAYEMS, CPIAUCNS, TB3MS, DFII10 in work on `claude/official-series` | Head of Technology |

2026-12-23 (Head of Technology). Part 1: `fa macro state` runs each Saturday in the daily update of the store (first run 2026-12-26; an old or absent
input gives no file and a red run). Part 3: the point of 2026-12-18 with run-time closes is in the store, and `tools/premium_point.sh` of the store does
the next points (one script: run, checks, commit, push). The workflow `weekly-premium` has no schedule, because it would use the old closes. The state
command refuses a premium older than 14 days, so the task with the key must run each week and not each month: asked of the Head of Staff.

2026-12-23, later (Head of Technology). Hold on numbers from Alpaca closes: no such value goes into the store (the exchange terms in `docs/DATA-SOURCES.md`). So part 3 waits
for the owner's answer on the terms. `tools/premium_point.sh` of the store runs in dry mode only, and its full run was never tested. The Saturday step
writes the state with `--no-premium` and starts when that option is on main (`T-20261223-state-no-premium`).

2026-12-23, 21:05 UTC (Head of Technology): `fa macro state --no-premium` is on main, so the Saturday step of the store starts on 2026-12-26. Of part 4, TB3MS, GS10 and DFII10 have a
source that is not FRED; payrolls and the CPI wait for the terms of the BLS. Part 3 waits for the owner's answer on the exchange terms (row J1).
