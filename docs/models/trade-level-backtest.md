# Model: trade-level backtest of the DCF signal (`fa portfolio trades`, `fa portfolio walkforward`)

<!-- The code and the hypothesis file are the correct source. This file points to them. -->

Updated: 2026-12-01. Commit: 1c7cb91 (the run of record; ticket `T-20261121-trade-level-backtest`, chain row V5).

## Purpose
The owner asks for a buy or a short, "for how long or until what price point". The model turns the weekly panel of the
automatic DCF model into trades. It asks if a rule, chosen walk-forward from a fixed grid, earns more than the equal weight
of the list after the cost. It is part of `docs/models/value-rank-strategies.md` (item 12, the panel). It gives a description
of survivors, not a proof (see Limits).

## Inputs
| Input | Source | Note |
|---|---|---|
| The panel | `fa portfolio panel` (fa-panel v2) | P10, P25, P50, P75, P90, mean and the close of the day before, for each ticker and day. Only the weekly days are used. |
| The daily bars | `<cache>/<T>/prices.json` | open, high, low, close. SPY gives the weekly calendar. |
| The rules | `trading/hypotheses/data/trade-walkforward-v1-rules.toml` | 144 rules: 2 sides, 2 entry quantiles, 4 targets, 3 stops, 3 time limits. Cost 10 bp on each side. |
| The hypothesis | `trading/hypotheses/trade-walkforward-v1.toml` | The pass rules P1 to P5, written before the first run. |

## Method (short)
1. Signal. A long if the close of the day before is at or below the entry quantile (P10 or P25) of the row; a short if it is
   at or above P75 or P90. A row with a missing quantile gives no signal.
2. Entry at the open of the first trading day after the panel day. Exit at the first of: the target (the P50 or the mean of
   the entry row, or a move of 15% or 30%), the stop (15% or 30% against, or none), the time limit (13, 26 or 52 weeks, the
   close). A gap at the open leaves at the open. A day that touches the stop and the target is the stop. The entry day counts.
3. One trade at a time for each ticker and rule. Counts: `no_room` (the open is already past the target), `no_target`
   (the P50 or the mean is 0 or less, or the mean of the row is missing under the target "mean"), `unresolved` (no exit before the data ends; not in the file).
4. Return after cost: long `exit (1 - c) / (entry (1 + c)) - 1`; short `(entry (1 - c) - exit (1 + c)) / entry` less the
   borrow fee for the days held (A-204).
5. Excess: the return of the trade less the return of the equal weight of the scored names of the same panel day over the same
   days (mean of `close of the exit day / open of the entry day - 1`; names with both prices), with the sign of the side. A
   short is measured against a short of the equal weight.
   The benchmark is date-matched: the equal weight of the names scored on the panel date of the trade (that Friday), over the
   same entry and exit days.
   Two details of that benchmark: it leaves at the close of the exit day, also when the trade leaves inside the day at its
   target or stop; and it includes the traded name itself (one name in about 500 of the equal weight).
6. Walk-forward choice at each signal date `t`: the rule with the best mean return over ALL its trades with a signal before
   `t`. A trade with an exit before `t` counts with its return. A trade still open counts with its return marked to the
   close of the last trading day before `t`, after the entry cost and the borrow fee. A rule needs 30 trades (a convention).
   The earlier draft used the closed trades only: that favours the rules that close their winners fast and leave their losers
   open. The choice reads no trade and no price of `t` or later (tests plant both).
7. Page: P1 (the mean of the calendar-month means of the excess, over 0, t of 2.0 or more, Newey-West 12 lags), P2 (the
   same procedure on the placebo trades: |t| below 2.0), P3 (the mean excess above 0 in the signals before 2022 and from
   2022), P4 (200 trades or more), P5 (SURVIVOR BIAS: the total is "NOT A PASS: SURVIVOR BIAS" while the list is today's list).

**The window of a run with no hypothesis file.** The last day of a walk-forward run is the latest signal day or exit
day of the trades files. The command refuses a run that reaches a registered window of `trade-walkforward` or of the same signal
(`value-rank`, `value-rank-weekly`: from 2018-01-01), unless the call names the window (`trading/runs/README.md`, "The windows and an
exploratory run"). `fa portfolio trades` uses the same rule. Its last day is `--end`: no panel row and no bar after it is used, and the
header holds it as `trades_end`. Limit: a trade with no exit by then counts as unresolved, so the last weeks have too many quick exits.

## Outputs
- `--out` of `trades`: one row for each trade (rule, ticker, side, dates, prices, reason, days, return, equal-weight return,
  excess); a header with the keys of the panel and the rules; a footer with the count. `--summary`: one row for each rule.
- `fa portfolio walkforward`: the page (P1 to P5, the total, the figures with no pass rule, the limits), the walk-forward
  trades, and with `--hypothesis` the add-only run log `trading/runs/trade-walkforward-v1/`.
- The placebo (P2): `fa portfolio trades --shuffle 7` on the same panel permutes the value bundle across the names on each day
  (the ratio of each quantile to the close of its own row, the same seeded permutation as `backtest --shuffle`). Its trades
  file goes to `walkforward --placebo-trades`. The command refuses a pair with another panel, grid, code or store.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-021 | Cost | 10 bp on each side | The convention of the backtest. |
| A-204 | Borrow fee | 50 bp a year (a second look at 300) | An ASSUMPTION: the store has no borrow-fee data. |
| none | Minimum trades | 30 | A convention of the hypothesis, not measured. |

## Limits
- SURVIVOR BIAS: the universe is today's list. It flatters the longs and hurts the shorts. No pass is possible until chain
  row M1 gives the universe of each date.
- Price returns only (no dividend; a short pays none). Daily bars: a stop or a target that the day range touches fills at its
  price. The open is the daily open, not an auction fill. No market impact.
- The rules run apart. When the choice changes the rule, the walk-forward can hold two trades of one ticker, each from its own rule.
- The path for the deflated Sharpe ratio is the mean return of the trades of each signal week. The holds overlap, so it is a
  rough input. The trial count is 144 rules + 22 prior variants = 166.
- The years 2018 to 2026 were seen by earlier runs of the value signal: the run describes. Only a paper record is a test.
- The placebo permutes the value bundle of the panel, not the panel build: the model is not run again on shuffled data.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/portfolio/trades.rs`, `walkforward.rs` (outside the key of the score code: `rust/score_key_exclude.txt`) |
| Model or parameter file | `trading/hypotheses/trade-walkforward-v1.toml`, `trading/hypotheses/data/trade-walkforward-v1-rules.toml` |
| Rules convention | The rules file of a hypothesis `<id>` is `trading/hypotheses/data/<id>-rules.toml`. `walkforward --hypothesis` reads it from HEAD, hashes it and refuses the run if the `rules_sha256` of the header of `--trades` or `--placebo-trades` differs (the message names both hashes). |
| Command | `fa portfolio trades --panel P --cache C --rules R --out T [--shuffle 7]`, then `fa portfolio walkforward --trades T --placebo-trades T7 --out W --hypothesis trading/hypotheses/trade-walkforward-v1.toml` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked` (tests in `portfolio/trades.rs` and `portfolio/walkforward.rs`, fixtures only) |

## Review status
Not reviewed. The design gate of Quality and Risk passed the hypothesis file. The code gate is not done. No run on real data.
