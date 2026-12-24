---
id: T-20261208-journal-replace-chain
title: The journal side of the start day cash flow counts a fill of a replace chain once
area: trading
status: done
owner: louellet-git
head: quant
branch: claude/quant-orders-journal-403
story: E4.S7
order: 5
merged: pull request 681
created: 2026-12-08
requested_by: louellet-git
acceptance: The journal side of `start_day_cash_flow` resolves a replace chain like the broker side (the carried fill counts once, under the last order of the chain), or compares chain roots and not single ids. Quality's probe is the test: order A (2 shares, 1 filled at 700) is replaced by B (B carries A's fill, filled 1), B is cancelled; the journal has a paper_status line for A and for B, each filled 1 at 700; the day cash flow is -700, not -1400. Done before the first sleeve with orders above 1 unit, or before the targets run uses this function.
---
Quality's finding on PR 524 (2026-12-08). The fault was there before PR 524: `prior_cash` keeps one entry for each client id, so a carried fill counts under A and under B. The broker side resolves the chain (`st.today`: -700). Today the risk is low: spy-a and spy-opt-b orders are for 1 share or 1 contract, so a replaced order cannot have a part fill.
