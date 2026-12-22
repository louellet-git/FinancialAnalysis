---
id: T-20261130-fiscal-year-label-5253
title: Two annual rows get the same fiscal-year label for a 52/53-week filer (JNJ 2023-01-01 and 2023-12-31)
area: engine
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
story: E1.S2
order: 3
branch: claude/share-count-fy-label
created: 2026-11-30
acceptance: Each annual row of a 52/53-week filer has its own fiscal-year label (by the rule of the filer's fiscal year, not by the calendar year of the period end); a fixed-answer test on the JNJ fixture shows the period ends 2023-01-01 and 2023-12-31 as two years; the vintage backtest and the report give a point-in-time base for each vintage; the changed reference values are in a table for the model-change gate.
---
Found on 2026-11-30 in the fix of `T-20261121-backtest-10ka-vintage` (pull request 316): the JNJ fixture has the period ends
2023-01-01 (filed 2025-02-13) and 2023-12-31 (filed 2026-02-11), both labelled 2023. The fix of that ticket made the choice point in time,
but a base with period end 2023-01-01 is still labelled 2023. It concerns every 52/53-week filer. See
`docs/models/vintage-backtest.md` (limits).
