# A-055: The template `lender`: claims of 25% of the assets and interest of 15% of revenue

Updated: 2026-12-23. Commit: the pull request of `T-20261223-mortgage-reit-class`.
Status: proposed 2026-12-23; the model-change gate decides.

## Choice
`mapcheck::checks::is_lender`. A company that no earlier template rule finds is `lender`, and gets no value, when for its last
fiscal year:
- it has no current-assets total;
- loans + debt or mortgage securities + servicing rights (the largest tag of each group) are 25% (0.25) or more of total assets;
- the interest expense (else the interest paid) is 15% (0.15) or more of revenue. A year with no revenue above 0 passes with an
  interest expense above 0.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Every command that reads the template | `rust/mapcheck/src/checks.rs` | `LENDER_CLAIMS_SHARE`, `LENDER_INTEREST_SHARE`, `LENDER_CLAIMS_TAGS` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Claims alone | It finds title insurers, asset managers and timeshare sellers (17 names at 25%) |
| Interest alone (15%) | 47 `standard` names, also brokers and lessors |
| Interest income / revenue | RITM tags no interest income that the variables read |
| A list of names, or the SIC code | A list does not follow the data; many names have no SIC code in the store |

## Why this choice
A lender holds claims that earn interest, and debt is its raw material. The limits are conventions: 15% is above the 95th
percentile (11%) of interest / revenue of the `standard` names. No reason uses a price or a value error. The limits were set
with the fixed cases known. Design: `analysis/priors/lender_refusal_design_2026-12-23.md`.

## Effect on the result
Store `385e6c48e`, 2,003 names (`sp500`, `next500`, `next1000`), latest year: 8 names leave `standard` (AGM ARR EFC FMCC HASI
PFSI RITM STWD), all in `next1000`. The set is the same for claims limits of 20% to 30% and interest limits of 15% to 35%.
For past dates the rule misses some years (STWD 2013 to 2021, RITM 2021).

## Who decided and when
Proposed by the agent of the ticket, 2026-12-23. Owner decision: not known.

## When to examine it again
When a company that is not a lender gets the template, or when the company facts carry the loans of a filer that is not found.
