---
id: T-20261222-one-report-form
title: "B3 part 1: one report form and one log line for an option bot and a stock rule, and the admission reads it"
area: trading
status: done
merged: https://github.com/louellet-git/FinancialAnalysis/pull/583
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
story: E4.S1
branch: claude/one-report-form
created: 2026-12-22
acceptance: "`fa trade backtest --bot X --report-out F` and `fa portfolio backtest --strategy dcf-sleeve --report-out F` write the same form (schema 1); `fa algo admit` reads the form of a task and refuses a missing, bad, dirty, failed or foreign report; a task with no report works as before; `FA_SCORE_CODE_KEY` and each number of record are the same."
---
Row B3 of `EPICS.md`. Quant's row I4 (the backtest of the option insurer) and row S1b need it. Order of the Head of Staff,
2026-12-22 (owner word 16:25 UTC): B3 is the first item.

- The form only copies numbers that a run already made. It names the price kind: `market`, `model` or `mixed`.
- The code is in `rust/src/trading/algo/report_form.rs` (on the exclude list of the score key).
- A form is never a `.json` file in `trading/runs/<id>/`: that folder counts each file as a variant.
- Not in part 1: value-rank and momentum (they need `portfolio/cli.rs`, which is in the score key; do them with the key
  change of refactoring stage 3), and the algo replay. I4 writes the form itself.
- Open, for Quant: no engine tests a stock rule on SPY today; S1b needs one.

**Built, 2026-12-22.** Two decisions of the Head of Technology:
1. A report form that is refused stops only a run that can open a position. `fa algo close` and a `--close-only` run do not read the form.
2. A task of the sleeve `dcf-stocks` runs the strategy `targets`; its form must have the strategy `dcf-sleeve` (the name of the backtest).

3. (Quality and Risk, gate of pull request 583) Only a form on `origin/main` counts, and the checkout must have the same text. So a form goes
   through a pull request before it admits a task.

Limit: a form on main went through a pull request; the check still cannot prove that a command wrote it. The commands write the verdict `none`, so a person or a reviewed
change must write `pass` and the hypothesis. No task names a report today, so nothing changes for the three paper tasks.
