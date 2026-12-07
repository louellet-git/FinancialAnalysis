# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-07 22:00 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file.
- Sleeves on the paper account, each in three firings a weekday (A 09:35-11:40, B 11:45-13:40, C 13:45-15:55 NY):
  spy-a (1 SPY share, task paper-spy-step-a), spy-opt-b (one long SPY call, paper-spy-option-b, plus a close-only
  firing 11:35-15:55), dcf-stocks (20 names, strategy targets, paper-dcf-stocks). Each firing: fresh container,
  clone, build, 9-minute chunks with --until. Read one: get_trigger -> last_run.session_id (cse_X = session_X)
  -> list_events kinds ["result"].
- dcf-stocks: the --send firings of 12-07 stopped with exit 64 (no --poll-secs 5 in my firing text; 0 orders).
  PR 517: a test of the exact command, targets-2026-12-08.csv (same 20 names, data cut 12-04, engines b6109ad and
  515ad21), first_build_date 2026-12-08. Firing texts fixed; cron 8-11 Dec; end reminder 12-11 16:15 NY disables them.
  Needs Quality's gate and a yes from Fundamental Research. If not merged before 09:35 NY, 12-08 sends nothing.
- PR 479 (start day cash flow) merged; smoke test open: firing B of spy-a on 12-08 (1 share held overnight).
- 12-07: spy-a 8 orders, -1.40 USD; spy-opt-b 10 orders, -9.00 USD; both stopped at the cap (a planned stop).

## Next
- Read the firings of 12-08 (dcf A first: the first fills of the sleeve); JOURNAL to Quality; one line to Staff.
- Tickets (backlog): T-20261205-targets-request-budget, T-20261204-option-close-days, T-20261203-option-feed-name,
  T-20261203-alpaca-403-kind, T-20261203-summary-shows-broker, T-20261121-rates-append-dup (fix on its branch).
- Then the two-leg put credit spread order (I3, 6f) and I4 (insurer backtest).

## Rules learned (tested)
- A dry run without --send does not run the --send checks (task arguments, keys). Test the exact firing command
  with a unit test (plan_mode with entrypoint remote_trigger) before the first --send firing.
- A firing text must print the `fa:` line first: the usage text after it is longer than a tail of 80 lines.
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

## Team line (2026-12-07)
Lesson: a dry run proves less than a --send run; the --send-only checks need their own test. Change: no agent or
skill change; the check is now a unit test in paper.rs (PR 517), which covers the gap at its source.

Dream pass: 2026-12-07 22:00 UTC, after the compaction; hook not seen. Next: before the next compaction.
