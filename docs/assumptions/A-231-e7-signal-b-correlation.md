# A-231: correlation 0.8 of the rule and buy and hold (signal B power)

Updated: 2026-12-14. Commit: cb0cfe81 (the code does not use this value; see "Where used").

## Choice
Correlation = 0.8 between the Sharpe ratio of a trend rule and the Sharpe ratio of buy and hold. It is an
assumption (design page, section 5, "Power"; Table 8; Table 11). The unit is a ratio with no unit.

Fixed and measured:
- Fixed: 0.8 for the power numbers of Table 8 of the page.
- Measured: the run reports the correlation on the calibration months, for the disclosure only (page, section 10,
  open point 3). A measured value does not change the rule or the threshold.

A fixed value changes only with a new design page and a new trial count (R1, section 8).

## Where used
| Model | File | Parameter name |
|---|---|---|
| E7 signal B (power) | `analysis/macro/2026-12-06-e7-macro-model-design.md`, section 5, Table 8 | correlation |
| E7 range engine | `rust/src/macro_test/ranges.rs` | Not used. The range engine has no signal B (`ranges.rs`, header) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Another correlation value | Not known. The page lists no alternative |
| Measured correlation as the input | The page fixes the assumption before data (page, rule of the page) |

## Why this choice
The page reasons that the rule and buy and hold share the months when the rule is long (page, section 5). It gives
no source for 0.8 and calls it an assumption. The source of the value is not known. The author of the page chose a round value for the power arithmetic, with no source and no sensitivity run (Head of Economics, merlan1996, 2026-12-14).

## Effect on the result
With S = 0.5 and correlation 0.8, SE(difference) = 0.671 / sqrt(T) (page, section 5). Table 8: GLD branch 1
(T = 21) threshold 0.33, g80 0.45, power 42% at a true gain of 0.30. URA branch 1 (T = 15): 31%. Branch 2
(T = 8.9): 18%. R1, section 2: both funds are branch 2, so power is 18%. No other sensitivity number is known.

## Who decided and when
The design page of the Head of Economics (merlan1996), 2026-12-06, with the gate of the Head of Quality and Risk
and the approval of the Head of Staff (page, header and section 10, open point 5). The person who chose 0.8: not known.

## When to examine it again
When the run measures the correlation and it is far from 0.8. Or when a new design page changes signal B.
