---
id: T-20261223-mortgage-reit-class
title: "Mortgage REITs in the class standard get a cash-flow value: refuse them"
area: importer
status: done
merged: pull request 662 (867d30c3), 2026-12-23
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: E3.S1
branch: claude/debt-market-value
created: 2026-12-23
acceptance: "`fa dcf auto` gives no value for STWD and RITM, with a reason. A rule from the facts decides, not a list of names. The page names each ticker of the three lists that changes, before and after."
---
Seen on 2026-12-23 (store 385e6c48e): STWD and RITM have the template `standard`, and `fa dcf auto` gives them a value from free cash flow. ARR is `standard` too, but its mapping status FAIL stops the value.
For a lender, debt is the raw material, so this value has no clear meaning. DX (`fund`), BXMT (`bank`), NLY and AGNC get no value now.

**Result, 2026-12-23: the rule `lender_refusal` gives no value in the live commands** (the function `mapcheck::checks::is_lender`, record A-055; page `analysis/priors/lender_refusal_design_2026-12-23.md`).
- Rule, from the facts of the last fiscal year: no current-assets total, claims (loans, securities, servicing rights) of 25% or more of the assets, and interest of 15% or more of revenue.
- 8 of 2,003 names change, all in the next 1000: STWD, RITM, PFSI, FMCC, EFC and AGM lose a value; ARR and HASI had none, and now have this reason. All other rows are equal in each column.
- Limit: on past dates the rule misses some years (STWD 2013 to 2021, RITM 2021), because the loan tags of these years are not in the company facts.

**Closed 2026-12-23.** Added by the gate: on dates from about 2024-02-29 to 2025-02-27 the rule refuses KKR also (A-055).
