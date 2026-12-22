# Actions that only the owner can do (FinancialAnalysis)

Kept by the Head of Staff of `louellet-git`. State: 2026-12-22, 22:22 UTC. Owner word, 2026-12-22 21:31 UTC:
"If you need stuff done by me, ask Claude duet to do it on my behalf." This page is the list for that assistant.
An assistant does only what its own rules and the approvals of the owner permit. It puts the rest in front of
the owner. This page has no secret, no account number and no amount of the owner.

**Table: the open actions.** See the column "Value": it says what moves when the action is done.

| Id | Action | Who can do it | Value | Detail |
|---|---|---|---|---|
| A1 | Merge pull request 562 (order code, paper account only: the safe start of a sleeve) | The owner on GitHub, or his word "merge pull request 562" in the session "FA-L - Head of Quality and Risk" | High: eight owner tickets, the exposure check and the firing texts wait behind it | Gate of Quality and Risk: PASS; CI green. The permission check of the Quality session refused its own merge |
| A2 | Merge pull request 577 (control 6f of `docs/QUALITY-STANDARDS.md`: the distance close goes, five controls come) | As A1 | High: the order code of the insurer follows this text | Written by Quality and Risk; independent read by the Head of Staff: accept |
| B1 | Decide the place of the saved option quotes of the Alpaca account | The owner | Medium: a data-terms question stays open until then | Alpaca customer agreement, section 30: no "reproduce, distribute" of market data with no written consent. Options: 1 a private store that only the owner's sessions read; 2 stop the save and remove the files (recommended since 2026-12-22 21:52 UTC: the insurer test failed and no program needs the quotes); 3 continue; 4 ask Alpaca first |
| B2 | Yes or no: a test of a smaller compaction window (250,000 tokens in place of 620,000) on one head for one week | The owner (a setting) | High for cost: the re-read of the context is 50% to 64% of the cost of a head | The setting `autoCompactWindow` |
| B3 | The model of the five heads | The owner, in each head session | Cost: the price table of `rust/src/usage.rs` has Fable at 2 times Opus | Recommendation of the Head of Staff: do not convert all; at most Quality and Risk |
| C1 | A Google Cloud account for a free always-on machine (e2-micro) | The owner (an account with a payment card) | High: paper trading and data runs with no AI session and no daily rebuild | Ticket `T-20261121-algo-host-gcp`; the setup is ready (pull request 571) |
| C2 | The Alpaca paper key as an Actions secret of the private repo `louellet-git/fa-data` | The owner (a secret) | Medium: the monthly macro run and the weekly premium run as code | Only if C1 is not done; no value of the key goes in any message |
| D1 | One message to the second person of the repo (`merlan1996`) | The owner | Medium: the macro model waits for two answers | Their heads need their own Alpaca key for closes after 2026-12-16; tickets `T-20261222-e7-split-s3-s4` and `T-20261214-e7-loaders` wait for an answer to the end of 2026-12-23; the agent files now use Opus for 13 roles |
| E1 | Optional: his own copy of the GVZ index history, attached in the Quant Research session and in the Quality and Risk session | The owner by hand (Cboe terms: a personal copy, no automatic read) | Low: one test with 50% power | With no file by 2027-01-31, signal A of E7 closes as "not decided" |
| E2 | Later: the EDINET key, the tag `sleeve-v1-eligible-515ad21`, the R floor of the insurer (at row I5) | The owner | Low now | - |
| F1 | Only if the access with no key is too small (the Head of Economics checks this first): two free registrations, UN Comtrade (comtradeplus.un.org) and the US Census Bureau trade API (api.census.gov), one key each | The owner (a registration with his own address; each key goes only through the secure credential form, never a file or a chat) | Medium: the kg between each pair of countries for the supply map (cobalt first). The map starts without them | Design page `analysis/macro/2026-12-22-e7-supply-map-design.md` (pull request 594). No purchase. Comtrade data is for internal use: private store only |

When an action is done, the Head of Staff removes its row and writes the result in `RECORD.md`.
