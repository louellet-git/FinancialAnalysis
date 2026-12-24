# Actions that only the owner can do (FinancialAnalysis)

Kept by the Head of Staff of `louellet-git`. State: 2026-12-24, 21:30 UTC. Owner word, 2026-12-22 21:31 UTC:
"If you need stuff done by me, ask Claude duet to do it on my behalf." This page is the list for that assistant. His word of 2026-12-23 00:40 UTC: "Ignore duet". So only his own word or his own click closes a row.
An assistant does only what its own rules and the approvals of the owner permit. It puts the rest in front of
the owner. This page has no secret, no account number and no amount of the owner.

**Table: the open actions.** See the column "Value": it says what moves when the action is done.

| Id | Action | Who can do it | Value | Detail |
|---|---|---|---|---|
| B1 | Optional: change his word of 2026-11-21 ("Shared store, I accept") on the 49 saved option chain files of the private store. Option 1: take them off the head of the store (the history keeps them). Option 2: also a private place that only his sessions read. Option 3: they stay (the state now) | The owner | Low: his word covers the files; the daily save is off since 2026-12-22 23:09 UTC; no work waits | Quality and Risk gave an alarm on 2026-12-23 07:46 UTC and took it back at 07:58 UTC (its error: it had not read his word). Views: Technology, keep them until the answer to J1; the Head of Staff, option 1 or 3 make a small difference |
| C1 | A Google Cloud account for a free always-on machine (e2-micro) | The owner (an account with a payment card) | High: paper trading and data runs with no AI session and no daily rebuild | Ticket `T-20261121-algo-host-gcp`; the setup is ready (pull request 571) |
| C2 | The Alpaca paper key as an Actions secret of the private repo `louellet-git/fa-data` | The owner (a secret) | Medium: the monthly macro run and the weekly premium run as code | Only if C1 is not done; no value of the key goes in any message |
| D1 | One message to the second person of the repo (`merlan1996`) | The owner | Low: our heads do not wait (decision of the Head of Staff, 2026-12-23); they do the parts that do not overlap | Their heads need their own Alpaca key for closes after 2026-12-16; tickets `T-20261222-e7-split-s3-s4` and `T-20261214-e7-loaders`; the agent files now use Opus for 13 roles |
| E1 | Optional: his own copy of the GVZ index history, attached in the Quant Research session and in the Quality and Risk session | The owner by hand (Cboe terms: a personal copy, no automatic read) | Low: one test with 50% power | With no file by 2027-01-31, signal A of E7 closes as "not decided" |
| E2 | Later: the EDINET key, the tag `sleeve-v1-eligible-515ad21`, the R floor of the insurer (at row I5) | The owner | Low now | - |
| G1 | One number, typed by him in a head session or in the Head of Staff session: the largest fall of the base sleeve from its peak that he accepts | The owner (rule of Quality and Risk: only a value that he typed goes in the file) | None now: the table for a range of limits is made without it; the paper sleeve starts only with it | No agent recommends a value (ruling of Quality and Risk, 2026-12-24); an earlier recommendation of Quant Research is withdrawn. The table is on main: `trading/research/2026-12-24-base-sleeve-limits.md` (one row for each limit from 20% to 60%; a value that is not in the table needs one more registered run) |
| J1 | Before any step to a business or to real money: say if the use of the Alpaca market data is personal use or business use | The owner | None now: we work on the safe side (ruling of Quality and Risk, 2026-12-23) and no work waits | NYSE agreement, taken in by the Alpaca customer agreement: "solely for his or her personal, non-business use"; no furnishing to another person. The git history of this public repo keeps the numbers that left the pages; a rewrite of the history or a private repo is his choice, and nobody asks for it |

When an action is done, the Head of Staff removes its row and writes the result in `RECORD.md`.
