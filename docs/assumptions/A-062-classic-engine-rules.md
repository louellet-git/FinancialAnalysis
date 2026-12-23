# A-062: history rules, defaults and guards of the classic engine

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model document: `docs/models/driver-and-classic-engines.md`.

## Choice
- Free cash flow of a year = operating cash flow - capex. SBC, interest and acquisitions are not adjusted.
- With no margin input, the margin is the mean of the last 5 fiscal years. Its standard deviation is at least 0.01.
- At least 4 fiscal years with a positive free cash flow. Else the engine gives an error.
- Draws are independent normals. Growth and margin are constant for 10 years. Discount at the year end.
- Cuts: cost of capital at least 1%; margin 0% to 100%; `wacc - terminal growth` at least 0.1% in the denominator.
- Defaults with no input: growth 15% (std 5%), cost of capital 10% (std 1%), terminal growth 3% (std 0.5%).
- Net debt of a ticker with no override = total debt - cash and equivalents. Short-term investments are not cash here.
- The value of `fa dcf classic` for each share is the enterprise value / shares. Net debt goes out only with `--net-debt`.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Classic engine | `classic.rs:9-10`, `:68-75`, `:137-141`, `:178`, `:246-250`, `:261-271` | `MIN_POSITIVE_FCF_PERIODS`, `MARGIN_LOOKBACK` |
| Scenarios | `scenarios.rs:141-173` | `capital_structure_for` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| FCFF with interest added back, SBC as a cost (IBM review F1 and F5) | Applied to the IBM presets by hand. Not in the derived margin |
| The bridge of the automatic model (investments are cash, A-020) | Not known |
| The limit of A-057 (2% gap) | `HIDDEN-ASSUMPTIONS.md` #15 states the difference. No reason found |

## Why this choice
The engine is the Rust form of the old Python `dcf.py`. No source found for 4, 5, 1%, 0.1% or the defaults.
The IBM review found that this free cash flow is wrong for a WACC discount with net debt subtracted: F1 (debt counted two times).
It also found that SBC that is not charged, with a fixed share count, gives a double benefit: F5.
Those findings are closed for IBM. No decision applies them to the derived margin of a different ticker.

## Effect on the result
Not known for a ticker with a derived margin. For IBM, F1 moved the P50 by +US$34 then -US$8, and F5 by -US$17.
F12: the 0.1% floor lets near-equal rates control the tails (deferred).

## Who decided and when
Not known. The values are in the first plan (`docs/superpowers/plans/2026-06-03-financial-analysis-pipeline.md`).

## When to examine it again
Before `fa dcf classic` or `fa dcf scenarios` is used for a decision on a ticker that is not IBM. A person or a review decides:
apply F1 and F5 to the derived margin, or keep the classic engine as a reference only.
