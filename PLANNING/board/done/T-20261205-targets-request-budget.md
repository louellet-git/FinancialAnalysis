---
id: T-20261205-targets-request-budget
title: The targets run of dcf-stocks reads the account cash inside the request budget, so a buy is not refused for "cash not known"
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S5
order: 2
merged: pull request 679
created: 2026-12-05
requested_by: louellet-git
acceptance: In a session of 42 chunks with the same 20 targets, no buy is refused with "the cash of the account is not known (the request budget of the minute is used)". The run reads the account once and keeps the cash for a set time, or spends the budget for each minute in a fixed order (the account first, then the quotes). A test with the fake broker and a full budget. The control of the request budget (the limit for each minute) does not change.
---
Dry run of 2026-12-04 (42 chunks, targets of 2026-12-04, no order): about 480 of about 600 visible refusals were "the cash of the account is not known (the request budget of the minute is used)". Each chunk could send 0 to 15 of the 20 buys; chunks 18, 20 and 42 sent none. Over the session, 19 names got at least one would-send line; DVA got none, because of the spread rule (more than 1% of the mid), not because of the budget. With --send, an order that is sent is not sent again on the same day, so the budget delays the first build but does not stop it. The next rebalance (rule 4) must not meet this delay.
