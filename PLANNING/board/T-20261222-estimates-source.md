---
id: T-20261222-estimates-source
title: "Search a free source of consensus estimates and earnings dates with terms that permit our use"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 5
story: E5.S2
branch:
created: 2026-12-22
acceptance: "One page of `docs/research/` or a table in this ticket gives, for each candidate, the terms (quoted, with the date), the cost, the coverage and the age of the data, and a yes or no; or it says that no free source exists. No purchase."
---
Nasdaq refuses our client since 2026-12-17, so the store gets no new estimate, price target or earnings date
(`docs/traps/2026-12-22-nasdaq-site-refuses-the-client.md`). Order of the Head of Staff, 2026-12-22: no purchase; each command that reads
estimates prints their date; search after row B3.

1. Read the terms first, before any request (skill `data-source-onboarding`). Do not get around a block, a login or a rate limit.
2. Earnings dates: the 8-K item 2.02 list of the SEC gives the past dates. Measure how well the past dates of a company give the next one.
3. The date line of the commands is a separate small part; do it with `T-20261222-price-source-stop`.
