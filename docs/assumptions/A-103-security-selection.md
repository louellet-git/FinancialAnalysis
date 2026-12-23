# A-103: Which securities enter the curve fit

Updated: 2026-12-23. Commit: 867d30c3 (checked).

## Choice
In the fit: notes and bonds (`MARKET BASED NOTE`, `MARKET BASED BOND`) with a coupon above 0,
a positive end-of-day price, no call date, and a life of 0.25 year (3 months) or more from
settlement. Out of the fit: bills, TIPS and floating rate notes, callable bonds, zero coupon
securities, securities with no yield solution. The panel of `fa recon history` uses a life of
0.5 year (6 months) or more and no bills.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Treasury fit (`docs/models/treasury-fit-rich-cheap.md`) | `rust/src/fit.rs` (`select`) | `min_years` (0.25) |
| Rich and cheap | `rust/src/richcheap.rs` | `select(settle, quotes, 0.25)` |
| History panel | `rust/src/history.rs` | `r.years >= 0.5` |
| Bond listing, rich and cheap | `rust/src/recon.rs`, `richcheap.rs` | under 7 days to maturity skipped |
| Bills and notes under 0.25 year | `rust/src/richcheap.rs` (`analyse`) | priced on the curve, not in the fit |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Add bills to the fit | Not known. Bills are a different market (money market demand). |
| Other minimum life | Not known. No study. |

## Why this choice
Convention for a coupon curve: the curve is for notes and bonds (`fit.rs` ).
The minimum life of 3 months and 6 months is an author choice, no study.

## Effect on the result
Over the 58 stored days, the date means of the bill residual are negative on each date: 6 to 11 months
-12.3 to -6.6 bp, 11 months and more -15.0 to -1.6 bp (`fa recon rich-cheap --dates D1,D2,...
--bills-by-bucket`). So the exclusion changes any curve that has bills in it. The cause is not tested.

## Who decided and when
Not known. Ticket `T-20261120-arb-2-rates-recon` (2026-11-20).

## When to examine it again
When bills are needed in the curve, or when the 6-month panel limit hides a short-end effect.
