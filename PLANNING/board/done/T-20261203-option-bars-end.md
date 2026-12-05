---
id: T-20261203-option-bars-end
title: The option bars read of the report asks for no end time on today (HTTP 403 on the free plan)
area: trading
status: done
merged: PR 473
owner: louellet-git
head: quant
story: E4.S5
order: 1
created: 2026-12-03
requested_by: louellet-git
acceptance: `option_bars` sends no `end` when the window reaches the New York date of today (the rule of the stock bars). A test checks the URL with a past end and with today. The real `fa algo report --date 2026-12-03` gives RISK PASS with the close of the held call.
---
Cause: option firing C of 2026-12-03 bought 1 SPY261224C00760000 at 1.92 (14:33 New York). The start check of the next chunk read the option bars with `end=2026-12-03T23:59:59Z`. An end later than 15 minutes ago asks for recent OPRA data, and Alpaca answered HTTP 403 "OPRA agreement is not signed". The report then had "STOP NOT CHECKABLE" (fail-closed, correct), and the start gate stopped option firing C and stock firing C (exit 64). The same request with no `end` gives HTTP 200 with the bar of 2026-12-03.

Smoke test (2026-12-03, 21:20 UTC, this branch): `fa algo report --date 2026-12-03` gives RISK PASS; spy-opt-b: order 0003 filled 1 at 1.92, sleeve P&L +13.00 USD.

Seen, not changed here: the client labels an HTTP 403 as `RateLimited`. The name is wrong for this case; the effect (fail-closed) is correct.
Done: PR 473 (merged d8d2f86), Quality and Risk PASS 2026-12-03; no CLEARED-2026-12-03 file (the gate computes the report again and gets a PASS).
