---
id: T-20261222-e7-s6-cobalt-map
title: E7.S6, the cobalt map for the owner - the tables `sites` and `events`, and the kg by operator and by destination out of the DRC, with no reader
area: docs
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S6
branch: econ/e7-s6-cobalt-map
created: 2026-12-22
acceptance: One page on main for the owner, through the gate of Quality and Risk. It gives, for cobalt - the countries, the towns, the mines and the operators with the share of each in world mine output; the kg out of the DRC by operator and by destination country (CTCPM Table 8 and Table 14, as cited numbers, one quarter checked by hand); the events list with each "secondary" fact read at its source or marked. The page shows no price level and no price series. It also gives two numbers - the cost of the agent pass on the DRC tables for one quarter, and the estimate of a reader - and the result of the check of UN Comtrade and US Census access with no key.
---
Order of the Head of Staff, 2026-12-22 22:22 UTC, after the design page
`analysis/macro/2026-12-22-e7-supply-map-design.md` (PR 594). The part that answers the owner comes first; a
reader comes only where it shows value.

Steps of this ticket (Economics, no work of Technology):
1. `events` for cobalt: read each "secondary" fact at its source. Start with the stop of exports of 2026-11-30.
2. `sites` for cobalt: the USGS chapters and the operator reports (Fundamental Research is asked for the
   operator reports that it has).
3. The kg by operator and month, and by destination country, from the CTCPM tables. An agent or the head reads
   them; the head checks one quarter by hand against the file.
4. Check at the source if UN Comtrade and the US Census Bureau give the cobalt codes with no key.
5. The owner page.

Not in this ticket: the Eurostat reader (Technology, its own ticket); the reader of the DRC PDF tables (decided
after this ticket, from the two numbers); the command and the tests T1 and T2 (last).

Limits: 300 USD for the pilot; one message to the Head of Staff at 150 USD. No second commodity before the
owner has read the cobalt page. Terms: CTCPM "Tous droits réservés" (cited numbers, no copy of the file);
Comtrade rows in the private store only; no cobalt price level on a public page.
