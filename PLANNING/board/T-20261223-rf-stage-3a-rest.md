---
id: T-20261223-rf-stage-3a-rest
title: "RF stage 3a, the rest: the tests go out of the files that Quant uses now"
area: importer
status: backlog
owner:
requested_by: louellet-git
head: technology
order: 2
story: E6.S6
branch:
created: 2026-12-23
acceptance: "The sorted list of test names is the same before and after; both suites pass with the same counts; no code line outside a test module changes."
---
Files: `trading/algo/`, `portfolio/harness.rs`, `market/option_arb.rs`, `market/alpaca.rs`, `market/splits*.rs`, `rates.rs`. Start after the word of Quant, with the same method
as `T-20261223-rf-stage-3a` (each moved line stays the same; the new file has `tests` in its name, so it is out of the score key).
