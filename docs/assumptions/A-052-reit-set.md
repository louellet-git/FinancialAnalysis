# A-052: The set of the REIT model

Updated: 2026-12-23. Commit: the pull request of `T-20261119-evaluator-reit`.

## Choice
A company is in the set when all are true on the date, from the facts filed by that date:
- the template of the last fiscal year is `reit`;
- the mapping status is not FAIL, and the values are in US dollars;
- the income tax of 3 years is not above 10% of (net income + depreciation + tax) of 3 years.

The candidates are the tickers of all lists in `rust/mapcheck/universe`. A ticker outside the lists that
passes the rules gets a value from `fa dcf auto` too.

## Where used
| Model | File | Parameter name |
|---|---|---|
| REIT model | `rust/src/dcf/auto_reit.rs` | `TAX_LIMIT`, `TAX_YEARS`, `set_rule` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| SIC code 6798 | Many tickers have no SIC code in the store |
| Template only | It keeps companies that pay corporate tax (HHH, JOE, CXW) |
| A list of tickers | It does not follow the data, and it cannot work at a past date |

## Why this choice
A REIT pays little corporate tax. No reason uses the price.

## Effect on the result
The class numbers of the model come from the members. The set has 88 members on 2026-12-23. The study of the
design saw 93. The written rule also takes out CCI, SLG, DHC, GNL and NHP: their tax base over 3 years is
small or negative. These names get "no value". This is not a fail of the model. The rule stays (design
section 9).

## Who decided and when
The Head of Fundamental Research, 2026-12-23 (design section 2). The 10% limit came after a view of the data.

## When to examine it again
When a member stops its REIT election, or when mortgage REITs get a class.

Limits: the lists hold the names of today (survivor bias).
