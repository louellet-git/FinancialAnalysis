# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-23 21:10 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file. 2026-12-22: "Yes hold removed, continue work"; "take
  ownership, and bring us towards our goal of a small profitable firm + addressing tickets logged by owners"; "We also
  need our macro model up and running too".
- Paper account: 19 names of dcf-stocks (firings off; they stay to the March rebalance:
  `trading/runs/dcf-sleeve-paper-v1/RULE-OWNER-DECISIONS.md`); no SPY share, no option, no open order. The Head of
  Staff switched off the firings of spy-a and spy-opt-b on 12-22: do not switch them on. No task of the old sleeves is
  renewed after 12-31. A new sleeve gets new firings from the repo texts.
- Daily: a one-shot reminder at 16:22 NY runs `fa algo report --date <today>` (GET only), then the next reminder.
  12-22: PASS. A STOP NOT CHECKABLE day: no message, a row in the journal
  `stop-not-checkable-journal.md` (branch claude/quant-snc-journal). The row: date, exact line with no price, the names, the SHA-256 of the broker answer. A different BREACH: the exact line to Quality.

## Next (orders of the Head of Staff, 2026-12-22 and 12-23)
0. `T-20261223-base-sleeve`: the design passed (PR 614). The command is on main (PR 621). No run before the owner gives L
   (the largest fall); L goes in `trading/sleeves/base-sleeve.toml`; only Quality merges that file, and only from a message that the owner typed. Then a second calculation with different code.
1. Order code, one PR after the other: (a) PR 562 (A-119, PASS of Quality) waits for the owner's word: do not merge it. After it,
   Quality clears the dates, and I tell the Head of Staff which programs read a store close as a current price (only `fa dcf sleeve`).
   (b) branch claude/quant-targets-batch; (c) claude/quant-orders-journal-403; (d) claude/quant-paper-split (paper.rs is a folder
   of 43 files; its script: branch claude/quant-split-script). Main of 12-23 is merged into (b), (c) and (d), tests pass. If paper.rs changes, run the script again. Then tell Technology that my files are free.
2. The option insurer (SPY put spreads) is stopped (Head of Staff, 12-22): the one test is a FAIL, -23.9 USD a spread against
   44.7. The credit cut decides it (from bars of 2024 to 2026; no page gives the result without it). PR 585 is closed; its branch stays, with
   five open changes in `done/T-20261222-insurer-order-code`. Next idea: `trading/research/2026-12-22-queue-candidates.md`
   (run none; filters accepted, Quality writes A1) and `2026-12-22-breadth.md` (110 names or more), `2026-12-22-live-records.md` (the search through published signals is stopped by the Head of Staff; the owner says where to search next). Stock backtests: the window guard is on main (PR 611); a read of a registered window needs `--read-window`, a reason that Quality accepts, and its record in the commit.
3. `T-20261214-e7-signals`: signal B failed all four tests (PR 565, merged). Signal A is "not decided"; only
   GLD with the GVZ file of the owner can change it (last day 2027-01-31).
4. The March list: `T-20261222-march-targets-build`. v1 has a known fault (outside owners, 10 of 20 names): its result page
   must name it (`trading/runs/dcf-sleeve-paper-v1/NOTES.md`). The first correction failed its test (PR 656); no new version before a second method passes.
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
- Run the real command myself before I pass an agent report on; check a defect report of a head against the data. No push to an open code PR except to correct it.
- A section 8 control beats my brief: read the control text before I brief an agent on order code.
- No --send from an interactive session; only from an approved scheduled firing (entrypoint remote_trigger).
- No automatic Cboe read. Alpaca: no raw quote or option bar in git or the store. Paper orders only. Numbers from Alpaca data (Quality, 2026-12-23): a price or the value of one position: never in the repo or the store; totals of our account or a sleeve: permitted; a market statistic: not on a page, not in the store.
- Messages: the merged pull request is the report; a message to the Head of Staff only for a decision, a blocker or an alarm.
- Budget to 2026-12-30 16:00 UTC (Head of Staff): about 150 USD, two agents at most; at 110 USD one line and no new agent run.

## Standing words of the person
- "You don't need me to tell you to continue unless I tell you to stop": take the next ticket. "Before asking me anything, please look into it": research first; recommend.
- "whatever is repeatable ... is built into the correct engine" (2026-11-21).

## Team line (2026-12-23)
Lesson: the number of years decides such a count (MGM: 60%, 28% and -12% for one, three and five years).
Change: a claim on a company fact says which years it uses, and shows a second choice of years.

Dream pass: 2026-12-23 21:10 UTC, after the fourth compaction; hook not seen. Next: before the next compaction.
