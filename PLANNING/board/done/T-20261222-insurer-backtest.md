---
id: T-20261222-insurer-backtest
title: I4 - the backtest of the option insurer, with real option bars from 2024 and model prices for the older crashes
area: trading
status: done
merged: PR 566
owner: louellet-git
head: quant
story: E4.S6
order: 1
branch: claude/quant-insurer-backtest
created: 2026-12-22
requested_by: louellet-git
acceptance: A hypothesis file in trading/hypotheses/ is committed before the first run. A command of the Rust program gives the result of the first policy (one SPY put credit spread, control 6f) with model prices over the full SPY history, by year and in each crash window, and with Alpaca historical bars from 2024-02, and the gap between the two for the same dates and contracts. Each number has its price label. The capital and reserve numbers follow section 9 of docs/QUALITY-STANDARDS.md. The report says if the policy earns more than its benchmark after costs. No raw option bar goes to git or the store. The gate of Quality and Risk passes.
---
Chain row I4 (order of the Head of Staff, 2026-12-22). Inputs: `docs/models/option-insurer-design.md` (row I1), `docs/QUALITY-STANDARDS.md` sections
8 (6f) and 9, `analysis/macro/calendar/catastrophes.csv` (row X1), `analysis/macro/2026-11-30-variance-margin.md` (row X3). Row B3 (the one report
form, `T-20261222-one-report-form`) is in build at Technology: the engine and the hypothesis file do not wait for it.

2026-12-22, ruling of Quality and Risk, before the first run: the run is permitted under row A1 with `measurement_only = true`. Conditions: (a) "measurement,
no verdict on the edge" next to each number, and the power (0.22 full history, 0.05 bar part) in the header; (b) one registered run, no parameter changes
after a result, a second variant is a new trial; (c) no result sends 6f to paper as a source of income and no result changes the size of 6f; (d) the run
goes into the total of `trading/hypotheses/QUEUE.md`. Benchmark: cash is permitted for this measurement, with SPY total return on the same lines. Public
page: aggregates of model USD amounts only; no row of one spread, no option bar and no bar price of a spread in the repo.

2026-12-22, the one registered run is done (`analysis/options/2026-12-22-insurer-measurement.md`): measurement, no verdict on the edge. The policy lost 8.4 USD a
spread after costs with model prices, and the result on the bars is negative too. The gate of Quality and Risk passed (PR 566). Condition before the next
`fa trade insurer --fetch`: the default bar cache goes to `data/local`, outside the clone of the data store. Row B3 (the report form) follows later.
