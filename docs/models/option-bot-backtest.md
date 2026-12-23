# Model: option bot backtest and the model price of the option legs

Updated: 2026-11-30. Commit: not yet made.

## Purpose
WARNING: every option price in this backtest is a model price (Black-Scholes-Merton on a volatility index times a fitted scale, with an
invented skew and spread). No real option quote is used. `fa trade pricecheck` measures the gap between the model price and the Alpaca historical bar close (see "Model against the Alpaca bar close"). A result is a test of a rule on a model, not a
record of fills. The repo sends no order to a broker.

`fa trade backtest` runs rule-based bots (SPY and QQQ option structures) on cached bars. Each bot is one
isolated paper account. The command gives one leaderboard row for each bot. It is for research, to find
a rule that deserves a forward test (`docs/models/paper-trader.md`).

## Inputs
| Input | Source | Note |
|---|---|---|
| Bars (5-minute, hourly, daily) of SPY and QQQ | data cache, `Store` in `rust/src/trading/data.rs` | stored Yahoo bars (made by `fa trade fetch` before 2026-12-23; frozen) |
| 30-day volatility | `^VIX` (SPY), `^VXN` (QQQ), `data.rs` | In percent in the file, divided by 100 |
| 1-day volatility | `^VIX1D`; for QQQ scaled by VXN/VIX (`data.rs`) | No value: the 30-day value is used |
| Short rate | `^IRX`, close of the day before (`data.rs`) | No file: 0.04 (`DEFAULT_RATE`) |
| Dividend yield | constants: SPY 1.04%, QQQ 0.47% (`dividend_yield`, A-159) | Trailing 12 months at 2026-11-18, used for all years |
| Account rules | `RiskConfig::default()` (`engine.rs`) and the command options | See the table of records |

## Method (short)
1. The price of a leg is Black-Scholes-Merton with a continuous dividend yield (`pricing.rs`, European, settled at intrinsic value at expiry).
2. The ATM volatility is the 1-day value at one session or less and the 30-day value at 30 sessions or
   more, times the scale of the symbol (SPY 0.95, QQQ 1.03). In between it is linear in time (`pricing.rs`).
3. The skew multiplies the ATM volatility by a quadratic in the standard log-moneyness (`pricing.rs`).
4. Time to expiry is a variance clock, not calendar time (`pricing.rs`). One close-to-close day is 1/252 year. A session is an NYSE session (holidays are skipped, `calendar.rs`), and an expiry is a listed expiry (Friday only before 2018, Monday, Wednesday, Friday from 2018, each session from 2022-11-14; A-146).
5. Half-spread is 0.5% of mid, at least $0.01 and at most $0.05 for each leg (`pricing.rs`).
   An entry pays the ask on long legs and receives the bid on short legs. An exit does the opposite.
6. For each bar (`engine.rs`): fill the entries that the bot queued on the last bar, at this bar open.
   Then mark the positions at the close and test the exits. Then settle the positions that expire today at
   intrinsic value. Then call the bot. The bot sees data up to the bar close only.
7. The engine sizes each entry from the maximum loss of the structure and the account rules
   (`engine.rs`). The structure has defined risk only (`structures.rs`).
8. Exits (`strategy.rs:ExitRules`) use the liquidation value on the bar close. No exit fills inside a bar.
9. `summarize` (`metrics.rs`) cuts the bars in time: the first 70% are in-sample, the rest are
   out-of-sample (or from a date: `--oos-from`). Sharpe is the mean of the daily equity returns minus the daily risk-free rate (rate/252), over their standard deviation, times the square root of 252; the output also prints the gross Sharpe.

## Outputs
A table with, for each bot: return, maximum drawdown, Sharpe (net of the risk-free rate), trades, win rate, profit factor, for all bars
and for the out-of-sample part, and the count of rejected entries and of blocked exits.
`--out FILE` writes a CSV file. `--trades-dir DIR` writes the trades and the equity curve of each bot. Each run appends a line to `data/processed/trade_backtest_runs.jsonl` and prints how many distinct variants (bot and setting) that file holds.
The notes of each bot and the table of 2026-10-11 are in `trading/research/` (not a source of the numbers:
run the command again).

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-140 | Volatility input | VIX, VXN, VIX1D, linear in time, times 0.95 (SPY) or 1.03 (QQQ) | The scale is a fit to the Alpaca bar closes of 2024 to 2026 |
| A-141 | Skew | slope -0.12, curve 0.03, 0.6 to 2.5 | Fixed smile for all days. It stays (a test without it makes the puts 5 vol points too cheap) |
| A-142 | Spread and fill rule | clip(0.5% mid, 0.01, 0.05) | Cross the half-spread, entry and exit |
| A-143 | Commission | $0.65 for each contract, each side | Expiry has no exit fee |
| A-144 | Risk-free rate | `^IRX` of the day before; 0.04 | Only for discounting |
| A-145 | Dividend yield (old) | 0 | Replaced by A-159 on 2026-11-30 |
| A-159 | Dividend yield | SPY 0.0104, QQQ 0.0047 | Constants for all years |
| A-146 | Variance clock and calendar | overnight 0.25, U profile, NYSE holidays 2005 to 2026, listed expiries | Dates of the listed expiries are approximate |
| A-147 | In-sample split | 0.7 of the bars, or `--oos-from` | One split in time, not a rolling test |
| A-148 | Account rules | $2,000, 3%, 3 positions, 12%, 6%, 20 units, PDT | Default account of the owner |

## The bots
A bot is a `Strategy` (`strategy.rs`). The registry is `rust/src/trading/bots/mod.rs`. The notes of each
bot are `trading/research/<name>.md`. Bars: D daily, H hourly, 5m 5-minute. Symbol: SPY if not stated.

| Bot | Bars | Rule (one line) |
|---|---|---|
| baseline_weekly_call_spread | D | Template. Friday: 0.40-delta call debit spread, 5 sessions. Runs only with `--include-templates` |
| s01_orb_0dte | 5m | Break of the 30-minute opening range: 0DTE debit spread in the break direction |
| s02_vwap_revert_0dte | H, QQQ | Far from VWAP in a quiet session: 0DTE credit spread back to VWAP |
| s03_gap_fade | H | Moderate opening gap: 0DTE debit spread against the gap |
| s04_gap_and_go | H | Large gap that holds: 1DTE debit spread with the gap |
| s05_ic_0dte | H | Calm regime: narrow 0DTE iron butterfly at mid-morning |
| s06_last_hour_momentum | H | Return of the first bar sets the side: 0DTE debit spread at 15:30, to expiry |
| s07_overnight_drift | H | Late call debit spread, exit the next morning |
| s08_trend_regime | D | Close above SMA(200), SMA(50) above SMA(200): $1 call debit spread, 30 sessions |
| s09_rsi2_pullback | D, SPY+QQQ | Uptrend and RSI(2) below 5: call debit spread, 10 sessions |
| s10_vix_regime | D, QQQ | Calm VXN: put credit spread |
| s11_vrp_condor | D | Monday: $1-wing iron condor, 28 sessions |
| s12_turn_of_month | D | Call debit spread across the turn of the month |
| s13_fomc_drift | D | Call debit spread over the day before a scheduled FOMC statement |
| s14_spy_qqq_rotation | D, SPY+QQQ | Relative-strength leader above SMA(200): call debit spread, 20 sessions |
| s14b_spy_trend_calls | D | The same, SPY only (ablation of s14) |
| s15_squeeze_breakout | H, SPY+QQQ | First bar out of a Bollinger-in-Keltner squeeze: debit spread, 3 sessions |
| s16_donchian_breakout | D, SPY+QQQ | 20-session channel break: debit spread with the trend, rolled |
| s17_capitulation_bounce | D | 3% drop, VIX spike, rising SMA(200): call debit spread, 10 sessions |
| s18_pin_butterfly | H | Quiet afternoon near VWAP: cheap 0DTE call butterfly at VWAP |
| s19_opex_cycle | D | Calendar of the OPEX weeks: weekly call or put debit spread |
| s20_walkforward_model | D | L2-logistic model of the 5-day direction, refit every 21 sessions: debit spread if P at or beyond 0.62 or 0.38 |
| s21_bollinger_fade | D | First close outside the 20-day 2-sigma band: 0.25-delta credit spread against it. Needs `--max-risk 250` |

## Limits
- All prices are model prices. A real chain has other volatility, other skew and wider spreads.
  `trading/research/s11_vrp_condor.md` and `s05_ic_0dte.md` say where the bias is in favor of the bot.
- No early assignment (the SPY and QQQ options are American; the model is European), a constant dividend yield for all years, no early closes. The equity curve marks open positions at mid (`engine.rs`). Exits fill at bid and ask.
- The ATM scale is a fit on 2024 to 2026 and the backtest goes back to 2005: for the earlier years it is an extrapolation.
- Exits fill at a bar close only. A stop inside a bar is not seen. Strike grid: $1.
- The split is by bar count, or by a date with `--oos-from`. The authors of the bots saw all bars; several notes say that they tried
  more variants than planned. The command logs each run and prints the variant count (`data/processed/trade_backtest_runs.jsonl`, a local file; the count only grows when a new setting is run, and it does not hold the runs that were made before 2026-11-30).
  The out-of-sample columns are not a clean test. The forward test is `fa trade paper`.
- A bot result with few trades (the leaderboard of 2026-10-11 has bots with 17 or fewer) is noise.
- Do not use a result for a trade without the gate of `docs/QUALITY-STANDARDS.md`.

## Model against the Alpaca bar close
Command: `fa trade pricecheck --from 2024-02-05 --to 2026-11-27 [--underlying QQQ]` (the cache is `data/local/alpaca_option_bars/`, local only, not in the data store; `--fetch` reads it).
The sample is 10 contracts a week (cells of call or put, K/S 0.85 to 1.05, 1 to 45 days, a seeded draw, with the two neighbour strikes as candidates), 146 weeks.
The bar is a daily bar of the Alpaca option history of our plan. The feed is probably indicative, not OPRA, and the close is the last trade of the day, not a quote:
the result is the gap between our model price (the model mid at the close of the day) and the Alpaca bar close, not the gap to the market. Filters, each with its count in the output: volume
below 10 contracts, close below $0.10, close below intrinsic value minus $0.05 (a stale trade), a day outside 1 to 45 days or K/S 0.85 to 1.05, no model input. A day with no bar is a day with no
trade: it is not priced and no backtest fills on it. The output lists the no-trade days of the contracts (sessions in the window minus days with a bar; the per-contract counts are in the local cache).
Result of 2026-11-30, SPY, 3,889 compared bars (the model of this document): model mid minus bar close, mean $+0.01, mean absolute $0.49; percent of the close: mean +7.8%, median -1.1%
(the mean is high because cheap out-of-the-money calls have a large percent gap); vol points: mean +0.08, standard deviation 2.35. Puts K/S 0.85-0.90: -1.65 (sd 4.8); calls K/S 1.02-1.05: +1.66.
Stress rows: Aug 2024 +1.04 vol points (48 bars), Apr 2025 +0.86 (154 bars, sd 5.1). QQQ, 4,236 bars: vol points mean -0.12, sd 3.00. The in-spread column shows that 4 to 5 percent of the closes fall inside the model bid and ask.
Limits: the SPY and QQQ options are American, the model is European (a deep in-the-money put has an early-exercise value that the model does not have); the sample is 2024 to 2026; the bars are one trade per day.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/trading/` : `engine.rs`, `pricing.rs`, `pricecheck.rs`, `structures.rs`, `strategy.rs`, `metrics.rs`, `stats.rs`, `data.rs`, `calendar.rs`, `cli.rs`, `bots/` |
| Parameter file | None. The values are constants in the code |
| Command | `fa trade backtest [--bot ID] [--max-risk N] [--risk F] [--equity N] [--commission N] [--start D] [--end D] [--is-fraction F \| --oos-from D] [--atm-mult X]`; `fa trade pricecheck --from D --to D [--cache DIR] [--fetch]` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked` |
| Research notes | `trading/research/LEADERBOARD.md` and one note for each bot |

## Review status
Not reviewed by the steps of `docs/QUALITY-STANDARDS.md`. The Rust code is a port of the earlier Python
backtester (`engine.rs` and `pricing.rs` comments say results match to the last digits).
`stats.rs` exists for that match (sums in the order of numpy).
