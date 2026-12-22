# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-22 17:00 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file. 2026-12-22: "Yes hold removed, continue work"; "take
  ownership, and bring us towards our goal of a small profitable firm + addressing tickets logged by owners"; "We also
  need our macro model up and running too".
- Paper account: 19 names of dcf-stocks (firings off; they stay to the March rebalance:
  `trading/runs/dcf-sleeve-paper-v1/RULE-OWNER-DECISIONS.md`); no SPY share, no option, no open order. The Head of
  Staff switched off the firings of spy-a and spy-opt-b on 12-22: do not switch them on. No task of the old sleeves is
  renewed after 12-31. A new sleeve gets new firings from the repo texts.
- Daily: a one-shot reminder at 16:22 NY runs `fa algo report --date <today>` (GET only), then the next reminder.
  12-21: PASS, dcf-stocks 4.78% under its peak. A STOP NOT CHECKABLE day: no message, a row in the journal
  `stop-not-checkable-journal.md` (branch claude/quant-snc-journal). A different BREACH: the exact line to Quality.

## Next (order of the Head of Staff, 2026-12-22)
1. `T-20261222-sleeve-start-safe` (A-119): PR 562, at the gate of Quality. Then Quality clears the dates.
2. `T-20261222-insurer-backtest` (row I4), then S4. The rules file and the engine are pushed, not run: Quality rules on
   the power (0.22), the benchmark and the publication of the model amounts first.
   B3 (one report form) is in build at Technology. `T-20261121-paper-alpaca-chain` is on this path.
3. `T-20261214-e7-signals`: signal B failed all four tests (branch claude/quant-e7-signal-b; the PR adds its QUEUE.md row
   after PR 560). Signal A waits for the loaders and GVZ.
4. `T-20261222-own-sleeve-gross` (coded, PR after 562); then the firing texts with a test, the evening rehearsal (PR 530, draft), the replay test.
5. The owner tickets of E4.S5 and E4.S7 in batches: one PR for a group of related faults, each with its test. A ticket
   with no value now: its id and one line of reason to the Head of Staff, who decides.
- February: tell Quality if dcf-stocks is under its 10% stop; a March rebalance under a stop needs a code path first.

## Rules learned (tested)
- A mutant copy that shares CARGO_TARGET_DIR with the branch replaces its test binary. Give each copy its own folder.
- Test builds of a team run: CARGO_PROFILE_TEST_OPT_LEVEL=0; the repo profile only for the suite before the PR.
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

## Team line (2026-12-22)
Lesson: I gave the cause of a refused firing two times before I read its log, and it was wrong two times (12-10 cleared;
the 12-16 refusal was the gross check). Change: read the log of the firing first (get_trigger, list_events), then state
the cause. No agent or skill change.

Dream pass: 2026-12-22 17:00 UTC, after the compaction; hook not seen. Next: before the next compaction.
