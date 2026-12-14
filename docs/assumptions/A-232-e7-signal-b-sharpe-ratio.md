# A-232: Sharpe ratio S = 0.5 (signal B power)

Updated: 2026-12-14. Commit: cb0cfe81 (the code does not use this value; see "Where used").

## Choice
S = 0.5, an annual Sharpe ratio. It is an assumption for the standard error of a Sharpe ratio over T years,
about sqrt((1 + 0.5 x S^2) / T) (design page, section 5, "Power"; Table 8; Table 11).

Fixed and measured:
- Fixed: S = 0.5 for the power numbers of Table 8 of the page.
- Measured: the run reports S on the calibration months, for the disclosure only (page, section 10, open point 3).
  A measured value does not change the rule or the threshold.

A fixed value changes only with a new design page and a new trial count (R1, section 8).

## Where used
| Model | File | Parameter name |
|---|---|---|
| E7 signal B (power) | `analysis/macro/2026-12-06-e7-macro-model-design.md`, section 5, Table 8 | S |
| E7 range engine | `rust/src/macro_test/ranges.rs` | Not used. The range engine has no signal B (`ranges.rs`, header) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Another S | Not known. The page lists no alternative |
| Measured S as the input | The page fixes the assumption before data (page, rule of the page) |

## Why this choice
The page gives no source for 0.5 and calls it an assumption. The source of the value is not known. The author of the page chose a round value for the power arithmetic, with no source and no sensitivity run (Head of Economics, merlan1996, 2026-12-14).

## Effect on the result
With S = 0.5 and correlation 0.8, SE(difference) = 0.671 / sqrt(T) (page, section 5). Table 8 gives the power at a
true Sharpe gain of 0.30: 42% (T = 21), 31% (T = 15), 18% (T = 8.9). R1, section 2: the funds use T = 8.9 and
power 18%. No other sensitivity number is known.

## Who decided and when
The design page of the Head of Economics (merlan1996), 2026-12-06, with the gate of the Head of Quality and Risk
and the approval of the Head of Staff (page, header and section 10, open point 5). The person who chose 0.5: not known.

## When to examine it again
When the run measures S and it is far from 0.5. Or when a new design page changes signal B.
