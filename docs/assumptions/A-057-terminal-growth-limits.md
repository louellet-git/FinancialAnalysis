# A-057: limits of the terminal growth

Updated: 2026-12-23. Commit: 01fea7cb (base).
Model documents: `docs/models/path-engine.md`, `docs/models/driver-and-classic-engines.md`.

## Choice
The engine lowers the drawn terminal growth of a path with these limits, in this order:
1. Not above the growth target of the same path (`terminal.cap_by_process = "growth"`). The target is the drawn company mean.
2. Not above the risk-free rate at the end of the horizon plus `rf_margin` = 0.0.
3. Not above the cost of capital of the end of the horizon less 2% (`TG_WACC_GAP` = 0.02).

**The switch `tg_cap_fade` is off by default: `tg_cap_fade` off (`--rules tg_cap_fade=0`).**
With the switch on, limit 1 uses the long-run level of the growth process: the target plus the end of the drift of the fade,
cut at `lo` and `hi` (model file: `terminal.cap_fade = "end"`). The value 2 uses the drift of the last projected year
(`"last_year"`), for information only.
The code and #161 disagree. The switch `tg_cap_fade` holds the form of #161. It stays off.
Study of 2026-12-23: not decided by data (standard error of `w` 0.28, limit 0.18). The default stays.

The automatic builder writes limits 1 and 2 into each model file. The ANT and NVDA files have them. The IBM path file does not.
The driver engine has only limit 3. The classic engine has a different limit (A-062).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Path engine | `rust/src/dcf/paths.rs` (`eval`) | `cap_by_process`, `cap_fade`, `rf_margin`, `TG_WACC_GAP` |
| Driver engine | `rust/src/dcf/driver.rs:18`, `:407` | `TG_WACC_GAP` |
| Hand checks at the means | `rust/src/dcf/model.rs:263`, `analysis.rs:125` | `TG_WACC_GAP` |
| Automatic model | `rust/src/dcf/auto.rs` | `cap_by_process`, `cap_fade`, `rf_margin = 0.0`, rule `tg_cap_fade` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Limit 1 with the drift of the fade (`tg_cap_fade=1`, form of #161) | Measured below, not adopted: #161 and A-001 (mean L) disagree. The study could not decide |
| Limit 1 with the drift of the last projected year (`tg_cap_fade=2`) | For information only: the fade can be longer than the horizon |
| No limit by the growth target | No source found. Measured below |
| No limit by the risk-free rate | No source found. Measured below |
| A gap that is not 2% | No source found. A code constant: no option changes it |
| Terminal growth from the faded segment growth for each path | Not built: ticket T-DCF-3 (`PLANNING/tickets.md`) |

## Why this choice
Limit 3: the IBM review ticket T-DCF-2 (`analysis/IBM/REVIEW.md`, from F12) says "enforce wacc > tg + 2% jointly".
Limit 1: the code and `HIDDEN-ASSUMPTIONS.md` #161 give the aim: growth after the horizon does not pass the long-run growth of the revenue. Limit 2: no source found.
Limit 1 compares the target without the drift. A company with a mean above L fades to L, so its long-run level is below
its target. #161 speaks of the long-run growth. A-001 gives the terminal growth the mean L, and the form of #161 lowers that mean
for a fast company to about L less 0.4 standard deviations. These are two written aims that disagree. So the form is a choice.
The data did not decide it (section 11 of `analysis/priors/terminal_growth_limit_design_2026-12-23.md`).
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
Limit 1 lowers the P50 by US$44 (IBM) and US$35 (JNJ). This is two tickers only. No list run of this measure exists.
Driver engine, IBM: limit 3 cuts 0.09% of the paths (`analysis/IBM/DRIVER-REVIEW.md`).

**The switch `tg_cap_fade`** (information for the study; tables in section 10 of the design page). S&P 500, as of 2026-12-15: 284 of 420 values change, 280 go down and 4 go up.
Median P50 on / off: 0.948. The rank correlation of value / price is 0.995, and 4 of 83 names of the top fifth change. IBM does not change. GOOG: P50 89.61 off, 79.99 on.

## Who decided and when
The switch off by default: Quality and Risk, 2026-12-23 (section 9 of the design).
Limit 3: the IBM review (2026-07). Limits 1 and 2: not known. The path engine is from 2026-11-19 (`HIDDEN-ASSUMPTIONS.md` #155 to #161).

## When to examine it again
Limit 1: when more years can give an error of 0.18 or less (a new design; the date is not known). Also at each study of the terminal growth (A-001) and with T-DCF-3.
