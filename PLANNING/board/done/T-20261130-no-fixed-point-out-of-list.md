---
id: T-20261130-no-fixed-point-out-of-list
title: Take a company refused for no fixed point of the equity weight out of the list median (A-039)
area: engine
status: done
merged: PR 395 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: V4
order: 0.021
branch: claude/no-fixed-point-out-of-list
created: 2026-11-30
acceptance: In `fa dcf implied` and every list search, a company with the refusal "no fixed point of the equity weight" at our premium is not in the median and is counted by reason; a test shows the median and the list premium equal with and without it; the regime dates are run on main and on the branch; A-039 says the change.
---
Asked by the Head of Staff on 2026-11-30 after the trace of the list premium of 2026-11-20 (3.07% -> 3.19%, PR 333).
Same class of defect as PR 361: a refusal counted as the number 0 in the median. On 2026-11-20 (S&P 500, store
48f0b33) 13 companies (for example AMZN, INTC) count as 0; the list premium is 3.19% with them and 3.44% without them.
A member that has a value at our premium keeps its model value at each trial premium (0 where its equity is not positive
at that trial premium): a continuous model result, not a refusal; the membership does not change inside a search.

Closed 2026-12-01: merged in PR 373 (82d749c) after the model-change gate of Quality and Risk; the market premium of record of 2026-11-20 is 3.44%.
