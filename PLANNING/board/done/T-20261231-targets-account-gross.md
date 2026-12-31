---
id: T-20261231-targets-account-gross
title: The run of dcf-stocks checks the account gross limit before a buy
area: trading
status: done
merged: pull request 690
owner: louellet-git
head: quant
story: E4.S7
order: 2
branch: claude/quant-targets-account-gross
created: 2026-12-31
requested_by: louellet-git
acceptance: "Before each buy, the run of dcf-stocks reads the positions of the account. All the positions plus the open buys and the order are at most the account gross limit (control 3). A test with a fixed answer has a buy at the limit and a buy over it, with an open position of a different sleeve. A read that fails refuses the buy. Gate of Quality and Risk, before any firing of dcf-stocks."
---
Quality and Risk found it in the gate of pull request 689 (2026-12-31): `targets_run.rs` checks the sleeve's own cash and gross, not the gross of the account. The run of SPY and of the option (`check_order`) has the check.
