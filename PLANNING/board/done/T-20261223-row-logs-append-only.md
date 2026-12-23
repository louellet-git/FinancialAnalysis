---
id: T-20261223-row-logs-append-only
title: "The two logs that get a row at each write are append-only: blind_read_log.tsv and data_checks.csv"
area: trading
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.8
story: E4.S1
branch: claude/row-logs
created: 2026-12-23
merged: pull request 640
acceptance: "`cargo test` fails when the text of `analysis/priors/blind_read_log.tsv` or `trading/runs/dcf-sleeve-paper-v1/data_checks.csv` on main is not a prefix of the text here (only rows at the end are new), with fixed tests for a removed, a changed and an added row; the base is found as in `rust/tests/run_records.rs`."
---
Order of Quality and Risk, 2026-12-23 (gate of pull request 611). `rust/run_records.txt` cannot protect these two files, because each write changes their sha256.
