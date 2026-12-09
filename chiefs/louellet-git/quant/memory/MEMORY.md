# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-08 17:15 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file.
- Sleeves on the paper account, each in three firings a weekday (A 09:35-11:40, B 11:45-13:40, C 13:45-15:55 NY):
  spy-a (1 SPY share, task paper-spy-step-a), spy-opt-b (one long SPY call, paper-spy-option-b, plus a close-only
  firing 11:35-15:55), dcf-stocks (20 names, strategy targets, paper-dcf-stocks, cron 8-11 Dec). Each firing: fresh
  container, clone, build, 9-minute chunks with --until. Read one: get_trigger -> last_run.session_id (cse_X =
  session_X) -> list_events kinds ["result"].
- 12-08: the FIRST FILLS of dcf-stocks: 8 of 8 (VIRT ADT JEF CPB PR MGM RYAN CAG); FNF, DVA refused (spread); no order
  before 11:09 (the IEX quote of VIRT had ask 0). At 11:18 a BREACH "STOP NOT CHECKABLE" (BF-B, MOG-A in the benchmark
  list: Alpaca HTTP 400 for the chunk) stopped every sleeve. Fix PR 520 (report of 12-08 then RISK PASS); waits for
  Quality's gate. spy-a A: 7 fills, flat. PR 479 smoke: same-container part correct; new-container part open.
- End reminder 12-11 16:15 NY disables the three dcf firings and gives Quality the filled share.

## Next
- Merge PR 520 after the gate and green CI; read the next dcf firing (the order day goes on only if C starts).
- T-20261207-firing-texts-in-repo (order 1) before any new firing; then T-20261208-targets-alert-at-day-end,
  T-20261208-report-old-targets-files, T-20261205-targets-request-budget, and the other backlog tickets.
- Then the two-leg put credit spread order (I3, 6f) and I4 (insurer backtest).

## Rules learned (tested)
- A dry run without --send does not run the --send checks (task arguments, keys). Test the exact firing command
  with a unit test (plan_mode with entrypoint remote_trigger) before the first --send firing.
- A firing text must print the `fa:` line first: the usage text after it is longer than a tail of 80 lines.
- A batched request to Alpaca fails whole on one store-form name (BF-B): test with one dash name (docs/traps).
- Run the real command myself before I pass an agent report on; check a defect report of a head against the data.
- A formula needs a fixed answer from an independent source at each branch, and a mutant that must fail.
- A new ticket goes on main before its work (`fa board check`). One branch for each ticket, from origin/main.
- Do not push to an open code PR except to correct it (each push runs the paid check).
- A section 8 control beats my brief: read the control text before I brief an agent on order code.
- No --send from an interactive session; only from an approved scheduled firing (entrypoint remote_trigger).
- No automatic Cboe read. Alpaca: no raw quote or option bar in git or the store. Paper orders only.
- Messages: one per validated result or blocker to the Head of Staff; no status reports. At 85% account use,
  start no new build or long run.

## Standing words of the person
- "You don't need me to tell you to continue unless I tell you to stop": report, then take the next ticket.
- "Before asking me anything, please look into it": research first; a question carries a recommendation.
- "for quant work, we're going to require as continuous as possible" (2026-11-21).
- "whatever is repeatable ... is built into the correct engine" (2026-11-21).
- "the agents should not be overly sophisticated just overall lean and of quality".

## Team line (2026-12-08)
Lesson: one store-form name (BF-B) in a batch of 100 makes the whole Alpaca request fail; the tests had no dash name.
Change: a trap entry (docs/traps/2026-12-08-alpaca-symbol-dot-form.md) and a test with dash names (PR 520). No agent
or skill change: the data-source-onboarding skill already points to the trap list.

Dream pass: 2026-12-08 17:15 UTC, after the compaction (the pass of 12-07 22:00 covered the work before it); hook not
seen. Next: before the next compaction.
