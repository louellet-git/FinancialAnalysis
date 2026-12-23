---
id: T-20261222-insurer-order-code
title: S4 - the order code of the option insurer on paper (a put credit spread, control 6f)
area: trading
status: done
merged: none (PR 585 closed with no merge)
owner: louellet-git
head: quant
story: E4.S6
order: 2
branch: claude/quant-insurer-order-code
created: 2026-12-22
requested_by: louellet-git
acceptance: The paper run opens and closes one SPY put credit spread under control 6f, with the insurer report (premium, claims, costs, capital ratio), and passes the gate "Order code (paper only)" of Quality and Risk before any `--send`. Lessons of four closed tickets of the SPY demo tasks, each with a test. (1) A dry run applies the same caps and the same strike search as a run with `--send` (T-20261202-option-dry-run-cap). (2) Each order line and the JOURNAL show the quote feed (T-20261203-option-feed-name). (3) The summary line shows the broker position and fills, not the simulator ones (T-20261203-summary-shows-broker). (4) A close line shows the true days to the expiry (T-20261204-option-close-days).
---
Row S4 of `docs/models/option-insurer-design.md`, section 9. Needs: the gate of the measurement (`T-20261222-insurer-backtest`), the report form
(`T-20261222-one-report-form`), and the paper rehearsals of E4.S7. The measurement of 2026-12-22 gave a loss after costs for the first policy
(measurement, no verdict on the edge): a paper run of this policy tests the order pipe and is not a source of income.

2026-12-22, finding of the Head of Technology: `Client::contracts` (`rust/src/market/alpaca.rs`) asks for `type=call` only, and the paper option run
(`rust/src/trading/algo/option.rs`) uses it. S4 needs puts: use `Client::contracts_of_type` (branch `claude/e7-loaders`), with a test that the list has puts.

2026-12-22, order of the Head of Staff, after the code of S4: one quote record a week with no order, for about 30 weeks. It answers if the broker pays
the model credit less the cut. It goes into the one scheduled run of Technology that has the key. It stores our own numbers only (the model value and the
difference), no Alpaca value. Give it its own ticket when the code of S4 is on main.

2026-12-22: `Client::contracts_of_type(..., call: bool)` is on main (PR 576). `call = false` gives the puts.

2026-12-22, part 1: `rust/src/trading/algo/spread.rs` has the decision logic of 6f (contract choice, entry, exit, mark, broker state, order body and its check). It
sends no order and no command uses it. Questions to Quality and Risk before part 2 (the wiring):
1. Extrinsic trigger: 6f says that a stale or missing quote counts as met, with no in-the-money condition. The code does that. So one quote older than 15 s closes a
   spread that is far out of the money. The backtest uses the condition. How old are the quotes of the indicative feed? Measure it before a `--send`.
2. A long put with no bid gives no natural price, so no closing order goes and a person gets an ALERT. This is probable for a spread with almost no value at the time close.
3. An early close: 12:00 is then the deadline too. The code moves the time close to 09:00 (orders from 09:35).
4. The closing order is not repriced: 6f gives no rule, and one id for each day stops a second order.
5. At a one-leg state or a kill the code cancels open orders and sends none. Does a cancel agree with "sends no order"?
Part 2 must also take the positions and orders of other sleeves out before `classify`, because two sleeves of the paper account hold SPY and a SPY call.

Answers of Quality and Risk, 2026-12-22, all in the code of part 1:
1. Code to the text of 6f in pull request 577: a stale SPY price meets the trigger; a stale put quote meets it only while SPY is below the short strike. It counts after two loops in a row
   (`STALE_LOOPS`). Measurement behind it: 24 reads from 15:28 to 15:36 New York, two legs at three expiries, the oldest quote 3.9 s, no missing bid. One quiet period only; not
   measured at the open, in a fast market, or in the last days of an expiry.
2. A missing bid of the long put counts as 0 in the closing limit. The mark stays at the width.
3. On an early close the time close stays at 12:00.
4. A new price of the closing order at most every 5 minutes.
5. A cancel at a one-leg state or a kill is permitted. The journal shows its reason.
Also from pull request 577: the cash test (short strike x 100) on each day while the spread is open. For part 2: the sleeve of its own in the envelope with 50 x width x 100, the account
stop when the stock and the long put of an assignment are still held at 15:00 on the last trading day, and the option level of the account. The distance exit stays on in
`Rules::today` until pull request 577 is on main.

2026-12-22, closed with no merge (decision of the Head of Staff). The option insurer in SPY put credit spreads stops as a profit path: its one registered test is a FAIL
(-23.9 USD a spread against a target of 44.7, `analysis/options/2026-12-22-insurer-hedged-result.md`). The credit cut decides that verdict: without it the result is above the target. The cut
comes from the bar closes of 2024 to 2026 and is used for all years. So the exact claim is: with free data we cannot show that the premium pays, and the prices that we can check
say that it does not. Part 2, the pipe test and the weekly quote record are not made. The branch `claude/quant-insurer-order-code` stays. Before a person uses its code, five changes of
Quality and Risk are open:
1. A calendar that does not reach the expiry gives a last trading day that can be a holiday. Refuse to run, or use the session rule with holidays.
2. A new price uses the cap of 10 orders. Count the orders, and stop the new prices when one order remains. A cancel does not count.
3. A failed daily cash test must block a new spread in `decide_entry`.
4. The mark must be limited to 0 to the width.
5. The check of the short strike (3%) needs its own test, at a SPY price that is not a whole number.
A line of the insurer on a different underlying is a new idea with its own entry.
