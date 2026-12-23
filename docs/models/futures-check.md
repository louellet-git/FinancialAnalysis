# Model: Futures cross-check

Updated: 2026-12-23 (the ZQ check is removed). Commit: not yet made.

## Purpose
The check compares a futures price with a second source, and says if the two agree inside a tolerance.
One check exists: VIX futures (two Cboe files). The check of the 30-day fed funds future (ZQ against the NY Fed EFFR)
stopped on 2026-12-23: its price came from Yahoo, and no program asks Yahoo (`docs/DATA-SOURCES.md`).
A pass does not prove a price of another contract. CME prices (ES, NQ, Treasury, SOFR) have no second source (`docs/HIDDEN-ASSUMPTIONS.md` #76).

## Inputs
| Input | Source | Note |
|---|---|---|
| VX settle, one date | Cboe daily settlement file | Monthly contracts only (`VX/` symbol). |
| VX settle, history | Cboe history file of each monthly contract | Row of the same date. |

## Method (short)
1. `run` builds the dates: `--date D`, else the last 5 weekdays before today (`check.rs`).
2. VX: for each monthly contract of the daily file, read its history file and the row of the date. A file that is missing with HTTP 404 is left out. A real missing file gives HTTP 403, and the check stops with an error (defect O9, A-130). Mismatch when `|diff| > 0.005` points (`compare_vx`, `check.rs`).
3. `check_vx` goes through the dates and stops at the first date that has at least one compared contract (`check.rs`).
4. The command exits with 1 on a mismatch.

## Outputs
For each check: the text of the check, the source name, the number compared, and the list of mismatches (label, ours, theirs).

## Assumptions
Each choice has one record in `docs/assumptions/`.

| Record | Name | Value | One line |
|---|---|---|---|
| A-128 | VX tolerance | 0.005 index points | Cboe settle against Cboe history. |
| A-129 | ZQ tolerance and month average | retired 2026-12-23 | The ZQ check is removed. |
| A-130 | Scope of the check | Monthly VX; one date | Few points are compared. |

## Limits
- A pass shows that two files agree. It does not show that a price is right. Both VX files are from Cboe: one fault can be in both.
- A missing VX history file stops the check (HTTP 403 is not skipped). See A-130 and `T-20261120-arb-4-futures-basis`.
- Backtest: none applies, because the command is a check of two files at one date. It is not a forecast.
- No check for the weekly VX contracts and for the quarterly rate futures.
- `fa futures check` can download a missing file. Run it with the data store in `data/raw` to avoid a request.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/futures/check.rs` (`compare_vx`, `check_vx`) |
| Command | `fa futures check [--date D]` |
| Tests | `rust/src/futures/check.rs`, module `tests` (`cargo test --manifest-path rust/Cargo.toml --lib futures::check`) |

## Review status
Not reviewed. The trap `docs/HIDDEN-ASSUMPTIONS.md` #76 states the limit of the check.
