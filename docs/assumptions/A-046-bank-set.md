# A-046: The set of the bank model

Updated: 2026-12-22. Commit: the pull request of `T-20261119-evaluator-bank`.
Status: open. The design was read by Quality and Risk on 2026-12-22; the tests B3 and B4 are not run.

## Choice
`bank_model` on (`--rules bank_model=1`): the banks of the set have a value. The stored premium series (`fa dcf premium-series`) has
`bank_model=0` as its default, so its list does not change until a new version of the series.

A company is in the set when all three are true on the date of the model:
- the template is `bank` (`mapcheck::checks::filer_template`);
- the SIC code is 6021 or 6022 (commercial banks);
- net interest income / total assets of the last fiscal year is known and is not above 5% (0.05).

The class numbers come from the members of the two universe lists (`sp500.txt`, `next500.txt`). A ticker outside the lists that
passes the three rules gets a value too. Each other company of the template `bank` gets no value
and a reason.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Bank model | `rust/src/dcf/auto_bank.rs` | `SIC_CODES`, `NII_ASSETS_MAX`, `set_rule`; `Rules::bank_model` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| All companies of the template `bank` | The ROE of the brokers has no persistence (study A4: phi -0.04); the lenders are 5 companies |
| A list of tickers | A copy of a result; it does not follow the data |

## Why this choice
The SIC rule removes the brokers (6211), the lenders (6141, 6199) and two false members (CNH 3531, FAF 6361). The share rule
removes COF (above 5% in each year from 2016) and ALLY (no net interest income under the tags of the registry). No reason uses
the price.

## Effect on the result
Store `/home/user/fa-data`, date 2026-12-22: 38 companies of the two lists, the 35 deposit banks and 3 custody banks of the study
(test `b2_the_set_of_the_store`). `fa dcf pit --template bank --counts-only`: 35 members at the cut 2017 (BNY has the template
`standard` on its last year up to 2017; PNFP and CBC have no year up to the cut) and 36 at the cut 2020.

## Who decided and when
The Head of Fundamental Research, 2026-12-22 (design section 1).

## When to examine it again
When the card lenders get a model, or when a filer in the set changes how it reports.

Limits: the SIC code is the code of today, not of a past date. The class is the names of today (survivor bias).
