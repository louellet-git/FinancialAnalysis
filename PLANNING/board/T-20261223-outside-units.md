---
id: T-20261223-outside-units
title: "Outside owners, second method: count the units and the shares of the other owners at the date of the 10-K"
area: engine
status: in-progress
owner: louellet-git
head: fundamental
story: E3.S1
order: 2
branch: claude/f-outside-units-1223
created: 2026-12-23
requested_by: louellet-git
acceptance: "For a company with units that the outside owners can change into listed shares (an Up-C, a partnership), the count of the units comes from the 10-K, and the value for each share uses the listed shares and the units together. The count is an identity at one date, not a forecast from the profit. A test that is written before the run compares the outside part from the count with the ownership part that the 10-K states. A company with no such units does not change. A company with another type of outside owner keeps the warning of A-053. Gate: Quality and Risk."
---
Follows `T-20261223-outside-owners`: the correction by the past part of the profit failed its test, one probable reason being that the owners change units into listed shares.
10 of the 20 names of the paper list of 2026-12-08 have outside owners. Probable kinds (to be checked in the 10-K): units or a second share class (RYAN, KNTK, VIRT, VNOM, HESM, PR), another kind (MGM, DVA, CF, FNF).
