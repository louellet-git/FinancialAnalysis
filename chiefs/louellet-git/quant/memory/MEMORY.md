# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4).

## State on 2026-11-30 23:50 UTC
- Owner words: "Full steam"; full session for each strategy unless its hypothesis file says otherwise (17:10 UTC);
  a firm with sleeves and a scorecard; an option insurer at 200,000 USD design capital; Cboe: no value in a public file.
- MET 2026-11-30: G2 (first paper order), Q1 (PR 334), I1 (PR 336), G3 (PR 367), full session (PR 344, 371), G5 (PR 385:
  sleeves at the same time, sleeve ledger, fa algo close, adjustments.toml, 6e by the program).
- Day 1: 9 orders, 8 fills, 1 cancel, flat, +1.78 USD, cap reached, RISK PASS; control 7 PASS.
- Firings of spy-a (weekdays, New York): A trig_01CPfiXgNbrp8pxT7hB6TbaT 09:35-11:40, B trig_015H8qa6cXhrKpJsKR4Vr8T2
  11:45-13:40, C trig_01GeBZuxM2vbidG7BP1GMxbH 13:45-15:55. Output filtered; about 4 USD a day. Fast stop: pause the
  tasks, then the Alpaca dashboard. Read a firing: get_trigger -> last_run.session_id, list_events.
- Option sleeve: dry run trig_01QKTqX6yLxGP89W3on9pNof 2026-12-01 09:35-09:50; then JOURNAL to Quality; first --send and
  full-session firings only after Quality's answer. 6e is closed by the program from 14:30; a person is the backstop.
- Open with persons: Luc runs `fa algo close --order-task paper-spy-step-a` once without --send (output to Quality);
  the proxy refused the delete of branch claude/quant-insurer-i1 (Luc deletes it).
- Known items: warm-up on last-trade closes vs live mid; no lock between two processes (before a larger sleeve);
  B9 (leaderboard old, expiry dates, 2024-02 split, --atm-mult sensitivity); scorecard sleeve history ticket.

## Next
- fa algo log-export (control 7 store log: allow-list, no broker value or object; test), then the two-leg put credit
  spread order (I3, 6f), then I4 (insurer backtest; measure the SPREAD error); way (b) of PR 338 for GLD and TLT.
- S3 (dcf-stocks): needs the sleeve-own-value stops (scorecard ticket), S3b, the owner's T1 word; engine pinned at b6109ad.

## Rules learned (tested)
- Run the real command myself before I pass an agent report on; check a defect report of a head against the data.
- A formula needs a fixed answer from an independent source at each branch, and a mutant that must fail.
- A new ticket goes on main before its work (`fa board check`). One branch for each ticket, from origin/main.
- Do not push to a branch in review; do not push to an open code PR (each push runs the paid check; a comment-only
  push to an open PR runs it too and cancels the running one).
- A section 8 control beats my brief: read the control text before I brief an agent on order code.
- `fa selftest golden` before a code PR (it replaced the hand diffs against main; Linux recorder only).
- No automatic Cboe read (terms, 2026-11-21). Alpaca: personal use, no copy in git or the store; no raw quote
  in a committed file. Paper orders only, under QUALITY-STANDARDS section 8.
- A break on indicative quotes measures the data, not the market (143 SPX breaks: 59 above $1 a share).
- Messages: results, blocks over half a day, decisions of the person and conflicts go to the Head of Staff;
  permission refusals go to the Head of Technology. No status reports.

## Standing words of the person
- "You don't need me to tell you to continue unless I tell you to stop": report, then take the next ticket.
- "Before asking me anything, please look into it": research first; a question carries a recommendation.
- "for quant work, we're going to require as continuous as possible" (2026-11-21).
- "whatever is repeatable ... is built into the correct engine" (2026-11-21).
- "the agents should not be overly sophisticated just overall lean and of quality". Windows computer.

## Pages
- `../industry-2026-11-21.md`, `responsibilities.md`, `arbitrage/register/README.md`,
  `analysis/priors/arb_invariants_*.md`, `analysis/macro/2026-11-21-stress-windows.md`.

Dream pass: 2026-11-30 23:50 UTC. Next: before the next compaction.
