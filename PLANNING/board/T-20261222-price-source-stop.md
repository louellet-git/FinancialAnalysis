---
id: T-20261222-price-source-stop
title: "The daily closes of the store stopped on 2026-12-16: Nasdaq refuses our client; a new source for the new rows"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
story: E5.S1
branch: claude/price-source-stop
created: 2026-12-22
acceptance: "Each sp500 ticker and SPY has the close of the last market day in the store; the new rows come from a source whose terms or an owner word permit the stored copy; the rows before 2026-12-16 are unchanged; a run that adds few rows is red and a person hears of it on the same day."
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
- **Blocked by an owner word.** The word of 2026-11-21 ("Shared store, I accept") covers the Alpaca option chains. Daily stock
  bars in the shared store need their own word. Until then: a read into the local cache of a session is permitted.
- **Not possible.** Tiingo: the free plan forbids a stored copy (owner: no plan). Yahoo: HTTP 429.
