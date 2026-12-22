---
id: T-20261203-option-feed-name
title: Show the option quote feed ("indicative") on each order line and in the JOURNAL
area: trading
status: done
merged: closed 2026-12-22 (no value now)
owner: louellet-git
head: quant
story: E4.S5
order: 5
created: 2026-12-03
requested_by: louellet-git
acceptance: Each option `PAPER ORDER` line and the `paper_contract` journal line of `fa algo run` print the quote feed name (for example `feed=indicative`). The JOURNAL to Quality gives the fill rate of the limits at the indicative ask (orders filled / orders sent). One sentence in `docs/models/algo-engine.md` says that the entry price and the 15 s freshness check use a modified quote, not a real-time NBBO. A test with the mock broker shows the feed name on the order line.
---
Source: the Alpaca documentation (optionlatestquotes): "`indicative` is a free indicative feed where trades are delayed and quotes are modified." The documentation gives no delay and no quote time definition. Quality and Risk, 2026-12-03: a finding, not a stop. Do not change the entry rule (for example to the mid price) under this ticket: that is a strategy change with its own test and gate.

Closed 2026-12-22 by the Head of Staff, no value now: the code path belongs to the two SPY demo tasks, which end 2026-12-31 and are not renewed. It is
the order line of the one-call sleeve. Its lesson (each order line and the JOURNAL show the quote feed) is in the acceptance of `T-20261222-insurer-order-code`.
