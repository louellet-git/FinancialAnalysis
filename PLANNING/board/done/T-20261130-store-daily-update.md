---
id: T-20261130-store-daily-update
title: Daily automatic update of the data store after the close (public sets first), with a check that fails loudly
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
story: E3.S6
order: 1
branch: claude/store-daily-update
created: 2026-11-30
merged: none here (the work is the workflow daily-update.yml of the store, first run 2026-11-30)
acceptance: Each market day after the close, an automatic run brings the SEC facts, the Treasury curves and the Federal Reserve sets of the lists up to date inside each source's limits, commits them to fa-data, and ends with a check that the commit of the day exists and holds the day's files (else it fails, and the failure is seen); the weekly line says what is old; the first five runs have a measured cost.
---
Decision of the Head of Staff (2026-11-30), with Luc's word "Please take ownership of decisions regarding the system":
build 1 of the warehouse plan. Form: a GitHub Actions workflow in fa-data for the public sets (no model, no key),
a scheduled task into a writer session for what needs a key. Price and estimate files only after the store is private.
