---
id: T-20261223-yahoo-fund-distributions
title: "The distributions of URA come from a source with clear terms, not from Yahoo"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.92
story: E5.S2
branch: claude/no-yahoo-loaders
created: 2026-12-23
acceptance: "`fa` gets the ex-dates and the cash per share of URA from Alpaca corporate actions, the issuer or the SEC (terms read), equal to the 20 stored ex-dates (2010-12-29 to 2025-12-30) or with each difference named; no request to Yahoo."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/market/fund_distributions.rs`, `fund_attribution.rs`. The total-return series of the macro test uses it.
