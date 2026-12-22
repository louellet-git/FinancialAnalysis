# A-047: the base of the automatic model is the last four quarters

Updated: 2026-12-22. Status: open. The rule is off by default until the score is read.

## Choice
Default now: `base_roll` off (`--rules base_roll=0`). The limits: 10 days, 1.0% of the revenue, 2 years.

With the rule on:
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
| The last fiscal year (the default now) | The model forecasts quarters that are already reported (trap 194) |
| Stop the history at a year with two scopes | It removes the companies that restated: 618 bases roll in place of 808 (47 companies) |
| The old forecast, with its level moved to the last four quarters | It is the third arm of the score (Q4b) |

## Why this choice
The balance sheet and the discount already use the date of the last 10-Q. The three limits are a judgment. They were fixed before the data
(`analysis/priors/base_four_quarters_design_2026-12-22.md`), and no fit and no price set them.

## Effect on the result
Not known. The score and the before and after come from one run each (design, Tables 2 and 3).

## Who decided and when
Open. The Head of Staff put the ticket first on 2026-12-22. Quality and Risk read the design on the same day.

## When to examine it again
After the score.
