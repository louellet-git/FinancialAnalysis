# Model: algo engine and its paper broker (`fa algo`)

Updated: 2026-11-30. Commit: of the pull request "cloud order task" (set at the merge).

## Purpose
`fa algo` runs one rule on live quotes, or on a replay, with one engine. It tests the pipe: data, decision, order, fill, journal.
The rule is `demo`, a mean reversion on one-minute closes. It has no edge. No result is used for a decision.
With `--broker alpaca-paper --send` the engine also sends LIMIT orders of 1 share to the Alpaca PAPER account.
Without `--send` the run is a dry run. It prints and journals the order that it would send.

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
- Orders are limit orders, day orders, 1 share, long only, with no margin and no option (A-156, A-157).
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
- The journal is `data/processed/algo/<date>/demo-orders.jsonl`. Git ignores it. It holds the intent before each call, the broker reply,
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

The chunks. The firing runs the command in chunks of at most 9 minutes (`--until` now plus 9 minutes, up to the end of the firing; the last firing of the day ends at 15:45), one after the other. A session is three firings that never overlap: 09:35 to 11:40, 11:45 to 13:40 and 13:45 to 15:45 New York. Each chunk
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

## Limits of use
- No live order. A live order needs a new owner approval and a review.
- A paper result is not evidence for a live result. A paper fill has no queue, no market impact, no regulatory fee and no depth.
- IEX quotes are not the NBBO. The NBBO is at least as good as the IEX quote, so a limit at the IEX touch is marketable.
- Step A allows SPY shares only. Options are not allowed (section 8, control 6).
- The sleeve capital is the equity of the paper account. The write-up limits (exit price, spread and fees) are for a person, not for this code.
- A run is a pipe test and a cost measurement. It does not show an edge.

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
| 7 Log | `paper.rs`: `PaperHook::log`, `write_pairs`, `journal_path` | `the_order_journal_is_under_the_ignored_folder_and_each_line_has_the_time`, `each_journal_line_is_also_printed_with_the_prefix_and_without_a_key_or_an_account_number` |
| 8 Shorts | `paper.rs`: `check_order` (sell branch); `engine.rs`: `long_only` | `a_sell_that_makes_the_position_negative_is_refused`, `long_only_rejects_a_sell_that_makes_the_position_negative` |
| Tripwire | `source.rs` | `no_order_code_in_the_repo`, `the_tripwire_catches_planted_forms` |

## Records
A-155 (simulator fill rule), A-156 (order caps), A-157 (limit price).

## Code and command
`rust/src/trading/algo/`. Command: `fa algo run --strategy demo --symbol SPY --broker alpaca-paper [--send [--order-task NAME]]`.
Tests: `cargo test --manifest-path rust/Cargo.toml --locked algo`.
