# A-119: the price of a held stock that has no trade on a date (paper sleeves)

Updated: 2026-12-22. Commit: the pull request of ticket T-20261222-sleeve-start-safe.
Model document: `docs/models/algo-engine.md`.

## Choice
The risk report values each held name of a sleeve at its daily bar of the date. A held STOCK with no bar on the date gets,
in this order:
1. the price of the last fill of the sleeve on that date;
2. the close of the NYSE session just before the date. An older close is not used (limit: one session).

The rule holds only when SPY has its bar of the date and no price read failed. The report names the stock and its price.
In all other cases the stop of the sleeve is NOT CHECKABLE. An option has no such rule.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Risk report and start gate | `rust/src/trading/algo/paper/gate.rs` | `last_price_of`, `sleeve_history` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| No price: the stop is NOT CHECKABLE (the rule before 2026-12-22) | On 2026-12-17 at 09:38 New York three thin names had no IEX trade yet, and each start was refused |
| The rule for today only | A date with no trade in the full day changes from checked to NOT CHECKABLE on the next morning |
| The last close of any age | It hides a halted or delisted name |
| The price of the broker position | It exists only for the present, not for a past date. The run uses it for its own check at the start |
| The same rule for an option | The value of an option can change much in one day with no trade |

## Why this choice
A day with a bar of SPY and no bar of the name is a day with no IEX trade of the name (the source is the IEX feed; the name can trade on other venues, and the one-session limit is the bound), so its last IEX trade is the
last known price. `sleeve_pnl_path` already used this price for the peak and for the previous close.

## Effect on the result
The value of the sleeve can be wrong by the move of that name since its last trade. A name is about 5% of the sleeve, so
a fall of 40% of one name is about 2% of the sleeve (the daily loss stop). The run checks the same stop at its start with
the prices of the broker, so the report is not the only check.

## Who decided and when
The Head of Staff ordered the last-close rule on 2026-12-22. The Head of Quant Research chose the limits. The gate of
Quality and Risk is necessary before the merge.

## When to examine it again
When the price source changes from the IEX feed, or when a sleeve holds a name with a weight above 5%.
