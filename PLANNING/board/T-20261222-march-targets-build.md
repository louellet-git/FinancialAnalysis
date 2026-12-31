---
id: T-20261222-march-targets-build
title: The March build of the dcf-stocks targets file (rebalance day 2027-03-22): the steps that must be done first
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S7
order: 3
branch: claude/quant-share-check
created: 2026-12-22
requested_by: louellet-git
acceptance: The targets file of 2027-03-22 is on main through the gate of Quality and Risk, and its pull request shows each step below with its result.
---
Steps before the build:
1. Base: run `fa dcf sleeve` with `--rules base_roll=0`, and write the base in the targets file. Condition of Quality and Risk, 2026-12-22: the base change A-047 becomes the
   default of the automatic model, and 114 of 415 S&P 500 values move by more than 25%. The other way is a new version of the sleeve hypothesis with `base_roll=1`, registered and
   gated before the build. The rule file fixes the engine of its commit (rule 2): check that the build agrees with it.
2. Share scale: compare the diluted shares of the model with the cover share count for each selected name, by hand or in code. Rule 7 reads the cover count only, so it does not see
   a fault such as COP (diluted shares 1,000 times too small, found by Technology on 2026-12-22, branch `claude/share-scale-guard`). Proposal of the Head of Fundamental Research.
   Quality and Risk accepted it on 2026-12-22 as a data check, not a change of the rule, with three conditions: (a) the band is fixed now: a ratio of diluted shares to cover shares
   outside 0.5 to 2.0 refuses the name; (b) each refused name is in the output with its two counts; (c) the build also prints the list without the check.
3. Prices: the closes must be current. The store closes stopped on 2026-12-15 and 2026-12-16 (`T-20261222-price-source-stop`).
4. Share classes: `T-20261222-class-share-order` is done.
5. Stop: if dcf-stocks is under its 10% stop, a code path for a rebalance under a stop comes first. Tell Quality and Risk in February.

2026-12-23, results:
- Step 1 has its answer. The list of v1 comes only from a build of commit b6109ad (`fa dcf sleeve` on main refuses the rule file, `docs/traps/2026-12-01-sleeve-v1-list-only-from-the-pinned-engine.md`).
  That commit has no `base_roll`: its base is the last fiscal year. So no option is necessary.
- Step 2: the check in code is on branch `claude/quant-share-check` and does not merge now, because v1 cannot use it (the pinned engine does not have it). In March, compare the counts by hand for the
  selected names, with the counts of the pinned engine. Open choice for a later rule: 28 of 277 eligible names have no cover count in the SEC facts; the check refuses them, and that is a change
  of the universe. The better choice is "kept, not checked", as in rule 7.
- A check by hand of the 20 names of 2026-12-08 found no scale fault. It found a different fault: `trading/research/2026-12-23-dcf-outside-owners.md`.

2026-12-23, Quality and Risk: the condition on `base_roll` is closed. The check by hand of the 20 names is accepted for March. For a later rule: a name with no cover count is "not checked"; each list
prints the count of such names, and the build stops if they are more than a quarter of the selected names. The result page of v1 has a condition: `trading/runs/dcf-sleeve-paper-v1/NOTES.md`, 2026-12-23.

2026-12-23, one more step before the targets file (Head of Fundamental Research, PR 637, PASS of Quality and Risk): `fa dcf sleeve --share-check FILE --date D`. FILE comes from `fa dcf screen --out` of the pinned
build on the same day (universe of the rule, `--as-of` the data cut, `--sims 1`); the check runs with the present program. Exit 0: go on. Exit 3: no new list on that date; write the stop in the sleeve log, and
Quality and Risk decides before the next date. It compares the pinned engine with the present mapping, so it does not see a fault that both have. The check by hand of the 20 names (against the cover count) stays.

2026-12-31, before the first firing of March (from the gates of pull requests 689 and 690):
- The order task `paper-dcf-stocks` ends on 2027-03-02, before the rebalance day, so it needs a new review and new dates. The account limits and the reports of past dates read the task file. If the
  entry gets a new `owner_word`, the past dates count the sleeve only by its position, with an ALERT. If a second entry comes, `fa algo report` takes `first_build_date` from the first one. Choose the form
  with a test, and run `fa algo gate` after the change: each past date must keep its verdict.
- Two small corrections of `targets_run.rs`, in the next change of the order code (Quality and Risk, not urgent): (a) an open buy with no known mark counts as 0 USD; use the limit price of the order. Now no
  buy goes while an order is open, so the sum is always 0. (b) A failed read of the positions writes a refusal line at each poll; write it one time.
- With `dcf-stocks` alone, the account gross limit is 20% of the equity now, the same as a full build. The last buy of the build can wait or be refused. Quality and Risk accepts this; no change of the limit
  without its gate.
