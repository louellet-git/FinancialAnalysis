# A-061: limits and short-history constants of the automatic model builder

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model document: `docs/models/auto-path-model.md`.

## Choice
Constants of the builder that have no `--rules` key, or that A-020 does not list:
| Constant | Value |
|---|---|
| Growth values in the company history (`HIST_GROWTH`) | 4 years |
| Company mean of the growth, limits | -50% to +150% |
| Growth and margin of a path, limits | growth -80% to +300%; margin -100% to +100% |
| Persistence `phi` in the fit | -0.9 to 0.99 |
| Persistence `phi` for the half-life | 0.02 to 0.95 |
| Half-life of the fade to the long-run level | 1 to 10 years |
| Ramp of the fade | 2 to 60 years |
| Shock to growth level ratio, with no fade cells | 0.45 |
| Lower bound of the drawn equity risk premium | 2% |

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/auto.rs:39`, `:1007`, `:1031`, `:1050`, `:1058`, `:1448`, `:1480`, `:1487`, `:1493`, `:1825` | the constants above |
| Path limits | `rust/src/dcf/calibrate.rs:26-28` | `GROWTH_LIMITS`, `MARGIN_LIMIT` (also the sample limits, A-013) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| 5 years of growth, as the margin history has (A-020) | Not known |
| Other limits | Not known. No option changes them |

## Why this choice
`GROWTH_LIMITS` and `MARGIN_LIMIT` are the sample limits of the process table (A-013).
The premium bound of 2% is the bound of the IBM driver `erp` (`analysis/IBM/driver_model.toml`); A-022 states it.
The other values: no source found. They are guards, so a person can think that they change a value in rare cases only.
No count of the tickers where a limit binds exists.
The margin of a path can be negative to -100%. The growth limit of +300% also applies to the cut of the yearly values.

## Effect on the result
Not known. No option changes these constants, and no run measured them.

## Who decided and when
Not known.

## When to examine it again
When a count shows how often each limit binds. When a ticker has a value that depends on a limit (for example very fast growth).
