# A-140: volatility input of the model price of the option bots

Updated: 2026-11-30. Commit: not yet made.

## Choice
The ATM volatility of each priced option is a volatility index times a scale of the underlying (B2, 2026-11-30): SPY 0.95, QQQ 1.03
(`atm_scale` in `rust/src/trading/pricing.rs`; `VolSnapshot.scale`). The index values stay as they are for the rules of the bots (`Ctx::vol`).
Before 2026-11-30 the scale was 1.00 for both (the index as the ATM volatility). The index series are:
- 30-day: `^VIX` for SPY, `^VXN` for QQQ (`rust/src/trading/data.rs`).
- 1-day: `^VIX1D`. For QQQ the value is VIX1D times VXN / VIX (`data.rs`). No VIX1D value: the
  30-day value is used.
- At one session or less to expiry: the 1-day value. At 30 sessions or more: the 30-day value. In
  between: linear in time (`rust/src/trading/pricing.rs`). Floor of the result: 0.01 (`pricing.rs`).
- An intraday index series with no value at a bar uses the previous daily close (`data.rs`).
The scale is a fit to the Alpaca historical bar closes of 2024-02 to 2026-11 (`fa trade pricecheck`, see Why). It is used for all years of the backtest, back to 2005: that is an extrapolation.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest (`docs/models/option-bot-backtest.md`) | `rust/src/trading/pricing.rs` | `SyntheticPricer::atm_vol` |
| Option bot backtest | `rust/src/trading/data.rs` | `vol_symbol`, `vol_frame`, `load_market` |
| Paper trader (model legs) | `rust/src/trading/paper.rs` | `price_signals` (uses `md.vol`) |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Real option quotes of the past | Not known to exist free (`trading/research/LEADERBOARD.md`: "no free historical option quotes exist"). The Alpaca bar closes of 2024 on are a check, not a quote (see Why) |
| Index with no factor (the first version) | The measurement below: 0.6 to 0.9 vol points too high for SPY, 0.5 too low for QQQ |
| A factor from a variance-swap argument (VIX is above the ATM vol) | Not needed: the factor of the measurement is used, and it is stated as a fit |
| Realized volatility | Not known. No record |

## Why this choice
B2 measurement, 2026-11-30: `fa trade pricecheck --from 2024-02-05 --to 2026-11-27` (SPY 3,889 and QQQ 4,236 compared bar closes of
the sample of 10 contracts a week; the feed of our plan is probably indicative, the close is the last trade of the day, not a quote).
Mean of (model vol - vol of the bar close), in vol points, out-of-the-money side and K/S 0.99 to 1.01 (SPY, skew on):
index x 1.00: +0.84 (puts +0.59, calls +1.30); x 0.95: +0.08 (puts -0.16, calls +0.51); x 0.92: -0.38; x 0.90: -0.69.
By year at x 1.00: +0.87 (2024), +0.79 (2025), +0.89 (2026); at x 0.95: +0.18, -0.03, +0.14. QQQ at x 0.95: -1.56; at x 1.00: -0.66; at x 1.03: -0.12.
So SPY 0.95 and QQQ 1.03. This is a measurement against bar closes, not against the market; the sample is 2024 to 2026 only.
The fit is censored: pricecheck drops bar closes below 0.10 USD and bars with a volume below 10. This removes many cheap far
out-of-the-money bars, so the mean vol-point gap is biased toward the options that trade more. Every backtest output and run-log line
says "model prices; ATM scale fitted on 2024-2026 bar closes, extrapolated before 2024" (Q1 gate). A split of each bot result at
2024-02 and a sensitivity with `--atm-mult` 0.95, 1.00 and 1.05 are open in B9.
Before B2 the reason was convenience: VIX, VXN and VIX1D are the free daily series of implied volatility. No review record or study
gave the choice. Source: author choice, no study. The earlier Python pricer did the same (`pricing.rs`).
The VIX is a variance-swap number that includes the skew. The pricer then adds a skew (A-141), so the
put side counts the skew two times (`s11_vrp_condor.md`, "What IS model-assumed", item 1).
VIX1D is not usable before 2023: the ratio falls back to 1 and the term structure is flat
(`trading/research/s10_vix_regime.md`).

## Effect on the result
B2 changed the leaderboard (`fa trade backtest --end 2026-10-09`, the same data, before and after this step only): s05 from +83.8% to +46.2% for all bars
(OOS +26.7% to +5.3%); s18 from +57.0% to +19.9%. The short-volatility bots lose most: a lower vol means a lower credit.
The old measurement for the bot s11 only (SPY, no costs, start $6,000), scaling the whole pricer surface (`s11_vrp_condor.md`,
sensitivity table): 1.00x gives +153.9% and Sharpe 1.20. 0.93x gives +95.0% and Sharpe 0.84. 0.82x
gives +23.2% and Sharpe 0.25. No such run exists for the other bots. Run date and seed of that table: not known.

## Who decided and when
Not known. The pricer came from the Python code; the Rust port is in commit e692700 (2026-11-19).
The variance-clock change: commit ec78ccf (2026-10-11).

## When to examine it again
When a source of real historical SPY or QQQ option quotes exists. Before a trade that depends on a bot
whose result is sensitive to the level of volatility (s05, s11, s18, s21).
