---
id: T-20261223-paper-split
title: The order file paper.rs (12,000 lines) is split into modules, with no change of behaviour
area: engine
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 4
branch: claude/quant-paper-split
merged: pull request 682
created: 2026-12-23
requested_by: louellet-git
acceptance: `rust/src/trading/algo/paper.rs` is a set of modules with one subject each (limits and envelope, ledger and history, order hook, admission, report, stops and markers), and its tests are next to the code that they test. Each item has the same text as before; only the place, the visibility and the imports change. The same tests pass with the same count, and `fa algo report`, `fa algo gate` and `fa algo admit` give the same output as before.
---
Reason: a reader, a reviewer and an agent must read one file of 12,000 lines for each change of the order code. Smaller files make a review cheaper and a fault easier to find.
Order: after PR 562, the branch `claude/quant-targets-batch` and the branch `claude/quant-orders-journal-403`. A script makes the split, so it can run again if one of these branches changes.
