---
id: T-20261223-class-p-out
title: "Remove the class P numbers from Alpaca data (prices) from the present text of the public repo"
area: docs
status: done
merged: pull request 654
owner: louellet-git
head: quality
story: E6.S4
order: 1
branch: claude/class-p-out
created: 2026-12-23
requested_by: louellet-git
acceptance: "No present page of the scope has a class P number from Alpaca data, the two option golden cases use a made-up chain, and both test suites pass."
---
Order of Quality and Risk, 2026-12-23. The ruling is in `chiefs/louellet-git/quality/RECORD.md` ("values derived
from Alpaca market data"). A class P number is a price, or a number from which a price can be calculated again. Git
history is not rewritten.

Changed, by group of the inventory:

- Group 1 (board pages): 1 file (`done/T-20261130-g5-sleeves-together.md`). PR 645 removed the other values.
- Group 3 (golden outputs): the 2 golden files now come from a made-up chain (ticket `T-20261223-golden-invented-chain`;
  `rust/tests/fixtures/madeup_chain/`, `rust/tests/golden/`). The study page is done by PR 645.
- Groups 7 and 8 (documents): PR 645 did them.
- For the golden cases: `fa options check` and `fa vol fit` take `--cache DIR` (`README.md` says so).

Not in this ticket:

- Class M (market statistics made from Alpaca prices) stays in the text. It waits for the answer of the owner, or for
  2027-01-06.
- Group 2 (`rust/src/market/options_cli.rs`, one test value): Quant changes it on the order-code branches.
- Records keep their text: `chiefs/*/RECORD.md`, the ledgers and `trading/algo/CLEARED-*`.
- Other work holds `rust/src/trading/algo/paper.rs`, `trading/hypotheses/`, `analysis/options/data/`, `trading/runs/`,
  `trading/research/2026-12-23-niches.md` and `analysis/macro/2026-12-23-conditions.md`.
