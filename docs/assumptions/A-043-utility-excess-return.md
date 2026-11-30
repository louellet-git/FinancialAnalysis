# A-043: The value of a regulated utility is an excess return on common equity

Updated: 2026-11-30. Commit: the pull request of `T-20261120-evaluator-utility`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
A company with the template `utility` has the value `V = B0 + sum (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`
(10 explicit years, `docs/models/utility-excess-return.md`). Values of the rules:
- ROE: `r(t) = mu + phi (r(t-1) - mu) + e`; `mu` = `w` x the own mean + `(1 - w)` x the class median; `w = tau^2 / (tau^2 + sigma^2 mvf)`.
  The class median, `phi`, `sigma` and `tau` are computed from the utility company-years filed on or before the date.
- Payout `pi` = (dividends + buybacks) / net income to common, the own median of the last 5 years, cut to the class P10 and P90 of the same
  payout. It is gross: the value is a value for each share on the shares of today, and new shares add no value to the old shares (decision of the Head, 2026-11-30).
- Terminal: `TV = B(10) (mu - k) / (k - g)`, `g = min(L, mu (1 - pi))`, `L` of record A-001. The terminal ROE is `mu`.
- Refusal if `k - g` is below 1 point (0.01). Flags on the report: terminal share above 60%, `k - g` below 2 points.
- A ROE outside -30% to +40% is not used.
- Cost of equity: the rule of the path model (10-year zero yield + beta x ERP); no floor on the beta.
- Basis: common equity (`equity` less `preferred_equity`); ROE = net income to common over the common equity at the start of the year.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Utility excess-return model | `rust/src/dcf/excess_return.rs` | `MIN_K_MINUS_G`, `Excess::growth` |
| Utility evaluator | `rust/src/dcf/auto_utility.rs` | `ROE_LIMITS`, `PAYOUT_YEARS`, `class_numbers`, `own_fit` |
| Report flags | `rust/src/dcf/auto_utility.rs` | `UtilityValue::flags` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Free-cash-flow path model | A utility spends more than its operating cash flow for years: value at or below 0 for 27 utilities |
| Dividend discount model | No stable growth number: the Gordon value of ES is 2.6 times the close (study B5) |
| A floor on the beta | A judgment with no measure; one rule for all companies (decision of the Head, 2026-11-30) |
| ROE that fades to the cost of equity | The allowed return persists; regulation resets the ROE to it (decision of the Head, 2026-11-30) |

## Why this choice
The ROE is the number that regulation sets, and the data show it: the ROE of a utility is noisy and has almost no memory
(study `analysis/priors/bank_utility_study_2026-11-20.md`, Part B). No reason uses the price. The limits 1 point, 2 points, 60%
and 5 years are conventions of the design (`analysis/priors/utility_value_model_design_2026-11-30.md`); the limits of the ROE are those of the study.

## Effect on the result
Store `/home/user/fa-data-golden`, `fa dcf utility --as-of 2026-11-20`: 34 utilities with a value above 0; value over book P10 1.38,
P50 1.88, P90 2.24; the value at `k` - 1 point is 1.1 to 1.6 times the value at the means, at `k` + 1 point 0.7 to 0.9 times.
The 15 utilities with no value in the free-cash-flow model (A-039) have a value. Point in time: `fa dcf pit --template utility --cut 2017` (and `--cut 2020`); the cells are in the pull request.

## Who decided and when
The Head of Fundamental Research, 2026-11-30 (system decisions of the delegation of that day), after the read of Quality and Risk.

## When to examine it again
After the point-in-time result of the equity band (the first version has no shock of the clean-surplus gap), and when the
allowed return of each state is an input (step 2 of the ticket).
