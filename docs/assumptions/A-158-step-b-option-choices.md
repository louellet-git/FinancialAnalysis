# A-158: choices of step B (one long SPY call)

Updated: 2026-11-30 (gate G3 of step B; G5: 6 e by the program with one working order, and `fa algo close`). Commit: set at the merge.

## Choice
- Expiry: the listed expiry nearest to 21 calendar days after the order date, inside 7 to 45 days (control 6 d). A tie takes the earlier expiry. The expiry must be a trading day of the market calendar (`GET /v2/calendar` on the paper host) and must not be after the end date of the order task (`order-tasks.toml`, `end`). If the calendar cannot be read, or the end is not known, there is no entry.
- Strike range (G3, cycle 3): one request for the contract list of calls, with strikes from 2 USD below the SPY quote up to 15% above it (`STRIKE_BELOW`, `STRIKE_ABOVE_SHARE`). The old range of 10 USD gave no strike inside the 5% cap for a small sleeve. The snapshots are read for the candidates in chunks of 20, nearest first, and the search stops at the first chunk that has a strike that passes. A conventional bound, not fitted.
- Strike (decision of Quality and Risk, 2026-11-30, gate G3): at that expiry, the strike nearest to the SPY quote (a tie takes the lower strike) whose debit (limit x 100) is at most 5% of the SLEEVE capital and which passes every test of control 6 c. The code goes down the list of strikes, nearest first, and takes the first that passes both. If none passes, there is no order. The sleeve capital is the capital share of the sleeve (5% for `spy-opt-b`) times the account equity. A small sleeve gives a strike far from the money: this is the effect of the 5% cap, not a choice of view.
- Entry: where the demo rule buys, the run buys 1 call to open, with a limit at the ask (rounded down to the cent), a day order. No second entry while a position is held or a buy order is open.
- Exit (decision of Quality and Risk, 2026-11-30, gate G3): the program may sell to close before the deadline of control 6 e. Where the demo rule sells, the run sells the call to close with a limit that is at least the bid (the bid rounded up to the cent), a day order. The close needs a bid and a fresh quote that is not crossed (at most 15 s old). It is not tested for the spread and the open interest. The program also closes by itself (G5, 6 e by the program; decision of Quality and Risk, 2026-11-30): from 14:30 New York on the trading day before the last trading day before the expiry (change of 2026-12-02, PR 441; before it, the window started on the last trading day) (30 minutes before the deadline of 15:00, which is one hour before an early close, so from 11:30 for a 13:00 close), also after the deadline, and at any time of the expiry day, the run sells the call to close whatever the signal with ONE working day order: a limit of at least the bid, repriced at most every 5 minutes (each replacement counts as an order and goes only while 2 orders of the cap are free: itself and one for a person's close; else the program holds its last order), not cancelled after 30 s. It never does this after a stop or a kill. The ALERT stays. The person's path is `fa algo close --order-task NAME --send` (with `--after-kill` after a kill): a sell to close of the held call with a limit of at least the bid, a day order with the sleeve's prefix; the deadline of 15:00 stays as the backstop for a person if the program could not close. A manual close outside the program needs a row in `trading/algo/adjustments.toml`; an expiry or an exercise needs none (the ledger reads the broker events). After a notice `fa algo close` still runs: it sells the call, or the 100 shares per contract that an exercise left in the option sleeve. If nobody closes the call and it is in the money at the expiry, it is exercised and the paper account then holds 100 SPY shares (about 73,000 USD), far above each limit; the largest loss is the debit only when the call is closed or expires out of the money.
- Open interest (decision of Quality and Risk, 2026-11-30, gate G3): the count of the contract list of the trading API (`open_interest`, the count of the day before). If the snapshot has the field, the snapshot is used first. If neither has it, the entry is refused: the code never invents it.
- Age of a quote: measured from the read of the snapshots (not from the read of the SPY quote).
- The ALERT of control 6 e: from the first loop of the last two trading days before the expiry (`ALERT_LAST_TRADING_DAYS`, in the envelope as `alert_last_trading_days`), whatever the time. The run does not start when the market calendar cannot be read.
- The mark of the daily stop is the bid of the call, zero with no bid. A failed read of the option feed is logged, counts with the API errors (3 in a row end the run), and keeps the last mark.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Algo engine | `rust/src/trading/algo/option.rs` | `MIN_DAYS`, `MAX_DAYS`, `TARGET_DAYS`, `rank_contracts`, `check_entry_quote`, `check_exit_quote`, `cents_up`, `alert_line`, `MarketCalendar`, `close_deadline`, `program_close_due` |
| Algo engine | `rust/src/trading/algo/paper/hook_option.rs` | `PaperHook::option_entry`, `option_exit`, `option_poll`, `program_close_step` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Expiry nearest to 7 days | Time value falls fast, and the 15:00 close rule of control 6 e comes sooner |
| Expiry nearest to 45 days | A larger debit for the same 5% cap, and a longer wait for the close |
| A strike in the money or out of the money by choice | It needs a view on direction. The demo rule has none. (A strike out of the money because of the 5% cap is the rule above) |
| A close only by a person | Quality and Risk decided that the program may close (G3) and closes by itself on the last trading day (G5) |
| The open interest of the snapshot only | The snapshot of 2026-11-30 has no such field |

## Why this choice
The window 7 to 45 days is control 6 d (a convention, not fitted). 21 days and at the money are conventions: a call with a delta near 0.5 and
a debit well below the 5% cap. They are not fitted to any result. The exit at the bid is the same rule as step A (A-157): a marketable limit.
Quotes come from the Alpaca indicative feed (not OPRA): `docs/DATA-SOURCES.md`.

## Closed question of the gate
Control 6 e says that a person closes before 15:00 New York on the last trading day before the expiry. The question was if the program may sell to close earlier. Quality and Risk answered yes (G3, 2026-11-30), with the tests of the "Exit" line. Since 2026-12-03 (PR 463), control 6 e has a paper-stage rule: two program controls (the earlier close window and the close-only firing) replace the named person after the first clean close-only run that section 8 records.

## Effect on the result
None known. A paper result is not evidence for a live result.

## Who decided and when
The Head of Quant Research, for the ticket of step B, 2026-11-30. Quality and Risk decided the strike rule, the exit and the open interest at the gate G3 (2026-11-30).

## When to examine it again
After the first option paper fills, and at the gate of step B.
