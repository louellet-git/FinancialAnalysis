# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-16 17:40 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file. 2026-12-09: "hold off work after 15% used" (weekly
  limit): only the work that the Head of Staff names, in the first part of a week.
- Sleeves on the paper account: spy-a (firings A and B still on: the disable was refused; C off), spy-opt-b (A, B, C
  and close-only on; holds no option), dcf-stocks (19 names held, firings off since 12-11; positions stay to the March
  rebalance: `trading/runs/dcf-sleeve-paper-v1/RULE-OWNER-DECISIONS.md`). Read a firing: get_trigger ->
  last_run.session_id (cse_X = session_X) -> list_events kinds ["result"].
- Daily: a one-shot reminder at 16:22 NY runs `fa algo report --date <today>` (GET only); a BREACH line goes to
  Quality the same day; then the next reminder. 12-15: dcf-stocks 7.09% under its peak (the 10% stop is at 17994.13).
- Merged: PR 526 (the 5% check uses the close before the order day); PR 545 (item 2: stop markers `fa-stop-<scope>-<date>`
  on the paper watchlists, STOP/BREACH split, `trading/algo/stops.toml`). Quality PASS and merge; CLEARED-2026-12-10
  is on main (PR 546), so no start is refused. PR 530 (`fa algo gate`, draft) waits.

## Next
- Item 2 is done (PR 545). Send each "ALERT STOP MARKER NOT WRITTEN" line to Quality on its day (16:22 check).
- Smoke for Quality: send the first --send start line of spy-a or spy-opt-b after PR 545 (marker read, gate pass).
- February: tell Quality if dcf-stocks is under its 10% stop; a March rebalance under a stop needs a code path first.
- On hold: the gross check (item 1, after item 2), the bid mark for STOP NOT CHECKABLE, the FR conditions 2 and 3, PR 530 and the evening rehearsal, the replay fixtures, the firing texts ticket, I4.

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

## Team line (2026-12-16)
Lesson: a rebuild of a run's stop from the broker's minute bars did not give the run's stop (12-10: 10 USD off on a
2% line), so a run-time stop must be a record of the run, not a later calculation. Change: no agent or skill change:
the point-in-time-test skill covers rebuilds; the finding goes in the ticket and the PR text.

Dream pass: 2026-12-16 16:30 UTC, after the compaction (the work of 12-09 to 12-15 is in the State above); hook not
seen. Next: before the next compaction.
