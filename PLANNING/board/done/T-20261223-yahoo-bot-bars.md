---
id: T-20261223-yahoo-bot-bars
title: "The bars of the option bots come from a source with clear terms, not from Yahoo"
area: importer
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.9
story: E5.S2
branch: claude/no-yahoo-loaders
created: 2026-12-23
acceptance: "`fa trade fetch` makes no request to Yahoo and says in one plain message what stops (the hourly and 5-minute bars, VIX, VXN, VIX1D, IRX); the stored files and the leaderboard on them do not change."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/trading/fetch.rs` (SPY, QQQ, `^VIX`; daily and hourly). A running program uses it, so it is the first of the four. Alpaca has no index level: read the terms of the VIX source first (no Cboe file goes into the store).

**Scope, from the Head of Quant Research (2026-12-23):** no running program needs new bars, and no run needs the VIX level now. The stored history stays frozen, because the
numbers of record use it. Only SPY daily gets a new source. Readers of the stored files: SPY_1d (`fa trade backtest`, `premium`, `insurer`, `fa algo replay`, `calendar.rs`, the
beta of `dcf/auto.rs` when `SPY/prices.json` is absent); VIX, VXN, VIX1D and IRX (the bots, the premium study and the insurer, all stopped). Build no source for them before a
strategy needs one.

## Result of the removal (2026-12-23, branch `claude/no-yahoo-loaders`)

- `fa trade fetch` sends no request. It stops with one message and names what stops. The request code is deleted. `fa trade paper` downloads no bars
  and says so one time.
- **Not built: the new SPY days from Alpaca.** The run-time read (`market/live_closes.rs`) gives open, high, low, close and volume, so the data
  is sufficient. But no command can use new SPY days alone. `fa trade backtest`, `fa trade insurer` and `fa trade premium` also need `^VIX` for
  the same days. The loader (`trading/data.rs`) would use the last stored VIX for each new day, with no message. `fa algo replay` reads the 1-minute
  and 5-minute files, not `SPY_1d.csv`. The beta of `dcf/auto.rs` reads `SPY/prices.json` first, and `--live-closes` extends that file.
- **Open:** the second part of the acceptance line needs a decision of the Head of Quant Research: build it when a strategy has a VIX source, or
  remove it from the acceptance line.
- 2026-12-23: the line on new SPY days left the acceptance (proposal of Technology to Quant, no objection at the pull request). A strategy with a VIX source gets a new ticket.
