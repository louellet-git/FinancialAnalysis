---
id: T-20261223-mortgage-reit-class
title: "Mortgage REITs in the class standard get a cash-flow value: refuse them"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 3
story: E3.S1
branch: claude/f-mortgage-reit-1223
created: 2026-12-23
acceptance: "`fa dcf auto` gives no value for STWD and RITM, with a reason. A rule from the facts decides, not a list of names. The page names each ticker of the three lists that changes, before and after."
---
Seen on 2026-12-23 (store 385e6c48e): STWD and RITM have the template `standard`, and `fa dcf auto` gives them a value from free cash flow. ARR is `standard` too, but its mapping status FAIL stops the value.
For a lender, debt is the raw material, so this value has no clear meaning. DX (`fund`), BXMT (`bank`), NLY and AGNC get no value now.
