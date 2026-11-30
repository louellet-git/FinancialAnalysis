# A-141: fixed skew of the model price of the option bots

Updated: 2026-11-30. Commit: not yet made.

## Choice
The volatility of a strike is the ATM volatility times a multiplier (`rust/src/trading/pricing.rs`):
- `z = ln(K / S) / (ATM * sqrt(T))`, limited to -6 to +6. T is the variance-clock time (A-146).
- multiplier = 1 + (-0.12) * z + 0.03 * z^2, then limited to 0.6 to 2.5.
- Constants: `SKEW_SLOPE` = -0.12, `SKEW_CURVE` = 0.03, `MULT_FLOOR` = 0.6, `MULT_CAP` = 2.5 (`pricing.rs`).
The same shape applies on each day and for each expiry. Puts (z below 0) cost more than calls.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest (`docs/models/option-bot-backtest.md`) | `rust/src/trading/pricing.rs` | `SKEW_SLOPE`, `SKEW_CURVE`, `MULT_FLOOR`, `MULT_CAP` |
| Strike choice by delta | `rust/src/trading/engine.rs` | `strike_for_delta` (delta uses this volatility) |
| Paper trader (model legs) | `rust/src/trading/paper.rs` | `price_signals` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Flat volatility (no skew) | Not known. No record |
| Skew fitted to a real chain (the repo has a smile fit, `docs/models/heston-bates.md`) | Not known. No historical chains of SPY or QQQ in the cache |
| Skew that depends on the day or on the expiry | Not known |

## Why this choice
B2 decision, 2026-11-30: the skew STAYS and the ATM volatility is scaled (A-140). Finding B2 said that the put side counts the skew two times
(the VIX has it, and the pricer adds -0.12). The measurement against the Alpaca bar closes of 2024-02 to 2026-11 (SPY, `fa trade pricecheck`,
mean of model vol minus bar vol in vol points, ATM scale 0.95 in every row except the first) does not show a double count:
skew knob 1.0: all +0.08, puts -0.16 (K/S 0.85-0.90: -1.65; 0.90-0.95: -0.15; 0.95-0.98: -0.31); skew 0.5: puts -2.59 (0.90-0.95: -4.80);
skew 0 (no skew): puts -5.08 (0.85-0.90: -22.6; 0.90-0.95: -9.5; 0.95-0.98: -4.7). Without the skew the puts are far too cheap.
The VIX is a variance-swap number: it is above the ATM vol and below the vol of the wings, and the pricer's skew puts the wings back.
The calls: K/S 1.02-1.05 are +1.66 vol points too high (the call side of the skew is too steep for SPY), and the model has no separate call slope. Not changed.
Older reason: author choice, no study. No file gives the source of -0.12 or 0.03. The test `skew_and_spread_rules` in
`pricing.rs` only checks that puts are richer than calls. The notes of the bots call the skew "synthetic"
and "fixed" (`s10_vix_regime.md`, `s11_vrp_condor.md`): a real skew for a 28-session 32-delta strike "can be
much steeper" (`s11_vrp_condor.md`). The skew adds to the skew that VIX already has (A-140).

## Effect on the result
The fit above (`--skew-mult 0`, `0.5`, `1` of `fa trade pricecheck`). For a bot result: `fa trade backtest --skew-mult X` (A-154 has the grid). The credit-spread and condor bots (s05, s10, s11, s18, s21)
sell the wing, so their price depends on it.

## Who decided and when
Not known. The values came from the Python pricer (`pricing.rs`).
Rust port: commit e692700 (2026-11-19).

## When to examine it again
When a real SPY or QQQ chain history exists. Before a trade of a bot that sells or buys a wing.
Check `fa options check` and the Heston fit on a stored SPY chain for a real slope at the same delta.
