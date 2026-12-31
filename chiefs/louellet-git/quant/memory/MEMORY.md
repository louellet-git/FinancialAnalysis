# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4.S7).

## State on 2026-12-31 22:30 UTC
- Owner words: "Full steam"; full session 09:30-16:00 NY; a firm with sleeves and a scorecard; an option insurer at
  200,000 USD design capital; Cboe: no value in a public file. 2026-12-22: "Yes hold removed, continue work"; "take
  ownership, and bring us towards our goal of a small profitable firm + addressing tickets logged by owners"; "We also
  need our macro model up and running too".
- Paper account: 19 names of dcf-stocks (firings off; they stay to the March rebalance:
  `trading/runs/dcf-sleeve-paper-v1/RULE-OWNER-DECISIONS.md`); no SPY share, no option, no open order. spy-a and spy-opt-b ended on
  2026-12-31 (closing note in `trading/research/`): do not switch on their firings. No firing and no order by hand before
  `T-20261231-ended-sleeves-in-limits` is on main with the gate of Quality (the account limits take their sleeves from the order tasks). A new
  sleeve gets new firings from the repo texts.
- Daily: a one-shot reminder at 16:22 NY runs `fa algo report --date <today>` (GET only), then the next reminder. Each day to 12-31: PASS.
  No past date is STOP NOT CHECKABLE since PR 562, so no CLEARED file is necessary. A new such day: no message, a row (date, exact line with
  no price, the names, the SHA-256 of the broker answer) in `stop-not-checkable-journal.md` (branch claude/quant-snc-journal, not made yet).
  A different BREACH: the exact line to Quality.

## Next (orders of the Head of Staff, 2026-12-22 and 12-23)
0. `T-20261223-base-sleeve`: the table for each limit is on main (PR 680, `trading/research/2026-12-24-base-sleeve-limits.md`). The owner
   types L (the largest fall). No agent recommends a row (ruling of Quality). A number that is not in the list: register and run again first.
   Only Quality merges `trading/sleeves/base-sleeve.toml`. No trade before the gate T1.
1. The order-code branches are on main (PR 562, 679, 681, 682); `paper.rs` is the folder `trading/algo/paper/` (43 files). Order code in a
   file that is not in ORDER_FILES of `source.rs` fails a test. The dcf-stocks firings are off; the prompt of each must be a new copy of its
   file in `trading/algo/firings/` before a person switches it on. Technology has the free files now.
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
- A dry run does not check the session or the keys. `firing_tests.rs` tests the exact command of each firing text.
- A firing text must print the `fa:` line first: the usage text after it is longer than a tail of 80 lines.
- A batched request to Alpaca fails whole on one store-form name (BF-B): test with one dash name (docs/traps).
- Run the real command myself before I pass an agent report on; check a defect report of a head against the data. No push to an open code PR except to correct it.
- A section 8 control beats my brief: read the control text before I brief an agent on order code.
- No --send from an interactive session; only from an approved scheduled firing (entrypoint remote_trigger).
- No automatic Cboe read. Alpaca: no raw quote or option bar in git or the store. Paper orders only. Numbers from Alpaca data (Quality, 2026-12-23): a price or the value of one position: never in the repo or the store; totals of our account or a sleeve: permitted; a market statistic: not on a page, not in the store.
- Messages: the merged pull request is the report; a message to the Head of Staff only for a decision, a blocker or an alarm.
- Budget: 150 USD a week, two agents at most (Head of Staff).

## Standing words of the person
- "You don't need me to tell you to continue unless I tell you to stop": take the next ticket. "Before asking me anything, please look into it": research first; recommend.
- "whatever is repeatable ... is built into the correct engine" (2026-11-21).

## Team line (2026-12-31)
Lesson: two account limits had a fixed list of sleeves, so they became two times too wide on the day that two order tasks ended.
Change: a limit takes a list that depends on a date from the file with the dates, and a test has the day before, the day and the day after.

Dream pass: 2026-12-31 22:30 UTC, after the sixth compaction; hook not seen. Next: before the next compaction.
