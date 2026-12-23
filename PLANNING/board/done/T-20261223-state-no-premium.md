---
id: T-20261223-state-no-premium
title: fa macro state - never print a premium that was made with run-time closes; an option that prints "no permitted source" for the premium with no red run
area: cli
status: done
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S3
branch: econ/state-no-premium
created: 2026-12-23
acceptance: `fa macro state` skips a premium run that used run-time closes (`live_closes` = yes in its row, or `--live-closes` in its run record). `fa macro state --no-premium` prints the three premium rows empty with the source text "no permitted source of closes for the premium (hold of 2026-12-23)" and exit code 0. Tests for both, both test suites pass, the code review of Technology and the gate of Quality and Risk pass. The real command on the store prints no value of the run d704b4994a13.
---
Hold of the Head of Staff, 2026-12-23 05:43 UTC: no new number that derives from Alpaca data on a page of the repo or in the store, until
Quality and Risk rules. The weekly premium point is now made with Alpaca closes that are read at run time. The state file goes into the
store each Saturday, so the command must not copy that value. The Head of Staff asks for a plain "no permitted source" line in place of a
red run from 2027-01-02.

**Result, 2026-12-23.**
- A run is skipped when its row has `live_closes` with a value other than empty or `no`, or when the command of its run record has
  `--live-closes`. The selection takes the best run that is not of this type.
- `--no-premium`: the three premium rows have no value and no data date, with the source text "no permitted source of closes for the
  premium (hold of 2026-12-23)". The premium is not read, and the rows do not make the run late.
- When the premium is late or absent and a newer run was skipped for this reason, the message says so.
- Four new tests (13 in the module). Mutant of the agent: without the skip, three tests fail.
- Real runs for 2026-12-23 on the store (commit 70091cf9e): without the option, the run of engine 079b22470980 with the anchor 2026-12-15
  is taken, not the run d704b4994a13; with the option, the three rows say "no permitted source".
- Limit: the skip needs one of the two marks. A run from run-time closes with no mark would be used. The weekly run of Technology writes
  both marks.
