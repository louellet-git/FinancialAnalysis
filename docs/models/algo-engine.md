# Model: algo engine and its paper broker (`fa algo`)

Updated: 2026-11-30 (gate G3 of step B; G5, the sleeves at the same time). Commit: of the pull request "step B, admission and risk report" (set at the merge).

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
- The account stop (10% below the peak of the account equity) refuses a run at its start. The peak is the largest of: the equity now, the largest equity of the broker history of the last month, and the local peak file. The sleeve stop of each sleeve is in "The sleeves run at the same time".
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

The chunks. The firing runs the command in chunks of at most 9 minutes (`--until` now plus 9 minutes, up to the end of the firing; the last firing of the day ends at 15:55), one after the other. The firings of one sleeve never overlap; the sleeves run at the same time (G5), each in the full session: for each sleeve 09:35 to 11:40, 11:45 to 13:40 and 13:45 to 15:55 New York. Each chunk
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
- Control 6 e: while a position is open, each loop marks it at its bid (zero with no bid) for the daily stop. A failed read of the option feed is logged, counts with the API errors (3 in a row end the run) and keeps the last mark. From the first loop of the last two trading days before the expiry (`alert_last_trading_days = 2` of the envelope), whatever the time, the run writes an `ALERT:` line to the screen and the journal in each loop; the last trading day comes from the market calendar (a holiday and an early close, for example 13:00, move it and the deadline). The run reads the calendar at its start (from 14 days before today to 45 days after it, so the last trading days before an expiry are known also on the expiry day; a calendar with no day before the expiry makes the ALERT due) and does not start when it cannot; if a later read fails, the line starts 6 calendar days before the expiry and says so. The program never sells to close after a stop or with a kill file present. Every 10 s the run reads the account positions: an option position that no order of ours made, or our position gone, is a stop of control 4. One exception (2026-12-02): when a filled sell of today with the sleeve's prefix covers our position (the close of the close-only firing in another container), the run ends as a planned stop that names that client id, not a breach.
  Every 5 minutes it reads the notices: one is a stop. The Alpaca paper account syncs these notices at the start of the next day, so a stop on a notice can come late.
- Facts of control 0 for options (`docs/DATA-SOURCES.md`): our plan has the Indicative Pricing Feed (not OPRA). On the expiry day, opening orders for SPY must go in before 15:30 New York (later ones are rejected, and working
  opening orders on expiring contracts are cancelled); closing orders are allowed, but Alpaca may cancel a working close and liquidate at market; do-not-exercise requests are before 15:00 New York. Step B never opens
  on the expiry day (control 6 d), and a person closes before 15:00 on the last trading day before it.
- The close (decision of Quality and Risk, G3, 2026-11-30: the program may sell to close before the deadline). Control 6 e says that a person closes before 15:00 on the last trading day before the expiry; the program may close earlier. The code sells to close where the
  demo rule sells, with a limit that is at least the bid (the bid rounded up to the cent; a day order), behind the same `--send`. The close needs a bid and a fresh quote that is not crossed and not older than 15 s (measured from the read of the snapshot); it does not test the spread and the open interest. The program does not close by itself at a time: a person still closes before the deadline.
- The close window of 6 e (change of 2026-12-02, ticket T-20261202-option-close-early). The program close of 6 e starts one trading day earlier than before. T is the last trading day
  before the expiry (`MarketCalendar::last_before`), and T-1 is the last trading day before T. The window opens at 30 minutes before the deadline of T-1 (14:30 on a normal day, 11:30 when T-1
  closes at 13:00; each day has its own deadline), and it stays open on T, on the days after T and on the expiry day (`option.rs`: `close_window_from`, `program_close_due`). If the calendar
  has no T-1, the window starts 5 calendar days before T (all day); if it has no T, 7 days before the expiry. Both are early on purpose: the program only closes, so an early start costs
  nothing on paper. The entry refuses an expiry whose window is open already (`option_entry`). With the rule of 7 to 45 days this cannot happen on a real calendar, and a test keeps it.
  The window of the session stays: no order from 15:55. The ALERT starts at the first loop of T-1, as before.
- The report (`evaluate_report`): a call of the option sleeve that is still held at the end of a date D on which its window was open (D is the date of T-1 or later) is a BREACH: "6 e: the call
  <symbol> is still held at the end of <D>, inside its close window (expiry <E>): close it before the expiry". The position at the end of D comes from the ledger (`held_options_at_end`: the orders,
  the broker events and the adjustments dated up to D), so it is right for a past date too. `fetch_report_data` reads the market calendar (`GET /v2/calendar`); if the read fails, the window
  counts from 7 days before the expiry and the text says so (fail closed).
- Two processes of the sleeve (change of 2026-12-02). The main loop (the option firing, 13:45 to 15:55) and the close-only firing (`fa algo run ... --close-only`, below) can run at the same
  time in two containers. They share no disk, so the broker is the only common truth. (a) Neither process sends a close while an order of the sleeve is open at the broker: before each
  program close it reads the open orders and the orders of today (`close_precheck`) and waits when one that it does not track is open. (b) The first program close of a day for the sleeve has the
  client id `fa-<date>-<sleeve>-<strategy>-<tag>-0000` (`fixed_close_id`; the counter 0000 is never made by `next_id`), the same in both processes, with the sleeve prefix so the ledger counts it.
  The broker refuses a second POST of the id (HTTP 422). The process reads the order by its client id; if it is a sell of the same contract, the journal says "another process sent the close", the
  refusal is not an API error and not a stop, and the order does not count in `orders_today` twice. A later close of the day (after a cancel) takes a counter id. A reprice (PATCH) keeps its
  rule: a new client id of the sleeve. While the program close sends, an open sell of the same contract from another process is a wait (not the stop "another process may be running"); an
  open BUY of another process stays a stop.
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
  `fa algo admit FILE` prints the result for each task: exit 0 all admitted, 1 any refused or no task in the file, 64 usage. The files of the envelope and of the tasks refuse an unknown key (`deny_unknown_fields`: for example `max_qty = 50` or `live = true`); `admit` also refuses an `owner_word` after today, a strategy of no sleeve of the code (`demo` for spy-a and spy-opt-b, `targets` for dcf-stocks only), and a task of `dcf-stocks` while `SLEEVE_OWN_VALUE_STOPS` is false (it is true since S3: the run and the report stop each sleeve on its own value). With `--order-task` the admission also runs in a dry run, before any key is read.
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
- The capital of every percent limit is the SLEEVE capital: the capital share of the sleeve times the account equity (decision of Quality and Risk, 2026-11-30, gate G3). The 5% cap of one order, the 10% and 15% position limits, the gross exposure and the 2% daily loss stop use it; the report uses it for the 5% cap too. So `spy-a` has 15% (one SPY share is inside 5% of it), and a 1,000,000 USD account gives the option sleeve 50,000 USD and a cap of 2,500 USD for a debit. Since S3 the sleeve stops of the run AND of the report use the sleeve's own value (`sleeve_stop_numbers`: its start capital plus its own P&L; 2% of its value at the previous close; 10% of its own peak value). The account stops stay on the account (the daily loss on the sum of the capitals of the 3 running sleeves, 40%; 10% from the peak of the account equity). The gross exposure is that of the whole account.
- `fa algo report` groups the orders by the sleeve of their id and checks the caps, the order types and the sleeve limits for each sleeve. It prints a scorecard for each sleeve (`scorecard.rs`): the value of each day,
  the return since the sleeve start, the SPY total return over the same days with the same start capital, the difference, the largest fall from a peak, and the costs (the spread paid, from the journal if it is on the
  machine). The sleeve starts at its first fill; its start capital is its share of the account equity of that day. SPY prices come from the Alpaca daily bars (raw for the position, adjusted for dividends for the benchmark);
  an option is marked at its daily close of the indicative feed. It also prints the trading days since the start, the closed trades, and the lines "safety read due" (60 trading days or 15 closed trades) and "decision read due"
  (120 trading days and 30 closed trades). The scorecard is a measurement and never makes a BREACH. It makes no claim before the minimum counts of `docs/QUALITY-STANDARDS.md` section 8.

## The sleeves run at the same time (G5, design accepted by Quality and Risk 2026-11-30)
The sleeves `spy-a` and `spy-opt-b` run in firings at the same time on the one paper account, each in its own process (`paper.rs`: `read_sleeve_state`, `read_order_history`, `ledger_orders`, `reconcile`).
- The sleeve ledger. The position of a sleeve is the net of the fills of its own orders, found by the client id prefix `fa-<date>-<sleeve>-` (the old step A form `fa-<date>-demo-SPY-` is `spy-a`, `fa-<date>-demo-SPYOPT-` is `spy-opt-b`). The code reads the whole order history from `LEDGER_FROM` (2026-11-01) in pages of 500, each order once by its id; a read that fails, or a full page that brings no new order, is an error (fail closed). The option ledger is by option symbol. The known sleeves are `KNOWN_SLEEVES` (spy-a, spy-opt-b, dcf-stocks); the envelope must have exactly these.
- The reconcile. For each symbol of the account, the broker total equals the sum of the ledgers of all known sleeves, and no sleeve is short. Any difference (for example a position that a person made, with no prefix, or a position of ours that a person closed by hand with no adjustment row) is "position not ours": no sleeve starts, and `fa algo report` has a BREACH line for today until `CLEARED-<date>` is on main. The start checks it each time, also after a CLEARED file: the difference must be gone.
- The broker events (`build_ledger`, `read_option_events`). The code reads the account activities `OPEXP` (expiry), `OPEXC` (exercise) and `OPASN` (assignment) of the whole history and gives each to the one sleeve that holds the contract at the end of its date: the contract leaves that sleeve (an exercise of a call also gives it 100 shares of the underlying for each contract, at the strike). No file row is needed, so the ledger balances after an expiry, an exercise or an assignment. An event of a contract that no sleeve holds is not ours; two sleeves that hold it, or an event with no symbol or no quantity, is an error (fail closed). These events are also the notices of control 6 e (an `OPEXP` is one now): a notice of the last 7 days refuses the start of the option sleeve and stops its run.
- The adjustments (`trading/algo/adjustments.toml`, `parse_adjustments`, `build_ledger`). One `[[adjustment]]` for each manual close that a person made outside the program: `date`, `sleeve`, `symbol`, `qty` (positive: removed from the sleeve), `reason`, `by_whom`; no price and no broker id; an unknown field is refused. From its date the row removes `qty` from the sleeve's ledger. A negative row, or a row larger than the sleeve's position at the end of its date (it would make the sleeve short), is an error (fail closed). The adjusted ledgers must equal the broker total (the reconcile). The rows are append-only, only the Head of Quality and Risk merges a change, and the code reads the file from origin/main (git fetch, like `KILL` and `CLEARED`; any error stops), not from the checkout. The P&L of a row is the removed quantity at the daily close of its date. `fa algo report` prints each row of its date ("valued at the close of <date>").
- Long only by sleeve. The position of the checks is the sleeve's own (its ledger at the start plus the fills of this run). A sell of sleeve A is refused when A's own position minus A's open sells is below the quantity, even when the broker total is enough: A never sells B's shares. If the broker total is below the sleeve's position, the position is not known and the order is refused.
- Opposite orders. Before each send the run reads the open orders of all sleeves. An order opposite to an open order of another sleeve in the same symbol is not sent: it waits (a `paper_wait` journal line; the run goes on). If the broker still refuses it as a possible wash trade (HTTP 403, "wash trade"), it is a refusal of that order, not an API error, and it does not count toward the 3 errors.
- The other-process check. An open order of another known sleeve is expected. An open order with no known prefix stops the sleeve's run (each sleeve reads it, so all stop). An open order or an order of today of the sleeve itself that this process did not send stops it (two processes of one sleeve). At the start, an open order of the sleeve itself (an earlier firing) refuses the start.
- By sleeve: the open-order check, the cap of 10 orders a day (an order goes only when it and its possible cancel fit; the stock orders of `spy-a` no longer count in the cap of `spy-opt-b`), the size, the daily loss stop (2% of the sleeve capital, from the sleeve's own fills and marks) and the sleeve stop: a fall of 10% of the sleeve capital from the peak of the sleeve P&L (the cash flows of all its fills, events and adjustments plus its position at the mark: the broker mark of a stock, the bid of a call, also at the start). The peak (M1 of the risk review of G5) is rebuilt at each start from the broker history that the start reads: the sleeve's own fills in time order, the held quantity marked at each daily close (daily bars of the data host); the peak is the largest of those values, 0, the local file `paper-sleeve-<sleeve>-pnl-peak.json` and the P&L now. A failed read of the closes refuses the start (fail closed), and so does a start with fills and no source of the closes (the default of `PaperHook::new`; `fa algo run` and `fa algo close` set the source). The run writes the file when the peak rises and at the finish; the peak never goes to the data store. A sleeve stop stops that sleeve only.
- On the sum (the account): the gross exposure and the cash (as before), the account daily loss stop (M2 of the risk review: its base is the SUM of the capitals of the sleeves that run, 15% + 5% + 20% = 40% of `last_equity` since S3 (spy-a, spy-opt-b and dcf-stocks), so the stop is a loss of more than 2% of that sum, 0.8% of `last_equity`; `RUNNING_SHARE_PCT`; the report uses the same base; the start refuses when `last_equity` is not readable; each run reads the account every 30 s and before each order) and the account stop (10% below the peak of the account equity, at the start). The account stops, KILL and a BREACH stop all sleeves.
- The request budget is in the envelope: `caps.max_requests_per_minute_per_sleeve` (60 since S3; constant `REQUESTS_PER_MIN_PER_SLEEVE`); the known sleeves together stay inside the 200 a minute of the account (source: `docs/DATA-SOURCES.md`, "Request limit of the Trading API"). Each process checks its own share (`--poll-secs` and the budget of the trading requests). The reads of the option feed (the contract list, each chunk of snapshots, the quote of a close and the bid at the start), the read of the daily closes and the calls at a stop count in it; a call at a stop does not wait for it.
- A stop keeps the sleeve's own position (its ledger), not the broker total of all sleeves; the journal line has both (`position_kept_qty`, `broker_total_qty`).
- Local files: the simulator files of a day carry the sleeve (`demo-<sleeve>-inputs.jsonl`, `demo-<sleeve>-journal.jsonl`, `demo-<sleeve>-summary.json`, and the replay files); the order journal was already one for each sleeve. The STOP file stays one: it stops every sleeve on that machine.
- 6 e by the program (decision of Quality and Risk, 2026-11-30; window one trading day earlier since 2026-12-02): from 14:30 New York of T-1, the trading day before the last trading day before the expiry (30 minutes before the deadline of T-1; on an early close the deadline is one hour before the close, so from 11:30 for a 13:00 close), through all of the last trading day, also after the deadline of 15:00, and at any time of the expiry day, the option sleeve sells its call to close by itself, whatever the signal, with ONE working day order: a limit of at least the bid, no cancel after 30 s, so the cap is not spent. At most every 5 minutes its limit follows the bid by a replacement (`PATCH /v2/orders/{id}`, a new client id of the sleeve's prefix). Each replacement counts as an order in the cap (section 8 control 6: "a cancel or a replacement counts as an order"), and it goes only when 2 orders of the cap are free (itself and one for a person's close); else the program holds its last order at its limit. A PATCH that fails or has no clear reply (for example a timeout) is followed by a read of the replacement by its new client id, as after a failed POST: if it exists it is adopted and tracked, and the same id is never sent again; if the broker has none, the old order works on at its old limit and the journal has the failed reprice; any other answer stops the run (the state of the order is not known).
- The replace chains (`follow_replace_chains`). A replacement is a new order with a new id; its `replaces` names the order that it replaces (whose `replaced_by` names it back). The documentation does not say whether a replacement of a partly filled order carries the earlier fills (read 2026-11-30). The quantity says it: in a chain of total `Q` with fills `F` before an order, the order carries `max(0, F - (Q - qty))` of them. Each order is rewritten to its own fills before the ledger, the orders of a sleeve and the report read it, so each fill counts once. A chain whose fields do not agree, or a `replaces` of an order of ours that is not in the history, is an error (fail closed). The window of the session still holds (no order from 15:55; the run's stop then cancels the order). Never after a stop or a kill. The ALERT stays, and the person's deadline of 15:00 stays as the backstop. The engine follows the fill.

## `fa algo run --close-only`: the close-only firing of the option sleeve
`fa algo run --strategy demo --symbol SPY --broker alpaca-paper --instrument option --poll-secs 5 --until 15:55 --send --order-task paper-spy-option-b --close-only` (the arguments of the task; `cli.rs`: `close_only_run`;
`paper.rs`: `PaperHook::with_close_only`, `close_only_run`, `close_only_tick`, `CloseOnlyEnd`). It is a separate firing that closes the held call, so a missed close of the main loop cannot let the broker exercise it.
It is not `fa algo close` (that stays a close by a person, never from a scheduled firing).
- It keeps every check of a `--send` run: the kill files (local and on origin/main), the admission of the task and the envelope before any key, the order host or session rule, the sleeve lock, the market
  clock, the reconcile at the start (the ledger of the sleeves against the broker; a notice, an account stop or a sleeve stop refuses the start), the 10 orders a day cap, the journal. It does not start
  the engine, the simulator or the warm-up.
- The breach start gate is NOT applied (decision of the builder, for Quality and Risk to confirm): a close only lowers the risk, and the new BREACH of the report (a call held at the end of T-1) would
  otherwise block the very run that must close it on T. The run prints the result of the gate ("a normal start would be refused: ...") and goes on.
- An open order of the sleeve at the start does not refuse a close-only run (it is the close of the main loop). A normal run still refuses (`start refuses a held position, open orders ...`).
- Behaviour: no option held: it prints "close-only: the sleeve spy-opt-b holds no option" and exits 0 (no order request). A call is held and the close window opens later today, before `--until`: the run waits
  for it (no request while it waits; the local kill file ends the wait; the kill file on origin/main is read at each start, so the firing, which runs in chunks of 9 minutes, reads it at each chunk), so one firing at 11:35 covers T-1 (14:30, or 11:30 on an early close) and all of T. The main loop and the close-only firing must run on two machines (two cloud containers): on one machine the sleeve lock makes the close-only run wait 60 s, then refuse. Limits (gate of Quality and Risk, 2026-12-02): only the first close of a day has the fixed client id, so only it is atomic at the broker; a later close (after a refusal or a cancel) has a short race window between the read of the open orders and the POST, which the read and `same_view_as_broker` guard (a low risk on paper). A failed read of the calendar makes the report count the window from 7 days before the expiry (fail closed); it does not block the close-only run. The window
  opens on a later day or after `--until`: one line (it names the date and time at which the window opens) and exit 0. The window is open: the gated program close of 6 e (`program_close_step`: the same working day order, a limit of at least the bid, a reprice every 5 minutes at most)
  until the call is closed or `--until`. It prints `CLOSE FILLED: ...` (exit 0), `CLOSE NOT FILLED: ...` (exit 1; the working order stays at the broker and ends itself at the close of the day) or
  `CLOSE REFUSED: <reason>` (exit 1: a kill file, a stop, the cap of the day, a failed read). If the call is gone from the account and no notice exists, another process closed it: CLOSE FILLED. With a notice
  it is CLOSE NOT FILLED (a person reads the account).
- It never sends an order that opens or adds. `submit`, the one place that every order passes, refuses in this mode each order that is not a sell of an option contract (`close-only run: only a sell to close ...`).
- When an order of the sleeve is open at the broker and this run did not send it (the working close of the main loop), the run takes it over if it is a limit day sell of the held call with no fill
  (`adopt_foreign_close`): it polls it and reprices it. Otherwise it waits. The rules of the two processes are in the bullet "Two processes of the sleeve" above.
- A dry run of a close-only firing is not built: `--close-only` needs `--send`. The loop checks of the main run (the daily stop with the mark, the alert) do not run here: the run only closes.

## `fa algo close`: a close by a person
`fa algo close --order-task NAME --send [--after-kill]` closes the position of the sleeve of the task; without `--send` it is a dry run that reads with GET only (the transport refuses any other method) and prints what it would send (`cli.rs`: `close_command`, `parse_close_opts`, `close_kill_gate`; `paper.rs`: `check_close_permission`, `PaperHook::with_close`, `close_send`, `close_poll`, `close_finish`, `check_close_quote`).
- Who: a person runs it by hand, never a scheduled firing (`CLAUDE_CODE_ENTRYPOINT=remote_trigger` is refused, also for a dry run). `--send` keeps the rule of a run: never in a Claude Code or cloud session, and it needs the order host file.
- What: it only sells. The stock sleeve sells at most its own ledger position; the option sleeve sells to close the held call, or, when it holds no call, the shares of the underlying that an exercise gave its ledger (a stock sell of at most those shares; the broker total is read again before it). Never a buy, never more than the ledger position. The limit is at least the bid (`cents_up` of a fresh quote that is not crossed: at most 10 s old for the stock, the quote tests of a close for the call), a day order, with the client id `fa-<date>-<sleeve>-close-<tag>-NNNN`, so the sleeve's ledger keeps balancing and a run of the sleeve counts it.
- The same checks as a run: the paper host constant, the paper keys, the task in `order-tasks.toml` and its admission (the envelope check before any key is read), the reconcile at the start, the journal of the sleeve and its client ids, the market clock and calendar, the trading window, the open orders of the account.
- Stops: it may run after a sleeve stop or an account stop (that is when a person closes; the start writes a note). A kill file (the STOP file of the machine, `trading/algo/KILL` of the checkout, or KILL on origin/main) refuses it unless `--after-kill`; the journal line `paper_close_start` records the flag and a note goes with the order. It does not read the breach gate (a close reduces the risk). An expiry, exercise or assignment notice does not refuse it (decision of Quality and Risk, 2026-11-30): after a notice a person closes what the event left. The notice is named in a start note, in the journal line of the order (`after_notices`) and in a note of the report ("closing order ... by a person after the broker notice(s) ..."). A notice still refuses the start of a run.
- The cap: it counts in the day cap of the sleeve. At the cap it may still send ONE closing order (`fa-<date>-<sleeve>-closecap-<tag>-NNNN`); a second one that day is refused. The report shows "closing order above the cap by a person" as a note, not a BREACH (the order and its cancel are not counted against the cap; two such orders are a BREACH).
- The end: it reads the order every 2 s, cancels it after 30 s (the cancel counts as an order), and prints the final status (`CLOSE FILLED`, `CLOSE NOT FILLED`, or `CLOSE REFUSED: <reason>`; exit 0 only when filled, or for a dry run that would send). An order still open at the exit is cancelled.

## S3: the sleeve dcf-stocks (control 6 g; `rust/src/trading/algo/targets.rs`, `lock.rs`)
The sleeve `dcf-stocks` is a forward test on paper of the rule `trading/hypotheses/dcf-sleeve-paper-v1.toml`, not a proven edge:
the S3b result is a description on today's survivors, the test V5 failed in total, and the M2 run of record is not done. A paper
result is not evidence for a live result.
- The targets file (`targets.rs`: `parse_targets`, `parse_exclusion`, `from_sleeve_csv`): `trading/runs/dcf-sleeve-paper-v1/targets-<date>.csv`,
  committed and read from origin/main. Columns `rebalance_date,ticker,rank,weight,written_by`; no price, no P50 and no broker id. The
  date must be a rebalance date of rule 4 (the first NYSE session on or after the 20th of March, May, August and November) or the
  `first_build_date` of the order task. Refused: more than 20 names, a weight above 5%, a sum above 100%, a negative weight, a
  duplicate, a name outside `trading/hypotheses/data/dcf_sleeve_universe.txt`. An optional header block records the `--exclude`
  list of the rebalance (`# excluded_names`, `# excluded_by`, `# excluded_on`, `# excluded_reason = envelope: one share above 5% of
  the sleeve, not fractionable`); each field is checked, and an excluded name must not be in the targets.
- `fa algo targets --from-sleeve-csv FILE --written-by LOGIN --out FILE [--check-assets [--sleeve-capital USD]] [--excluded T1,T2]`
  makes the file from the CSV of `fa dcf sleeve`. With `--check-assets` it reads, for each name, `GET /v2/assets/{symbol}` on the paper
  host and the last daily close (GET only, inside the 60 a minute, fail closed), and lists each name that is not tradable, or not
  fractionable with one share above 5% of the sleeve, with the `--exclude` list for a rerun of `fa dcf sleeve`; it exits 3 and writes
  no file while such a name is in the list. The flag and the close are never written to a committed file. The skip happens when the
  list is made; the order code never picks a replacement: a name that fails at order time gets no order and an ALERT line (`plan`).
- Order days and the cap (6 g; `order_day`, `order_day_cap`): an order day is the date of a targets file on origin/main or one of the
  next 3 market days (for the names that did not fill). The cap of an order day is 2 x the names whose target is not the held
  position + 4, at most 44 (the constants `CAP_PER_NAME`, `CAP_EXTRA`, `CAP_MAX`, `EXTRA_ORDER_DAYS`, compared with the envelope keys
  `order_day_cap_per_name`, `order_day_cap_extra`, `order_day_cap_max`, `order_day_extra_market_days`). On other days no new order.
- The size (6 g; `size_rule`, `target_qty`): a fractional quantity (4 decimals, rounded down) for a name with `fractionable = true`;
  whole shares (the nearest, rounded down when the nearest is above 5% of the sleeve) for a name that is not fractionable, whose flag
  was not read (fail closed), or after a fractional reject of the broker in the same firing (6 g amended). No 7.5% skip in the code.
  The rest stays cash; there is no second pass for leftover cash (A-118).
- The plan of an order day (`plan`): sells first, then buys; one order a name; only names of the file are bought; a held name that is
  not in the file is sold in full.
- The close of a fractional position (`close_steps`, `market_part_allowed`): a limit sell of the held quantity at least at the bid;
  after a rejected fractional limit sell, the whole shares with a limit sell and the part below one share with ONE market day order
  between 09:35 and 15:55 (the only market order of the controls). The journal says which rule applied.
- The poll of the names (`name_read_interval_secs`): 20 names read at each poll of 5 s would be 240 requests a minute, above the 60 of a
  sleeve, so the run reads one name at each poll, in turn (each name every 100 s).
- The sleeve's own cash (all sleeves; `Facts::sleeve_cash`, `PaperHook::sleeve_own_cash`): a buy is refused above the sleeve's capital
  share of `last_equity` less its own positions at the mark less its own open buy orders, also when the account has cash. The cash of the
  account stays the second guard. Both are a refusal of the order, never a retry.
- The lock (`lock.rs`): each order process (`fa algo run --send`, `fa algo close --send`) holds an exclusive lock on the file of its
  sleeve, `data/processed/algo/order-<sleeve>.lock`, while it runs (`File::try_lock`: `flock` on Unix, `LockFileEx` on Windows). A second
  process of the same sleeve waits at most 60 s, then refuses with the reason; it never skips. Two different sleeves run at the same time on
  one host (Quality, 2026-12-02). The sleeve comes from the code (the instrument of the admitted task, or the dcf sleeve), never from a free
  command-line value: a name that is not in `KNOWN_SLEEVES` is refused. Across cloud containers the bound is the sleeve's own cash.
- The request budget is 60 a minute for each sleeve (`max_requests_per_minute_per_sleeve`; 3 known sleeves x 60 = 180, inside the 200 of
  the account). An HTTP 429 is an API error of control 5 (3 in a row end the run). The default `--poll-secs` is 2 (30 a minute).
- The order task `paper-dcf-stocks` (strategy `targets`) is in `trading/algo/order-tasks.toml` since phase 3 (with the sleeve-history
  scorecard, the condition of Quality and Risk); `SLEEVE_OWN_VALUE_STOPS` is true and `admit` admits it. `--send` of it is refused while
  `first_build_date` is not set (a person sets it).
- The quantity unit of the ledger (S3 phase 2): 1/10,000 of a share (`UNITS_PER_SHARE`, an integer; no float in the ledger). `parse_units`
  reads the broker's quantity texts exactly; more than 4 decimals are accepted only when the extra digits are zeros, else the read fails
  closed. The ledger (`LedgerOrder::filled_units`), the positions (`AcctPos::units`), the reconcile, the events, the adjustments and the
  report (`ReportOrder::filled_units`, the positions) count units. The runs of whole shares (spy-a, the option sleeve) convert their own
  entries with `whole_shares`, which refuses a fraction (fail closed).
- The run (`targets_run.rs`, `fa algo run --strategy targets --broker alpaca-paper --order-task NAME [--send]`): one process for the sleeve.
  The start: the account check and the account daily loss stop, the calendar, the whole history (the ledger in units, the events, the
  adjustments from origin/main, the reconcile), the orders of today (the cap count, the counter, the names done), the fractional rejects of
  the earlier order days of the file (the journals of those days and the broker history), an open order of the sleeve refuses the start,
  and `GET /v2/assets/{symbol}` for each name (counted; not readable: whole shares). The latest valid targets file comes from origin/main
  (`remote_targets`). Each loop: the kill files, the account stop every 30 s, the open orders (a cancel after 30 s counts as an order), one
  quote read in turn; then on an order day only, inside the cap (the order and its possible cancel), at most one new order: the plan of
  phase 1 (sells first, one order a name a day, a held name not in the file sold in full), sized at the ask; a sell at least the bid
  (`cents_up`), a buy at most the ask (`cents_down`); a fractional quantity for a fractionable name, else whole shares. The quote checks:
  at most 10 s old, not crossed, a spread at most 1% of the mid (else the name is not traded that day). A buy: at most 5% of the sleeve
  capital, inside the sleeve's own cash (the marks: the last quote mid, else the last fill price) and the cash of the account. A fractional
  reject of the broker (an HTTP 4xx whose reason names a fraction or the order type; any other reject is a plain refusal) is a refusal of
  that order (`targets_reject`, with the rule); the whole-share order of that name follows AT ONCE, in the same firing, and the run sends
  whole shares for all its remaining names that day (6 g amended: a new cloud container has no memory). Both orders count in the cap; this is
  the only case where one name gets two orders in one day, and the report check does not call it a breach. A sell of the rule of a fractional position: a limit sell of all; after a rejected fractional sell,
  the whole shares with a limit sell and the part below one share with ONE market day order (`fa-<date>-dcf-stocks-mpart-...`) between
  09:35 and 15:55; a part that did not close is an ALERT at the end of the run. A name that cannot be traded at order time gets one ALERT
  line and no order. A stop keeps the positions (control 4) and cancels the open orders. A dry run sends nothing and writes the intents.
  The order file tripwire (`source.rs`, `no_order_code_in_the_repo`) has two order files now: `paper.rs` and `targets_run.rs`.
- The report (`dcf_cap_of_day`): for dcf-stocks the cap of a day is the 6 g formula on n, the names whose target is not the held
  position. The run counts the names of its plan (the targets file against the sleeve's units held); the report counts the names that got
  an order of the rule that day (the run sends one order a name only for the names of its plan); on another day an order of the rule is a BREACH (a close by a person is not); cap reached is a
  note. On the 3 extra market days the run and the report take only the names that did not fill on the order day, with the remaining
  quantity of the plan of the order day, rebuilt from the broker orders of that day (`dcf_remaining`). Each buy is at most 5% of the sleeve capital (in
  units); a market order is a BREACH unless it is the sell of a part below one share with the `-mpart-` id.
- Gate cycle 1 of S3 (2026-12-01): the run checks the dcf-stocks sleeve stops (2% of the value at the previous close, 10% from the own peak
  value; `sleeve_stop_numbers`) at the start and at each step, the peak rebuilt from the history (`TargetsRun::sleeve_stop_now`). The cap n
  is exact (names whose target is not the held position), the same in the run and the report: 20 names with 18 at the target give 2 x 2 + 4 = 8.
  The market part of a close is permitted only in a full close of a name that leaves the targets or in a person's close; a rejected
  fractional TRIM sends the whole shares of the sell quantity only. A buy of the sleeve uses its own cash: capital plus the cash flows of
  its fills (not the marked positions). Each broker call of the run journals its intent and its answer or error (`targets_call`, control
  7). An asset flag that cannot be read gives whole shares; when that gives 0 shares, an ALERT line. A held name with no close, or a
  failed price read in the report (each chunk of prices is read alone), makes the sleeve stop "STOP NOT CHECKABLE": a BREACH, and the
  next start is refused. The targets file starts with `# source_commit = b6109ad44a13b1830e88ce14ac1d17a25451db93` (`TARGETS_SOURCE_COMMIT`;
  `fa algo targets` writes it; another commit is refused), and a `#` line after the CSV header is refused. The steps of a person's close
  count in the cap; the `-closecap-` exception is ONE closing order and its cancel. A close part that does not close after a send, a
  cancel, a reject or a quote refusal is an ALERT. The `--send` of the task `paper-dcf-stocks` takes the sleeve from the task.
- Gate cycle 2 of S3 (2026-12-01):
  - The report checks "STOP NOT CHECKABLE" only on a TRADING date (an NYSE session of the calendar: not a Saturday, a Sunday or a holiday), and
    today only after its daily bar exists (the SPY bar of today is in the prices); a failed price read keeps every trading date checkable,
    today included (`stop_checkable_on`).
  - The cap of a person's close is max(the order-day cap, 10), with the one `-closecap-` order (and its cancel) on top.
  - A target name with NO order of the rule on the order day (no fresh quote, a refusal, the cap, a missed firing) is never retried on the extra
    days (6 g: the extra days take only the remaining quantity of the orders of the order day; no new sizing). At the end of the order day and
    of each extra day, each such name that is not at its target (in the plan at the last mark; a name with no mark too) gets an ALERT. The
    scorecard counts a target name that is not held as not bought, so "build incomplete" counts it.
  - A fill with no fill price and no mark is never priced at 0: the position follows the broker, the run stops (fail closed) and an ALERT says so.
  - The scaled excess row uses the cash share at the previous close (the share that earned the return of the day).
  - Notes: the run's peak is intraday (the marks at each stop check, every 30 s) and the report's peak is at the daily closes, so the run is
    the stricter one. The marks are read one name a poll, in turn, so a mark can be about 100 s old (20 names at 5 s). A restart on order
    day 0 computes n again from the new holdings (the names already at their target drop out), so its cap can be below the orders of the
    day: it then refuses the next order (fail closed).
- Gate cycle 3 of S3 (2026-12-01), before the first `--send`:
  - Why a person's close of 12 names sends 9 plain closes and the one `-closecap-` order: each order needs room in the cap for itself and its possible cancel (an order goes only while orders_today + 2 <= cap). With 9 orders counted, a tenth plain close would need 11 places and is refused; the `-closecap-` order (with its cancel) is the one exception above the cap (control 4). The two names that are left are refused with a journal line and close on the next day.
  - The start restores the one closing order above the cap (`-closecap-`) from the broker orders of today, so a second `fa algo close` of the
    same day cannot send a second one (control 4).
  - At 6 orders a minute a person's close waits for the window: the name stays to do (`fa algo close --all` of 12 names sends 9 closes and
    the one `-closecap-` order; the 2 names above the cap are refused with a journal line).
  - The report applies the cap of the run's close (`dcf_person_cap`: max(the order-day cap, 10), ONE function for the run and the report) to a
    day with a close by a person; the orders of the rule alone stay inside the cap of the order day.
  - A fill with no fill price and no mark writes its `targets_fill` line (price null) and removes a position of 0 before the run stops.
  - A name counts as ordered on the order day only when the broker accepted its order (a successful POST; at the start, an order of the rule of
    the order day that is not `rejected`). A dry run counts the order that it would send.
- Run evidence (Head of Staff, 2026-12-02; the weekly limit refused whole firings on 12-01 and 12-02): for each market day since the start of a
  sleeve, the report prints "run" when the broker has an order of the sleeve on that day, else "no run or no signal (not distinguishable from
  the broker)" (`run_evidence`), and the scorecard line counts the days with neither an order nor a fill as "no evidence of a run", apart from
  the scored days. A firing refused by the platform leaves no broker trace, so the run log of the firings (the transcripts) is the source for
  "no run"; the report cannot prove a run on a day with no order.
- `fa algo close --order-task paper-dcf-stocks --symbol T | --all [--send [--after-kill]]` (`close_dcf`, `TargetsRun::with_person_close`): the
  close path of the run: a limit sell of the held units at least at the bid (`-close-`); after a fractional-sell reject, the whole shares with
  a limit sell and the part below one share with ONE market order (09:35 to 15:55). The G5 rules stay: only sells, at most the ledger, never
  from a scheduled firing, a kill file only with `--after-kill` (journalled), and at the cap (max(the order-day cap, 10); a person's close never
  runs the plan, so the 10 of control 6 is the floor, also on order day 0) one closing order above it (`-closecap-`, a note); a second one is
  refused. The stop path keeps the positions (control 4).
- The sleeve history (`sleeve_history`; ticket T-20261130-scorecard-sleeve-history): the report reads the whole history of each sleeve (the
  ledger in units since `LEDGER_FROM`, the events and the adjustments), its own P&L at each daily close (`sleeve_pnl_path`, the path of the
  stops of the run), and checks its stops on ONE basis with the run (`sleeve_stop_numbers`, the same function on the same inputs): the
  sleeve's own value is its start capital plus its own P&L (its ledger and its marks); the daily loss is against its value at the previous
  close (2%); the drawdown is against its own peak value (10%). The start capital (its capital share of the account equity of the broker
  history on the day of its first fill, never today's equity; a missing value is a BREACH, and no start in the run) counts only from the
  first-fill day. The run reads the account history of 4 months for it. The equity at the start of a run is no longer a basis of the sleeve
  stops (the account stop stays on the sum of the running capitals). An account move without a sleeve move does not change these numbers. The account stops stay as before. The scorecard prints the largest fall of the
  benchmark and the 1.5x test of the evaluation rule.
- The benchmark list (rule 6): `trading/runs/dcf-sleeve-paper-v1/benchmark-<date>.csv` beside the targets file, read from origin/main:
  `# written_by = <login>`, `# source_commit = 515ad217f0a8446a9114e0c63319a539137ec773`, then `rebalance_date,ticker`. It is the output of
  `fa dcf sleeve --eligible-out` of that commit, written BEFORE `--exclude`, so it keeps a name that the choice skipped: its count equals the
  sleeve's eligible count only on a date with no exclusion. Checked (`parse_benchmark`): the date of the targets, no duplicate, each name in
  the universe, at most 1,000 names, each target name in it. `fa algo targets --benchmark-from FILE --written-by LOGIN --out FILE` makes it.
  The targets come only from the engine of commit b6109ad (main refuses the v1 rule file since PR 402).
- The scorecard of dcf-stocks (`scorecard::dcf_scorecard`): for each rebalance, its order day and the next 3 market days with the names not
  filled and the cash share after each day. The first build is reported and NOT scored: the forward test and the benchmark start at the close
  of the day the build is complete (each target name held), or anyway after the 3 extra market days, with the line "build incomplete: N
  names not bought" and the cash share; it never waits on a name (an ALERTed name included). The benchmark keeps all its names. Each
  later rebalance IS scored: the benchmark rebalances at the close of the rebalance date. The benchmark is the equal weight of the names of
  the list at the close, with the value of the sleeve at the start, marked at the daily closes (a name with no close keeps its last close; a
  note says so). Each day: the cash part of the sleeve and two excess rows, both linked daily (geometric) from the scored start: the excess over the
  benchmark (the daily sleeve return less the daily benchmark return; the result) and the excess scaled to the invested share (the daily
  sleeve return less the invested share of the day before times the daily benchmark return: the stock choice without the cash drag). SPY
  total return is an information row. A rebalance with no valid list: "benchmark list missing for rebalance D", and no excess row from that
  rebalance on until the list is committed (no switch to SPY).

## Limits of use
- No live order. A live order needs a new owner approval and a review.
- A paper result is not evidence for a live result. A paper fill has no queue, no market impact, no regulatory fee and no depth.
- IEX quotes are not the NBBO. The NBBO is at least as good as the IEX quote, so a limit at the IEX touch is marketable.
- Step A allows SPY shares only. Step B allows 1 long SPY call (control 6 a to e) and waits for its gate.
- The sleeve capital is the capital share of the sleeve times the equity of the paper account. The write-up limits (exit price, spread and fees) are for a person, not for this code.
- A run is a pipe test and a cost measurement. It does not show an edge.

## Known items kept open
- The warm-up uses the last-trade closes of the one-minute bars, and the live input is the mid of the quote: a change of basis. The first decision can therefore come at the first live quote (a jump between the last bar close and the mid looks like a move). Quality and Risk holds this open for after G3. No fix now.
- A restart on the same day resets the simulator max loss to 0 (the broker day loss stop reads the fills from the broker).
- The report and the run stop each sleeve on its own value since S3 (ticket T-20261130-scorecard-sleeve-history); a held name with no close in the report is "STOP NOT CHECKABLE", a BREACH.
- The fields of the option events (`activity_type`, `date`, `symbol`, `qty`) are from the Alpaca documentation; no real expiry or exercise of this account has been read yet. An event that does not have them stops the start (fail closed). On paper the events come "at the start of the following day" (facts note, key OT).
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
| G5, the sleeves at the same time | `paper.rs`: `known_sleeve_of`, `read_order_history`, `ledger_orders`, `build_ledger`, `read_option_events`, `parse_adjustments`, `reconcile`, `read_sleeve_state`, `sleeve_pnl_path`, `sleeve_pnl_peak`, `same_view_as_broker`, `is_wash_refusal`, `account_loss_stop`, `stop_checks`, `program_close_step`, `reprice`, `close_send`, `check_close_permission`; `option.rs`: `close_deadline`, `program_close_due`; `cli.rs`: `sim_file`, `close_command`, `close_kill_gate`, `read_remote_adjustments`, `daily_closes` | `the_known_sleeve_of_an_id_and_the_ids_of_a_sleeve`, `the_sum_of_the_sleeve_ledgers_equals_the_broker_total_after_a_part_fill_of_each`, `the_order_history_is_read_in_pages_and_each_order_once`, `a_sell_of_sleeve_a_is_refused_when_a_holds_nothing_and_b_holds_one_share`, `an_open_order_of_another_sleeve_is_expected_and_an_opposite_one_makes_the_order_wait`, `a_manual_position_with_no_prefix_blocks_the_start_of_every_sleeve_and_is_a_breach_in_the_report`, `the_account_daily_loss_stop_stops_both_sleeves`, `a_sleeve_stop_stops_only_its_own_sleeve`, `a_wash_trade_refusal_of_the_broker_is_a_refusal_not_an_api_error`, `control_6_e_by_the_program_sells_the_call_to_close_from_14_30_of_the_day_before_the_last_trading_day`, `control_6_e_by_the_program_is_one_working_order_repriced_at_most_every_5_minutes_inside_the_cap`, `the_program_close_of_6e_is_due_from_14_30_on_the_last_trading_day_and_on_the_expiry_day_and_moves_with_an_early_close` (now from 14:30 of T-1), `the_close_only_run_ends_at_once_with_no_option_and_waits_for_the_close_window`, `the_close_only_run_sells_the_call_with_the_deterministic_client_id_and_reports_the_end`, `the_close_only_run_never_sends_an_order_that_opens_or_adds_and_keeps_the_cap_of_the_day`, `two_processes_send_one_close_the_second_waits_or_follows_the_first`, `a_new_entry_is_refused_when_its_close_window_is_open_already`, `the_report_breaches_when_a_call_is_held_at_the_end_of_a_day_inside_its_close_window`, `the_close_only_flag_needs_the_option_sleeve_send_and_an_order_task`, `the_close_command_sells_at_most_the_ledger_position_and_never_buys`, `the_close_command_is_refused_after_a_kill_without_after_kill_and_allowed_with_it`, `the_close_command_may_run_after_a_sleeve_stop_and_after_the_account_stop`, `at_the_cap_one_closing_order_goes_the_report_shows_a_note_and_a_second_one_is_refused`, `the_close_command_is_refused_from_a_scheduled_firing_and_its_send_from_a_session`, `the_kill_gate_of_the_close_needs_after_kill`, `an_adjustment_removes_a_position_so_the_reconcile_passes_after_a_manual_close`, `a_negative_or_too_large_adjustment_fails_closed`, `an_unknown_field_in_the_adjustments_file_is_refused`, `the_adjustments_are_read_from_origin_main_and_any_error_stops`, `a_broker_expiry_or_exercise_goes_to_the_sleeve_that_holds_the_contract_and_the_ledger_balances`, `the_sleeve_peak_is_rebuilt_from_the_broker_history_in_a_new_container_and_the_file_follows_it`, `the_account_daily_loss_stop_is_2_percent_of_the_sum_of_the_capitals_of_the_running_sleeves`, `spy_a_and_spy_opt_b_buy_at_the_same_time_against_the_cash_and_the_gross_of_one_account`, `a_start_marks_a_held_call_at_its_bid_and_the_option_reads_count_in_the_budget`, `a_replace_chain_with_a_part_fill_on_the_first_and_the_rest_on_the_last_gives_the_right_ledger`, `a_start_with_fills_and_no_source_of_the_daily_closes_refuses`, `a_failed_patch_reads_the_replacement_back_by_its_new_client_id`, `a_start_follows_a_replace_chain_that_carries_its_earlier_fills`, `after_a_notice_a_person_closes_what_the_event_left_and_a_run_is_still_refused`, `the_simulator_files_of_a_day_carry_the_sleeve_and_the_stop_file_stays_one`, `the_code_refuses_to_start_when_a_limit_of_the_envelope_and_of_the_code_differ` (the request budget) |
| 7 Log | `paper.rs`: `PaperHook::log`, `write_pairs`, `journal_path` | `the_order_journal_is_under_the_ignored_folder_and_each_line_has_the_time`, `each_journal_line_is_also_printed_with_the_prefix_and_without_a_key_or_an_account_number` |
| 8 Shorts | `paper.rs`: `check_order` (sell branch); `engine.rs`: `long_only` | `a_sell_that_makes_the_position_negative_is_refused`, `long_only_rejects_a_sell_that_makes_the_position_negative` |
| Tripwire | `source.rs` | `no_order_code_in_the_repo`, `the_tripwire_catches_planted_forms` |

## Records
A-155 (simulator fill rule), A-156 (order caps), A-157 (limit price), A-158 (step B choices: 21 days, at the money, the exit rule).

## Code and command
`rust/src/trading/algo/`. Command: `fa algo run --strategy demo --symbol SPY --broker alpaca-paper [--instrument stock|option] [--send [--order-task NAME]]`; `fa algo admit FILE`; `fa algo report --date D`; `fa algo close --order-task NAME [--send [--after-kill]]` (a close by a person); `fa algo run ... --instrument option --send --order-task NAME --close-only` (the close-only firing).
Tests: `cargo test --manifest-path rust/Cargo.toml --locked algo`.
