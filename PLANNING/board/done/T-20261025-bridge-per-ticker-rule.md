---
id: T-20261025-bridge-per-ticker-rule
title: Add bridge-per-ticker rule and validator
area: planning
status: done
merged: pull request 667 (9cba284f), 2026-12-23
owner: louellet-git
head: fundamental
story: E6.S2
branch: claude/f-bridge-rule-1223
created: 2026-10-25
acceptance: RULES.md carries a rule requiring a reviewed net-debt bridge per basket ticker, and a validator fails a ticker without one.
---
The default capital-structure derivation differs from the reviewed IBM bridge (candidate RULES.md R2).
Input from the mapping audit, 2026-11-19: the default net debt now uses the standard variable `total_debt`. The two estimates of total debt disagree by more than 2% for IBM, JNJ, HD, CVX and CSCO (`python -m scripts.mapping_audit --panel`). These tickers need a reviewed bridge first.
Input from the Rust test framework, 2026-11-19: on 312 US companies the estimates of total debt disagree for 47 (15%). `rust/mapcheck/target/release/mapcheck TICKER --detail` shows the estimates for a ticker.

**2026-12-23 (Head of Fundamental Research, by order of the Head of Staff).** The work starts. Quality and Risk stays the gate.
The ticket is not out of date. The standard variable `total_debt` and the debt work of 2026-12-23 give a better default number. They do not
say that a person or a review examined the lines between the debt and the equity value (pensions, leases, cash, stakes, litigation).

## Design (committed before the code)

1. **Scope.** A basket ticker is a ticker with a hand model: a file `driver_model.toml` or `driver_model_paths.toml` in `analysis/<TICKER>/`,
   or an entry in `capital_override` (`rust/src/dcf/scenarios.rs`). The automatic model (`fa dcf auto`, `screen`) is a screen. It is out of the scope.
2. **The bridge file.** `analysis/<TICKER>/bridge.toml`. It has: the date of the balance sheet; the net debt; one line for each item with its
   name, amount, sign, source (document and page or tag) and the reason of the stock-or-flow rule (IBM review F15: a stock is in the bridge only if its flow is not
   in the margin); the items left out, with the reason; the review state (`reviewed` with the name of the review record, or `not reviewed`).
   The model files do not change. No number of a model changes.
3. **The validator.** `fa dcf bridge [TICKER ...]` reads the files (no network). With no ticker, it examines each basket ticker. A ticker FAILS when:
   it has no bridge file; the lines do not add up to the net debt of the file (tolerance: 0.5% of the sum of the absolute amounts); the net debt of the file is not
   the net debt of its model file or of `capital_override` (same tolerance); a line has no source or no reason; the state is not `reviewed`, or the review record
   does not exist. Exit code 3 when a ticker fails.
4. **What a user of a value sees.** `fa dcf drivers`, `fa dcf scenarios`, `fa dcf classic` and `fa verdict` print one line for a ticker that fails: the net debt has no
   reviewed bridge, and rule R3 does not permit the value for a decision. The number does not change, and nothing is refused. IBM prints as before.
5. **The rule.** `PLANNING/RULES.md`, R3, with scope, origin, validator and specimen (a test model with no bridge, and one with a bridge that does not add up).
6. **The tests.** Fixed answers for each reason of a FAIL. One test on the real files: IBM passes, and each basket ticker has a bridge file. The test holds the list of
   the tickers that are not reviewed, so a new ticker with no file makes the suite fail.
7. **What the author must not do.** No new number for a bridge. The lines come from the documents of the ticker. If the documents do not give the lines, the file says so and the
   ticker fails. The state `reviewed` is only for a bridge with a review record of today: IBM (F15). Not JNJ, ANT, NVDA or DUOL.

## Differences from the design

1. **Tickers of the warning.** Only a ticker with a hand model gets the line. A ticker with no hand model (for example MSFT) is out of the scope.
2. **Place of the warning.** The line goes to stderr, after the output. Thus `--json` output does not change. A command that
   stops with an error prints no warning.
3. **Ticker only.** The check does not see `--net-debt`, `--model FILE` or other options of a run.
4. **More commands.** `fa report` and `fa analyze` give values too, so they print the line also. Their files and the pages of the local server do not have it.
5. **Fields of the file.** The file has a list `missing` for items that the repo does not give. An entry is a FAIL. A file
   with no `balance_date` is also a FAIL.
6. **`CAPITAL_OVERRIDES`.** `scenarios.rs` now holds the overrides in one table, so that the check can list them. The
   numbers do not change.
7. **IBM sources.** The repo documents do not give the page of the 10-K for any line. Each line says this. The XBRL amounts
   come from `analysis/IBM/report/SOURCE-AUDIT.md`, row 25. The date 2025-12-31 comes from rows 24 and 25 (fiscal year 2025).
8. **JNJ date.** The documents give no single date of a balance sheet. The field holds a text that says which filings the lines use.
9. **Age.** The check does not examine how old a bridge is. The bridge of IBM is from the balance sheet of 2025-12-31, as its model.

**Closed 2026-12-23.** Rule R3 and `fa dcf bridge` are on main. IBM passes. ANT, DUOL, JNJ and NVDA have no reviewed bridge, so their values are not for a decision. A review of one of them is a new ticket.
