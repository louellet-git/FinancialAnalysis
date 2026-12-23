---
id: T-20261204-option-close-days
title: The OPTION "to close" line shows the true days to the expiry, not 0
area: trading
status: done
merged: closed 2026-12-22 (no value now)
owner: louellet-git
head: quant
story: E4.S5
order: 7
created: 2026-12-04
requested_by: louellet-git
acceptance: The OPTION line of a sell to close shows the calendar days from today to the expiry of the held call (for example 20 days on 2026-12-04 for the expiry 2026-12-24). A test with a fixed answer. No change to an order, a limit or a check.
---
Seen on 2026-12-04 (option sleeve, sale of the call at 1.31): the line printed "(0 days)". Cause: the close path sets `days: 0` in `Chosen` (rust/src/trading/algo/paper.rs, the choice of the held contract for a close). The value is for the display only. Quality and Risk noted it on 2026-12-04.

Closed 2026-12-22 by the Head of Staff, no value now: the code path belongs to the two SPY demo tasks, which end 2026-12-31 and are not renewed. It is
a text of the one-call sleeve. Its lesson (a close line shows the true days to the expiry) is in the acceptance of `T-20261222-insurer-order-code`.
