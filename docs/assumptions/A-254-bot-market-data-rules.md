# A-254: bar and volatility data rules of the option bot backtest

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
- A bot with two symbols uses only the bar times that both have.
- Intraday volatility: a missing bar takes the last value for up to 12 bars, then the previous daily close.
- After that, each volatility column is filled forward, and the first gaps are filled BACKWARD (from a later bar).
- QQQ 1-day value: `^VIX1D` times VXN / VIX (ratio 1 if VIX is not above 0).
- `--end D` keeps a bar with a time up to 00:00 of D + 1. A daily run thus keeps the bar of the next day.
- Strike for a delta: bisection from 0.5 to 1.5 times spot, 22 steps, then the best of 3 strikes (s11: 0.7 to 1.3, 14).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest, paper trader | `rust/src/trading/data.rs` | `FFILL_LIMIT`, `vol_frame`, `load_market` |
| Strike choice | `rust/src/trading/engine.rs` | `strike_for_delta`, `bisect_strike` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Drop a bar with no volatility | Not in the code |
| No backward fill | Not in the code. A backward fill uses a later value |

## Why this choice
The code comments name the Python code (pandas) as the source of the fill rules. No reason is recorded for
12 bars. The `--end` rule has no comment: it looks like a defect.

## Effect on the result
Not measured. `--end 2026-10-08` gives bars up to 2026-10-09 (s08, 2026-12-23). The backward fill changes only
bars before the first value of a series.

## Who decided and when
Not known. Python code, then the Rust port.

## When to examine it again
When the `--end` rule is corrected, or when a new data source gives the bars.
