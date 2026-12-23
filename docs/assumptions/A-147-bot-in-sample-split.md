# A-147: in-sample and out-of-sample split of the bot backtest

Updated: 2026-12-23. Commit: 867d30c3 (checked).

## Choice
The first 70% of the bars of a bot are in-sample. The last 30% are out-of-sample (OOS). The cut is by bar
count, in time order: `cut = floor(n * 0.7)`. A trade is in OOS if its entry time is at or after the cut bar
(`rust/src/trading/metrics.rs`). Default 0.7: `rust/src/trading/cli.rs`; option `--is-fraction F`.
This is one split in time. It is not a rolling walk-forward test.
B4 (2026-11-30): `--oos-from D` sets the split by a date, the same for each bot: the first bar on or after D is the first out-of-sample bar (`Split::Date`, `metrics.rs`).
It replaces `--is-fraction` (not together; not with `--cut-scan` and `--price-grid`). The Sharpe columns are net of the risk-free rate: the daily return minus rate/252,
with the rate of the day (`^IRX`, A-144); the output also prints the gross Sharpe. A flat curve (no trade) has Sharpe 0.
Each `fa trade backtest` run appends a line to `data/processed/trade_backtest_runs.jsonl` and prints the count of distinct variants (bot and setting) that all runs of that file have.
The date or the fraction does not make the columns a clean test: the authors saw all bars.
The bot s20 refits its own model every 21 sessions. That is a different thing (`rust/src/trading/bots/s20_walkforward_model.rs`).
Other rules of the table (`metrics.rs`): Sharpe = mean of the daily excess returns / their standard deviation,
times the square root of 252. CAGR uses calendar days / 365.25. The drawdown is on all bars, not daily.
The leaderboard is in the order of the OOS Sharpe. `--cut-scan` moves the cut by 7 days, up to 42 each way (defaults).

The OOS statistics use the equity curve from the cut bar (the first OOS bar is the start of the curve).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest (`docs/models/option-bot-backtest.md`) | `rust/src/trading/metrics.rs` | `summarize(.., is_fraction)` |
| Option bot backtest | `rust/src/trading/cli.rs` | `--is-fraction` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Rolling walk-forward windows | Not known. No record |
| A split by date, equal for all bots | Now an option (`--oos-from`). The default stays 0.7 of the bars, so a published number keeps its meaning |
| Cross-validation with a purge | Not known |

## Why this choice
Author choice, no study. The doc comment says "the first 70% of the bars are in-sample by default" and
"a bot is TUNED on in-sample data only" (`metrics.rs`). The leaderboard says the OOS part is "never used for tuning by the bot itself".
It also says that "several bots admit to peeking or to running more than the ~6 allowed variants" (`trading/research/LEADERBOARD.md`).
So the rule is a rule of work. The code cannot enforce it.

## Effect on the result
The split changes which bars are called OOS, not the trades. No number for another fraction. The cut of a
bot with hourly bars from 2023 is a short OOS span, with few trades. The notes call a count of 17 or fewer noise.

## Who decided and when
Not known. Python code, then the Rust port (commits b57fe03 and e692700, 2026-11-19).

## When to examine it again
Before a decision on a bot. When the variant count of `data/processed/trade_backtest_runs.jsonl` is large (it is a local file, not in git: copy it into a result that uses OOS columns). When the cache has more bars.
