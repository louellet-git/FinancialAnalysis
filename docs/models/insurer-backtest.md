# Model: the insurer backtest (`fa trade insurer`)

Updated: 2026-12-22. Commit: 2c338200.

## Purpose
The command measures one policy of the option insurer: one SPY put credit spread at a time, by the rules of control 6f of
`docs/QUALITY-STANDARDS.md`. The design is `docs/models/option-insurer-design.md`. It sends no order. A run with a registered power
below 0.5 gives no verdict (row A1), and each output line says so.

## Inputs
| Input | Source |
|---|---|
| The policy and its choices | `trading/hypotheses/insurer-put-spread-v1.toml`, read from HEAD. The command refuses a file that is not committed |
| SPY, ^VIX and ^IRX daily closes | The trading cache (`TRADING_DATA_DIR`), read at run time. The output has no volatility index value |
| Option bars from 2024-02 | Alpaca, local cache `data/local/alpaca_option_bars` (`--fetch`, 34 requests). Not in git and not in the store |
| Crash windows | `analysis/macro/calendar/catastrophes.csv`. A description, not an input of the policy |

## Method (short)
1. Each trading day at the close: test the exits of the open spread, then a new entry if 6f permits the day.
2. Model part: the pricer of the option bots (`pricing.rs`; A-140, A-141, A-146, A-159). The price path of each spread is scaled to
   730.20 USD at its entry, so that a width of 5 USD and the costs have the same weight in all years.
3. Bar part: real strikes and the closes of the daily bars. With no bar at a close, the spread waits for the next day.
4. No entry when the credit is below 3 times its model error (2.35 volatility points on both legs).
5. Costs: 0.055 USD a share for each leg and trade, and 0.65 USD for each contract and trade (A-143).
6. Capital and reserves follow section 9 of `docs/QUALITY-STANDARDS.md`.

## Limits
- The calendar rule of the sessions is checked from 2005. Before 2005 some days differ from the real ones. The effect on the first run
  is 176 USD on the total.
- The exits are tested one time a day. Early exercise, an assignment and a fill of one leg only are not in the model.
- The first run: `analysis/options/2026-12-22-insurer-measurement.md`.

- On 2026-12-22 the code of PR 581 gave the same 130 output lines as the first run, except the line with the commit.

## The test after the SPY share
`fa trade insurer blind` tests a different entry, `trading/hypotheses/insurer-put-spread-hedged-v1.toml`: one new spread of 37 USD width each week, less the
same daily share of SPY above cash, less the measured error of the model credit (91.5 USD). `--cut` and `--noise` are the two blind steps and `--run` is
the one run. `--run` refuses code that is not committed. Result: FAIL (`analysis/options/2026-12-22-insurer-hedged-result.md`).

## Code and command
`rust/src/trading/insurer.rs`, tests `insurer_tests.rs`. `fa trade insurer [--plan | --fetch | --bars]`.
`rust/src/trading/insurer_blind.rs`, tests `insurer_blind_tests.rs`. `fa trade insurer blind [--cut | --noise | --run]`.
