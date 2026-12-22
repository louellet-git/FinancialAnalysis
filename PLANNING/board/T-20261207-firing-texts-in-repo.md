---
id: T-20261207-firing-texts-in-repo
title: The firing texts of the order tasks are in the repo, and a test passes each command through the task check
area: trading
status: in-progress
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 1
created: 2026-12-07
requested_by: merlan1996
acceptance: Each firing text of each order task is a file in the repo. A test reads the `fa algo run` command of each file and passes it through `check_order_task` on a date in the task window: each command is accepted. A changed option in a file makes the test fail. Each scheduled firing is a copy of its file. Done before the next new firing of any sleeve.
---
Cause: on 2026-12-07 the three dcf-stocks firings stopped with exit 64, because the firing text did not have `--poll-secs 5` (PR 517). The Head of Staff asked for one of two ways. Chosen: the texts in the repo with a test. Not chosen: the program builds the options from the task record, because then the check of the options against the record always passes (a control of Quality and Risk; a change of a control needs a review).
