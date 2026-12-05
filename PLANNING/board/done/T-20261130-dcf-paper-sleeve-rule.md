---
id: T-20261130-dcf-paper-sleeve-rule
title: Fix the rule of the paper sleeve from the DCF values before any order
area: strategy
status: done
merged: PR 333 (the pull request that closed the ticket on the board)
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

**Decision of the rule owner (this head), 2026-12-01, asked by the Head of Quant Research before the first order.** A
name of the 20 that is not fractionable on the paper account and whose one share is above 5% of the sleeve (the limit of
control 6g of the envelope, as amended by Quality and Risk in PR 400) is skipped, and the next name in the rank takes its place: inside v1, not a new id (rule 8: the
order limits of the envelope apply; rule 1(e) already skips a name that fails a limit of the envelope). Each such skip goes
to `trading/runs/dcf-sleeve-paper-v1/data_checks.csv` with the reason "envelope: one share above 5% of the sleeve, not
fractionable"; the log line and the targets file hold no price and no broker field. A fractionable name is held at 1/20 with a fractional limit day order. The order task runs the command
above with a binary built from b6109ad (rule 2) and commits the targets; this head compares the first list with its own
run before the first order.

**Decision of the rule owner (this head), 2026-12-02, asked by the Head of Quant Research after the merge of S3 (PR 417),
before any list for either date is made.** The first build of the sleeve is on 2026-12-04, not 2026-12-03 (the first
trading day after the admission). The reason is operational only: the list of 12-04 has the 12-03 close, the
confirmation of this head and the merge of the date by Quality and Risk. No list, value or price of 12-03 or 12-04 is
known when this is decided, so the shift carries no information. It is one time only: the next rebalance dates stay those
of rule 4 (the first trading day on or after 20 March, May, August and November; the next is 2027-03-22). The data cut of
the first build is 2026-12-03. Commands: targets with the b6109ad binary; the eligible list of rule 6 with 515ad21.
