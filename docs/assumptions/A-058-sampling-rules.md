# A-058: sampling rules of the value engines (paths, seed, bounds)

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model documents: `docs/models/path-engine.md`, `docs/models/driver-and-classic-engines.md`.

## Choice
- Paths: 10,000 by default. The screen uses 4,000 for each ticker.
- Seed: 7 by default. `fa dcf classic` without `--seed` takes the seed from the clock.
- A drawn number is `mean + std x z`. The engine applies the correlation first and cuts at `lo` and `hi` after it.
- A correlation matrix that is not positive definite is refused. The engine does not repair it.
- A cost of capital at or below 0 on one path stops the run.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Path engine | `paths_cli.rs:82-83`; `paths.rs:335`, `:737`, `:769-772`, `:876` | `--seed`, `--sims`, `lo`, `hi` |
| Driver engine | `cli.rs:232-233`; `driver.rs` (`correlation_matrix`, `draws_from_z`) | `--seed`, `--sims` |
| Screen | `auto_cli.rs:689-690` | `--sims` 4,000, `--seed` 7 |
| Classic engine and presets | `classic.rs:134`, `:243`; `scenarios.rs:33` | `n_simulations`, `SCENARIO_SEED` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A true truncated normal (resample, or the inverse distribution) | The text of the old Python engine: it needs scipy or rejection loops; the bias is second order for mild cuts |
| Repair of the matrix | The code says: change the entries |
| More or fewer paths | Not known |

## Why this choice
Cut after correlation: the module text of the deleted `financial_analysis/driver_dcf.py`
(`git show 4e6d0ba:financial_analysis/driver_dcf.py`). It says: check that no bound is within about 2 standard deviations of its mean.
One bound does not pass that check: IBM `g_infrastructure` `hi` = +3% is at 1.6 standard deviations (`HIDDEN-ASSUMPTIONS.md` #14).
10,000 paths: no source found. It is the default in the first plan (`docs/superpowers/plans/2026-06-03-financial-analysis-pipeline.md`).
Seed 7: a convention, so that a run gives the same numbers (`HIDDEN-ASSUMPTIONS.md` #31). No source for the number.
4,000 paths of the screen: no source found.

## Effect on the result
IBM automatic model file (as of 2026-11-20, store 385e6c48e, `fa dcf drivers IBM --model ibm.toml`):
seed 7 gives P10 13.40, P50 131.11, P90 406.75. Seed 8 gives 12.82, 130.51, 407.20. The P50 moves by 0.5%.
Program: a build of the outside-owner branch (PR 656), before PR 654. So `--as-of` did not remove facts that the SEC got after that date. The differences between the rows stay valid; the levels can change.
The effect of the number of paths and of a true truncated normal: not known.
IBM driver review: the cut of `ma_ratio` at 0 puts about 1.4% of the mass on the bound (`DRIVER-REVIEW.md`).

## Who decided and when
Not known. The IBM reviews used 10,000 paths and seed 7 (`DRIVER-REVIEW.md`, round 2).

## When to examine it again
When a bound binds often. When a published number depends on a tail (P10 of a small value).
