# Result: the test of the debt at market value

2026-12-23, Head of Fundamental Research. Ticket `T-20261121-rates-balance-sheet`. Design and readings: `debt_market_value_design_2026-12-23.md` (commit 68217faf, before the run). Store 385e6c48e.

**Result.** The model can move the fair value that a company reports with the yield curve (D2, D3 and D4 pass). It cannot make a fair value for a company that reports none (D1 fails, so D1 stays out).
So the change applies only to a company with a reported fair value and a maturity ladder: at most 84 of the 503 companies of the list today. The others keep the book value.

| Test | Rows (companies) | Error of the estimate | Error of the simple rule | Pass rule | Result |
|---|---|---|---|---|---|
| D1, no fair value known | 1,251 (171) | 0.0832 | book value 0.0813 | 20% lower | **FAIL** (2% higher) |
| D2, the fair value of the year before known | 1,073 (149) | 0.0380 | no change 0.0543; book value 0.0786 | 20% lower than the better one | **PASS** (30% lower) |
| D3, years with 50 rows or more | - | D1: better in 8 of 15 years. D2: better in 11 of 14 | - | two thirds of the years | D1 **FAIL**, D2 **PASS** |
| D4, mean error | - | D1: -0.019. D2: -0.001 | - | -0.03 to +0.03 | **PASS**, both |

The error is the mean absolute difference of the ratio "fair value / book value", so 0.038 is 3.8% of the debt.

## How strong is the pass of D2?
- **It is moderate.** The rows of one year move together, so the evidence is 16 years and not 1,073 rows. The mean gain of the years has a t value of 1.85.
- **2022 gives much of the gain.** In 2022 the curve moved much and the "no change" rule had an error of 0.168; the estimate had 0.040. Without 2022 the error is 0.0379 against 0.0461 (18% lower, which is below the pass rule of 20%).
  This is the use that we want: the correction is for a year in which the curve moves.
- The list is of today's names (survivor bias).

## Why D1 fails
The error depends on the coupon, that is, interest expense / book debt. For a coupon below 3% the estimate is 0.117 too low; above 6% it is 0.141 too high. The probable cause is that this number is not the coupon of the bonds:
it has interest on other items, floating debt and swaps in it. In D2 the same fault is in the two dates and goes out in the difference. This cause is not tested.

## Rows that are out
149 of 1,885 fiscal years have a ratio outside 0.6 to 1.4. Of the 216 companies with a ratio inside, 67 have no row in D2 (no year before, no ladder or no interest).

## What goes into the model
R = F + M(d) - M(e) for a company with F and M; else R = 1. Two points that the design did not say, decided before a value was calculated:
1. A company with a fair value but no ladder (27 companies today) keeps the book value, because no test covers it.
2. The correction in dollars is (R - 1) x the book value of the debt in F, and that book value is not more than the total debt of the model. So short-term debt and leases stay at book value.
