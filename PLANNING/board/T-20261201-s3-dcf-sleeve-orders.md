---
id: T-20261201-s3-dcf-sleeve-orders
title: S3, the orders of the DCF stock sleeve (dcf-stocks) on paper
area: trading
status: in-progress
owner: louellet-git
head: quant
story: E4.S5
order: 1
branch: claude/quant-s3-build-end
created: 2026-12-01
requested_by: louellet-git
acceptance: An order task for the rule trading/hypotheses/dcf-sleeve-paper-v1.toml is in trading/algo/order-tasks.toml and admitted by code through the gate of Quality and Risk ("Order code (paper only)"); a dry run with no --send is clean; then the first build with --send after Quality reads the journal lines. The scorecard does not score the build days; the forward test and the date-matched equal-weight benchmark start at the close of the day the build is complete.
---
Chain row S3 (`PLANNING/board/EPICS.md`). A forward test on paper, not a sleeve with a proven edge: S3b is a description on survivors (an upper value), V5 is a total fail, and the M2 run of record is not done.
Parts (Quality and Risk, 2026-12-01): a lock between the order processes (one at a time on the account); the cash check by sleeve; the sleeve-history scorecard (T-20261130-scorecard-sleeve-history), then SLEEVE_OWN_VALUE_STOPS turns true; the targets file (committed, read from origin/main, one file for each rebalance date, no price, no broker id); the strategy "targets" (sells first, whole shares, the skip above 7.5% of the sleeve if Fundamental Research adds it to the rule file).
The list comes from `fa dcf sleeve` built from the commit of the rule file (b6109ad), not from the newest main.
2026-12-07: the first build did not start. The three --send firings stopped before any request (exit 64): the firing text did not have `--poll-secs 5`, so the run used the default 2 s and the task check refused it. The dry run had no --send and did not run this check. A test now runs the exact firing command through the task check. The order day moves to 2026-12-08 (`targets-2026-12-08.csv`: the same 20 names, ranks and weights, engines b6109ad and 515ad21 agree; CTVA skipped again). The cause of the move is the firing command, not the data. The data cut is 2026-12-04 and not D-1 (2026-12-07): the store (main ca1abeb) has no close of 2026-12-07. The rule 4 dates do not change (Fundamental Research, 2026-12-07). A dry run of a named task now runs the same task check as the --send run (it is a rehearsal); only the session check stays out. The firing text gets `--poll-secs 5` and prints the `fa:` line first.
2026-12-08: the first fills. Firing A sent 8 orders and all 8 filled (VIRT, ADT, JEF, CPB, PR, MGM, RYAN, CAG); FNF and DVA were refused (spread above 1% of the mid). No order went before 11:09: the first order waits for a quote of each name, and the IEX quote of VIRT had no ask until then. At 11:18 the next chunk stopped on "STOP NOT CHECKABLE" (no close for ADT, CAG, MGM), and the breach gate then refused every start of every sleeve. Cause: the benchmark list writes BF-B and MOG-A; Alpaca writes BF.B and MOG.A, and answers HTTP 400 "invalid symbol" for the whole chunk of 100 names. Fix: the closes read asks for the Alpaca form and keeps each close under each name (`alpaca_symbols_of`, a test). With the fix, `fa algo report --date 2026-12-08` gives RISK PASS (sleeve value 19975.83 USD, own P&L -10.08 USD).
2026-12-08, end of the order day: 18 of 20 names filled (cash share 10.1%, RISK PASS). Not bought: VNOM (not filled in the time limit, cancelled) and DVA (spread above 1% all day). The extra days are 12-09 to 12-11; the build ends with the close of 12-11. The next step (branch claude/quant-s3-build-end) is the result of the build for Quality and the start of the forward test.
