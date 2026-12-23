---
id: T-20261222-insurer-hedged-entry
title: The queue entry of the low-noise test of the insurer (the spread after its share of the SPY move) and its two blind steps
area: trading
status: done
merged: PR 590
owner: louellet-git
head: quant
story: E4.S6
order: 1
branch: claude/quant-insurer-run-result
created: 2026-12-22
requested_by: louellet-git
acceptance: `trading/hypotheses/insurer-put-spread-hedged-v1.toml` is on main and Quality and Risk accepts it. A command gives step one (the error of the model credit of the 37 USD width, from entry prices only) and step two (the standard error of the mean hedged result, with no mean, total or sign in the output or in a log), each with a test. The two values give the power. At 0.5 or more: the one run and its page. Below 0.5: the row in `QUEUE.md` becomes `refused`.
---
Quality and Risk accepted the idea as a new id on 2026-12-22 (gate of PR 574). The hold entry has too little power, because most of the noise of a spread is the move of SPY.

2026-12-22, the one run (code of PR 584): FAIL. M = -23.9 USD a spread, standard error 11.49, target 44.7. Page:
`analysis/options/2026-12-22-insurer-hedged-result.md`, PASS of Quality and Risk (PR 590).
