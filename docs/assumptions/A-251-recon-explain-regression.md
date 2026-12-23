# A-251: the regression of `fa recon explain`

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
- Ordinary least squares, with HC1 standard errors. The sample is notes and bonds of 6 months or more.
- 10 features: coupon minus par rate, age, on-the-run flag, SOMA share, stripped share, log of the amount
  outstanding, original 30-year with 5 to 15 years left, original 30-year with less than 5 years,
  original 20-year, futures deliverable (any contract, front quarterly month).
- A security with a missing feature is left out. A CUSIP that is not in the SOMA file has a share of 0.
- The mean residual needs 4/5 of the cached dates, at least 10. No date after `--date` is read.
- Regressions: date residual; the same with years to maturity; mean residual; without the two 30-year groups.
- Sensitivity: the curve is fitted again without original 30-year bonds, and then also without SOMA shares of 60% or more.

## Where used
| Model | File | Parameter name |
|---|---|---|
| `fa recon explain` | `rust/src/explain.rs` | `FEATURES`, `run_spec`, `deliverable`, `print_sensitivity` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Other features (a special repo rate, dealer positions) | The data do not have them (the output says this) |
| A panel regression | Not in the code |

## Why this choice
No reason is recorded for the set of features, the 4/5 rule or the 60% limit. The futures basket rules are
in `docs/ARCHITECTURE.md` (with their sources).

## Effect on the result
Not measured here. The command needs New York Fed and Fiscal Data files that are not in the store, so it did
not run on 2026-12-23. It gives an association, not a cause.

## Who decided and when
Not known.

## When to examine it again
When the public files are in the store, or when a result of the regression is used.
