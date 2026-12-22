---
id: T-20261121-backtest-environment-2
title: Backtest environment parts 2 and 3 (total return, risk outputs, the deflated Sharpe, point-in-time members)
area: trading
status: backlog
owner: louellet-git
requested_by: louellet-git
head: technology
order: 4
story: E1.S2
branch:
created: 2026-11-21
acceptance: The harness reports total return with dividends, the risk outputs of the Head of Quality and Risk and a deflated Sharpe from the variant count; part 3 has a point-in-time member list with delisted names, from a source whose terms permit it.
---
The rest of `PLANNING/board/done/T-20261121-backtest-environment.md` (the needs of the heads are there).
Part 2: total return with dividends (a source first); the risk outputs (max drawdown and its length, exposure, concentration,
worst day and worst 5 days, CVaR 95/99, stress dates, turnover); the deflated Sharpe by name; the equal-weight line on the
scored names. Part 3: point-in-time index members and delisted prices (a new source, terms first; no free source with
open terms was found on 2026-11-21 for prices before 2016). The split basis is ticket `T-20261121-split-table`.
Only for the heads that need it (word of the person, 2026-11-21).

## Harness notes for the next change (Head of Quality and Risk, 2026-11-21, MIN)
1. The poison check compares only the targets and the trades before D: a score that moves without crossing a rank does
   not show. Compare the signals of D and earlier too (a small change inside `poison_compare`).
2. `index_from_cache` drops the market index with no message when SPY has fewer than 520 rows (the beta falls back to 1),
   so a truncation test cut early looks like a look-ahead (Fundamental Research hit this). Print a warning when the index
   is dropped.

Start (2026-11-30, Head of Technology; the backtest is one system that Technology leads, Head of Staff): part 2 without the
dividends (they need a source and a private store): the risk outputs, the deflated Sharpe from the variant count, the
warning when the index is dropped, and the poison compare of the signals. Part 3 waits for a source.

Part 2 without dividends (2026-11-30, pull request 315): risk outputs (drawdown and its length, exposure, concentration,
worst day and 5 days, CVaR 95/99, stress windows, turnover, capital need), the deflated Sharpe from the variant count
(shared with the bots), the equal-weight line on the scored names, the warning when SPY is dropped as the index, the
poison compare of the signals, and the first line "today's members (survivorship), price returns (no dividends)". Open:
the dividends (a source and the private store) and part 3 (a source for point-in-time members); the ticket stays in the
backlog for them.

**Parked.** Decision of the Head of Staff, 2026-12-22 (owner tickets of the Head of Technology): no free source with open terms gives the dividends, or the members and prices of the companies that left the
index. Each backtest report names this limit. The owner word "no survivor bias" stays the goal of row M1 of `EPICS.md`.
