---
id: T-20261222-a1-entry-form
title: Write the entry form of the idea queue and the rule that refuses a hypothesis run with no power line
area: docs
status: done
merged: 2026-12-22 (#560, 6305c4c)
owner: louellet-git
requested_by: louellet-git
head: quality
order: 1
story: A1
branch: claude/happy-dirac-iudepz
created: 2026-12-22
acceptance: trading/hypotheses/README.md has the entry form (reason for the edge and who pays, target edge from a decision rule, power on our data, cost) and the queue order; trading/hypotheses/QUEUE.md exists; the harness refuses a run of a new file (an id not in ENTRY_EXEMPT) with no [entry] or no power line, and a run with power below 0.5.
---
Row A1 of `PLANNING/board/EPICS.md`. Order of work of the Head of Staff, 2026-12-22 (item 2). The code part (the refusal in the
harness, `rust/src/portfolio/harness.rs`) is in the same pull request; Quant Research reviews it. Row A1 ends when three ideas went through the queue
to a verdict. The first idea that waits: the month turn on small companies (owner question of 2026-12-11).
