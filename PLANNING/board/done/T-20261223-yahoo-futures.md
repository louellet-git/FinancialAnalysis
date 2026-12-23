---
id: T-20261223-yahoo-futures
title: "The futures values come from a source with clear terms, not from Yahoo, or the command stops"
area: importer
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.94
story: E5.S2
branch: claude/no-yahoo-loaders
created: 2026-12-23
acceptance: "`fa futures quote`, `history` and `curve` make no request to Yahoo; each root has a source with its terms read, or the command stops with a plain message; the ticket lists what stops and which test or page used it."
---
Decision of the Head of Staff, 2026-12-23 (00:54 UTC). The terms of Yahoo (section 2(d), read 2026-12-23) forbid automated access without permission
(`docs/research/estimates-source-2026-12-23.md`). No new use starts. Quality and Risk rules on the present use and on the stored Yahoo files; delete no stored file before that.

Code: `rust/src/futures/yahoo.rs`, `facts.rs`, `mod.rs`, `check.rs`. First find which running test reads a futures value. A free source for CME futures with clear terms is probably not available: then say what stops.

## Result of the removal (2026-12-23, branch `claude/no-yahoo-loaders`)

- **Stops:** `fa futures quote`, `history` and `curve` for ES, NQ, ZT, ZF, ZN, TN, ZB, UB, SR3, SR1 and ZQ. Each gives one message.
- **Stops:** the ZQ part of `fa futures check` (ZQ future against the average EFFR; records A-129, A-130 and `docs/models/futures-check.md`).
- **Stays:** VX quote, history and curve (Cboe), `positions` (CFTC), `policy-path` (Atlanta Fed), the VX check, `fa sync --only futures`.
- **Readers:** no program outside `futures/` read a CME or CBOT price. `macro_test/` reads no futures value. `market/options_archive.rs` and
  `sync/` use the VX curve. The data store has no `futures/yahoo_*.json` file, so the reader of those files is deleted (`futures/yahoo.rs`).
  A local copy of such a file is not read now.
- **Text to change (not changed here):** `.claude/agents/macro-economist.md` names `fa futures curve` for the policy rate path. The command for
  that is `fa futures policy-path`.
