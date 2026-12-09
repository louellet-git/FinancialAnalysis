---
id: T-20261204-start-day-cash-flow
title: A start with no local journal keeps the broker's positive cash flow of today (false day-loss stop of 2026-12-04)
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S5
order: 1
created: 2026-12-04
requested_by: louellet-git
branch: claude/quant-start-day-cash-flow
merged: PR 479 (f89d5c6, 2026-12-04)
acceptance: At the start of a run, the day cash flow is the broker's cash flow when the local journal has no fill of today (a new cloud container), and the lower of the two when it has fills. A test with the numbers of 2026-12-04 (stock -3.03, not -739.03; option -74, not -205). The first firing B or C that starts after a sale of a position of an earlier day shows the correct day_cash_flow in its paper_start line.
---
Cause: each firing runs in a new container, so a later firing has no local journal (journal cash flow 0). The start used min(broker, journal). With a positive broker cash flow (a sale of the share or the call of the day before), the result was 0, and the day P&L was minus the whole base of that position. On 2026-12-04 the stock sleeve showed -739.03 against its limit 300.09, and the option sleeve showed -205 against 100.28. Firings B and C of both sleeves stopped at their start with "broker stop" (a false stop; the real day P&L was -3.03 and -74).

Also in this branch: the two tests that read the committed order task file expect first_build_date 2026-12-04 (PR 477). Main failed these two tests after PR 477.

PR 479 is merged (Quality and Risk PASS, with the added test through the mock broker: a sale of a position of an earlier day, then a start in a new container; stock +2.00, option -74.00, no stop). The smoke test is still open: the first firing B or C after a sale of a position of an earlier day must show the correct day_cash_flow in its paper_start line. Quant reads that firing and writes the result here.

2026-12-07: no smoke result yet. No firing sold a position of an earlier day: both sleeves started the day flat, and no firing B or C showed a false stop (day P&L at the end: spy-a -1.40 USD, spy-opt-b -9.00 USD). The case comes on 2026-12-08: spy-a holds 1 SPY share overnight (firing C was refused its sell at the order cap, 9 of 10, a planned stop). If firing A sells it, firing B of 2026-12-08 is the smoke test.
2026-12-08: part of the smoke result. Firing A of spy-a sold the share of 12-07 (order 0001, 724.37). Each later start in the same container showed a correct day_cash_flow: chunk 10 shows -716.95 USD with 1 share held. This is the fills of the day before it (+4.19 USD) less the share of 12-07 at the previous close (about 721.14 USD; the IEX close is 721.09 USD). The day P&L was about +2.7 USD, so no false stop. The case of a NEW container (firing B, no local journal) did not run: the breach gate refused firing B at its start (the HTTP 400 of the S3 closes, T-20261201-s3-dcf-sleeve-orders). That case stays open until the next firing B or C that starts after a sale of a position of an earlier day.
2026-12-08, later: the new-container case FAILED. spy-a firing C (a new container) stopped at 14:34 on a false day loss (day cash flow -1445.19 USD; the correct value is about -720.59 USD). The fix is in T-20261208-day-cf-partial-journal.
