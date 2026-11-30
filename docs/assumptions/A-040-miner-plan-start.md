# A-040: The mine plan starts at the start of the licensed construction

Updated: 2026-11-30. Commit: the pull request of `T-20261130-miner-model-nexgen`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
Year -4 (the first year of capital) of the Rook I plan starts on 2026-06-08. Each row of the plan is at the middle of
its year from that date (`valuation.construction_start` in `analysis/NXE/miner_plan.toml`).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Miner value model | `rust/src/dcf/miner.rs` (`row_times`) | `valuation.construction_start` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The study timing (year -4 = the decision to invest) | The decision date of the study is not a calendar date |
| A first-production date of the company | The company does not publish one |

## Why this choice
The MD&A of Q3 2026 (prepared 2026-11-09) says that the licence came on 2026-03-05 and that construction started on
2026-06-08. The plan of the study has 4 years of capital before production, so this is a reading of the schedule.

## Effect on the result
Start one year later (2027-06-08): US$7.02 a share against US$7.53; needed price US$89.6/lb against US$84.8/lb
(`fa dcf miner`, 2026-11-30, store 48f0b33).

## Who decided and when
The Head of Fundamental Research, 2026-11-30.

## When to examine it again
When the company gives a first-production date, or a quarter reports a delay of the construction.
