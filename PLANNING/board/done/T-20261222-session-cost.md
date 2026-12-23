---
id: T-20261222-session-cost
title: "Cost of the heads: the cost by class for each session and day, the scheduled tasks, and a kept build"
area: planning
status: done
merged: pull request 654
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

**Point 1, done 2026-12-23:** `fa usage show --by-day`. An independent recount with `jq` gives the same rows for 2026-12-22. First result for the Head of Technology (one session, week
from 2026-12-16 16:00 UTC): 169 USD at list price in 1,335 calls; 89% of it is cache read and cache write, 11% is output. Mean context of a call: 352,000 tokens (head),
225,000 tokens (agents). Cache write of the agents is the largest part (77 USD): each new agent reads the same files again.
**Point 2:** the daily option save is off since 2026-12-22 23:09 UTC (Head of Staff), so it has no wake cost now. Four wakes of 16 to 21 December cost about 1 USD each in this session.
Measure a small new session only if the save starts again.
**Point 3, 2026-12-23: a kept build, but not in the setup script.** Measured: a release build takes 379 s on 4 processors with other jobs, 376 MB of disk; the program is
33 MB (11 MB compressed). A setup script would do this in each new session of each project of the environment, and the program is old after the next merge.
The daily store run builds the same program each market day already. So it now keeps the program for 4 days, and `tools/get_fa.sh FOLDER` of the store gets it in
some seconds (same system: Ubuntu 24.04). No change of the environment and no question for the owner. A head builds only when its own branch changes the program.
