# A-057: limits of the terminal growth

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model documents: `docs/models/path-engine.md`, `docs/models/driver-and-classic-engines.md`.

## Choice
The engine lowers the drawn terminal growth of a path with these limits, in this order:
1. Not above the growth target of the same path (`terminal.cap_by_process = "growth"`). The target is the drawn company mean.
2. Not above the risk-free rate at the end of the horizon plus `rf_margin` = 0.0.
3. Not above the cost of capital of the end of the horizon less 2% (`TG_WACC_GAP` = 0.02).

The automatic builder writes limits 1 and 2 into each model file. The ANT and NVDA files have them. The IBM path file does not.
The driver engine has only limit 3. The classic engine has a different limit (A-062).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Path engine | `rust/src/dcf/paths.rs:969-983` | `cap_by_process`, `rf_margin`, `TG_WACC_GAP` |
| Driver engine | `rust/src/dcf/driver.rs:18`, `:407` | `TG_WACC_GAP` |
| Hand checks at the means | `rust/src/dcf/model.rs:263`, `analysis.rs:125` | `TG_WACC_GAP` |
| Automatic model | `rust/src/dcf/auto.rs:1850` | `cap_by_process`, `rf_margin = 0.0` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| No limit by the growth target | No source found. Measured below |
| No limit by the risk-free rate | No source found. Measured below |
| A gap that is not 2% | No source found. A code constant: no option changes it |
| Terminal growth from the faded segment growth for each path | Not built: ticket T-DCF-3 (`PLANNING/tickets.md`) |

## Why this choice
Limit 3: the IBM review ticket T-DCF-2 (`analysis/IBM/REVIEW.md`, from F12) says "enforce wacc > tg + 2% jointly".
Limit 1: the code and `HIDDEN-ASSUMPTIONS.md` #161 give the aim: growth after the horizon does not pass the long-run growth of the revenue. No study.
Limit 2: no source found.
Limit 1 works in one direction. It lowers the terminal growth and never raises it. So the mean terminal growth of A-001 is not the mean that the paths use.

## Effect on the result
Automatic model file, as of 2026-11-20, store 385e6c48e, 10,000 paths, seed 7, value for each share in US$.
Commands: `fa dcf auto T --cache <store> --as-of 2026-11-20 --write t.toml`, remove the line, `fa dcf drivers T --model t.toml --no-attribution`.
| Run | P10 / P50 / P90 | Value at the means | Paths cut: target / rate / gap |
|---|---|---|---|
| IBM, as built | 13.40 / 131.11 / 406.75 | 160.65 | 57.5% / 7.5% / 0.58% |
| IBM, without limit 1 | 34.26 / 175.54 / 438.96 | 189.95 | 0% / 18.1% / 1.35% |
| IBM, without limit 2 | 13.40 / 131.73 / 417.16 | 160.65 | 57.5% / 0% / 2.93% |
| JNJ, as built | 61.20 / 183.47 / 441.49 | not read | 47.3% / 9.3% / 7.28% |
| JNJ, without limit 1 | 93.90 / 218.87 / 459.65 | not read | 0% / 18.1% / 13.79% |

Program: a build of the outside-owner branch (PR 656), before PR 654. So `--as-of` did not remove facts that the SEC got after that date. The differences between the rows stay valid; the levels can change.
Limit 1 lowers the P50 by US$44 (IBM) and US$35 (JNJ). This is two tickers only. No list run exists.
Driver engine, IBM: limit 3 cuts 0.09% of the paths (`analysis/IBM/DRIVER-REVIEW.md`).

## Who decided and when
Limit 3: the IBM review (2026-07). Limits 1 and 2: not known. The path engine is from 2026-11-19 (`HIDDEN-ASSUMPTIONS.md` #155 to #161).

## When to examine it again
Now, for limit 1: it is large and has no study (ticket `T-20261223-terminal-growth-limit`). Also at each study of the terminal growth (A-001) and with T-DCF-3.
