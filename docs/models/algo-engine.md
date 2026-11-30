# Model: algo engine and its paper broker (`fa algo`)

Updated: 2026-11-30 (gate G3 of step B). Commit: of the pull request "step B, admission and risk report" (set at the merge).

## Purpose
`fa algo` runs one rule on live quotes, or on a replay, with one engine. It tests the pipe: data, decision, order, fill, journal.
The rule is `demo`, a mean reversion on one-minute closes. It has no edge. No result is used for a decision.
With `--broker alpaca-paper --send` the engine also sends LIMIT orders of 1 share to the Alpaca PAPER account.
Without `--send` the run is a dry run. It prints and journals the order that it would send.
With `--instrument option` (step B) the order is 1 long SPY call, not 1 share (section "Step B").

## Inputs
| Input | Source | Note |
|---|---|---|
| Quote | Alpaca data host, latest quote, feed IEX (free plan) | IEX is not the NBBO. A quote older than 10 seconds is skipped |
| Market clock | `GET /v2/clock` on the paper host, with the paper keys | A dry run reads the paper keys only for this call, when they are set. It never sends them elsewhere and never makes an order request. Without paper keys the run makes no request to the trading host. It uses the New York hours rule: weekdays 09:30 to 16:00. Holidays are not known then |
| Account, positions, orders | Paper host, only with `--send` | Read before each order. At each start the run also reads the state at the broker (see "The state from the broker") |
| Equity history | `GET /v2/account/portfolio/history?period=1M&timeframe=1D`, paper host | The largest equity is the sleeve peak. If it cannot be read, the start is refused |
| Minute bars | `GET /v2/stocks/SPY/bars?timeframe=1Min&limit=21&feed=iex&sort=desc&start=<New York midnight>`, data host, data keys | Read only. The warm-up of the demo window (see "The cloud order task") |
| 20-day dollar volume | Alpaca daily bars (IEX volume) | Used for the liquidity limit |
| Keys | Data: `APCA_API_KEY_ID` and `APCA_API_SECRET_KEY`. Orders: `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY` | The `APCA_` keys must be paper keys or data keys, never live keys. On the order host both pairs can hold the same paper key. The order code reads only its own pair |

## The simulator
It fills in memory. A buy fills at the ask and a sell at the bid, on the first input 250 ms after the decision. The fee is 0.005 USD a share (A-155).
It has no partial fill, no queue and no market impact. The loss stop is approximate.
The simulator flattens its own position at a stop, for its own P&L. It never touches the broker position.

## The paper broker (`rust/src/trading/algo/paper.rs`)
- The order host is the constant `https://paper-api.alpaca.markets`. No variable changes it. The client follows no redirect.
- The Alpaca account object has no field "paper". The check is the host constant (a live key does not work there), status `ACTIVE` or `PAPER_ONLY`, no block, and USD.
  The run log says "paper: yes" or "paper: no". It never shows the account number.
- Each reply must match the request: id, client id, symbol, side, quantity, type and limit price. A mismatch stops the run.
- Orders are limit orders, day orders, 1 share (step B: 1 call contract), long only, with no margin (A-156, A-157, A-158).
- The constant `LIMITS` holds the paper limits of `chiefs/louellet-git/quality/proposal-sleeve-limits.md`. A limit that cannot be checked refuses the order.
- The sleeve stop (10% below the peak) refuses a run at its start. The peak is the largest of: the equity now, the largest equity of the broker history of the last month, and the local peak file.
- A stop (kill file, 2% daily loss, three API errors, the end time `--until`) cancels all open orders and keeps the position.
  It writes the log line with the quantity and the average entry price. It sends no new order. A person closes a position.
  The run prints "position kept: N shares; a person closes it". The next run refuses to start while the account holds the symbol.
  An exit with no stop (an error path) also cancels the open orders.
  The program cancels only the orders that it sent: the client id has the prefix `fa-<date>-demo-SPY-` and is in the journal.
  It cancels nothing when the start did not complete (for example when the account has open orders).
- `--send` is an act of the person. The order-host check stops a mistake, not a person who wants to go around it.
- In a session, the order task also needs `CLAUDE_CODE_ENTRYPOINT=remote_trigger`. Like the other session checks, an agent can set the variable itself, so it stops a mistake, not a person or an agent who wants to go around it.
- `--send` runs on the laptop, on the order host, or in the approved order task (next section). In a Claude Code or cloud session
  (a variable `CLAUDECODE` or `CCR_*`) it is refused, unless the command is the approved order task.
  On the laptop and the order host it needs the order host file outside the repo: `$HOME/.config/fa/order-host`, on Windows `%APPDATA%\fa\order-host`.
  Its first line must be the host name of the machine. The refusal prints the one command that makes the file:
  `mkdir -p ~/.config/fa && echo <host name> > ~/.config/fa/order-host`.
- The journal of a sleeve is `data/processed/algo/<date>/demo-<sleeve>-orders.jsonl` (one file for each sleeve; the report also reads the old file `demo-orders.jsonl` of step A). Git ignores it. It holds the intent before each call, the broker reply,
  and a `paper_pair` line. The pair shows the order, the broker fill and the simulator fill of one decision.

## The cloud order task (`trading/algo/order-tasks.toml`)
Owner word of 2026-11-30 (`chiefs/louellet-git/staff/RECORD.md`): `--send` may run in a scheduled cloud task, on the Alpaca PAPER account only.
Section 8 of `docs/QUALITY-STANDARDS.md` does not change. The design is `chiefs/louellet-git/quant/design-cloud-order-task-2026-11-30.md`.

What permits it. The committed file `trading/algo/order-tasks.toml` has one entry, `paper-spy-step-a`: owner word 2026-11-30, end date
2026-12-31, strategy `demo`, symbol `SPY`, broker `alpaca-paper`, `poll_secs` 5, `latest_until` 15:45 (New York; the full session from 2026-12-01, owner word 2026-11-30; before: 11:55). In a session, `--send` is
refused unless the command has `--order-task paper-spy-step-a`, today (New York date) is on or before the end date, and `--strategy`,
`--symbol`, `--broker` and `--poll-secs` equal the entry. `--until` must be given and must be at most `latest_until`. A new review renews the
task: a new end date in a pull request. This is a guard against a mistake, not against a person (as control 2 says).
The laptop and the order host keep the order host file rule. A task name that is given there must be right too.

Keys. The task sets `ALPACA_PAPER_KEY_ID="$APCA_API_KEY_ID"` and `ALPACA_PAPER_SECRET_KEY=proxy-injected`. The proxy adds the real secret. The code
reads only the `ALPACA_PAPER_*` variables and the paper host constant. The account check stays.

The state from the broker. Each firing is a new container, so no local file is needed. At each start of a `--send` run (also on the laptop; the local
journal and the peak file stay as a second record) the run reads, with GET only:
- `GET /v2/account/portfolio/history?period=1M&timeframe=1D`: the largest equity is the sleeve peak for the 10% stop. A point with no value or with zero is skipped (the real reply of the paper account has `0.0` for each day before it had money; the
  documentation does not say this). If the reply cannot be read or has no positive point, the start is refused. The documentation does not say if the point of today is in the list; the equity now counts too.
- `GET /v2/positions`: quantity, `avg_entry_price`, `lastday_price`.
- `GET /v2/orders?status=all&symbols=SPY&after=<New York midnight>&direction=asc&limit=500`: our orders of today (client id prefix
  `fa-<date>-demo-SPY-`) with `filled_qty` and `filled_avg_price`. The order object has the total fill only; a list of single fills is the account
  activities, which this code does not read. These orders give: the day P&L for the 2% stop (the cash flow of the fills plus the position at the mid; a
  position from an earlier day is valued from `lastday_price`), the count for the cap of 10 a day (all orders with our prefix, also the cancelled
  and rejected), and the largest counter, so that the next client id follows it. If the journal of the day has a larger count or counter, it wins; the lower
  cash flow wins. A list with 500 entries may be cut, and the start is refused.
- `GET /v2/orders?status=open&symbols=SPY`: any open order for the symbol refuses the start, as before.

A position at the start. Flat is always a good start. A position of SPY is ours when it is 1 share and equals the net filled quantity of all orders with
our prefix (`GET /v2/orders?status=all&symbols=SPY&limit=500`, any day). Then the run continues it: the simulator starts with it, and the demo rule may
sell it. Long only stays. Any other position, or any difference, refuses the start: it cancels nothing, keeps the position, sends no order, and prints
`position not ours: tell the Head of Staff`. Our orders of today that do not match a flat account also refuse (the day P&L would not be known).

The chunks. The firing runs the command in chunks of at most 9 minutes (`--until` now plus 9 minutes, up to the end of the firing; the last firing of the day ends at 15:55), one after the other. A session is four firings that never overlap (New York time): the option sleeve 09:35 to 09:50 (`paper-spy-option-b`, `latest_until` 09:50 with its `window_reason`; temporary, until the sleeves can run at the same time, chain row G5), then spy-a 09:55 to 11:40, 11:45 to 13:40 and 13:45 to 15:55. Each chunk
reads its state from the broker again. At the end of a chunk the normal stop of control 4 runs: it cancels our open orders and keeps the position. The next chunk
continues the position.

The warm-up. At the start the demo window of 20 one-minute closes is filled from the last 20 completed one-minute bars of today (data host, IEX,
`limit=21` and `sort=desc`, so that the newest come; the open minute is dropped). The bar of the present minute is dropped. A bar close is the last trade, and the live closes are mids; the first
closes differ a little. A chunk can decide at its first minute change. If the bars cannot be read (or the newest is older than 5 minutes), the run goes on
and the window fills in 20 minutes.

The stops. The fast stop: pause or delete the scheduled task (Claude app), then disable trading in the Alpaca dashboard. The slow stop: commit
the file `trading/algo/KILL` to main (a pull request). At the start of each chunk (each run with `--order-task`) the run does `git fetch origin main` and
`git cat-file -e origin/main:trading/algo/KILL`, because the checkout of a firing is fixed when it starts. The file exists, or the fetch or the read fails
(also a timeout of 60 s): the run does not start. Only a clean "does not exist" lets it go. The file in the repo folder (`FA_REPO`) is checked too, and
in each loop; an error that is not "not found" counts as present. A running chunk stops at its next loop (it cancels our open orders and keeps the position)
and lasts at most 9 minutes. The existing `data/processed/algo/STOP` stays.

Two processes. Before each send the run reads the open orders for the symbol and our orders of today from the broker. An open order that this process did
not send, or an order with our prefix that it does not know, stops the run (it is not adopted). A refused client id (HTTP 422 or 409) also stops the run.

Pinned options. With `--order-task` the options `--stale-secs`, `--max-pos`, `--max-loss`, `--spread-share`, `--latency-ms`, `--fee` and `--date` are refused.
The file `order-tasks.toml` is read from the working tree, so a session can edit it: it is a guard against a mistake, not against a person.

The sleeve peak comes from the history of the last month (daily points) and is checked at each start, not inside a chunk.

The log (control 7 for now). With `--order-task` each journal line (the order intent, the broker reply, the status, the simulator decision and fill, the stop) is also
printed to stdout with the prefix `JOURNAL `, with no key and no account number. The transcript of the firing is the log; the broker keeps each order and
fill by client id. A dry run with `--order-task` also reads the state at the broker with GET only (a transport that refuses any other method) and prints a
summary. The data store is public, so no log goes there. Whether this transcript meets control 7 beyond the interim is a decision of Quality and Risk.

## Step B: one long SPY call (`--instrument option`, `rust/src/trading/algo/option.rs`, `paper.rs`)
The default is `--instrument stock` (step A, unchanged). With `--instrument option` the rule is the same demo rule. Where it buys, the run buys 1 call to open. Where it sells, the run sells that call to close.
Only a long call: no put, no short leg, no multi-leg order, no index option, no exercise by the program. The simulator still trades the stock (a pipe test of the rule); the
journal pair shows the option fill of the broker next to the stock fill of the simulator.
- Contract (control 6 b to d, A-158): the expiry nearest to 21 calendar days inside 7 to 45 days; at that expiry, the strike nearest to the SPY quote whose debit (limit x 100) is at most 5% of the sleeve capital and which passes control 6 c (the list of calls runs from 2 USD below the quote to 15% above it, in one request; the code reads snapshots in chunks of 20, nearest first, and stops at the first strike that passes; if none passes, there is no order). A real run also reads the market calendar (`GET /v2/calendar`, paper host; holidays and early closes), refuses an expiry that is not a trading day or is after the `end` of the order task, and fails closed when the calendar or the end is not known. The list is `GET /v2/options/contracts` of the trading
  API (the data keys, a read). The quote of the one contract is the Alpaca snapshot, feed `indicative`. Each option price that the run prints or journals is labelled `indicative`.
- Control 6 b: the order value is the limit x 100 (the maximum loss). It is the value of the 5% cap, of the position limits and of the gross exposure, and it must be at most the account cash.
- Control 6 c: the limit is the ask rounded down to the cent. The entry is refused when the quote is missing, crossed, older than 15 s, when the spread is more than 10% of the mid, or when the open
  interest is below 500. The snapshot of 2026-11-30 has no open interest field; the contract list has `open_interest` (the count of the day before). The code takes the snapshot field if it exists, else the
  contract list, and refuses when neither has it. The code never invents it.
- Control 6 a: at most one open option position. A second Buy decision (a position held or a buy order open) is refused BEFORE a contract is chosen, and the held contract is set only after the broker accepted the order, so a refused entry never replaces the contract of the exit and of the daily mark. The state at the start reads the option positions, our option orders (client id `fa-<date>-demo-SPYOPT-NNNN`) and the exercise notices (`GET /v2/account/activities?activity_types=OPEXC,OPASN`).
  Each list is read with no symbol filter (the filter for an option symbol is not documented) and found by the id prefix. A position that is not the net fill of our option orders refuses the start.
- Control 6 e: while a position is open, each loop marks it at its bid (zero with no bid) for the daily stop. A failed read of the option feed is logged, counts with the API errors (3 in a row end the run) and keeps the last mark. From the first loop of the last two trading days before the expiry (`alert_last_trading_days = 2` of the envelope), whatever the time, the run writes an `ALERT:` line to the screen and the journal in each loop; the last trading day comes from the market calendar (a holiday and an early close, for example 13:00, move it and the deadline). The run reads the calendar at its start (from 14 days before today to 45 days after it, so the last trading days before an expiry are known also on the expiry day; a calendar with no day before the expiry makes the ALERT due) and does not start when it cannot; if a later read fails, the line starts 6 calendar days before the expiry and says so. The program never sells to close after a stop or with a kill file present. Every 10 s the run reads the account positions: an option position that no order of ours made, or our position gone, is a stop of control 4.
  Every 5 minutes it reads the notices: one is a stop. The Alpaca paper account syncs these notices at the start of the next day, so a stop on a notice can come late.
- Facts of control 0 for options (`docs/DATA-SOURCES.md`): our plan has the Indicative Pricing Feed (not OPRA). On the expiry day, opening orders for SPY must go in before 15:30 New York (later ones are rejected, and working
  opening orders on expiring contracts are cancelled); closing orders are allowed, but Alpaca may cancel a working close and liquidate at market; do-not-exercise requests are before 15:00 New York. Step B never opens
  on the expiry day (control 6 d), and a person closes before 15:00 on the last trading day before it.
- The close (decision of Quality and Risk, G3, 2026-11-30: the program may sell to close before the deadline). Control 6 e says that a person closes before 15:00 on the last trading day before the expiry; the program may close earlier. The code sells to close where the
  demo rule sells, with a limit that is at least the bid (the bid rounded up to the cent; a day order), behind the same `--send`. The close needs a bid and a fresh quote that is not crossed and not older than 15 s (measured from the read of the snapshot); it does not test the spread and the open interest. The program does not close by itself at a time: a person still closes before the deadline.
- The order task `paper-spy-option-b` (`trading/algo/order-tasks.toml`) has the same pins as step A and `instrument = "option"`. Its first `--send` waits for the gate of the order code of step B. The expiry of an entry must be on or before its `end` (2026-12-31): from about 2026-12-10 the nearest expiry to 21 days is after the end, so there is no entry then.

## The engine follows the broker
With a paper broker the simulator position follows the broker. When an order of a decision ends (filled, cancelled, expired, rejected, or refused by the checks) with a filled quantity that differs from the simulator fill of that decision, the hook writes a journal line `{"kind": "paper_sync", ...}` with both quantities, and the engine moves its position and its cash to the broker (a `broker_sync` line in the engine journal). The price is the broker fill price for a stock fill that the simulator did not make, else the simulator price that is undone, else the mid. The program never sends an order to make the two agree. Example: a buy that the simulator filled and the broker cancelled unfilled leaves the engine flat, so the rule does not try to sell a position that the broker does not hold. A fill in the cancel race (the TTL cancel arrives after the broker filled) is synced the same way; the next buy is refused because the size check reads the broker position before each send. A dry run makes no sync.

## Trading window (`docs/QUALITY-STANDARDS.md` section 8, "Trading window")
- By default a paper strategy trades the full session. The envelope `[task]` has `earliest_new_york = "09:35"`, `no_new_position_after_new_york = "15:45"` and `latest_until_new_york = "15:55"`; the code compares them with constants.
- No order before 09:35. An order that opens or adds to a position (a buy; the code is long only) is refused from 15:45. A sell that closes or reduces our long may go until 15:55. Nothing from 15:55. All orders are day orders.
- On an early-close day (the broker calendar, `GET /v2/calendar` on the paper host) the last two times are 15 and 5 minutes before the close (for example 12:45 and 12:55 for a 13:00 close); 09:35 does not move. Each `--send` run reads the calendar at its start (step A: today; step B: the next 45 days) and does not start when it cannot, or when today is not in it.
- A task may have `flat_at_close = true`: between 15:45 and 15:55 the program sells our position with a limit at the bid (a day order, every 30 s while no sell is open; the cap of 10 holds; never after a stop or a kill). Default false: the position may stay overnight.
- A task without `latest_until` gets 15:55. A `latest_until` before 15:55 needs a non-empty `window_reason`, or `admit` refuses it. `--until` defaults to 15:55.
- One session is many firings, which never overlap, for example 09:35-11:40, 11:45-13:40 and 13:45-15:55. Each firing reads the open orders and positions before its first order and refuses to start while an order of the sleeve is open; the order counter and the cap of 10 a day come from the broker state.
- The cap of 10 orders a day is unchanged (a cancel counts). An order may need its own TTL cancel later, so a new order goes only when the order and that cancel both fit: at 9 the next order is refused. When an order is refused at the cap, the run stops as a planned stop, and `fa algo report` shows "cap reached" (9 or 10 of 10) with RISK PASS: reaching the cap is not a breach (only more than the cap is), so it does not block the next day.

## Admission, risk report and CLEARED (`docs/QUALITY-STANDARDS.md` section 8, "Automatic admission")
- The envelope `trading/algo/envelope.toml` (Quality and Risk owns it) holds the limits as data. `admit(task, envelope)` in `paper.rs` refuses a task with a field outside the envelope, an `end` in the past, or an `end` more than
  92 days after its `owner_word`. At each `--send` the run checks, after the session and entry guards and before any key is read: the envelope parses, each limit equals the constant of the code (`check_envelope_constants`;
  the envelope never widens a constant), and the named task is admitted. `cargo test` admits each task of `order-tasks.toml`, so a pull request with a task outside the envelope fails.
  `fa algo admit FILE` prints the result for each task: exit 0 all admitted, 1 any refused or no task in the file, 64 usage. The files of the envelope and of the tasks refuse an unknown key (`deny_unknown_fields`: for example `max_qty = 50` or `live = true`); `admit` also refuses an `owner_word` after today, a strategy that is not `demo`, and any task of the sleeve `dcf-stocks` (constant `SLEEVE_OWN_VALUE_STOPS` = false: the sleeve stop and the daily loss line use the account equity, not the own value of the sleeve). With `--order-task` the admission also runs in a dry run, before any key is read.
- `fa algo report --date D` reads the broker with GET only and writes no file. It prints the orders, fills, refusals and errors of that New York date against the envelope and the stops, and, when the journal of the day is on the machine, the simulator fill
  next to the broker fill and the spread paid against the decision mid. The last line is exactly `RISK PASS` or `RISK BREACH: <reasons>`. A report that cannot be made is a BREACH. Reasons: more than 10 orders in a day or 6 in 60 s;
  an order that is not a limit and day order, of another symbol, a put, over 1 share or 1 contract, or over 5% of the sleeve; a short; a daily loss over 2%; the equity 10% below the peak; an exercise or assignment notice; and (for today) a position that no order of ours made.
- A BREACH does not age. A breach of any date since the first order of ours blocks each start with `--send` (also the order task) until the file `trading/algo/CLEARED-<date>` of that date is on origin/main (`scan_dates`: every date from the first order to today; the file is asked for only on a date with a breach). The report reads 100 days of orders and 4 months of equity history. A cancel counts as an order: the cap of 10 a day counts the orders and the orders with the status `canceled`. The start reads the broker (GET) and the file like the kill file
  (`git fetch`, `git cat-file -e`; any error stops the run). Only Quality and Risk writes the file.

## Sleeves (envelope v2)
The envelope has `[[sleeve]]` tables. A sleeve has a name, a share of the paper account and its own limits; it only narrows the account limits. The code runs two: `spy-a` (1 SPY share, step A) and `spy-opt-b`
(1 long SPY call, step B), with 15% (`spy-a`) and 5% (`spy-opt-b`) of the account (constants `SLEEVE_STOCK`, `SLEEVE_OPTION`, `SLEEVE_STOCK_SHARE_PCT`, `SLEEVE_OPTION_SHARE_PCT`, compared with the envelope at each start). `dcf-stocks` is in the envelope, but the code
does not run it: `admit` refuses a task for a sleeve whose fields it cannot check.
- Each task of `order-tasks.toml` has a `sleeve`. `admit` checks the task against the account limits and the limits of its sleeve (the instrument, the symbols and the quantity, or the underlyings). `--order-task` also
  pins the sleeve to the `--instrument`.
- The client order id carries the sleeve: `fa-<date>-<sleeve>-<strategy>-<tag>-NNNN`. The old id of step A (`fa-<date>-demo-SPY-NNNN`) is read as the sleeve `spy-a`, so today's orders still count.
- The capital of every percent limit is the SLEEVE capital: the capital share of the sleeve times the account equity (decision of Quality and Risk, 2026-11-30, gate G3). The 5% cap of one order, the 10% and 15% position limits, the gross exposure and the 2% daily loss stop use it; the report uses it for the 5% cap too. So `spy-a` has 15% (one SPY share is inside 5% of it), and a 1,000,000 USD account gives the option sleeve 50,000 USD and a cap of 2,500 USD for a debit. Two limits stay at the account: the sleeve stop (10% from the peak of the account equity: the broker has no equity history for a sleeve) and the daily loss and the peak lines of the report. The gross exposure is that of the whole account.
- `fa algo report` groups the orders by the sleeve of their id and checks the caps, the order types and the sleeve limits for each sleeve. It prints a scorecard for each sleeve (`scorecard.rs`): the value of each day,
  the return since the sleeve start, the SPY total return over the same days with the same start capital, the difference, the largest fall from a peak, and the costs (the spread paid, from the journal if it is on the
  machine). The sleeve starts at its first fill; its start capital is its share of the account equity of that day. SPY prices come from the Alpaca daily bars (raw for the position, adjusted for dividends for the benchmark);
  an option is marked at its daily close of the indicative feed. It also prints the trading days since the start, the closed trades, and the lines "safety read due" (60 trading days or 15 closed trades) and "decision read due"
  (120 trading days and 30 closed trades). The scorecard is a measurement and never makes a BREACH. It makes no claim before the minimum counts of `docs/QUALITY-STANDARDS.md` section 8.

## Limits of use
- No live order. A live order needs a new owner approval and a review.
- A paper result is not evidence for a live result. A paper fill has no queue, no market impact, no regulatory fee and no depth.
- IEX quotes are not the NBBO. The NBBO is at least as good as the IEX quote, so a limit at the IEX touch is marketable.
- Step A allows SPY shares only. Step B allows 1 long SPY call (control 6 a to e) and waits for its gate.
- The sleeve capital is the capital share of the sleeve times the equity of the paper account. The write-up limits (exit price, spread and fees) are for a person, not for this code.
- The two sleeves cannot run at the same time. They share the STOP file and the simulator files of the day (`demo-inputs.jsonl`, `demo-journal.jsonl`, `demo-summary.json`: a new run moves the old files aside), the request budget of the key, and the rule that an open order of another process stops a run. Run one sleeve, end it, then run the other.
- A run is a pipe test and a cost measurement. It does not show an edge.

## Known items kept open
- The warm-up uses the last-trade closes of the one-minute bars, and the live input is the mid of the quote: a change of basis. The first decision can therefore come at the first live quote (a jump between the last bar close and the mid looks like a move). Quality and Risk holds this open for after G3. No fix now.
- A restart on the same day resets the simulator max loss to 0 (the broker day loss stop reads the fills from the broker).
- The percent limits that use the account (the sleeve stop and the daily loss of the report) are not the limits of one sleeve: the broker has no equity history for a sleeve. The report's daily loss and the sleeve peak use the account equity until the ticket `T-20261130-scorecard-sleeve-history` gives each sleeve its own value (before `dcf-stocks` starts).
- The gross check adds the positions of the whole account and compares the sum with 100% of the SLEEVE capital. So it can refuse an entry of `spy-opt-b` when other sleeves hold positions. Quality and Risk accepts this (it is stricter, not looser).

## Backtest: none applies, because the demo rule is a pipe test with no claim of return, and the paper fills are a forward measurement of costs.

## Controls of `docs/QUALITY-STANDARDS.md` section 8
| Control | Code | Named test |
|---|---|---|
| 0 Terms | `docs/DATA-SOURCES.md`, section "Alpaca paper trading" | No test: a document |
| 1 Endpoint | `paper.rs`: `PAPER_HOST`, `paper_url`, `host_is_paper`, `RealTransport::send`; `mapcheck` `Client::no_redirect` | `host_is_compared_exactly_and_the_url_is_built_from_the_constant`, `a_base_url_setting_never_changes_the_order_host`, `a_redirect_is_not_followed_and_the_order_is_not_sent_again`, `no_redirect_client_follows_no_redirect_over_real_http` |
| 2 Keys | `paper.rs`: `PaperKeys::read`, `choose_mode`, `check_order_host`, `check_send_permission`, `check_order_task`, `parse_paper_account`, `ny_hours_gate`; `cli.rs`: `plan_mode`, `clock_gate` | `only_the_paper_variables_are_read`, `without_send_or_without_keys_no_request_is_possible`, `without_send_the_mode_is_a_dry_run_even_when_the_paper_keys_are_set`, `send_makes_a_transport_only_on_an_order_host_with_keys`, `send_is_refused_in_a_claude_code_or_cloud_session`, `send_needs_the_order_host_file_with_this_host_name`, `the_inside_the_repo_check_resolves_dots_symlinks_and_relative_paths`, `the_account_check_refuses_a_bad_account_before_any_order`, `a_secret_in_an_error_text_is_taken_out`, `without_the_paper_keys_the_start_gate_uses_the_new_york_hours_and_no_request`, `the_committed_order_task_file_has_the_one_approved_entry`, `a_session_send_is_refused_without_the_task_name_or_with_other_arguments_or_after_the_end_date`, `on_the_laptop_the_order_host_file_rule_stays_with_or_without_the_task`, `the_approved_task_in_a_session_reaches_the_account_check_and_other_commands_make_no_request`, `the_order_task_sends_only_from_a_scheduled_firing` |
| 3 Limits | `paper.rs`: `LIMITS`, `check_order` | `the_limit_constant_is_the_paper_table`, `each_limit_refuses_and_a_missing_fact_refuses`, `the_hook_reads_the_account_for_each_order_and_refuses_when_it_cannot` |
| 4 Stops | `paper.rs`: `PaperHook::stop`, `cancel_all`, `Drop`, `poll`; `engine.rs` | `the_stop_cancels_open_orders_keeps_the_position_and_sends_no_new_order`, `a_loss_stop_through_the_engine_keeps_the_broker_position`, `the_broker_loss_stop_asks_the_engine_to_stop`, `a_send_run_with_the_kill_file_makes_no_post`, `the_cancels_at_a_stop_skip_the_budget_and_the_error_count`, `an_exit_with_no_stop_cancels_the_open_orders`, `a_restart_keeps_the_day_pnl_from_the_journal`, `a_refused_start_with_an_open_order_that_is_not_ours_sends_no_cancel`, `a_stop_cancels_only_the_orders_that_this_program_sent`, `a_position_that_is_not_ours_refuses_the_start_and_sends_and_cancels_nothing`, `the_committed_kill_file_refuses_an_order_and_stops_a_run_at_its_next_input`, `the_committed_kill_file_flattens_and_stops_like_the_stop_file`, `live_also_stops_at_the_second_kill_file_while_it_waits`, `order_task_options_and_the_kill_file_of_the_repo`, `the_kill_file_on_origin_main_stops_a_run_and_any_error_stops_it_too`, `the_real_git_runner_sees_a_kill_file_committed_to_main_and_a_missing_origin`, `a_kill_file_that_cannot_be_checked_counts_as_present`, `an_order_task_run_refuses_each_free_option`, `an_order_of_another_process_between_the_start_and_the_send_stops_the_run_and_is_not_adopted`, `a_refused_client_id_stops_the_run_and_the_existing_order_is_not_adopted`, `the_journal_tee_takes_out_a_key_and_an_account_number_itself`, `the_sleeve_peak_comes_from_the_broker_history_and_a_missing_history_refuses` |
| State at the start | `paper.rs`: `read_broker_state`, `parse_our_orders`, `check_position_is_ours`, `dry_state_report`, `GetOnly`; `source.rs`: `parse_minute_bars`, `warm_up_closes`; `demo.rs`: `warm_up` | `the_counter_the_cap_and_the_next_id_come_from_the_broker_when_the_journal_is_empty`, `the_day_loss_stop_uses_the_fills_at_the_broker`, `a_position_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_sell_it`, `a_full_page_of_orders_refuses_because_the_list_may_be_cut`, `a_dry_run_reads_the_state_with_get_only_and_prints_a_summary_without_the_account_number`, `minute_bars_give_the_last_20_completed_closes_oldest_first`, `the_warm_up_is_one_read_on_the_data_host_with_the_bars_path_and_never_pages`, `a_warm_up_window_lets_the_first_minute_change_decide`, `a_warm_up_from_bars_lets_a_chunk_decide_at_the_first_minute_change`, `a_start_position_can_be_sold_by_the_rule_and_long_only_stays` |
| 5 Duplicates, errors | `paper.rs`: `next_id`, `accept_reply`, `verify_order`, `apply_fill` | `client_order_ids_are_unique_short_journaled_and_never_repeated`, `a_failed_send_reads_the_order_by_its_client_id_and_never_retries`, `three_api_errors_in_a_row_end_the_run`, `one_failed_send_counts_once_in_the_error_count`, `a_reply_that_does_not_match_the_request_marks_the_order_failed_and_stops_the_run`, `a_filled_quantity_above_the_order_or_negative_or_not_whole_is_refused`, `a_reply_with_no_id_is_read_by_the_client_id_so_no_open_order_is_untracked`, `a_status_read_for_another_order_or_with_a_bad_fill_stops_the_run`, `a_status_read_that_falls_from_filled_1_to_filled_0_is_refused_and_stops_the_run` |
| 6 Caps | `paper.rs`: `check_order`, `Budget` | `orders_are_day_limit_orders_with_the_quote_as_the_limit`, `no_option_and_no_other_symbol`, `no_margin_the_order_value_must_be_inside_the_cash`, `at_most_six_orders_a_minute_and_ten_a_day_and_the_budget`, `the_ten_a_day_cap_counts_the_orders_at_the_broker` |
| 6 a (option) | `option.rs`, `paper.rs`: `check_order` (option branch), `read_option_state`, `option_account_checks` | `control_6_a_one_long_call_only_one_position_no_put_no_short_no_second_contract`, `a_second_entry_while_a_position_is_open_is_refused_through_the_hook`, `a_call_of_ours_from_an_earlier_day_is_continued_and_the_rule_may_close_it` |
| 6 b (option) | `paper.rs`: `check_order` (value x 100) | `control_6_b_the_max_loss_is_the_debit_times_100_and_must_be_inside_the_cap_and_the_cash` |
| 6 c (option) | `option.rs`: `check_entry_quote`, `check_exit_quote`, `cents_down` | `control_6_c_each_quote_refusal_sends_nothing_and_says_why`, `control_6_c_each_quote_test_refuses`, `a_close_needs_a_bid_and_a_fresh_uncrossed_quote_only` |
| 6 d (option) | `option.rs`: `choose_contract`, `expiry_window` | `the_expiry_is_the_nearest_to_21_days_inside_7_to_45_and_the_strike_is_the_nearest_to_the_quote`, `the_expiry_choice_and_the_window_of_control_6_d`, `step_b_buys_one_call_nearest_21_days_at_the_money_with_a_limit_at_the_ask` |
| 6 e (option) | `option.rs`: `alert_line`, `mark_bid`; `paper.rs`: `option_poll`, `option_account_checks` | `the_alert_starts_at_noon_on_the_last_trading_day_before_the_expiry`, `control_6_e_the_alert_starts_at_noon_the_day_before_the_expiry_and_repeats_in_each_loop`, `control_6_e_a_position_that_no_order_of_ours_made_and_a_notice_are_stops`, `control_6_e_the_daily_stop_marks_a_long_option_at_its_bid_and_at_zero_with_no_bid` |
| Step B other controls | `paper.rs` | `the_sell_rule_closes_the_call_with_a_limit_at_the_bid_and_a_wrong_reply_symbol_stops_the_run`, `the_kill_file_the_other_process_and_the_cap_apply_to_the_option_branch`, `a_dry_run_of_step_b_names_the_contract_makes_no_order_request_and_previews_the_checks` |
| Admission | `paper.rs`: `admit`, `admit_send`, `check_envelope_constants`; `cli.rs`: `plan_mode_with`, `admit_command` | `every_committed_task_is_admitted_by_the_committed_envelope`, `a_task_outside_the_envelope_is_refused_for_each_field`, `the_code_refuses_to_start_when_a_limit_of_the_envelope_and_of_the_code_differ` |
| Sleeves, scorecard | `paper.rs`: `sleeve_of_cid`, `is_our_id`, `admit`; `scorecard.rs` | `the_client_id_carries_the_sleeve_and_the_old_id_of_step_a_still_counts`, `the_report_names_the_sleeve_of_each_id_and_prints_the_scorecard_and_the_reads`, `a_stock_sleeve_is_valued_each_day_and_compared_with_spy`, `an_option_sleeve_uses_the_option_close_and_counts_closed_trades`, `the_safety_and_the_decision_reads_come_from_the_size_of_the_record` |
| Risk report, CLEARED | `paper.rs`: `fetch_report_data`, `evaluate_report`, `breach_gate`; `cli.rs`: `report_command`, `breach_start_gate`, `remote_file_exists` | `the_report_passes_a_clean_day_and_prints_the_pairs_and_the_spread_paid`, `the_report_breaches_for_each_reason`, `a_breach_blocks_the_start_until_the_cleared_file_is_on_main_and_an_unreadable_file_blocks_too`, `the_report_data_is_read_with_get_requests_only_and_our_orders_are_found` |
| Gate G3 of step B | `paper.rs`: `option_entry`, `decision_option`, `count_cancel`, `scan_dates`, `admit`, `sleeve_capital`; `option.rs`: `rank_contracts`, `MarketCalendar`, `alert_line`, `cents_up`; `alpaca.rs`: `contracts_url`; `cli.rs`: `plan_mode_with`, `warm_up_outcome` | `a_refused_second_buy_never_replaces_the_held_contract`, `a_buy_that_the_broker_refuses_does_not_set_the_contract`, `a_cancel_counts_toward_the_ten_a_day_cap_at_run_time`, `the_cancels_of_a_stop_and_of_an_earlier_run_of_the_day_count_too`, `the_report_counts_a_cancel_as_an_order`, `the_alert_starts_at_the_first_loop_of_the_last_two_trading_days_whatever_the_time`, `a_holiday_and_an_early_close_move_the_last_trading_day_and_the_deadline`, `control_6_e_a_holiday_moves_the_alert_and_an_early_close_moves_the_deadline`, `an_entry_needs_the_market_calendar_a_trading_day_for_the_expiry_and_an_expiry_inside_the_task`, `a_breach_blocks_the_start_until_the_cleared_file_is_on_main_and_an_unreadable_file_blocks_too`, `the_task_file_and_the_envelope_refuse_an_unknown_field`, `a_task_with_a_future_owner_word_an_unknown_strategy_or_no_task_is_not_admitted`, `an_order_task_is_admitted_in_a_dry_run_too_before_any_key_is_read`, `the_contract_list_stays_on_the_paper_host_whatever_the_base_url_setting_says`, `the_strike_is_the_nearest_whose_debit_is_inside_the_cap_and_which_passes_control_6_c`, `the_percent_limits_use_the_sleeve_capital_not_the_account`, `the_option_fills_of_the_journal_carry_the_multiplier_and_the_stock_fills_stay_out`, `the_age_of_an_option_quote_is_measured_from_the_read_of_the_snapshot`, `a_failed_read_of_the_option_feed_is_logged_counts_as_an_api_error_and_never_sets_the_mark_to_zero`, `a_failed_warm_up_stops_a_broker_run_and_never_leaves_a_start_price_of_the_premium`, `a_dry_run_buy_of_one_share_gives_a_day_pnl_of_the_price_move_only`, `a_send_buy_of_one_share_filled_at_p_with_a_later_mid_m_gives_a_day_pnl_of_m_minus_p_only`, `m06_our_stock_orders_of_the_day_count_in_the_cap_of_the_option_sleeve`, `m16_a_quantity_that_differs_from_ours_on_our_own_contract_is_a_stop_and_refuses_the_start`, `m19_two_option_positions_at_the_start_refuse_the_run_even_when_one_is_ours`, `m18_and_m20_the_option_flag_and_the_capital_share_range_are_checked` |
| 7 Log | `paper.rs`: `PaperHook::log`, `write_pairs`, `journal_path` | `the_order_journal_is_under_the_ignored_folder_and_each_line_has_the_time`, `each_journal_line_is_also_printed_with_the_prefix_and_without_a_key_or_an_account_number` |
| 8 Shorts | `paper.rs`: `check_order` (sell branch); `engine.rs`: `long_only` | `a_sell_that_makes_the_position_negative_is_refused`, `long_only_rejects_a_sell_that_makes_the_position_negative` |
| Tripwire | `source.rs` | `no_order_code_in_the_repo`, `the_tripwire_catches_planted_forms` |

## Records
A-155 (simulator fill rule), A-156 (order caps), A-157 (limit price), A-158 (step B choices: 21 days, at the money, the exit rule).

## Code and command
`rust/src/trading/algo/`. Command: `fa algo run --strategy demo --symbol SPY --broker alpaca-paper [--instrument stock|option] [--send [--order-task NAME]]`; `fa algo admit FILE`; `fa algo report --date D`.
Tests: `cargo test --manifest-path rust/Cargo.toml --locked algo`.
