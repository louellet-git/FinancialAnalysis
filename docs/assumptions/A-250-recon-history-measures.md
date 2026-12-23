# A-250: measures of `fa recon history`

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
- The panel has notes and bonds with a life of 6 months or more (A-103). Lags are business days.
- The command needs 12 price files or more. A date that does not fit is skipped with a message.
- Autocorrelation and `phi` at lags 1, 5 and 10, raw and "within" (the mean of the security removed).
- Half-life = lag x ln(0.5) / ln(phi), with `phi` from a regression through the origin.
- Reversal: the 10% most cheap and most rich of each date (dates with 10 securities or more), k = 1, 5, 10.
- A group row needs 30 pairs or more. The list of long records needs 2/3 of the dates, at least 10.
- The comparison with GSW uses only dates that have a GSW row of the same day.

## Where used
| Model | File | Parameter name |
|---|---|---|
| `fa recon history` | `rust/src/history.rs` | `run_history`, `report`, `reversal`, `security_means` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Other lags, other share of extremes | Not known |
| A unit-root test | Not in the code |

## Why this choice
No reason is recorded for the values. The module comment of `history.rs` gives the reason for "within": a security
that is always cheap has a high raw autocorrelation. It also names two biases: price noise in the extremes, and
the small-sample bias of the within version.

## Effect on the result
Large: raw and within values differ much. Over 58 days, the lag-1 half-life is 13.7 days raw and 0.8 days within
(`fa recon history`). The effect of other lags or shares is not measured.

## Who decided and when
Not known.

## When to examine it again
When the store has much more than 58 days, or when a half-life is used for a decision.
