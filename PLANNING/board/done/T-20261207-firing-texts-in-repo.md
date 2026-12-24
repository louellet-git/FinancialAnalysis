---
id: T-20261207-firing-texts-in-repo
title: The firing texts of the order tasks are in the repo, and a test passes each command through the task check
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-targets-batch
merged: pull request 679
created: 2026-12-07
requested_by: merlan1996
acceptance: Each firing text of each order task is a file in the repo. A test reads the `fa algo run` command of each file and passes it through `check_order_task` on a date in the task window: each command is accepted. A changed option in a file makes the test fail. Each scheduled firing is a copy of its file. Done before the next new firing of any sleeve.
---
Cause: on 2026-12-07 the three dcf-stocks firings stopped with exit 64, because the firing text did not have `--poll-secs 5` (PR 517). The Head of Staff asked for one of two ways. Chosen: the texts in the repo with a test. Not chosen: the program builds the options from the task record, because then the check of the options against the record always passes (a control of Quality and Risk; a change of a control needs a review).

2026-12-22: the three texts of `paper-dcf-stocks` are in `trading/algo/firings/`, an exact copy of the prompts that ran from 2026-12-08 to 2026-12-11. The test `firing_tests.rs` passes each command through the checks of a `--send` start and refuses a changed option. The two SPY tasks have no file: their firings are off and the tasks end 2026-12-31. A new task that ends later needs its files, or the test fails.
