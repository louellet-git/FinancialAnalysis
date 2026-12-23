# A-048: The label of a captive finance arm

Updated: 2026-12-22. Commit: the pull request of `T-20261121-evaluator-captive-finance`, part (1).

## Choice
A company has the label when the finance receivables, or the cash paid in the year for new finance receivables, are 10% or more
of the total assets. All three must be true for the last fiscal year of the inputs of the model:
- the template is `standard`;
- the total assets are known and above 0;
- at least one of the two shares is 10% or more.

The label changes no value. A variable with no value is not a zero. When the two variables have no value, the company has no
label, and the output does not say that the company has no finance arm.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic model (label only) | `rust/src/dcf/auto.rs` | `CAPTIVE_FINANCE_SHARE`, `captive_finance` |
| Variables | `financial_analysis/standard_variables.toml` | `finance_receivables`, `purchases_of_finance_receivables` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The balance only | Some companies give the balance only by segment (Deere, Ford), and the facts have no segments |
| Add the equipment that is leased to customers | Rental companies would get the label |

## Why this choice
The 10% is a convention. The arm must be large enough that its debt changes the value of the total. No reason uses the price.
The design and its tests are in `analysis/priors/captive_finance_detection_design_2026-12-22.md`.

## Effect on the result
No value changes. The label is a warning in `fa dcf auto` (and one more in the column `warnings` of the screen), the token
`captive-finance` in the column `flags` of the screen and of the implied file, and one sentence on the page of
`fa dcf price`.

Limits: a company that tags neither variable has no label, and a balance that is only a part of the arm can be below 10% (IBM:
the lease receivable of fiscal year 2025 is 2.5% of the total assets). The label follows the inputs: `--as-of` of
`fa dcf auto` and of `fa dcf screen` does not cut the facts by the filing date; `fa dcf implied` with a date and
`fa dcf price` do.

## Who decided and when
The Head of Fundamental Research, 2026-12-22 (the design).

## When to examine it again
When the two businesses get their own values (part 2 of the ticket), or when the list of labels has more than 1 wrong label
in 5.
