# Token ledger: quant (louellet-git)

| Run | Date | Scope | Subagent tokens (approx) | Notes |
|---|---|---|---|---|
| 1 | 2026-11-20 | T-20261120-option-history-root-defect: group the quotes by root and expiry (`volatility-derivatives-quant`) | 58,000 | Code and 4 tests done; smoke test blocked (no Alpaca key id) |
| 2 | 2026-11-20 | Arbitrage survey (`Explore`) and review notes of the root fix (`volatility-derivatives-quant`) | 170,000 | Five tickets written; gate PASS-WITH-NOTES, SPX and SPY real runs by the Head of Technology |
| 3 | 2026-11-20 | arb-1 chain check (`volatility-derivatives-quant`, 3 rounds) and arb-2 step 1 (`rates-credit-quant`, 3 rounds) | 290,000 | Both gates PASS-WITH-NOTES; one pull request for the two tickets |
| 4 | 2026-11-21 | arb-1b, arb-2 step 2, vol-1 (2 review cycles), vol-7 (2 cycles), arb-4 step 1 (four agents) | 900,000 | All gates passed; one pull request (work before the branch answer) |
| 5 | 2026-11-21 | Test audit (`test-engineer`) and ticket quant-test-audit-1 (two agents) | 160,000 | Gate PASS-WITH-NOTES; three parser defects fixed |
| 6 | 2026-11-21 | Algo paper engine (`strategy-researcher`, 4 rounds), host research (`general-purpose`, 3 rounds), industry note (`general-purpose`) | 700,000 | Gate PASS-WITH-NOTES (cycle 2); the person chose a free Google e2-micro |
| 7 | 2026-11-21 | alpha-1 stage 1 fixes, SABR (2 cycles), model documents (7 agents), arbitrage register (4 agents), trade grids, recon-lasting, selftest golden (2 cycles each), engine inventory | 2,000,000 | Merged 147, 148, 151, 158, 183, 187, 189, 196; all gates passed |
| 8 | 2026-11-25 | Paper orders: Alpaca facts (`general-purpose`), step A (`rust-engineer`, 4 rounds), live loop runs | 450,000 | Plan to the Head of Staff; PR 131 merged; step A gate PASS (cycle 3) |
| 9 | 2026-11-30 | Cloud order task and first paper orders (firings), Q1 pricer fixes (`volatility-derivatives-quant`), I1 design page (`volatility-derivatives-quant`), step B and G3 fixes (`rust-engineer`, 3 rounds) | 1,000,000 (estimate) | G2, Q1 (PR 334) and I1 (PR 336) met; G3 in cycle 2 |
| 10 | 2026-12-04 | Paper firings of 12-01 to 12-04 (3 sleeves), option bars end fix (PR 473), dcf-stocks targets and dry run (PRs 476, 477), start day cash flow (PR 479), firing prompt stop rule | not measured (no subagent; firings run in their own sessions) | PR 479 gate PASS with one added test; the dry-run journal accepted by Quality and Risk |
| 11 | 2026-12-07 | dcf-stocks --send firings of 12-07 (exit 64, cause found with a test), PR 517 (targets of 12-08, test of the firing command), firing texts fixed, dashboard and dream pass | not measured (no subagent) | PR 517 waits for the gates |
| 12 | 2026-12-08 | First dcf-stocks fills (8 of 8), the BREACH of 11:18 (BF-B form, HTTP 400), fix PR 520 with a test and a GET smoke report, JOURNAL to Quality, trap entry, two backlog tickets, dashboard | not measured (no subagent) | PR 520 waits for the gate |
| 13 | 2026-12-16 | Item 2 stop fix: ticket, bar rebuild of the 12-10 stop (does not match the run), design question to Quality, dashboard and dream pass | not measured (no subagent) | A to D coded with 12 tests (mutants caught), both suites pass, smoke of the report; PR to the gate |
| 14 | 2026-12-16 | PR 545 merge record: ticket to done, dashboard, one message to the Head of Staff | not measured (no subagent) | PR 545 merged (b107d119), CI green |
| 15 | 2026-12-22 | Daily reports of 12-16 to 12-21, tickets sleeve-start-safe, own-sleeve-gross and insurer-backtest (PR 553, PR 557), item 1 coded (A-119), three team runs started (signal B, insurer backtest, gross check), dashboard and dream pass | not measured (runs open) | item 1 on its branch, checks run |
