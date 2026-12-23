---
id: T-20261222-session-cost
title: "Cost of the heads: the cost by class for each session and day, the scheduled tasks, and a kept build"
area: planning
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1.5
story: E6.S5
branch: claude/session-cost
created: 2026-12-22
acceptance: "(1) `fa usage` prints for each session and day the cost by class (input, cache read, cache write, output), the number of calls and the mean context size at a call, with a test; (2) the ticket has the measured cost of the daily option save in the head session against a new small session, and the choice; (3) a proposal with the measured time and disk of a kept `fa` build in the setup script of the environment (the owner decides)."
---
Order of the Head of Staff, 2026-12-22 (owner word 21:26 UTC on an efficient system). Do it after row B3. Finding: the largest cost of each head is the read of
its own context at each call, so the cost follows the context size times the number of calls.

For (2): the option save needs 4 more market days (16 of 20 on 2026-12-22). In November the new sessions of the first try could not push to the store,
so check the push right first.
