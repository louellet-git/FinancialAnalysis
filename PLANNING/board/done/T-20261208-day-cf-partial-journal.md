---
id: T-20261208-day-cf-partial-journal
title: The start day cash flow compares the local journal only with the broker fills of the same orders
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-day-cf-ids
merged: PR 524 (2026-12-08)
created: 2026-12-08
requested_by: louellet-git
acceptance: At the start of a run, the day cash flow is the broker's cash flow of the day, plus min(0, journal cash flow - broker cash flow) over the client ids that are in the local journal. A test with the numbers of 2026-12-08 (a new container whose journal has only order 0008, buy 724.05; the broker day +0.55 net; a carried share at 721.14) gives -720.59 and no stop. The tests of 2026-12-04 stay green. Smoke: the first firing B or C in a new container after a fill of this container shows the correct day_cash_flow, with no false stop.
---
Found on 2026-12-08 (the smoke test of PR 479, T-20261204-start-day-cash-flow). spy-a firing C stopped at 14:34 with "STOP (broker stop)": day cash flow -1445.19 against a day loss limit of 300.01. `start_day_cash_flow` took min(broker, journal) when the journal had fills. A new container's journal has only the fills of its own firing (-724.05). The broker has the whole day (+0.55), so the minimum dropped the fills of firings A and B. The stop is fail-closed (no loss). The same pattern comes again when an earlier firing of the day has a positive net cash flow (for example, the sale of a share held overnight).
2026-12-08: PR 524 merged (cac284b; Quality PASS on 86a0246, CI green). The smoke is the first chunk of firing B or C on 2026-12-09 that starts after a fill of its own container.
