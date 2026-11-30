# A-041: The cost update is three factors on the rows of the study

Updated: 2026-11-30. Commit: the pull request of `T-20261130-miner-model-nexgen`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
The update of 2024-08-01 has no yearly table. Its totals scale the rows of the 2021 study: capital and depreciation x
1.6923 (C$2.2 billion / C$1.3 billion), operating cost and working capital x 1.8285 (C$13.86/lb / C$7.58/lb),
sustaining capital and closure x 1.8129 (C$785 million / 433, the sum of the rows). Production does not change ("the
mine life and production profile ... is consistent with the FS", release).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Miner value model | `rust/src/dcf/miner.rs` (`Factors`, `cash_flows`) | `update.capital_factor`, `update.opex_factor`, `update.sustaining_factor` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The study costs | The update is the newest cost estimate of the company (MD&A Q3 2026) |
| The company's own values of the update only | They have one rate (8%) and the company's date; the model needs rows for its rate, its date and the paths. They are the second reading of the page |

## Why this choice
The release gives totals only. A factor for each class keeps the timing of the study.

## Effect on the result
The check T1b (written before the run: within 5% of the company's own value at each price from US$50) FAILED: the
scaled rows give +23.8% (US$50) to +7.6% (US$150). So the value of the model is high. Study costs instead: US$8.60 a
share against US$7.53; needed price US$74.3/lb against US$84.8/lb. The company's own values give a needed price of
US$93.9/lb (2026-11-30, store 48f0b33).

## Who decided and when
The Head of Fundamental Research, 2026-11-30.

## When to examine it again
When the company files a new technical report with a yearly table.
