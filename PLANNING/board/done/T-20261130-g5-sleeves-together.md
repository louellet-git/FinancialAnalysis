---
id: T-20261130-g5-sleeves-together
title: G5, the sleeves run at the same time on one account
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S5
order: 1
branch: claude/quant-g5-sleeves
merged: PR 385
created: 2026-11-30
requested_by: louellet-git
acceptance: Two sleeves (spy-a and spy-opt-b) run in firings at the same time on the one Alpaca paper account, each in the full session, with the gate of Quality and Risk passed. Each sleeve has its own open-order check, position, cap of 10 orders a day, size and stops, from the client_order_id prefix of the sleeve. A sleeve ledger (the net of the fills of the sleeve's own orders) is reconciled with the broker total at each start and in the daily report; a difference blocks every start until CLEARED-<date>. The account limits of section 8 apply to the sum of the sleeves. The request budget is split between the sleeves in the envelope. Then the option sleeve sells to close before 15:00 on the last trading day before the expiry (6e) in its own full-session firings.
---
Chain row G5 (Head of Staff, 2026-11-30), before S3 and S4. The temporary slot of the option sleeve (09:35 to 09:50, PR 371) ends with it.
The first real order of the option sleeve waits for G5: no option order with a person as the only control of 6e.
If nobody closes the call and it is in the money at the expiry, it is exercised and the paper account then holds 100 SPY shares (value removed 2026-12-23: market data terms), far above each limit. The largest loss is the debit only when the call is closed or expires out of the money.
