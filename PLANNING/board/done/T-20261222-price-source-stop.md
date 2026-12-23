---
id: T-20261222-price-source-stop
title: "The daily closes of the store stopped on 2026-12-16: Nasdaq refuses our client; a new source for the new rows"
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
story: E5.S1
branch: claude/live-closes
created: 2026-12-22
merged: pull request 636
acceptance: "Each sp500 ticker and SPY has the close of the last market day in the store; or a run-time read gives it to each program that needs it, from a source whose terms permit that use; the rows to 2026-12-16 are unchanged; a run that adds few rows is red and a person hears of it on the same day."
---
Reported by the Head of Fundamental Research, 2026-12-22.

- **Fact.** 399 of 503 tickers end on 2026-12-16, 101 on 2026-12-15; SPY ends on 2026-12-15. The daily update was red on
  12-17, 12-18, 12-19 (two runs) and 12-22; no one saw it.
- **Cause.** `api.nasdaq.com` and `www.nasdaq.com` close the connection of our client, from the update machine and from the
  cloud container (tested 2026-12-22, one request each). We do not change the client name and do not go around it. The
  Nasdaq estimates have the same stop.
- **Done.** The commit text of the update gives the count of price files; the daily option save prints "CHECK FAILED" for a
  red update run (store commit of 2026-12-22).
- **Source that fits: Alpaca consolidated bars** (`APCA_DATA_FEED=sip`, one day late at most). Compared with the store:
  equal closes since 2021-11-05 for A and BRK-B; largest difference 0.09% for IBM and 0.20% for SPY. Before 2021-11-04 the IBM
  closes differ by 3.3% (Nasdaq adjusts for the Kyndryl spin-off, Alpaca does not): add new rows only, do not replace a history.
- **Terms, read at the source on 2026-12-22.** Terms and Conditions: "No part of the Service or Content may be copied, reproduced,
  [...] transmitted or distributed in any way (including “mirroring”) to any other computer, server, web site or other medium for
  publication or distribution or for any commercial enterprise, without Alpaca’s express prior written consent." Customer
  agreement, section 30: "I agree not to reproduce, distribute, sell or commercially exploit the market data in any manner without
  written consent from Alpaca." The second clause has no "for publication" limit. So a stored copy, and a second reader who does
  not hold the account, have no clear permission. The saved option chains have the same question (owner word of 2026-11-21).
- **Recommendation: no stored copy.** Each session reads the closes after 2026-12-16 from Alpaca at run time (503 tickers in a few
  requests) and adds them in memory to the store rows. The heads of `merlan1996` read with their own key.
- **Not possible.** Tiingo: the free plan forbids a stored copy (owner: no plan). Yahoo: HTTP 429.

## Not affected (Head of Quant Research, 2026-12-22)
The paper runs and the risk report read their closes from Alpaca at run time (`daily_closes`, `rust/src/trading/algo/cli.rs`).
Affected: each signal after 2026-12-15 and the targets file of March; the price pages and the market premium.

## Design of the run-time read (approved by the Head of Staff, 2026-12-22: the rule, not an interim; the build is open)
1. An option `--live-closes` (off by default: a run of record stays reproducible from the store). It asks Alpaca one time for the
   tickers of the run, from 10 days before the last store row, split adjusted, feed `sip`, and keeps the rows in memory.
2. The one reader of the price files (`rust/src/market/prices.rs`) adds the rows after the last store row. It writes no file.
3. The overlap days must agree with the store to 0.5%. If they differ by a split ratio, the old rows get that ratio. For any other
   difference (a spin-off), the ticker gets no new row and the run names it.
4. The output prints the source and the newest date, and how many tickers do not have it. No key: the run stops with that reason.
5. The files are in the score key: do this in one key change with the exclude list (part 2 of `T-20261206-score-walk-cfg-test`),
   so that the cached panel is built again one time.
6. Until a new source of estimates exists, each command that reads the estimates prints their date (Head of Staff, 2026-12-22).

Parts: (1) the rule, the clauses, the trap and the source table: this branch, documents only. (2) The code of the run-time read
and point 6: a next pull request, with the key change.

Found at the build of part 2 (2026-12-22):
- The targets of March come from `fa dcf sleeve`, and the rule `dcf-sleeve-paper-v1` runs only in a build of commit b6109ad. Each
  later build refuses the rule. So `--live-closes` cannot give these targets. The Head of Quant Research needs a decision.
- The store is not all at 2026-12-16: `BF-B` had a Yahoo update to 2026-12-21 (store 2b3d5f1b2).

## The weekly market premium (Head of Economics, 2026-12-22)
- The stored point `series/premium/079b22470980/2026-12-18` has the anchor 2026-12-15: it is a value of 12-15. Do not use it as a point of
  12-18. A folder is written one time and not changed, so the rerun gets a new engine folder.
- From 2026-12-25 the weekly run writes no row: it refuses an anchor older than 7 days (`ANCHOR_MAX_AGE`, `auto_premium.rs`).
- The run-time read must also serve this run. The update machine has no Alpaca key, and `values.csv` has a column of closes. So the
  rerun runs where the key is, and it must not write that column to the store (the premium and the values are our results).
- The SEC repair (store 385e6c48e) does not change the points of 12-04 and 12-11 (Head of Economics, same engine commit).
