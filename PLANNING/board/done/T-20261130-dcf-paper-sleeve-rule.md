---
id: T-20261130-dcf-paper-sleeve-rule
title: Fix the rule of the paper sleeve from the DCF values before any order
area: strategy
status: done
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.020
branch: claude/dcf-sleeve-rule
created: 2026-11-30
acceptance: The rule file `trading/hypotheses/dcf-sleeve-paper-v1.toml` (universe, signal, 20 names, equal weight, long only, quarterly dates, two benchmarks) is on main before any order; Quant Research has the form of the signal list for its order task; Quality and Risk writes the evaluation rule.
---
Decision of the Head of Staff, 2026-11-30, about 14:20 UTC, after a question of the person (relayed; the record is
`chiefs/louellet-git/staff/RECORD.md`). No order before: the evaluation rule of Quality and Risk and the admission of the
order task. The paper forward test is permitted by the Head of Staff on the owner's delegation of 2026-11-30; a
forward test, not a proof (T1 ticket).

Command for the order task: `fa dcf sleeve --rule trading/hypotheses/dcf-sleeve-paper-v1.toml --date D [--cache DIR]
[--out FILE] [--log FILE] [--exclude T1,T2]`. Rule 7 is in the code: the data check of each name, skip and replace, the
log `trading/runs/dcf-sleeve-paper-v1/data_checks.csv`; exit 3 with a REFUSE line when more than 3 of the 20 places
are flagged or fewer than 20 names stay (no trade on that date). `--exclude` only for a fault that the check cannot see.

Signal list for the order task (one CSV for each rebalance, made by `fa dcf auto` on the rebalance day):
`rebalance_date,ticker,rank,p50,close_prior,ratio,base_revenue_usd,weight` with 20 rows, weight 0.05 each.

**Merged:** PR 314 (b6109ad), 2026-11-30, after the gate of Quality and Risk (two cycles, PASS). A note of the gate for
a later change: in the run path, `price_checked` finds "not checked" by the start of a note text; if that text changes,
the count drops to 0 with no error. A typed flag is safer.
