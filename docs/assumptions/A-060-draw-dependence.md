# A-060: dependence between the draws of the automatic model

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model document: `docs/models/auto-path-model.md`.

## Choice
The automatic model writes two correlations only: the year-1 value with the company mean, for growth and for margin.
Each comes from the AR(1) form and is cut to -0.99 to 0.99.
All other draws are independent: growth, margin, equity risk premium and terminal growth.
The yearly shocks of growth, margin and rate are independent (no `[[shock_corr]]`).
Beta is fixed for a path. The terminal growth limits (A-057) add a link between terminal growth, growth and rate.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/auto.rs:1856-1857` | `[[corr]]` of the model file |
| Path engine | `rust/src/dcf/paths.rs` (`corr_matrix`) | no entry: 0 |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Correlations of a hand file (ANT: target growth with target margin 0.4; NVDA: shocks of growth and margin 0.6) | No source found. These values are judgments for one company |
| A measured correlation from the panel | Not built |

## Why this choice
No source found. No file gives a reason for the independence.
Evidence against it: IBM review F6 says that independent draws understate the left tail (deferred, T-DCF-1).
`analysis/ANT/driver_model_paths.toml` has a shock correlation of growth and margin of 0.02.

## Effect on the result
IBM automatic model file (as of 2026-11-20, store 385e6c48e, 10,000 paths, seed 7). The added values are a test, not a proposal:
target growth with target margin 0.4, and shocks of growth with margin 0.6.
| Run | P10 / P50 / P90 (US$) | Mean |
|---|---|---|
| As built | 13.40 / 131.11 / 406.75 | 178.07 |
| With the two correlations | 6.94 / 135.11 / 464.38 | 197.46 |

Program: a build of the outside-owner branch (PR 656), before PR 654. So `--as-of` did not remove facts that the SEC got after that date. The differences between the rows stay valid; the levels can change.
The effect on a list and on the coverage of the point-in-time test: not known.

## Who decided and when
Not known.

## When to examine it again
When the correlation of growth and margin is measured on the panel. When the tails of the point-in-time test are studied.
