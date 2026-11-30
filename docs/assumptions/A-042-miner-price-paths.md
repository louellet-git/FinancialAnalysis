# A-042: The price paths are driftless from the spot, volatility 0.30 a year

Updated: 2026-11-30. Commit: the pull request of `T-20261130-miner-model-nexgen`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
P(t) = spot x exp(0.30 W(t) - 0.30^2 t / 2), in real US$: the mean stays at the spot. The spot is the last month-end on
or before the date. 10,000 paths, seed 7.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Miner value model | `rust/src/dcf/miner.rs` (`path_values`) | `valuation.volatility` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A return to a long-run level (the design) | No published level is permitted: the long-term price of a consultant is a price forecast. The series shows no return (below) |
| The volatility of one-month changes (0.219) | The plan is long; the 12-month changes are the nearer measure |

## Why this choice
Measured on the month-end spot of the Cameco page (UxC and TradeTech averages), 1988-01 to 2026-10, read 2026-11-30:
the standard deviation of log changes, for each year of the horizon, is 0.219 (1 month), 0.304 (12 months), 0.325
(30 months) and 0.346 (75 months). It does not fall with the horizon, so the series shows no return to a level. The series is
nominal (US$ of each month); the model applies its volatility to a real price. The inflation part of a 12-month change
is small against 0.30, but the measure is of the nominal price. The
World Bank file of the store has no uranium series. The repo holds these results only, not the series (the rule of
2026-11-26 for outside values); the copy of the page that was read has the SHA-256
fd826d86cccef9af23c659c9cc68d25a59696e3c846fdc7cea18c41f61950bf6.

## Effect on the result
Volatility 0.22 / 0.30 / 0.35: P10 2.21 / 0.90 / 0.20, P50 6.26 / 5.30 / 4.64, P90 14.13 / 16.15 / 17.18 US$ a share.
The flat value and the needed price do not change.

## Who decided and when
The Head of Fundamental Research, 2026-11-30.

## When to examine it again
When T3 runs (a monthly price series in the store), or when a second commodity is added.
