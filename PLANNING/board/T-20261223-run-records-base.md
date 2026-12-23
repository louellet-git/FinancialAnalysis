---
id: T-20261223-run-records-base
title: The run record test compares with the main that the GitHub check started on
area: engine
status: backlog
owner: louellet-git
requested_by: louellet-git
head: technology
order: 5
story: E4.S7
branch:
created: 2026-12-23
acceptance: "On GitHub, `rust/tests/run_records.rs` compares the records with the main commit that is a parent of the tested merge commit, and a merge to main during a check does not fail it. A removed or changed record still fails (planted fault). A test shows both. The gate of Quality and Risk passed."
---
Cause (2026-12-23, pull request 654): the check of head 5846d743 started at 08:42 UTC with main 5f017da7. Pull request 656 went to
main during the check, with new run records. The test does `git fetch --depth=1 origin main` and uses `FETCH_HEAD`, which is the newest main. So it
said "a record is never removed", but no person removed a record. The false failure costs one more check of about 10 minutes.

Proposal: with `GITHUB_ACTIONS` set and a merge commit at `HEAD`, read the first parent of `HEAD` (`git cat-file -p HEAD`), fetch that
commit, and use it. Without a merge commit (a run on main), keep the rule of today. This test is a control of Quality and Risk.
