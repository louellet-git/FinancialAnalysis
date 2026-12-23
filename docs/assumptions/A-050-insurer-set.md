# A-050: The set of the insurer model and its base without AOCI

Updated: 2026-12-23. Commit: the pull request of `T-20261119-evaluator-insurer`.
Status: the point-in-time test has no result. The model is off by default.

## Choice
`insurer_model` off (`--rules insurer_model=0`): no company of the template `insurer` has a value. `--rules insurer_model=1` gives the
insurers of the set a value, as a screen.

A company is in the set when both are true on the date of the model:
- the template is `insurer` (`mapcheck::checks::filer_template`);
- the SIC code is 6300 to 6499, or the store has no SIC code.

The base is equity - preferred equity - all of AOCI. AOCI of a year: `accumulated_oci`; else the year before + `comprehensive_income`
- `net_income`; else the year has no row. Never zero.

Dividends to common (in the payout yield): `dividends_paid`. `preferred_dividends` is subtracted only when the source tag holds all
classes (`PaymentsOfDividends`), as in the bank model. No value is 0.

The table of the parts of AOCI (currency, pension) is not part of the program: the parts have no standard variable. A one-time
script outside the repo makes it for the page.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Insurer model | `rust/src/dcf/auto_insurer.rs` | `SIC_RANGE`, `set_rule`, `insurer_years`; `Rules::insurer_model` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| All companies of the template `insurer` | BLK and AMP are not insurers |
| Equity with AOCI | AOCI moves with the interest rates and is not a return of the business |
| Take out the securities part only | The sum of the parts agrees with the total in 69 of 166 years |

## Why this choice
Design sections 2, 3, 11 and 12. No reason uses the price.

## Effect on the result
Store `385e6c48e`, latest year: 62 companies of the three lists (test `c2_the_set_of_the_store`).

## Who decided and when
The Head of Fundamental Research, 2026-12-23.

## When to examine it again
After the score, or when a filer of the set changes how it reports.

Limits: the SIC code is the code of today. The class is the names of today (survivor bias). The base does not show the loss from a
rise of the interest rates.
