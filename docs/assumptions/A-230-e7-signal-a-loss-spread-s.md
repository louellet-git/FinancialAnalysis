# A-230: s of the paired loss difference (signal A power)

Updated: 2026-12-14. Commit: cb0cfe81 (the code does not use s; see "Where used").

## Choice
s = 0.20, an assumption. s is the standard deviation of the paired loss difference d(t) divided by the mean loss
(design page, section 4, "Power of the full rule"). The unit is a ratio with no unit.

Fixed and measured:
- Fixed: s = 0.20 for the power tables of the page (Table 7). It is an assumption (page, section 4; Table 11).
- Measured: s on the shape months only, before any test month is scored. The run prints s, g80 and the verdict
  of the trigger. The measured s feeds the trigger (page, section 4, "Trigger for not decided"; section 10,
  open point 3).
- Fixed: the trigger limit g80 above 8.0% gives "not decided". The minimum is 24 shape months (R1, section 5, item 1).

A fixed value changes only with a new design page and a new trial count (R1, section 8).

## Where used
| Model | File | Parameter name |
|---|---|---|
| E7 signal A (power and trigger) | `analysis/macro/2026-12-06-e7-macro-model-design.md`, sections 4 and 8, Table 7 | s |
| E7 range engine | `rust/src/macro_test/ranges.rs` | Not used. The range engine has no signal A (`ranges.rs`, header) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Use the measured s alone for the power tables | Not known. The page fixes the assumption before data (page, rule of the page) |
| Trigger limit that lets URA with Alpaca pass at N = 21 | R1 closes this path (R1, section 5, item 1) |

## Why this choice
The page needs a number for the power arithmetic before any data is read. The page gives no source for 0.20
(page, section 4: "This is an assumption"). The source of the value is not known. The author of the page chose a round value for the power arithmetic, with no source and no sensitivity run (Head of Economics, merlan1996, 2026-12-14).

## Effect on the result
Power of signal A at s = 0.20 (page, Table 7): GLD with GVZ, N = 82, g80 = 6.9%. GLD and URA with Alpaca, N = 21,
g80 = 9.3%, above the limit of 8.0%. At N = 21 the trigger passes only if the measured s is 0.163 or less (page,
section 4). R1 gives the trigger for N = 82: s of 0.323 or less. No other sensitivity number is known.

## Who decided and when
The design page of the Head of Economics (merlan1996), 2026-12-06, with the gate of the Head of Quality and Risk
and the approval of the Head of Staff (page, header and section 10, open point 5). R1, 2026-12-06, fixed the minimum
shape months. The person who chose 0.20: not known.

## When to examine it again
When the run measures s on the shape months and prints a value far from 0.20. Then the trigger decides, and a new
design page is needed to change the table values.
