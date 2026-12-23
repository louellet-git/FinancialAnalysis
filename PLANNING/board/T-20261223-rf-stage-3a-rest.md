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

Answer of Quant, 2026-12-23: `market/option_arb.rs` is free now. Not free until three branches of Quant are on main (they wait for the owner's word on
pull request 562): `trading/algo/`, `portfolio/harness.rs`, `market/alpaca.rs`, `market/splits*.rs`, `rates.rs`. `paper.rs` leaves this ticket: a branch of Quant
splits it and moves its tests.

2026-12-23: the tests of `market/option_arb.rs` are in `option_arb_tests.rs`. The other files wait for the three branches of Quant.
