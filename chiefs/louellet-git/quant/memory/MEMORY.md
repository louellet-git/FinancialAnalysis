# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4).

## State on 2026-11-30 17:15 UTC
- Owner words today (via the Head of Staff, RECORD.md): "Full steam"; an automatic Quality gate; a firm with sleeves and
  a scorecard; an OPTION INSURER at a design capital of 200,000 USD; chain of deliverables in EPICS.md, no dates.
  Cboe: no consent e-mail, so no Cboe value in a public file, ever. The insurer capital floor (R) is not set: I5 waits.
- MET today: G2 (first paper order 11:02 NY, 1 SPY at 730.66; day: 4 orders, 4 fills, flat, +0.71 USD), Q1 (PR 334),
  I1 (PR 336, docs/models/option-insurer-design.md; "Not reviewed" until its gate; branch delete refused by the proxy,
  Luc deletes it).
- Daily paper task trig_01CPfiXgNbrp8pxT7hB6TbaT, weekdays 09:53-11:55 NY, push on (fresh container: clone + build;
  read its transcript: get_trigger -> last_run.session_id, list_events). Fast stop: pause it, then the Alpaca
  dashboard. Task end 2026-12-31 (order-tasks.toml).
- G3 cycle 2 (branch claude/quant-paper-option-b, ../wt-stepb, 05723eb + 3 more changes of Quality in work):
  alert_last_trading_days = 2, admit() blocks dcf-stocks until sleeve-own-value stops, wider strike search.
  Then PR, merge on green; then `fa algo log-export` (allow-list: no broker value, no broker object; test).
- Next build after G3: log-export, the two-leg put credit spread order (I3, control 6f), the scorecard sleeve
  history (ticket T-20261130-scorecard-sleeve-history), then I4 (the insurer backtest; measure the SPREAD error).
- S3 (dcf-stocks): waits for G3, S3b, the owner's T1 word, and sleeve-own-value stops; build fa dcf sleeve from the
  rule commit b6109ad (PR 314), not from the newest main. Benchmark: equal weight of the same universe.
- Variance margin of a line (PR 338): (a) a local run that Quality reproduces, words on main; or (b) our own
  implied volatility from broker option prices (from 2024-02). (b) for GLD and TLT is mine (I4, I5).
- Known items: warm-up on last-trade closes vs live mid (basis change; open after G3); B9 (leaderboard old, expiry
  dates need a page, 2024-02 split, --atm-mult sensitivity, run-log variant key).

## Next
- G3 cycle 2 verdict -> PR -> merge. Then log-export, the spread code, the scorecard ticket, I4.
- Then the register capture, arb-3; engine rows 13/14, 18, 20a.

## Rules learned (tested)
- Run the real command myself before I pass an agent report on; check a defect report of a head against the data.
- A formula needs a fixed answer from an independent source at each branch, and a mutant that must fail.
- A new ticket goes on main before its work (`fa board check`). One branch for each ticket, from origin/main.
- Do not push to a branch in review; do not push to an open code PR (each push runs the paid check).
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

Dream pass: 2026-11-30 17:15 UTC. Next: before the next compaction.
