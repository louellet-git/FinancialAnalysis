---
id: T-20261222-march-targets-build
title: The March build of the dcf-stocks targets file (rebalance day 2027-03-22): the steps that must be done first
area: trading
status: in-progress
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

2026-12-23: step 2 (the share check) starts now in code. The other steps wait for March 2027.
