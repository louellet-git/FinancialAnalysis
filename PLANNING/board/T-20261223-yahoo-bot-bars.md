---
id: T-20261223-yahoo-bot-bars
title: "The bars of the option bots come from a source with clear terms, not from Yahoo"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 0.9
story: E5.S2
branch:
created: 2026-12-23
acceptance: "`fa trade fetch`, `fa trade backtest` and `fa trade paper` work with no request to Yahoo: SPY and QQQ bars from Alpaca at run time (no stored copy); the VIX level has a source with its terms read, or the command stops with a plain message that names what is missing; the leaderboard on the stored bars is unchanged."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/trading/fetch.rs` (SPY, QQQ, `^VIX`; daily and hourly). A running program uses it, so it is the first of the four. Alpaca has no index level: read the terms of the VIX source first (no Cboe file goes into the store).
