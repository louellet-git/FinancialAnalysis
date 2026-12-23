---
id: T-20261223-yahoo-futures
title: "The futures values come from a source with clear terms, not from Yahoo, or the command stops"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.94
story: E5.S2
branch: claude/no-yahoo-loaders
created: 2026-12-23
acceptance: "`fa futures quote`, `history` and `curve` make no request to Yahoo; each root has a source with its terms read, or the command stops with a plain message; the ticket lists what stops and which test or page used it."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/futures/yahoo.rs`, `facts.rs`, `mod.rs`, `check.rs`. First find which running test reads a futures value. A free source for CME futures with clear terms is probably not available: then say what stops.
