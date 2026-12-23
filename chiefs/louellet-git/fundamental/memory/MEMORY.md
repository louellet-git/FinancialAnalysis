# Dashboard: fundamental (louellet-git)
For the next session of this head: the judgments about value that are not in the code, and what the
person decided. Keep this file below 60 lines. Started 2026-11-20.
Dream pass: 2026-12-05 21:40 UTC. Hook: not seen after the compaction of 2026-12-05 (no hook text came; the
session started before PR 485). Team line (2026-12-05): lesson: a universe rule for a past date needs its exact
text and a seen check before the code (the title test missed 5 titles); change: `point-in-time-test` skill, Build 7.

## Goal now and subsequent steps (`RECORD.md` has the words; the board and `EPICS.md` have the state)
1. Three tests of the stock model FAILED (M2, V5, M6). M6 = the blind read of design v6, 2026-12-03 (V1 rank correlation
   +0.053, t 2.075 against 4.871): `analysis/priors/v6_blind_read_2026-12-03.md`. No run on its blind cuts again.
   The gap is a new hypothesis that can pass a fixed test (HoS 2026-12-22, after the owner removed the hold).
2. Done 2026-12-22: the four-quarter base (A-047, PR 588) and the bank model (PR 605; B3 and B4 FAIL, off by default; no page, list,
   premium or sleeve uses `bank_model=1`; a version 2 needs new years or a new cut). 2026-12-23: the captive finance label FAILED two
   times, not on main. Now: step 1 of `low-net-issues-french-v1` (waits for the window guard and one French file); one run of `fa dcf returns` with two dated notes on the COP fault (waits for the window guard).
3. Sleeve v1 live: first build 2026-12-08 (PR 517; data cut 12-04, same 20 names as my rebuilds), 19 of 20 bought.
   The tag of 515ad21 waits for the owner. The store step after 12-09 goes to Technology and Quant.
4. T1 fails; the frozen forecasts (PR 252) are scored about 2027-04. No weekly trade until T1 passes (Luc).
5. Since 2026-11-30 the Head of Staff takes the system decisions (Luc's delegation).

## Decisions of this head (records in `docs/assumptions/`; no reason uses the price)
- L = min(10-year zero yield, 4.0%), NOMINAL (A-001). Acquisition charge = w x expected spend (A-002).
- The value at the means is deterministic and is NOT the expected value (the mean is higher).
- Sleeve v1 (2026-12-11): the first build of 19 of 20 (DVA had no order on 12-08) is accepted; the forward test starts.
  No DVA purchase before March; the cause is in the run record; the scorecard uses the same cash; reports say "build incomplete".
  All rule-owner decisions: `trading/runs/dcf-sleeve-paper-v1/RULE-OWNER-DECISIONS.md` (12-15: positions stay after a stop).

## Lessons (tested)
- Read `git log` and the chain on main before you write a state: the pass of 12-05 listed M6 as the next step, two days after its read.
- Write the exact rule text (whole words, the first security word decides) before the code; then a seen check.
- Check a number of another head against the rule text (n from 1,282 was wrong; the base is the new smallest count).
- A missing-data rule can select by fate (delisted companies lose their filing lists): print the share, list the gaps.
- Before a build, check that the store has the close of D-1; the store can lag one day.
- A band that is shifted and still has 80% inside is too wide, not correct (Quality, 2026-12-22): read the inside share with the share below P50.
- When main moves under an open pull request, test the merged tree on this machine before the merge.
- Before a test on a new list, check that the store has each input of the rule for that list (SIC codes: 12 of 1,000).
- A stale close mixes dates in a sum: leave the row out and name it.
- Price files are split-adjusted to TODAY: a past value per share needs the share basis of the vintage.
- A backtest uses a table cut before its first year; compare with the equal weight of the SAME list.
- Commit after the build and the tests pass in one chain; stage explicit paths; agents use the Edit tool only.
- A gate runs the code: a rule can move the centre when it is meant to move the width (acq_cv).
- A page for Luc: the first lines give the question, the answer and its meaning. Read his words before you cite them.

## Standing words of the person
- Preliminary results first; a report only after his go-ahead; no number to Luc before validation; no data purchase.
- Reports: one page, a PDF, by `chiefs/louellet-git/staff/memory/owner-report-style.md`.
- What is repeatable goes into the correct engine. A data problem goes to Technology. A merged ticket moves to `done/`.
- "Backtesting is integral": a point-in-time backtest before each model change or strategy.
- Anthropic (ANT): numbers and words of the filing only, with the disclosure.

## Tested rules and contacts
- Heads by session title (send_message; ids from `list_sessions`, never in a file).
- Head of Staff (2026-12-22): a message only for a decision of the Head of Staff, a blocker or an ask for the owner; the merged pull request is the report; before a new amendment, ask if the plan
  is good enough to run. No status reports. A permission refusal goes to Technology.
- After each compaction: dashboard, dream pass if missed, team line, board (`chiefs/ORIENTATION.md` 8.7).
- Merge: `gh api -X PUT repos/<o>/<r>/pulls/N/merge -f merge_method=merge -f sha=<full sha>`; no gh pr, no GraphQL.
- `rust/` or `analysis/` changes start a check run; `docs/`, `chiefs/`, `PLANNING/`, `trading/` do not. Order: corrections, Quality reads the difference, read the check result in a SEPARATE step, merge. No price or return of one name from Alpaca on a page (2026-12-23).
- Tokens: `get_session` `usage.cost_usd` (829.62 USD at 2026-12-05 21:40 UTC).

## Pages
- `attribution-state.md`: the week study. `responsibilities.md`: the area and the boundary with Quant.
