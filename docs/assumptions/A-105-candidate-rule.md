# A-105: Rule for a rich or cheap candidate

Updated: 2026-12-23. Commit: 867d30c3 (checked).

## Choice
A security is a candidate if all three hold:
1. `|res_bp|` is larger than the larger of its cost and the RMSE of the fit of the day;
2. `|z|` is 2 or more;
3. its life is 0.25 year or more.
Sign: `res_bp` = observed yield minus fitted yield. Plus is cheap. Minus is rich.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Rich and cheap (`docs/models/treasury-fit-rich-cheap.md`) | `rust/src/richcheap.rs` (`survives`) | `z.abs() >= 2.0`, `years >= 0.25` |
| Fit RMSE | `rust/src/richcheap.rs` | `noise_bp` (in-fit securities) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A fixed bp limit | Not known. |
| A persistence test | `rich-cheap` does not test it. `fa recon history --lasting` does it apart (A-117). |

## Why this choice
The cost and the fit error are the noise that a residual must exceed (comment `richcheap.rs`
). The value 2 for `z` is an author choice, no study. The stricter rule for a lasting
residual is a different rule (A-117). A bill can be a candidate if its life is 0.25 year or more.

## Effect on the result
Not known as a sensitivity. Output of 3 dates: 14 of 401, 18 of 400, 14 of 400 securities
are candidates (same note, section 3.2).

## Who decided and when
Not known. Ticket `T-20261120-arb-2-rates-recon` (2026-11-20).

## When to examine it again
When the candidates are used for a decision, and when the repo rate and borrow data exist
(`docs/HIDDEN-ASSUMPTIONS.md` #112).
