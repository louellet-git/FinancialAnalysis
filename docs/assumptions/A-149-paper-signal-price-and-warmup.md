# A-149: signal price and warm-up window of the paper trader

Updated: 2026-12-22. Commit: not yet made.

## Choice
Signal price (`rust/src/trading/paper.rs`): for each leg of a signal that the bot queued on the last bar:
1. The Alpaca `indicative` chain (`rust/src/trading/chain.rs`) has the leg (exact strike and expiry) with a
   usable quote: use its bid and ask. A quote needs bid above 0, ask at or above bid and implied volatility
   above 0 (`chain.rs:quote`).
2. The chain has no such quote: use the model price at the time now (A-140 to A-146).
3. `--no-live`: the model price at the last bar close. The chain fails (no keys, an error of the server, an empty
   reply, an index): the model price at the time now, and a line says why.
Entry = long legs at the ask, short legs at the bid (the same rule as A-142). The `source` text names the case.
The paper account itself does not use these prices: it uses the model price of the engine.

Age of a quote (`paper.rs:quote_age`): the line gives the time and the age of the oldest leg quote. Above
20 minutes (`OLD_QUOTE_MINUTES`) it says "OLD". On a weekend, or before 09:30 or from 16:00 New York, it says
"market closed at the run". An old quote still gives the price: the text tells the person not to read it as live.

Warm-up window before the paper start (`paper.rs`): 2 years for daily bots, 120 days for hourly
bots, 30 days for 5-minute bots. The bot start date can move the window later (`paper.rs`).
Paper start: the date of the first run (New York date), or `--start D`, saved in the state file (`paper.rs`).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Paper trader (`docs/models/paper-trader.md`) | `rust/src/trading/paper.rs` | `price_signals`, `quote_age`, `OLD_QUOTE_MINUTES`, `warmup_start` |
| Paper trader | `rust/src/trading/chain.rs` | `Chain::quote`, `Chain::from_snapshot`, `Chains::get` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Fill the paper account with the live quote | Not known. The account runs from bars in the cache, so it has no quote at the fill |
| Yahoo option chain | Needs a cookie and a crumb and answered with HTTP 429 (tested 2026-11-19, `chain.rs`) |
| Refuse an old quote and use the model price | Not chosen: the text shows the age, and the account does not use the price |
| A longer warm-up for each bot | Not known. No record |

## Why this choice
The source of the chain: the Alpaca `indicative` feed, free with the keys of the repo (T-20261121-paper-alpaca-chain,
2026-12-22). Until 2026-11-21 the source was the Cboe delayed quotes; the Cboe page prohibits automatic downloads
(T-20261121-cboe-off). The reason for bid and ask: same as A-142. The 20 minutes: author choice, no study (above
the 15-minute delay that Alpaca states for the trades of the indicative feed). The warm-up lengths: author choice,
no study. A bot with an indicator longer than the window (for example the 252-day percentile of s10, or SMA(200))
can lack bars: not known if this was checked.

## Effect on the result
Not known. The chain price only informs the person. Compare the model price and the chain price on a signal:
the `source` text and the entry value are in the report and the state file. No stored comparison.

## Who decided and when
Not known by name. Commit e692700 (2026-11-19), "Trading: bars, live chain and paper trading in Rust".

## When to examine it again
After the first weeks of paper signals: compare the model entry price with the chain entry price of the
same signal. When Alpaca changes the feed, or when an OPRA feed is bought.
