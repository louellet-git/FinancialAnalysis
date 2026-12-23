---
id: T-20261223-bot-data-defects
title: "The option bot backtest: `--end` keeps one day too much, a backward fill, and a fixed commission in two bots"
area: trading
status: backlog
owner: louellet-git
head: quant
branch:
story: E4.S4
order: 9
created: 2026-12-23
acceptance: "`--end D` gives no bar after D for daily and intraday bars (test); a bar before the first value of a volatility series is left out or refused, not filled from a later bar (test); s11 and s14 take the commission from the engine; the leaderboard before and after is in the pull request, and A-143 and A-254 change with it."
---
Found by the agent `model-documenter` on 2026-12-23 (`T-20261120-model-docs-backlog`, parts 5 to 7). Quant confirmed points 1 to 3 in the code.
1. `rust/src/trading/data.rs`, `load_market`: `--end D` compares with "at or before 00:00 of D + 1". A daily bar has the time 00:00, so the bar of D + 1 stays. `fa trade pricecheck` uses the same function.
2. The same function fills the first gaps of a volatility series from a later bar (look-ahead). It changes only the bars before the first value.
3. `bots/s11_vrp_condor.rs` and `bots/s14_spy_qqq_rotation.rs` have the commission 0.65 in their own budget test, so `--commission` does not reach it.

**Do it before a new bot result, not now.** The option bots are not a profit path, no order uses this code, and no bot test is planned.
