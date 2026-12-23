# A-053: the claim of the outside owners is not in the value for each share

Updated: 2026-12-23. Status: the correction failed its test O1; not in the value.

## Choice
`fa dcf auto` values the whole company and divides by the shares of the listed company. The claim of outside owners (noncontrolling interests, partnership units) stays in the value. So the value for each share is too high for such a company.
The program gives a warning and a row of `--explain`. It changes no value.

- h: the outside part of the profit, the sum of N / the sum of A of the last 3 fiscal years filed at the date (two at least). A = `net_income` + N. N = `net_income_noncontrolling`; else
  `net_income_incl_nci` - `net_income`, only when `net_income` has its own tag.
- After the share count: `max(0, 1 - (1 - h) x S / B)`. S is the share count of the model. B is S less the dilution of the latest fiscal year. Units that are in the diluted count are then not counted two times.

| Number | Value | Reason |
|---|---|---|
| Cut of h | 0 to 0.95 | A negative part is no claim; a part near 1 leaves no listed company |
| Floor of h | 0.02 | A small part does not move a decision: no label |
| Warning | 0.10 | The part after the share count |
| Book part | 0.10 | `noncontrolling_interest` / (`equity` + it): the warning when the part of the profit is not known |

All numbers are judgements (constants of `rust/src/dcf/outside_owners.rs`). None was fitted on a value or a price.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Warning of `fa dcf auto`, `fa dcf screen`, `fa dcf sleeve` | `rust/src/dcf/outside_owners.rs` | none (constants) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| **Take h out of the value** | Test O1 failed in the three bands: the past part is larger than the later part (mean error +33% and +52% of the part in the two higher bands) |
| The claim at its book value (`noncontrolling_interest`) | RYAN: a few USD a share against 0.60 to 0.70 of the profit |
| The part of the profit before tax | The outside owners of a partnership pay their own tax. Not tested |
| The count of the partnership units | An identity and not a forecast. Tried on 2026-12-23 from the 10-K: a number for 76% of the build companies (limit 80%). FAIL, not on main (`analysis/priors/outside_units_design_2026-12-23.md`) |

## Why this choice
Design `analysis/priors/outside_owners_design_2026-12-23.md`; result `analysis/priors/outside_owners_result_2026-12-23.md`. The rule of the design: a band that fails gets no cut. No second method on the same years.

## Limits
- The warning shows that the value is too high. It does not give the correct value.
- The warning can be too large or too small: the part of the profit is not the part of the value, and units change into shares.
- The tax receivable agreement of a partnership structure is a claim that is also not in the value.

## Who decided and when
Head of Fundamental Research, 2026-12-23, by the rule of the design.

## When to examine it again
When a source gives the count of the partnership units at each date, and says if the diluted count holds them.
