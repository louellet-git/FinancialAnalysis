---
id: T-20261222-insurer-order-code
title: S4 - the order code of the option insurer on paper (a put credit spread, control 6f)
area: trading
status: in-progress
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
