# Dashboard: quant (louellet-git)
What the next session of this head must know. Keep this file below 60 lines. Started 2026-11-20.
Rules: `chiefs/ORIENTATION.md`. Decisions of the person: `../RECORD.md`. Order: `PLANNING/board/EPICS.md` (E4).

## State on 2026-11-30 14:30 UTC
- Owner gave the Head of Staff the system decisions (2026-11-30). Owner words today: "Full steam"; "quant trading on w
  live paper data"; an automatic Quality gate, not a gate for each trade; the backtest model running (Technology
  leads the harness, E1.S2; I bring strategies; B1 to B4 first); a firm that trades and beats a benchmark (sleeves,
  scorecard); an OPTION INSURER (I lead product and pricing; Quality = risk function; design page by Fri 2026-12-04,
  after the week reset 2026-12-02 16:00 UTC; cost estimate 20 to 30 USD).
- Merged: PR 279 (cloud order task: --order-task paper-spy-step-a in trading/algo/order-tasks.toml, state from the
  broker, KILL from origin/main, warm-up, JOURNAL lines), PR 283 (--send only with CLAUDE_CODE_ENTRYPOINT=remote_trigger).
- Firings (fresh container: NO repo, clone + cargo build; 9-minute foreground chunks work; cannot message me, read
  its transcript with get_trigger -> last_run.session_id, list_events): test firing trig_01Lg6wXm2WtR6S7VJLGbqJ3C done;
  DRY RUN trig_01XQnNLum1oEA3MT68jnanyK at 2026-11-30 15:00 UTC; my reminder 15:22 UTC: if clean, create the first
  --send firing (same prompt + --send, until 11:55 NY), then the daily task (push on), id to the Head of Staff;
  send the JOURNAL lines to Quality.
- Building (agent, branch claude/quant-paper-option-b, worktree ../wt-stepb): step B (1 long SPY call, control 6;
  open gate question: may the program sell to close before the person's deadline) + the automatic admission of
  Quality (PR 291: admit vs trading/algo/envelope.toml, constants test, `fa algo report` RISK PASS/BREACH, the
  scorecard against SPY, CLEARED-<date> on main). One gate request for all.
- Sleeves: envelope proposal for sleeve 3 (Fundamental's DCF rule: sp500+next500 below 30B revenue, ~20 names equal
  weight, quarterly) sent to Quality and Fundamental; open: the 10-a-day cap vs a rebalance (my option A: spread).
- Week: my share ~95 USD; 67.74 used at 14:24 UTC on 2026-11-30 (cost_usd minus 169.53 at the reset).

## Next
- I1 the option insurer design page after Q1 (inputs: `../insurer-design-inputs-2026-11-30.md`; no date). Nine points of the Head of
  Staff message of 2026-11-30 14:24 UTC: product, pricing, reserves, capital, reinsurance, accumulation, reporting,
  evidence plan, the smallest envelope change: one SPY put credit spread).
- Findings B1 to B4 (option pricer) before any bot result; Technology asks for them for its harness.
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

Dream pass: 2026-11-30 14:30 UTC. Next: before the next compaction.
