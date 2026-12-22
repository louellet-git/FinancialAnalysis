---
id: T-20261222-window-guard
title: "A backtest that reaches a registered test window refuses to run unless the call names the window"
area: trading
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.5
story: E4.S1
branch: claude/window-guard
created: 2026-12-22
acceptance: "A backtest command whose dates reach a registered window stops before it reads a price, prints each window and the option that names it, and writes nothing; with the window named it runs and writes the read record as today; with no --end the run ends the day before the first such window and says so; a hypothesis run of record works as before; tests with fixed inputs show each case."
---
Order of the Head of Staff, 2026-12-22. Cause: on 2026-12-22 at 20:41 UTC an exploratory `fa portfolio backtest --strategy value-rank` of the Head of Technology had no `--end`,
so it ran to the last day and read three registered windows (records of `window-read-20261222T204139Z.json` in `trading/runs/`). The harness
only warned after the run ("GATE: BREACH registered_window_read"). A rule that a person or an agent must remember is a fault.
Merge it before the next stock backtest.
