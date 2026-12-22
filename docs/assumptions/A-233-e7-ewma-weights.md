# A-233: EWMA weights 0.94 (daily) and 0.97 (monthly)

Updated: 2026-12-14. Commit: cb0cfe81.

## Choice
- Weight 0.94 for the daily log returns of GLD and URA. The scale is times the square root of 21 trading days.
- Weight 0.97 for the monthly log changes of gold and uranium.
- The variance is `s2 = w x s2 + (1 - w) x r^2`. It starts at the first squared return (R2, C1).

Fixed and measured: both weights are fixed. Nothing about them is measured. They do not change after the data is
read. The page calls them the RiskMetrics values, marked "secondary" (not read at a primary source; page,
section 2 and section 10, open point 6).

A fixed value changes only with a new design page and a new trial count (R1, section 8). Condition C-Q1 of the
Head of Quality and Risk (2026-12-06) fixed the weights (page, section 8, Table 11; section 10, open point 3).

## Where used
| Model | File | Parameter name |
|---|---|---|
| E7 range engine | `rust/src/macro_test/ranges.rs` | `LAMBDA_DAILY` (0.94), `LAMBDA_MONTHLY` (0.97), `DAYS_PER_MONTH` (21.0) |
| E7 design page | `analysis/macro/2026-12-06-e7-macro-model-design.md`, section 2 | Scale sigma(t) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Fit the weight on the calibration months | The primary range has no fitted parameter, so it has the least room for overfitting (page, section 2; narrowing of the epic) |
| Another fixed weight | Not known. The page lists no other value |

## Why this choice
The primary range has no fitted parameter (page, section 2, "Fitted parameters: none"). The values are the
RiskMetrics values, a convention (secondary). The first-hand source of the values is not known.

## Effect on the result
Not known. No test of another weight exists in the files read. The calibration coverage in R2, section 2, is a
descriptive result for these weights. It is not a sensitivity number.

## Who decided and when
The design page of the Head of Economics (merlan1996), 2026-12-06. Condition C-Q1 of the gate of the Head of
Quality and Risk, checked at 7cc287b on 2026-12-06 (`chiefs/merlan1996/quality/ledger.md`, rows 3 and 4). The
approval of the Head of Staff, 2026-12-06 (page, section 10, open point 5). Model document: `docs/models/e7-ranges.md`.

## When to examine it again
When a new design page changes the scale method. Or when the weights are read at a primary source and differ.
