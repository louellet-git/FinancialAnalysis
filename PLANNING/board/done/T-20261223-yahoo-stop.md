---
id: T-20261223-yahoo-stop
title: "No program sends a request to Yahoo"
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.1
story: E5.S2
branch: claude/yahoo-stop
created: 2026-12-23
merged: pull request 634
acceptance: "The lowest request function refuses each Yahoo address (test); `fa sync`, `fa prices` and `fa trade fetch` do not ask Yahoo; the daily update of the store asks for no price; the stored files do not change."
---
Ruling of Quality and Risk, 2026-12-23 (its RECORD.md, 9192a8db), and order of the Head of Staff, 01:07 UTC.

**Cause.** The terms of Yahoo forbid automated access. The programs used it since November; nobody had read section 2(d) before 2026-12-23.

**Done.**
- `mapcheck::http::refused_host`: each request and each redirect passes it. A new caller cannot go around it.
- The source order of the prices, the plan of `fa sync` (prices, intraday, futures) and `fa trade fetch`.
- A stored Yahoo price file gets no new row and no replacement, unless a person names a source.
- Store workflow `daily-update.yml` (store commit 8bf1fba30, before the next run): SEC, Treasury and Federal Reserve only. It stops if a price or estimates
  file changes.

**Not done here:** the replacements (the four tickets `T-20261223-yahoo-*`).
