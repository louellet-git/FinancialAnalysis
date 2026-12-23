# Model: option bot backtest and the model price of the option legs

Updated: 2026-12-23. Commit: 867d30c3.

## Purpose
WARNING: every option price in this backtest is a model price (Black-Scholes-Merton on a volatility index times a fitted scale, with an
invented skew and spread). No real option quote is used. `fa trade pricecheck` measures the gap between the model price and the Alpaca historical bar close (see "Model against the Alpaca bar close"). A result is a test of a rule on a model, not a
record of fills. The backtest sends no order.
The option bots are not a profit path, and no new bot test is planned (`PLANNING/board/done/T-20261121-quant-engine-integration.md`).

`fa trade backtest` runs rule-based bots (SPY and QQQ option structures) on cached bars. Each bot is one
isolated paper account. The command gives one leaderboard row for each bot. It is for research.

## Inputs
| Input | Source | Note |
|---|---|---|
| Bars (5-minute, hourly, daily) of SPY and QQQ | data cache, `Store` in `rust/src/trading/data.rs` | stored Yahoo bars. `fa trade fetch` makes no request now. `fa prices intraday` can add Alpaca IEX 5-minute bars |
| 30-day volatility | `^VIX` (SPY), `^VXN` (QQQ), `data.rs` | In percent in the file, divided by 100 |
| 1-day volatility | `^VIX1D`; for QQQ scaled by VXN/VIX (`data.rs`) | No value: the 30-day value is used |
| Short rate | `^IRX`, close of the day before (`data.rs`) | No file: 0.04 (`DEFAULT_RATE`) |
| Dividend yield | constants: SPY 1.04%, QQQ 0.47% (`dividend_yield`, A-159) | Trailing 12 months at 2026-11-18, used for all years |

## Method (short)
1. A leg price is Black-Scholes-Merton with a dividend yield (`pricing.rs`, European, intrinsic value at expiry).
2. The ATM volatility goes from the 1-day value (one session or less) to the 30-day value (30 sessions or more),
   linear in time, times the scale of the symbol (A-140). Missing values: A-254. A skew multiplies it (A-141).
3. Time to expiry is a variance clock on NYSE sessions, and an expiry is a listed expiry (A-146).
4. Half-spread and fills: A-142.
5. For each bar (`engine.rs`): fill the queued entries at the bar open, mark and test the exits at the close,
   settle the positions that expire today, then call the bot. The bot sees data up to the bar close only.
6. The engine sizes each entry from the maximum loss and the account rules (A-148). Defined risk only (`structures.rs`).
7. `summarize` (`metrics.rs`) cuts the bars in time and gives the statistics (A-147).

## Outputs
For each bot: return, maximum drawdown, Sharpe (net of the risk-free rate), trades, win rate, profit factor, for all bars
and out-of-sample; rejected entries and blocked exits. `--out FILE` writes a CSV file, `--trades-dir DIR` the trades and
equity curves. Each run appends a line to `data/processed/trade_backtest_runs.jsonl` and prints the variant count.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-140 | Volatility input | VIX, VXN, VIX1D, linear in time, times 0.95 (SPY) or 1.03 (QQQ) | The scale is a fit to the Alpaca bar closes of 2024 to 2026 |
| A-141 | Skew | slope -0.12, curve 0.03, 0.6 to 2.5 | Fixed smile for all days. It stays (a test without it makes the puts far too cheap) |
| A-142 | Spread and fill rule | clip(0.5% mid, 0.01, 0.05) | Cross the half-spread, entry and exit |
| A-143 | Commission | $0.65 for each contract, each side | Expiry has no exit fee |
| A-144 | Risk-free rate | `^IRX` of the day before; 0.04 | Only for discounting |
| A-146 | Variance clock and calendar | overnight 0.25, U profile, NYSE holidays 2005 to 2026, listed expiries | Dates of the listed expiries are approximate |
| A-147 | In-sample split | 0.7 of the bars, or `--oos-from` | One split in time, not a rolling test |
| A-148 | Account rules | $2,000, 3%, 3 positions, 12%, 6%, 20 units, PDT | Default account of the owner |
| A-153 | Deflated Sharpe inputs | `--trials`, `--sr-var` (V = 1/T) | The DSR is an upper bound |
| A-154 | Price stress runs | spread x2, skew x1.5 and x0.5, mid fill | `--price-grid` |
| A-159 | Dividend yield | SPY 0.0104, QQQ 0.0047 | Constants for all years. It replaces A-145 (yield 0) |
| A-253 | Rule parameters of the bots | `const` lines in `bots/` | Chosen on the same data; large effect |
| A-254 | Data rules | 12-bar fill, backward fill, `--end` | `--end` keeps one day too much |
| A-255 | Sample of the price check | 10 a week, seed 7, filters | The fit of A-140 depends on it |

## The bots
The rule constants of each bot: A-253. A bot is a `Strategy` (`strategy.rs`). The registry is `rust/src/trading/bots/mod.rs`. The notes of each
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
- No early assignment (American options, European model), no early closes. Exits fill at a bar close only, at bid and ask.
  The equity curve marks open positions at mid. Strike grid: $1.
- The ATM scale is a fit on 2024 to 2026. For the years from 2005 it is an extrapolation.
- The authors of the bots saw all bars and several tried more variants than planned. The out-of-sample columns are not a
  clean test. The run log is a local file and does not hold the runs before 2026-11-30.
- The bots s11 and s14 use a commission of 0.65 in their own code: `--commission` does not change their pre-filter.
- A result with few trades is noise. `LEADERBOARD.md` (2026-10-11) is older than the price changes: run the command again.
- Do not use a result for a trade without the gate of `docs/QUALITY-STANDARDS.md`.

## Model against the Alpaca bar close
Command: `fa trade pricecheck --from 2024-02-05 --to 2026-11-27 [--underlying QQQ]`. It needs a local cache
(`data/local/alpaca_option_bars/`, not in the data store; `--fetch` reads it from Alpaca). Sample and filters: A-255.
The close is the last trade of the day, not a quote, so the result is the gap to the bar close, not to the market.
The run of 2026-11-30 compared 3,889 SPY bars and 4,236 QQQ bars. The model is too low for deep out-of-the-money
puts and too high for out-of-the-money calls. The gap is larger in the stress months (Aug 2024, Apr 2025).

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/trading/` : `engine.rs`, `pricing.rs`, `pricecheck.rs`, `grids.rs`, `structures.rs`, `strategy.rs`, `metrics.rs`, `stats.rs`, `data.rs`, `calendar.rs`, `cli.rs`, `bots/` |
| Parameter file | None. The values are constants in the code |
| Command | `fa trade backtest [--bot ID] [--max-risk N] [--risk F] [--equity N] [--commission N] [--start D] [--end D] [--is-fraction F \| --oos-from D] [--atm-mult X] [--spread-mult X] [--skew-mult X] [--mid-fill] [--trials N] [--cut-scan \| --price-grid]`; `fa trade pricecheck --from D --to D [--cache DIR] [--fetch]` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked` |
| Research notes | `trading/research/LEADERBOARD.md` and one note for each bot |

## Review status
Not reviewed by the steps of `docs/QUALITY-STANDARDS.md`. The Rust code is a port of the earlier Python
backtester (`engine.rs` and `pricing.rs` comments say results match to the last digits).
`stats.rs` exists for that match (sums in the order of numpy).
