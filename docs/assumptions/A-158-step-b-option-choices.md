# A-158: choices of step B (one long SPY call)

Updated: 2026-11-30. Commit: set at the merge.

## Choice
- Expiry: the listed expiry nearest to 21 calendar days after the order date, inside 7 to 45 days (control 6 d). A tie takes the earlier expiry.
- Strike: the listed strike nearest to the SPY quote (at the money). A tie takes the lower strike.
- Entry: where the demo rule buys, the run buys 1 call to open, with a limit at the ask (rounded down to the cent), a day order.
- Exit: where the demo rule sells, the run sells the call to close, with a limit at the bid (rounded down to the cent), a day order.
- Open interest: from the snapshot if it has the field; else from the contract list of the trading API (the count of the day before). If neither has it, the entry is refused.
- A close is tested for a bid, a quote that is not crossed and a quote at most 15 seconds old. It is not tested for the spread and the open interest.
- The mark of the daily stop is the bid of the call, zero with no bid.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Algo engine | `rust/src/trading/algo/option.rs` | `MIN_DAYS`, `MAX_DAYS`, `TARGET_DAYS`, `choose_contract`, `check_entry_quote`, `check_exit_quote` |
| Algo engine | `rust/src/trading/algo/paper.rs` | `PaperHook::option_entry`, `option_exit`, `option_poll` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Expiry nearest to 7 days | Time value falls fast, and the 15:00 close rule of control 6 e comes sooner |
| Expiry nearest to 45 days | A larger debit for the same 5% cap, and a longer wait for the close |
| A strike in the money or out of the money | It needs a view on direction. The demo rule has none |
| A close only by a person | Not chosen here: see "Open question" |

## Why this choice
The window 7 to 45 days is control 6 d (a convention, not fitted). 21 days and at the money are conventions: a call with a delta near 0.5 and
a debit well below the 5% cap. They are not fitted to any result. The exit at the bid is the same rule as step A (A-157): a marketable limit.
Quotes come from the Alpaca indicative feed (not OPRA): `docs/DATA-SOURCES.md`.

## Open question for the gate
Control 6 e says that a person closes before 15:00 New York on the last trading day before the expiry. It does not say if the program may sell to close
earlier. The code does, behind the same `--send`, only where the demo rule sells. The gate decides if this stays.

## Effect on the result
None known. A paper result is not evidence for a live result.

## Who decided and when
The Head of Quant Research, for the ticket of step B, 2026-11-30. The gate of the order code decides the open question.

## When to examine it again
After the first option paper fills, and at the gate of step B.
