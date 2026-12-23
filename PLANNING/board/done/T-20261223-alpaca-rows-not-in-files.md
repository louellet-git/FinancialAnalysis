---
id: T-20261223-alpaca-rows-not-in-files
title: "No command writes an Alpaca price row into a clone of the store"
area: importer
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.95
story: E5.S2
branch: claude/alpaca-files
created: 2026-12-23
acceptance: "`fa prices get`, `fa prices intraday` and the jobs `prices` and `intraday` of `fa sync` write no Alpaca row when the cache is a git work tree (the clone of the store): a plain message names the rule; in a cache with no git they work as before; a fixed test for both cases."
---
Found at the Yahoo removal (2026-12-23). An Alpaca price is class P (`chiefs/louellet-git/quality/RECORD.md`, 2026-12-23): never in the store. Today only a check in
the daily update of the store stops it (a changed price file is red). `fa prices intraday` also merges Alpaca bars into the frozen Yahoo file `trading/SPY_5m.csv`.
`market/live_closes.rs` has the test of a git work tree already (`refuse_tracked_output`): use it.
