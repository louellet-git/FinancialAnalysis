---
id: T-20261216-sleeve-stop-held-day
title: Keep a sleeve stop for the whole day across containers, split a sleeve STOP from a BREACH, and find an order after a stop
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-stop-held-day
merged: PR 545 (2026-12-16)
created: 2026-12-16
requested_by: louellet-git
acceptance: A stop of a sleeve in container 1 stops a start of the same sleeve in container 2 on the same New York day (no order), a start with no readable stop state is refused, and the next day starts clean; a sleeve stop with no order after it is a STOP of that sleeve only (the other sleeves start); `fa algo report --date 2026-12-10` gives a BREACH for the VNOM order after the stop of 11:49. Each part has a test with a fixed answer.
---
Finding MAJOR of Quality (control 4): on 2026-12-10 firing B stopped sleeve dcf-stocks at 11:49 New York (daily loss); firing C, in a new
container, bought VNOM at 13:49 and stopped again. The local journal does not go to the next container. Order of the Head of Staff
(2026-12-15): this fix only, after the weekly reset; the gate of Quality and Risk.

2026-12-16: the minute bars of the broker do not rebuild the stop of the run (12-10: stop line 19438.56 USD; the run saw 19432.70 USD with
quote mids; the lowest value from the bars is 19443.81 to 19450.17 USD). So the stop state must be a record of the run. The source of
the record is a question to Quality and Risk.

2026-12-16: Quality and Risk accepted a watchlist marker of the broker as the record (A to D, with conditions). The fix is on the branch.
Smoke (the real `fa algo report`, GET only, the branch as origin/main): 2026-12-10 gives the BREACH for VNOM after the stop of 11:49;
2026-12-11 gives a `STOP:` line and RISK PASS; 2026-12-15 RISK PASS.

2026-12-16: merged, PR 545 (merge b107d119, 17:36 UTC); CI green on head dda1dd8. After the merge, the breach gate refuses each --send start until Quality writes CLEARED-2026-12-10.
