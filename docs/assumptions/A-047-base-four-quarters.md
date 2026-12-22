# A-047: the base of the automatic model is the last four quarters

Updated: 2026-12-22. Status: decided 2026-12-22 by the pass rules of the design. On by default.

## Choice
`base_roll` on (`--rules base_roll=1`). The limits: 10 days, 1.0% of the revenue, 2 years.
The model starts from the four quarters that end at the last 10-Q, not from the last fiscal year. Each year of the history ends at the same
quarter: `rolled(k) = fiscal year(k) + year to date(k+1) - year to date(k)`. Three limits:
| Limit | Value | When the limit is broken |
|---|---|---|
| Difference in length of the two year-to-date periods | 10 days | the fiscal years stay |
| Difference of scope between the fiscal year and its year to date, in revenue | 1% | base year: the fiscal years stay; older year: the year-to-date revenue gets the factor of the two fiscal-year values |
| Years that the rolled history can be shorter than the fiscal history | 2 | the fiscal years stay |

The factor on an older year: a filer can give an old fiscal year again with a different scope, and not its quarter. The year-to-date
revenue of that year is then multiplied by (fiscal-year revenue in use) / (fiscal-year revenue in the scope of the quarter).
**Assumption:** the changed part has the same share of the quarter as of the year. The factor is on the revenue only and has no limit.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/auto_roll.rs`, `rust/src/dcf/auto.rs` | `base_roll`, `roll_limits` (`--rules base_roll=1,roll_days=,roll_scope=,roll_shorter=`) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The last fiscal year (the default before 2026-12-22; `--rules base_roll=0`) | The model forecasts quarters that are already reported (trap 194) |
| Stop the history at a year with two scopes | It removes the companies that restated: 618 bases roll in place of 808 (47 companies) |
| The old forecast, with its level moved to the last four quarters | It is the third arm of the score (Q4b). The roll has a smaller error at 1 year and at 2 years, by 0.005 |

## Why this choice
The balance sheet and the discount already use the date of the last 10-Q. The three limits are a judgment. They were fixed before the data
(`analysis/priors/base_four_quarters_design_2026-12-22.md`), and no fit and no price set them.

## Effect on the result
Source: `analysis/priors/base_four_quarters_result_2026-12-22.md`.
- Revenue error at 1 year: 0.144 against 0.186 (27,020 bases). Free cash flow: not worse (a weak pass; a few companies set the mean).
- S&P 500 list, 2026-12-15: 330 companies roll. Median change of the P50: 0.0%; P10 -19.7%, P90 +42.4%. MRNA loses its value; CEG, HOOD
  and OKTA get one.
- List premium of 2026-12-15 (`fa dcf implied`): 3.47% -> 3.65%.
- Not changed: `fa dcf pit`, `fa dcf returns`, `fa dcf walkforward` and the strategy `value-rank` (their inputs have fiscal years only), `fa dcf premium-series`
  (default `base_roll=0`), the utility model.

## Who decided and when
The Head of Fundamental Research, 2026-12-22, by the pass rules that the design fixed before the run. The Head of Staff put the ticket first.
Quality and Risk read the design before the code, and the gate of the change is in its pull request.

## When to examine it again
When the process table is estimated again, or when the mapping gets the quarters from the filings.
