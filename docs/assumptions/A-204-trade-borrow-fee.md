# A-204: borrow fee of a short in the trade-level backtest

Updated: 2026-11-30. Commit: not committed yet (ticket T-20261121-trade-level-backtest).
Model document: `docs/models/trade-level-backtest.md`.

## Choice
A short trade pays a borrow fee of 50 basis points a year on the entry price, for the calendar days held
(`borrow_bp` of each rule, default `--borrow-bp 50`). A long trade pays no fee. The cost on each side is 10 basis points
(A-021). The page of `fa portfolio walkforward` also prints the walk-forward short trades again with 300 basis points a year.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Simulator | `rust/src/portfolio/trades.rs` | `trade_return`, `mark_return`, `--borrow-bp` |
| Rules file | `trading/hypotheses/data/trade-walkforward-v1-rules.toml` | `borrow_bp` |
| Page | `rust/src/portfolio/walkforward.rs` | `STRESS_BORROW_BP` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A fee from a broker table | The store has no borrow-fee data |
| 300 basis points as the base | It is the second look on the page, not the base: a hard-to-borrow name can cost more than that |

## Why this choice
General collateral names of a large list cost about this much to borrow. This is an ASSUMPTION: no data in the store
supports it. The fee is a straight line in the days held, so the second look re-prices the same trades.

## Effect on the result
Each 100 basis points a year change a short trade of 26 weeks by about 0.5 percentage points. A short that is hard to
borrow can cost far more, and can be recalled. The short results are a backtest only: a paper short needs control 8 of
`docs/QUALITY-STANDARDS.md`.

## Who decided and when
The Head of Fundamental Research, in the hypothesis `trade-walkforward-v1`, 2026-11-30 (change 4 of the design read of
Quality and Risk gave the second look at 300 basis points). Review: not done.

## When to examine it again
When the store has borrow-fee data, and before any paper short.
