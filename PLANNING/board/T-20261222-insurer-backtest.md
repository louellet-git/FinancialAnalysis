---
id: T-20261222-insurer-backtest
title: I4 - the backtest of the option insurer, with real option bars from 2024 and model prices for the older crashes
area: trading
status: in-progress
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
