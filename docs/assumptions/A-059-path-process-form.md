# A-059: form of the yearly processes of the path engine

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model document: `docs/models/path-engine.md`.

## Choice
- Annual steps (`dt` = 1).
- A drawn parameter is constant for the path. Each process adds a yearly shock.
- A process value is a slow part plus an AR(1) shock plus a drift, then a cut. The cut does not go back into the process.
- The slow part goes to the target with a half-life (`ou`), or on a straight line (`ramp`).
- The shocks are normal. Year 1 has no shock.
- With no `persistence` in the file, the shock has the persistence of the slow part (`ou`), or 0 (`ramp`).
- The terminal value uses the cash flow of year N of the path, with its shock, times (1 + terminal growth).
  The growth changes in one step after year N.
- Defaults of a model file with no entry: rate mode `long`, tax rate 21%, loss limit 100%, no failure, failure draw `sampled`.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Path engine | `paths.rs:649`, `:787-793`, `:853-857`, `:985-995` | `dt`, `persistence`, `fcff_next` |
| Model file defaults | `process.rs:183`, `:216-217`, `:312-313` | `TaxSpec`, `default_rf_mode`, `default_failure_mode` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| One draw for each path, no yearly shock (the driver engine) | T-DCF-1 (IBM review F6): the ranges are too narrow |
| `persistence` = 0 | No source found. Measured below |
| Terminal value on the expected flow of year N, without the shock | No source found |
| Shocks with fat tails, or a cycle state | Not built |

## Why this choice
Two parts (slow and fast): `HIDDEN-ASSUMPTIONS.md` #156 and #157. The calibration of 996 companies
(`analysis/priors/process_priors_2026-11-19.toml`) gives the persistence and the size of the growth shock.
The terminal step: #161 states it as a fact. No reason found.
Normal shocks, annual steps, and the shock in the terminal base: no source found.

## Effect on the result
IBM automatic model file (as of 2026-11-20, store 385e6c48e, 10,000 paths, seed 7).
Command: add `persistence = 0.0` to the growth and margin processes, then `fa dcf drivers IBM --model FILE`.
| Run | P10 / P50 / P90 (US$) |
|---|---|
| As built (persistence of the slow part) | 13.40 / 131.11 / 406.75 |
| `persistence` = 0 | 19.94 / 133.08 / 379.89 |

The effect of the terminal base and of the normal shocks: not known.

## Who decided and when
Not known. The path engine is ticket `T-20261119-stochastic-dcf-drivers` (2026-11-19).

## When to examine it again
When the point-in-time test fails on a tail (`auto-path-model.md`, Limits). Before a path file is used as a reviewed model.
