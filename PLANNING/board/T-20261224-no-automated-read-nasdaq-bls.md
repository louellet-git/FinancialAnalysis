---
id: T-20261224-no-automated-read-nasdaq-bls
title: "No program asks Nasdaq or the BLS until a person reads their terms"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
story: E5.S1
branch: claude/tech-no-automated-read
created: 2026-12-24
acceptance: "`mapcheck::http::refused_host` refuses nasdaq.com and bls.gov with a text that gives the reason, and a test shows it; `fa sync` plans no request to the two hosts and says why; the stored files can still be read; both test suites pass; `docs/DATA-SOURCES.md` says it."
---
Decision of the Head of Staff, 2026-12-24 18:50 UTC, after the word of the owner of 18:34 UTC ("Don't ask me, take ownership."): the terms of Nasdaq and of the BLS count
as "no automated read" until a person reads them. The stored Nasdaq and BLS files are frozen, like the Yahoo files; Quality and Risk rules on their use.
To open a host again: a person reads the terms, and a new decision is recorded here.
