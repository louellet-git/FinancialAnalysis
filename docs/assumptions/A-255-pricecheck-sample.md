# A-255: sample and filters of `fa trade pricecheck`

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
The scale of A-140 and the skew decision of A-141 are fits on this sample.
- 10 contracts a week (`--per-week`), seed 7 (`--seed`): cells of side, K/S (0.85 to 1.05) and days (1 to 45).
- A bar is left out if: volume below 10, close below $0.10, close below intrinsic value minus $0.05,
  days outside 1 to 45, K/S outside 0.85 to 1.05, or no model input.
- The model is priced at the close of the day. A day with no bar is not priced.
- The implied volatility of a close is read only for K/S of 0.99 or more (calls) and 1.01 or less (puts).
- Stress months in the report: 2024-07-29 to 2024-08-16 and 2025-04-02 to 2025-04-25.

## Where used
| Model | File | Parameter name |
|---|---|---|
| `fa trade pricecheck` | `rust/src/trading/pricecheck.rs` | `Options`, `compare`, `MONEY_BANDS`, `DTE_BANDS`, `STRESS` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Quotes (bid and ask) | The plan has no history of quotes |
| All contracts | Not in the code. Not known |

## Why this choice
The code comments give the reason for the filters: a stale or thin close is not a price. No reason is recorded
for the values. The stored cache is local (`data/local/`), not in the data store.

## Effect on the result
The filters remove many cheap out-of-the-money bars, so the fit is toward options that trade more (A-140).
The size of the effect of each value is not measured.

## Who decided and when
Not known. 2026-11-30 (ticket `T-20261121-quant-doc-findings`).

## When to examine it again
When a source of real quotes exists, or when the scale of A-140 is fitted again.
