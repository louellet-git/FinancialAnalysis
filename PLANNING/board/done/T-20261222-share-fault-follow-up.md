---
id: T-20261222-share-fault-follow-up
title: "After the scale guard: check the March list of the paper sleeve, and refuse an impossible dividend yield"
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 2
story: E5.S1
branch: claude/f-share-1223
created: 2026-12-22
acceptance: "(1) Before the targets file of March 2027 is built, a table compares the share count that the fixed engine of the sleeve uses with the count of the present mapping for each of its candidates, and a ratio below 0.8 or above 1.25 stops the list until a person decides (changed from "above 2 times" on 2026-12-23: a 2-for-1 split on one side gives exactly 2). (2) `fa dcf returns` names and leaves out a row with a dividend yield above a fixed limit, with a test."
---
Cause: COP tagged its diluted shares 1,000 times too small for 2017 to 2019. The model gave US$39,733 a share on 196 past dates (2019-02-22 to 2022-02-11).

1. The engine of `dcf-sleeve-paper-v1` is fixed to commit b6109ad and does not have `rust/mapcheck/src/scale.rs`. The data check of its rule 7 reads the cover
   count and the public float, not the count that the model uses (Head of Quant Research). On 2026-12-22 no value of today changes with the guard.
2. `fa dcf returns` took a dividend yield of 1,731% (COP, model date 2019-04-10) with no warning (Head of Fundamental Research).
3. The values that stay about 1,000 times wrong after the guard: 201 values of 77 filers (of 2,484), for example AMCR `shares_basic` 1,600,000 in the 10-Q
   of 2025-12-31. The filing does not prove the right number there.

Board note 2026-12-23: Fundamental Research does this ticket for Technology (order of the Head of Staff, 2026-12-23).

Done 2026-12-23 (Head of Fundamental Research, lent by Technology). Code review: Technology. Gate: Quality and Risk, PASS.
- **March 2027, before the targets file:** build the pinned commit, make its file with `fa dcf screen --out` on the same day, then run `fa dcf sleeve --share-check FILE --date D`. The run on the data of 2026-12-15: 717 names, no stop.
- **A stop (exit 3) means no new list on that date.** Write the stop in the log of the sleeve. The decision (correct the data, or go on with the reason) goes to Quality and Risk before the next date. This is not a change of the rule `dcf-sleeve-paper-v1`.
- The 201 values of point 3 are open. The guard cannot prove the right number there.
