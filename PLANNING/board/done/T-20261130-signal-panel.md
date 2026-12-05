---
id: T-20261130-signal-panel
title: Signal panel of the value-rank strategy, computed once and cached (chain row B2)
area: trading
status: done
merged: PR 366 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/signal-panel
created: 2026-11-30
acceptance: `fa portfolio panel` writes, for each ticker and each rebalance date, the point-in-time score of the value-rank strategy to a cache file keyed by the store commit, the code commit and the split table; `fa portfolio backtest --panel FILE` reads it and gives the same numbers as the run without the panel; a variant runs in seconds; the time before and after is written in docs/models/value-rank-strategies.md.
---
Chain row B2 (PLANNING/board/EPICS.md). It takes part (1) of `T-20261121-trade-level-backtest` (the signal panel)
from the paused branch `claude/trade-level-backtest` (`rust/src/portfolio/panel.rs`, not reviewed). The trade simulator
and the walk-forward choice stay in that ticket.

Checks: the panel gives the same scores as the direct run (a parity test); a truncation test (a panel cut at date D
gives the same rows before D); a panel with a different store, code or split commit is refused with a message.

Done (2026-11-30, pull request 339, after two gate cycles of Quality and Risk): `fa portfolio panel`, `fa portfolio backtest
--panel`; score code key over all of `src` except a checked exclude list. Real run (sp500, store d2a5a7e3): panel 230 s,
monthly backtest 60.0 s to 1.86 s, same output. Follow-up (for M2): the simple ratios as panel columns and `--shuffle`.
