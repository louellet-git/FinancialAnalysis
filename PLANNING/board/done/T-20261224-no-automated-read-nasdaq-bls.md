---
id: T-20261224-no-automated-read-nasdaq-bls
title: "No program asks Nasdaq or the BLS until a person reads their terms"
area: importer
status: done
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

**Built, 2026-12-24.** The refusal is one table in `rust/mapcheck/src/http.rs`. `fa sync` skips the estimates, the Nasdaq calendar scan and the BLS CPI, and it does not ask a stored
Nasdaq price file. A calendar scan with a day that was not read writes no next date (`apply_calendar`).

Open, after the branches of Quant (`market/price_*.rs`): `fa prices get` with no `--source` can still replace a stored Nasdaq file when a key exists; `prices check` still has Nasdaq in its
default; three hints name `--source nasdaq`. Two command comments in `CLAUDE.md` (estimates, calendar) are old.

2026-12-24: merged (pull request 678). The rest is in the next pull request of Technology: `fa prices get` and `prices check` have no Nasdaq in their default, a frozen file stays also with
`--full`, and the hints name no closed source. Open: two command comments in `CLAUDE.md` (the owner was asked).
