---
id: T-20261223-golden-invented-chain
title: The two option golden files use an invented chain and not an Alpaca snapshot
area: engine
status: backlog
owner: louellet-git
head: technology
branch:
story: E4.S7
order: 5
created: 2026-12-23
requested_by: louellet-git
acceptance: `rust/tests/golden/options_check_spx.txt` and `rust/tests/golden/vol_fit_heston_spx.txt` come from a chain that our own model makes, with a new hash in `cases.toml`. No price of Alpaca stays in `rust/tests/`. The two cases still fail when the code of the check or of the fit changes. Quality and Risk passes the gate.
---
Ruling of Quality and Risk, 2026-12-23: the two files hold prices from Alpaca. They are test fixtures and not records. Quality and Risk gave the work to Technology (group 3 of its inventory), so that no two branches change one file.
