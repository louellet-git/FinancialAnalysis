---
id: T-20261202-treasury-url
title: Treasury daily yield-curve CSV gives HTTP 404 (the site moved); find the official new address and fix the loader
area: data
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/treasury-url
merged: pull request 423
created: 2026-12-02
acceptance: "`fa sync --only rates --force` downloads the nominal and real Treasury par curves of 2026 again from an official Treasury address read on the Treasury site; fixture tests; DATA-SOURCES row updated; the store run of the next market day passes its Treasury check."
---
The store run of 2026-12-02 (16:15 UTC): `daily-treasury-rates.csv/2026/all?type=daily_treasury_yield_curve...` and the real
yield curve give HTTP 404 (a Treasury 404 page; the site shows migrated content). The newest curve in the store is 2026-11-30,
so the store end check (Treasury at most 4 days old) fails from about 2026-12-05.
