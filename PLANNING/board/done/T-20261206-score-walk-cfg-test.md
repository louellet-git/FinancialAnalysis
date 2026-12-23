---
id: T-20261206-score-walk-cfg-test
title: "The score-key guard walk reads the code after a test-only item; then the list of the 37 files out of the walk"
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 6
story: E6.S6
branch: claude/live-closes
created: 2026-12-06
merged: pull request 636
acceptance: "Part 1: `reached()` in rust/src/portfolio/panel.rs stops reading a file only at a `#[cfg(test)]` that a module follows; a mutant test shows that production code after an early `#[cfg(test)] fn` is reached; the guard test passes on main with the same exclude list. Part 2 (after part 1): the 37 files that the walk does not reach go into rust/score_key_exclude.txt, with the proof of stage 2b and a full-text walk run; Quality and Risk gates it."
---
Decision of the Head of Staff (2026-12-06): starts after the reset of 2026-12-09, after the paper host; the fix comes first,
because a wrong exclusion gives an old panel with no warning.
Part 1 is finding 1 of the QA gate of PR 493. Today `reached()` reads a file up to its first `#[cfg(test)]`. No reached file
has a `#[cfg(test)]` on an item that is not a module (QA checked each file of the full-text walk), so the list is correct
today. Such items exist in files that the walk does not reach now (dcf/market_jst_score.rs, walkforward.rs, wf_v6.rs,
wf_power.rs, trading/algo/paper.rs).
Code of part 1 (not merged, no pull request yet): branch claude/score-walk-cfg-test, commit 9cc6f13 (`score_text`; mutant test
`the_walk_reads_the_code_after_a_test_only_item_and_not_a_test_module`, which fails with the old rule; the reach is 62 files
with both rules today). Merge main into it before the pull request, and run both suites again.
Part 2: on the 139 commits of stage 1, the full list gives 106 key changes against 118 with the list of PR 493 (12 more
avoided). PR 493 also moved `print_rows`, so `dcf/assumptions.rs` left the walk too: measure the count again.

Part 1 tested on 2026-12-22 with main merged in (4f1d644): `cargo test --locked` for `rust/` 2,049 passed, 0 failed, 5 ignored; `rust/mapcheck`
182 passed. The diff has one new test and removes none. The walk reaches 62 files with the old rule and with the new rule.
Part 2 comes on a new branch after the merge of part 1 (condition of Quality and Risk).

Part 2 measured again on 2026-12-22, in one key change with the run-time read (branch claude/live-closes, `T-20261222-price-source-stop`):
59 files, not 37, one line each in `rust/score_key_exclude.txt`. The walk reaches 66 files. `src/lib.rs` stays in the key.

