---
id: T-20261222-e7-s6-cobalt-events-look
title: E7.S6 - look at the cobalt events again (not before 2027-03-15, or sooner if a new act comes) and decide if the event test T1 can run
area: docs
status: backlog
owner: louellet-git
requested_by: louellet-git
head: economics
order: 9
story: E7.S6
branch:
created: 2026-12-22
acceptance: A dated note on the design page `analysis/macro/2026-12-22-e7-supply-map-design.md` (section 5) with (1) the new acts since 2026-12-22, each read at its source and added to `analysis/macro/data/e7-cobalt-map-2026-12-22/events.csv`; (2) the entry list `t1-episodes.md` brought up to date by the rule of Amendment 1, with each open candidate read or left out with its reason, and the list closed before any read of the price; (3) the count of episodes that were not seen. The test code is built only if the three conditions below hold. Gate of Quality and Risk.
---
Decision of the Head of Staff, 2026-12-22 23:34 UTC, at the close of the cobalt pilot:
1. No test code now for T1 and T2. A run that can only print "not decided" is not built.
2. The pilot stops on the Economics side. The owner page (`analysis/macro/2026-12-22-cobalt-supply-map.md`),
   `sites.csv`, `events.csv` and the entry list are the product.
3. No command and no Eurostat reader now. A reader comes only after the owner has read the page and asks for
   a second commodity or for the flows.
4. This ticket: the next look, so that nobody must remember it.

When: not before 2027-03-15 (the IMF price of February 2027 closes the window of the stop of 2026-11). Sooner
if a government or an operator makes public a new act that stops or frees cobalt supply.

The three conditions for a verdict of T1 (all three, else the verdict stays "not decided"):
1. Three or more episodes enter by the rule of Amendment 1 and were not seen: the price direction around the
   episode was not known to the person or the model that applies the rule, before the entry. Today 1 episode
   is not seen (the stop made public on 2026-11-23).
2. The entry list is closed and merged before the price is read around any event.
3. Each episode has its full window (the month before the event to 3 months after it) in the IMF series.

Limits that stay: no cobalt price level and no price series on a public page; CTCPM numbers as sums or cited
numbers only; Comtrade rows in the private store only; no purchase of data.

Notes of Quality and Risk at the gate of the entry list (2026-12-22):
- Nobody waits for T1. With one clean episode now, a verdict needs two more new acts; that can take years. All
  episodes before 2026 are seen, for the author and for the reviewer, so the history is a description only.
- Keep the stop of 2026-11 clean: no agent and no page reads the cobalt price after 2026-11-23 before the
  window closes in March 2027 and the test code is on main through the gate.
- The 6 open candidates need no work: they are seen in any case.
