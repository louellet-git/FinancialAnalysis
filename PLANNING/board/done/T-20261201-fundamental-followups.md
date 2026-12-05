---
id: T-20261201-fundamental-followups
title: Close three small follow-ups of the V5 validation and the market gauge
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: V5
order: 0.025
branch:
created: 2026-12-01
merged: PR 399 (b157415)
acceptance: The walk-forward page says "fitted on all years" only for a table that is not a cut table; its deflated Sharpe text names weekly Sharpe ratios of the rules; `fa dcf premium-series --solution-out FILE` writes the count of the members with no fixed point at s1 for each week (the main CSV keeps its columns); tests pass.
---
From the validation of V5 by Quality and Risk (MIN-B, MIN-D; MIN-A is the panel code of Technology) and from the promise to
Economics of 2026-11-30 (the solution flag of rule G4 as a column of the premium series).

Board update 2026-12-05 (Head of Staff): back to `backlog`. A part is merged (PR 399) and its branch is gone; the open parts are in the text above. The head sets `in-progress` with a new branch when work starts again.

Board update 2026-12-05 (this head): done. The three parts are on main (e817329, c4cf426; PR 399): the table text, the weekly Sharpe text and `--solution-out`.
