# A-159: dividend yield constants of the model price of the option bots

Updated: 2026-11-30. Commit: not yet made. Replaces the "no dividend" choice of A-145 (finding B1, `T-20261121-quant-doc-findings`).

## Choice
The model price has a continuous dividend yield q for each underlying, a constant for all dates
(`dividend_yield` in `rust/src/trading/pricing.rs`):
- SPY: q = 0.0104 (1.04%).
- QQQ: q = 0.0047 (0.47%).
- Any other symbol: 0.
`bs_price` and `bs_delta` use the forward S exp(-qT) and d1 with (r - q). Put-call parity is C - P = S exp(-qT) - K exp(-rT).
The option stays European: no early exercise (see the limits in `docs/models/option-bot-backtest.md`).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest (`docs/models/option-bot-backtest.md`) | `rust/src/trading/pricing.rs` | `dividend_yield`, `VolSnapshot.div`, `bs_price`, `bs_delta` |
| Option bot backtest | `rust/src/trading/engine.rs` | `Ctx::vol_at` (`VolSnapshot::for_symbol`) |
| Paper trader (model legs) | `rust/src/trading/paper.rs` | `price_signals` |
| Model against Alpaca bar close | `rust/src/trading/pricecheck.rs` | `compare` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Yield of 0 (the first version, A-145) | It prices calls too high and puts too low. The sign is known. |
| A yield for each date (trailing 12 months at that date) | The cache has no dividend history for SPY and QQQ. A constant is a limit (see below). |
| Forward from put-call parity of a real chain | The backtest has no option quote of the past. |
| Discrete dividends on the ex dates | The model has one rate for all expiries. Not needed for a yield of 1%. |

## Why this choice
Trailing 12 months of cash dividends over the close of 2026-11-18. The dividends are the Alpaca corporate actions
(`GET https://data.alpaca.markets/v1/corporate-actions?symbols=SPY&types=cash_dividend`, read 2026-11-30), ex dates
2025-12-19 to 2026-09-18 (four payments each):
- SPY: 1.993368 + 1.796999 + 1.903516 + 1.888834 = 7.582717 dollars; close 730.20 (Yahoo bar of the cache); 7.582717 / 730.20 = 1.0385%, rounded to 1.04%.
- QQQ: 0.79408 + 0.73282 + 0.81349 + 0.75143 = 3.09182 dollars; close 659.51; 3.09182 / 659.51 = 0.4688%, rounded to 0.47%.
  Cross-check: the Nasdaq site gives 0.46% for QQQ (`api.nasdaq.com/api/quote/QQQ/dividends?assetclass=etf`, read 2026-11-30). It has no ETF dividend page for SPY.
It is a convention for all years of the backtest (2005 to 2026). The true yield of SPY was about 1.8% to 2.0% in 2016 to 2019 and 1.2%
to 1.6% in 2020 to 2024. So a past backtest date has a yield that is too low, and the effect of the fix is too small for those years.

## Effect on the result
`fa trade backtest --end 2026-10-09`, the same data, before and after this fix only (finding B1): the report of the quant head
of 2026-11-30 has the lines. Example: s14 (SPY and QQQ call debit spreads, 20 sessions) from +398.9% to +635.9% for all bars;
s05 from +84.0% to +83.8%. The leaderboard changes: use `fa trade backtest` again, not the old text of `LEADERBOARD.md`.
The unit test `dividend_yield_fixed_answers` (`pricing.rs`) holds the closed-form values.

## Who decided and when
The quant head, 2026-11-30, on the ticket `T-20261121-quant-doc-findings` (B1). The owner can change the two numbers.

## When to examine it again
When a dividend history of SPY and QQQ is in the cache (then a yield for each date). When the yields differ from 1.04% and 0.47% by more than 0.3 points.
