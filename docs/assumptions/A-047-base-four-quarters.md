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

The 10 days are a convention: a year of 52 or 53 weeks moves the end of a quarter by 7 days, so 5 days is too small (18 companies of the S&P 500
list then do not roll) and 20 days changes no company. The 1% and the 2 years are conventions too.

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
- Most of the gain is the new level of the revenue. The rolled history adds 0.005 (test Q4b).
- S&P 500 list, 2026-12-15: 330 companies roll. Median change of the P50: 0.0%; P10 -19.7%, P90 +42.4%. MRNA loses its value; CEG, HOOD
  and OKTA get one.
- List premium of 2026-12-15 (`fa dcf implied`): 3.47% -> 3.65%.
- The premium series (decision of the Head of Staff, 2026-12-22): every stored row of `fa dcf premium-series` to this date is on the old base
  (the last fiscal year) and carries the label "old base (fiscal year)". A row on the new base exists only in the new version of the series
  (ticket `T-20261222-premium-series-new-base`, all weeks in one run). The two are never joined, and no page compares them.
- Not changed: `fa dcf pit`, `fa dcf returns`, `fa dcf walkforward` and the strategy `value-rank` (their inputs have fiscal years only), `fa dcf premium-series`
  (default `base_roll=0`), the utility model.

## Rules of use (conditions of Quality and Risk, 2026-12-22)
1. A page made with the old base keeps its engine and its numbers. A page made again after the merge needs a new gate, and it names the base.
2. The paper sleeve `dcf-sleeve-paper-v1` keeps the last fiscal year (`base_roll=0`), also at the March rebalance. Its pinned engine has no
   `base_roll`, and `fa dcf sleeve` sets it off. Only a new version of the hypothesis that names `base_roll=1`, registered and gated before
   the build, can change this.
3. `fa dcf price` and `fa dcf attribute` print the base.

## Who decided and when
The Head of Fundamental Research, 2026-12-22, by the pass rules that the design fixed before the run. The Head of Staff put the ticket first.
Quality and Risk read the design before the code, and gave the gate of the change a pass with conditions on 805f78c4 (it made the score again, byte-equal).

## When to examine it again
When the process table is estimated again, or when the mapping gets the quarters from the filings.
