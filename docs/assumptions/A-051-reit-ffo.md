# A-051: The value of an equity REIT is the present value of a dividend from FFO

Updated: 2026-12-23. Commit: the pull request of `T-20261119-evaluator-reit`.
Status: the model failed its point-in-time test (2026-12-23, T4 for 1 year; the coverage cells pass; `analysis/priors/reit_value_model_result_2026-12-23.md`). It is off by default.
The simulation of the strength (run 2, 2026-12-23) says that the test can decide: a correct model passes in
55.5%. Its true world holds the crash of 2009 and 2010 and no crash after 2010.
The dividend of one share is the paid tag, else the declared tag (design section 9).

## Choice
`reit_model` off (`--rules reit_model=0`). With `--rules reit_model=1`, `fa dcf auto` gives the value of
`docs/models/reit-ffo.md`. No screen, list or premium reads this model.

Values of the rules: FFO for each diluted share; growth = class median + common yearly shock + residual;
growth in the estimates clipped to -50% and +50%; a common shock needs 10 values in its year; payout = own
median of 3 years inside the class P10 and P90, not above 1; 10 years, then growth `min(mu, L)`;
cost of equity = the rule of the automatic model; net asset value at 5% to 8%, with no chosen rate.
No adjusted FFO, no path of rental growth, capital cost or rates.

## Where used
| Model | File | Parameter name |
|---|---|---|
| REIT model | `rust/src/dcf/auto_reit.rs` | `GROWTH_LIMIT`, `MIN_YEAR_VALUES`, `PAYOUT_YEARS`, `PROCEEDS_SHARE`, `CAP_RATES`, `BASE_WARNING`; `Rules::reit_model` |
| Variables | `financial_analysis/standard_variables.toml` | 10 memo variables with `no_period_date` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Adjusted FFO | Maintenance capex is not in the SEC facts |
| Own mean growth of a company | A second number to estimate; version 1 has one drift |
| One net asset value | No source of a capitalization rate that does not come from a price |
| FFO with no dividend (a free cash flow) | It needs the capex that the facts do not give |

## Why this choice
A person can calculate the value by hand. No reason uses the price.

## Effect on the result
Not known. No sensitivity table exists before the test.

## Who decided and when
The Head of Fundamental Research, 2026-12-23 (design sections 7 and 8).

## When to examine it again
After the score. A failed test needs a new design and new data.
