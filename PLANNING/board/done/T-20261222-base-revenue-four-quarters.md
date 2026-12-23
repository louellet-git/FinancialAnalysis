---
id: T-20261222-base-revenue-four-quarters
title: Start the automatic model from the revenue of the last four quarters
area: engine
status: done
merged: PR 588
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.001
story: E3.S2
branch: claude/base-revenue-four-quarters
created: 2026-12-22
acceptance: `fa dcf auto` starts from the revenue of the last four quarters filed on or before the model date (or from the fiscal year, with the reason in the output, when the quarters are not complete); a fixed-answer test and a point-in-time test pass; the assumption record and the before and after for a set of tickers that is fixed before the run are in the same pull request, with the gate of Quality and Risk.
---
From candidate 1 of `T-20261121-dcf-engine-from-tickers` (owner word 2026-11-21: "Ensure that work we do is repeatable and
contributes to the dcf engine"). The Head of Staff put it before the bank model on 2026-12-22.

**The fault.** `fa dcf auto` uses the revenue of the last fiscal year (`rust/src/dcf/auto.rs`, row "base revenue"). For a company that
grows fast, the base is old at the time of the price page. NVDA, 2026-11-21: 215.9 billion USD for the fiscal year against
361.8 billion USD for the last four quarters.

**To decide in the design, before the run:**
1. The rule for the four quarters: last fiscal year + the year to date of the last 10-Q - the same period one year before, each filed on
   or before the model date. The length of the periods in days (NVDA: a quarter of 14 weeks).
2. What moves with the base: the start date of the 10 years, the margin, the growth of year 1, the share-based pay ratio. A new base with an old
   start date counts the growth two times.
3. The point-in-time test (`fa dcf pit`) starts from fiscal years. It must test the same base that the model uses, or the bands are not
   tested for the new base.
4. The set of tickers for the before and after, and what makes the change a fail.

**Frozen things that must not change:** the paper sleeve `dcf-sleeve-paper-v1` runs on its pinned engine; the frozen forecasts of T1
(PR 252) keep their values.

**Start 2026-12-22.** Design with the pass rules, before any code: `analysis/priors/base_four_quarters_design_2026-12-22.md`. Quality and Risk
read it on 2026-12-22: it may go to code, with four changes, now in the design.

**Also in this change (`fa dcf price`, found 2026-12-22):** the page says "the price source had no newer row when the store was last updated". The
engine cannot know this: on 2026-12-22 the store had old closes because the update did not get them. The new text states only the fact: the
date of the last close in the store. When the curve date is later than the close, the page says so.
