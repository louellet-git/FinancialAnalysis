---
id: T-20261130-m2-walk-forward
title: One walk-forward command for the automatic model, one page, a scheduled run (chain M2)
area: engine
status: done
merged: PR 407 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.022
branch: claude/m2-design-v4
created: 2026-11-30
acceptance: The design passed its gate before the first run; the run of record is on main with its run time and token cost.
---
Chain row M2 (`PLANNING/board/EPICS.md`), with Technology. Needs M1 and B2. Design:
`analysis/priors/walk_forward_design_2026-11-30.md` (at the gate of Quality and Risk). Owner word of 2026-11-30
relayed by the Head of Staff (RECORD).

**Done, 2026-12-01.** The design (version 5, frozen, e954025; file commit 878d3b4) passed the gate of Quality and Risk
before the run of record. The run of record is on main through PR 382 (bf8b2f5): `analysis/priors/walkforward_record_2026-12-01.md`,
store 5db94b04, code 8ba49d3, run time 166 s, token cost 0. Validated by Quality and Risk (PASS-WITH-NOTES on the numbers).
Result: TOTAL FAIL on the seen cuts 2017-2023, not blind (S FAIL, P PASS, H PASS, B FAIL, V1 FAIL, V2 FAIL, V3 FAIL). Run 1
(design version 3) stays the record of that version (TOTAL FAIL). Next: the power of the test (ticket T-20261201-m2-power,
plan `analysis/priors/walk_forward_power_plan_2026-12-01.md`); the blind table needs M1 and M3.
