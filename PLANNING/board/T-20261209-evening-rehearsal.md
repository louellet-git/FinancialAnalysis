---
id: T-20261209-evening-rehearsal
title: An evening rehearsal of the next start: the start gate and the admission, read-only, in a new container after the close
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-targets-batch
created: 2026-12-09
requested_by: louellet-git
acceptance: `fa algo gate` runs the breach start gate of a --send run alone (GET only, no order, no order host) and prints GATE PASS (exit 0) or GATE BREACH: <reason> (exit 1). One scheduled task, each trading day after the close, in a new container: build, `fa algo admit trading/algo/order-tasks.toml`, `fa algo gate`, `fa algo report --date <today>`. It sends a message to the Head of Quant Research only when one of them fails. Smoke: the first evening run after the merge gives GATE PASS (or a real breach that it reports).
---
Requested by the Head of Staff on 2026-12-09, after the fifth false stop in six trading days. Each false stop was found at 09:35 or later, so a day or half a day of the record was lost. A rehearsal in the evening gives the night to correct a fault, and the gate of Quality and Risk can run before 09:35.

2026-12-09: `fa algo gate` on main (before PR 526) gives GATE BREACH with the false breach of 2026-12-08. This is the fault that the rehearsal must find. Admission of the three tasks: admitted.

2026-12-22: `fa algo gate` is in the targets batch, and PR 530 is closed. The command now looks at every sleeve and every date. No sleeve sends orders now, so there is no evening task: the daily
report has the same reads. The evening task (admit, gate, report) starts with the firings of the March rebalance, the evening before the first start.

2026-12-24: `fa algo gate` is on main (pull request 679). Still open: the scheduled evening task, before the first start of the March rebalance.
