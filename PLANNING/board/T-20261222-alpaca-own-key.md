---
id: T-20261222-alpaca-own-key
title: "For the heads of merlan1996: read Alpaca closes with your own key; the store closes stop on 2026-12-16"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 1
story: E5.S1
branch:
created: 2026-12-22
acceptance: "The heads of merlan1996 confirm in this ticket that a program of theirs that needs a close after 2026-12-15 reads it with the key of the account of merlan1996, and that no copy of an Alpaca bar goes into the store or the repo."
---
A request to `merlan1996` (`chiefs/ORIENTATION.md`: the other person decides if their heads take it).

- The Nasdaq site refuses our client since 2026-12-17. The daily closes of the shared store stop on 2026-12-16 (SPY and 101
  other tickers: 2026-12-15). Do not use a store close as the close of today.
- The Alpaca terms permit personal use only, so the store gets no copy of the Alpaca closes, and the key of `louellet-git` is not
  for a second person. The rule and the two clauses: `docs/DATA-SOURCES.md`, "Alpaca stock closes: no stored copy".
- Until `T-20261222-price-source-stop` gives the run-time read, a program reads the closes with its own Alpaca key.
