# A-049: The value of an insurer is an excess return on common equity without AOCI

Updated: 2026-12-23. Commit: the pull request of `T-20261119-evaluator-insurer`.
Status: the model failed its point-in-time test (2026-12-23, `analysis/priors/insurer_value_model_result_2026-12-23.md`). It is off by default (A-050).

## Choice
The model of `docs/models/insurer-value.md` (10 explicit years). Values of the rules:
- ROE: `r(t) = mu + phi (r(t-1) - mu) + e`, ROE = net income to common / B at the start of the year.
- Payout yield: `d(t) = max(0, d + u)`; `d` = own median of 5 years, cut to the class P10 and P90.
- Equity: `B(t) = B(t-1) (1 + r(t) - d(t))`.
- `mu` = `w` x own mean + `(1 - w)` x class MEAN; `w = tau^2 / (tau^2 + sigma^2 mvf)`, no slope cap.
- `(e, u)`: one pair of one past company-year of the class, drawn with replacement. `e` = the centred ROE residual; `u` = d(t) less the
  mean of the company.
- The class has the least cell of the calibration table, as the utility and bank class: 150 pairs of ROE values and 25 companies.
  With fewer, there is no class and no value.
- The point-in-time test starts at the cut 2016: the base years 2012 to 2015 are blind years of the repo. P1 and P2: cuts 2016 to
  2024. P3 and P4: cuts 2016 to 2022 (design section 12).
- Limits of a ROE value in the estimates: -100% to +100% (`INSURER_ROE_LIMITS`). The test counts each real value.
- `g = min(A-001, mu - d)`; no value when `k - g` is below 1 point. `k` = 10-year zero yield + beta x 4.41%; no floor.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Form | `rust/src/dcf/excess_return.rs` | `Excess::payout_yield`, `simulate_pool` |
| Class numbers | `rust/src/dcf/auto_insurer.rs` | `insurer_class`, `own_numbers`, `INSURER_ROE_LIMITS` |
| Evaluator | `rust/src/dcf/auto_utility.rs` | `build_excess` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Underwriting and investment drivers | The facts give no one definition of the combined ratio |
| Shrink to the class median | The ROE has a skew; the bank model was too low |
| Normal shocks | Real pairs keep the tails, the skew and the link of ROE and payout |
| Payout as a share of the income | A loss year gives no payout ratio |

## Why this choice
The design `analysis/priors/insurer_value_model_design_2026-12-23.md` (sections 4, 5, 10 and 12). No reason uses the price.

## Effect on the result
Not known as a sensitivity table.

## Who decided and when
The Head of Fundamental Research, 2026-12-23 (design sections 10, 11 and 12).

## When to examine it again
When a version 2 has a design.
