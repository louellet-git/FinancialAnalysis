---
id: T-20261121-rates-append-dup
title: Stop the Treasury curve refresh from adding a date that the file has
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: quant
story: E5.S1
order: 1.0
branch: claude/quant-recon-rows
merged: pull request 623
created: 2026-11-21
acceptance: A refresh of `rates/treasury_nominal_<year>.csv` replaces or skips a date that the file already has, a test with a file that already has the last date proves it, and `fa rates` gives the same output as before.
---
Found by Fundamental Research and reported by the Head of Technology (2026-11-21): a local refresh (`fa rates` or
`fa sync --only rates`) appended the 11/20/2026 row of `data/raw/rates/treasury_nominal_2026.csv` a second time, with
the same values. The store copy has it one time, so the defect is in the append path of `rust/src/rates.rs`. The readers
keep one row today, so no result is wrong. Agent: `rates-credit-quant`. Gate: `code-reviewer`.

2026-12-07: the fix and its test are on branch claude/quant-rates-dup (commit 05deb9c, 2026-11-21) with no pull request. Next: put it on a new branch from origin/main, run both suites, then the gate of `code-reviewer`.

2026-12-23: done on branch claude/quant-recon-rows. A refresh keeps each date one time, newest first, with a test.
