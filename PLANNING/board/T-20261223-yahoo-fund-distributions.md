---
id: T-20261223-yahoo-fund-distributions
title: "The distributions of URA come from a source with clear terms, not from Yahoo"
area: importer
status: backlog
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

## Result of the removal (2026-12-23, branch `claude/no-yahoo-loaders`)

`fa fund distributions` stops with one message. The request and the Yahoo parser are deleted. The stored `URA/distributions.json` and its readers
(`fa fund attribution`, the macro test) are not changed.

**Options for a new source** (from documentation and the records of this repo only; no page was read and no request was sent for this list):

1. **Alpaca corporate actions** (`GET /v1/corporate-actions`, type `cash_dividend`): ex-date, pay date and cash rate. The repo has the client
   (`fa splits get`). For splits it gave no row before 2016 (`docs/DATA-SOURCES.md`), so the ex-dates of 2010 to 2015 are probably missing. To
   read before use: the terms for a stored copy of a derived fact.
2. **The issuer** (Global X, the page of URA): the distribution history with ex-date and pay date. The terms are not read. No published API is
   known.
3. **SEC filings:** the N-CSR financial highlights give the distributions per share for each fiscal year (to 31 October), with no ex-date. The
   repo used them as the cross-check of 2021 to 2025. They can confirm a sum. They cannot give the ex-dates of the acceptance line.
- 2026-12-23: the Yahoo loader is out (pull request 654). The acceptance is not met: no permitted source with the ex-dates is known. The ticket waits for the read of the terms of a source.
