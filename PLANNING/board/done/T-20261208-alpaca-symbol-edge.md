---
id: T-20261208-alpaca-symbol-edge
title: One store-to-Alpaca symbol mapping for every stock read
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 2
merged: pull request 679
created: 2026-12-08
requested_by: louellet-git
acceptance: Each stock request to Alpaca (the asset check, GET /v2/assets/{n}, the daily closes of the targets run, the S3 closes of the report) sends the Alpaca form (BF.B) of a store name (BF-B) through one function, and keeps the answer under the store name. A test with a class-share name for each read. Done before the next targets file.
---
Quality's finding 1 on PR 520. PR 520 fixed only the closes of the report (`alpaca_symbols_of`). The asset check (cli.rs, about line 690) and `daily_closes` (cli.rs, about line 336) still send the store form. No target name has a dash today, so the risk is latent. Trap: `docs/traps/2026-12-08-alpaca-symbol-dot-form.md`.
