# The sleeve v1 list comes only from the pinned engine; the sleeve engine of main differs since PR 333

*Trap:* Rule 2 of `trading/hypotheses/dcf-sleeve-paper-v1.toml` fixes the engine of the commit of the rule file
(b6109ad); a later engine is a new id. Since PR 333 (b23fadc) main gives the regulated utilities the template `utility`,
and `fa dcf sleeve` keeps only the template `standard`. So a build of main gives a different list. With store 48f0b33,
main has 10 to 12 fewer eligible names than b6109ad on 2024-08-20, 2025-11-20, 2026-08-20 and 2026-11-23 (AEP, ED, ETR,
EVRG, FE, NFG, PEG, PPL, SO, SWX, UGI, WEC and others). On 2024-08-20 one of the 20 targets differs (b6109ad: UGI at
rank 12; main: BJ at rank 20). The other three dates have the same 20 names, so a check on one date can miss it.

*What to do:* Make the targets of v1 only with a build of b6109ad (the order task). Make the eligible list of rule 6
only with commit 515ad21 (branch `claude/sleeve-v1-eligible-out`: b6109ad plus `--eligible-out`; its targets, log and
stderr line are byte-equal to b6109ad on the four dates). A build of main refuses the v1 rule file (exit 2; the message
names b6109ad). A backtest of the rule that uses the engine of main has no utilities: say so in its report
(`analysis/priors/sleeve_backtest_2026-11-30.md`, section 5, item 6). A change of the engine for the sleeve is a new
rule id, with its own pinned commit in `PINNED`.

*Evidence:* `pinned_refusal` and `PINNED` in `rust/src/dcf/sleeve.rs`; the tests
`a_later_build_refuses_the_v1_rule_and_names_the_pinned_commit` and
`the_command_with_the_v1_rule_file_exits_2_before_it_reads_the_cache` (`rust/src/dcf/sleeve_tests.rs`); the ticket
`PLANNING/board/T-20261201-sleeve-eligible-out.md`.
