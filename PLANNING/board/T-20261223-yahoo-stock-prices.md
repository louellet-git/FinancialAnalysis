---
id: T-20261223-yahoo-stock-prices
title: "Yahoo leaves the source order of the daily stock prices"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.96
story: E5.S2
branch: claude/no-yahoo-loaders
created: 2026-12-23
acceptance: "The order of `fa prices` and `fa sync` has no Yahoo source; Tiingo stays first and Alpaca is a run-time read only; `fa analyze` and `fa report` name the source of each price; no request goes to Yahoo in the tests of the order."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/market/price_source.rs`, `prices.rs`, `price_cache.rs`, `analyze.rs`, `report/mod.rs`. `prices.rs` is in the score key, so join this change with an other key change. After `T-20261222-price-source-stop`.
