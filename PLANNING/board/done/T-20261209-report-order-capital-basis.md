---
id: T-20261209-report-order-capital-basis
title: The 5% check of the risk report measures an order against the close before its day, not the close of its day
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-breach-capital-basis
merged: PR 526 (2026-12-09)
created: 2026-12-09
requested_by: louellet-git
acceptance: In `evaluate_report`, the 5% limit of a buy uses the account equity at the close before the order date (the `last_equity` of the order day, the base that the run sizes with). With no earlier point, it uses the capital of the day, as before. A test with invented numbers gives no breach for an order of exactly 5% after the close of its day is in the history, and a breach one cent above. Smoke: `fa algo report --date 2026-12-08` gives RISK PASS, and the first firing of 2026-12-10 passes the start gate.
---
Found on 2026-12-09. Each firing of 2026-12-09 (spy-a and dcf-stocks, A and B) stopped at its first chunk (exit 64): "RISK BREACH: order fa-2026-12-08-dcf-stocks-targets-VIRT-0001 is worth 999.29 USD, over 5% of the sleeve capital 19983.76 USD", and the same for the other dcf buys of 2026-12-08. The run sized the buys at 5% of 20% of `last_equity` 99929.57 (the close of 2026-12-05): 999.30 USD. On 2026-12-08 the report had no point of that date and used the close before it, so the gate passed. On 2026-12-09 the history has the close of 2026-12-08 (99918.81, after the orders), and the report used it: 5% of 19983.76 is 999.19 USD. The breach is false: the capital moved after the orders. The stop is fail-closed (no loss).

2026-12-09: the fix on the branch. The real report of each date from 2026-11-30 to 2026-12-08 gives RISK PASS.
