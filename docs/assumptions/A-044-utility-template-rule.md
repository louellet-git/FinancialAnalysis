# A-044: The template `utility`: a rate base tag with a regulatory item, or a large regulatory share

Updated: 2026-11-30. Commit: the pull request of `T-20261120-evaluator-utility`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
`mapcheck::checks::is_regulated_utility` (called by `filer_template` after the tests for bank, insurer, fund and reit). A fiscal
year is `utility` if:
- it has a us-gaap tag that starts with `PublicUtilitiesPropertyPlantAndEquipmentNet`, `PublicUtilitiesPropertyPlantAndEquipmentPlantInService`,
  `PublicUtilitiesAllowanceForFundsUsedDuringConstruction` or `UtilitiesOperatingExpenseMaintenanceAndOperations`, and a tag with
  `Regulatory` in its name with a value other than 0; or
- (regulatory assets + regulatory liabilities) / total assets is 7% (0.07) or more.
The rule reads one fiscal year of the facts; with facts cut at a filing date, only facts filed on or before that date. The
independent producers (CEG, NRG) have the plant tags and no regulatory item: they stay `standard`.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Every command that reads the template | `rust/mapcheck/src/checks.rs` | `UTILITY_TAGS`, `UTILITY_REGULATORY_SHARE` |
| Class members of the utility model | `rust/src/dcf/auto_utility.rs` | `UNIVERSE` (the two lists `sp500.txt` and `next500.txt`) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The tags alone (36 tickers) | It finds CEG and NRG: no regulatory item, so no allowed return and no anchor for the ROE |
| Regulatory assets and liabilities only, with a share of 1.5% | SO and UGI (a filer that reports them with a dimension; the company facts do not carry them) are not found |
| A list of tickers | A copy of a result; it does not follow the data |

## Why this choice
A rate base earns an allowed return only under regulation, and a regulated company reports regulatory assets or liabilities in
one form or another (the net item of SO, the deferred tax of UGI). The 7% share is the rule of the study (B1): no false member in
the two lists. The fiscal-year limit of the study (a year that ends after 2024-06-30) is replaced by the date of the facts: AES has
the tags in the years 2015 and 2016 only, so its latest fiscal year has none. No reason uses the price.

## Effect on the result
Store `/home/user/fa-data-golden`: 34 utilities in the two lists (the 34 of the study); CEG, NRG, AES, VST and TLN are `standard`.
The 34 leave the template `standard`: `fa dcf pit` (standard) and `fa dcf calibrate` do not count them any more.

## Who decided and when
The Head of Fundamental Research, 2026-11-30 (design section 1; the producers decision).

## When to examine it again
When a producer gets a class, or when a filer in the lists changes how it reports regulatory items.
