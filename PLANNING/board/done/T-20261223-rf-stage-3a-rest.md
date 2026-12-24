---
id: T-20261223-rf-stage-3a-rest
title: "RF stage 3a, the rest: the tests go out of the files that Quant uses now"
area: importer
status: done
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

2026-12-24: done for eight files (`market/splits.rs`, `splits_rules.rs`, `portfolio/harness.rs`, `trading/algo/cli.rs`, `engine.rs`, `option.rs`, `scorecard.rs`, `targets.rs`).
Three files keep their tests inside. `market/alpaca.rs`: the same tripwire counts the trading hosts in this file, tests included, and a move changes the counts. `trading/algo/targets_run.rs`: its tests have order words, and the tripwire `no_order_code_in_the_repo` refuses a new file with them; the control is
not made looser for a move. `trading/algo/report_form.rs`: other test modules use its test module. The files below 250 lines stay as they are. Stage 3b (the split of `paper.rs`) is
done by Quant (pull request 682). With this ticket the plan of `docs/research/refactor-evidence-2026-12-02.md` is complete.
