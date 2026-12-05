---
id: T-20261130-fcf-low-side
title: The low end of the free cash flow range - a spend draw with the mean of the charge (chain V2)
area: engine
status: done
merged: PR 395 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.021
branch: claude/fcf-low-side
created: 2026-11-30
acceptance: A rule of the automatic model that draws the acquisition charge of each year with the lumpiness of the company's own spend and the mean of A-002; the value at the means does not change; the P50 check below passes; the model-change gate of Quality and Risk passes.
---
Chain row V2 (`PLANNING/board/EPICS.md`). Background: T1 part C and the refused `acq_cv` (A-010; gate of 2026-11-30:
the draw had the wrong scale, the whole spend against a charge of w times it, and the floor at 0 of a normal draw
biased the cost up; "a new form needs the scale of the charge (w x the spread) or a cap, and a check of the P50 and
the value at the means").

**Diagnosis (one run, before any candidate; development data).** `fa dcf pit --cut 2015 --half 0 --diag fcf`, store
48f0b33, code of main 2026-11-30. Free cash flow below P10 / inside / above P90 at T+1, by the acquisition spend of the
target year: none or below 0.5% (2,760) 10.6/78.6/10.8; 0.5% to 2% (399) 7.3/84.2/8.5; 2% to 5% (376) 10.9/84.8/4.3;
above 5% (708) 63.3/35.3/1.4. The fat low tail comes from the years with a large deal: the real free cash flow of the
test pays the whole spend of that year, and the model charges a constant `w` times the mean spend.

**The candidate, written before its first run (15:05 UTC, 2026-11-30).** Rule `acq_boot` (default off until the gate):
the charge of each year is the A-002 charge times `r / mean(r)`, with `r` drawn with equal chance, each year and on
each path, from the company's own spend ratios of the margin history (the same values as A-002, at most 5). So:
- the scale is `w` times the spread of the spend (the condition of the gate);
- the mean of the charge is the A-002 charge in each year (no floor bias: each `r` is 0 or more);
- the lumpiness is the company's own: a company with one large deal in 5 years has that deal in about 1 year of 5.
No new number. A company with fewer than 2 spend values, or with a mean of 0, keeps the fixed charge.

**The test, written before the first run.** Label: "not blind" (half 0 of the cut 2015 is development data; the three
periods were seen in part C).
1. The value at the means does not change for any company (`fa dcf implied`/`fa dcf price` path; a unit test, and the
   S&P 500 run of 2026-11-20: largest change below 1e-9 a share).
2. The P50 check (the condition of the gate): `fa dcf screen`, S&P 500, as-of 2026-11-20, store 48f0b33, against the
   rule off: the median change of the P50 inside -1% to +1% in each of the three spend groups of A-010 (2% or more,
   0% to 2%, none), and no ticker goes from a P50 above 0 to 0 or below.
3. The width, reported (not a pass rule; the data are seen): `fa dcf pit --cut 2015 --half 0 --diag fcf`, and
   `fa dcf pit --cut Y --base-to Y+2` for Y = 2014, 2017, 2020: free cash flow below P10 / inside / above P90 at T+1
   to T+3, and the row "above 5%".
If 1 or 2 fails, the rule stays off and the result goes to the Head of Staff. One candidate only; a second needs its
reason written here before its run.

**Result of the candidate `acq_boot` (15:40 UTC, 2026-11-30): items 1 and 2 PASS, item 3 shows almost no gain. Not
adopted; the code is removed (no bloat).** Code: main of 2026-11-30 plus the rule (not merged); store 48f0b33.
1. Value at the means: `fa dcf implied`, S&P 500, price date 2026-11-20: the 403 values and all other columns are the
   same with the rule (largest change 0.0). PASS.
2. P50 (`fa dcf screen`, S&P 500, as-of 2026-11-20, 4000 paths): median change by the charge of the model (the screen
   has the charge, not the spend; a change of the groups of the written test, stated here): charge 2% or more (69)
   -0.045%; 0% to 2% (204) 0.000%; no charge (130) 0.000%; no P50 goes from above 0 to 0 or below. PASS.
3. Width, free cash flow "all", below P10 / inside / above P90 at T+1, T+2, T+3, off -> on:
   - half 0, cut 2015: 19.1/72.4/8.4, 17.6/72.9/9.5, 16.6/72.3/11.2 -> 18.8/73.4/7.8, 17.3/73.5/9.2, 16.3/72.9/10.8;
     the years with a spend above 5% of revenue: 63.3% -> 61.7% below P10 at T+1.
   - 2014: 17.9 -> 17.7 below P10 at T+1; 2017: 16.6 -> 16.3; 2020: 19.5 -> 19.3.
Reading of this head: a draw at the scale `w` of the charge cannot reach the deal years. The real free cash flow of
the test pays the WHOLE spend of the year; the model (and its value) charges `w` times the spend, because the growth
it credits is `w` of the bought growth (A-002). So the fat low tail is mainly a difference of definition between the
test and the model, not a missing draw.

**Decision for the Head of Staff (a rule of a test, through the gate of Quality and Risk):**
(a) Score the free cash flow band against the like-for-like real value: the real free cash flow less `w` times the
    real spend (the part that the model charges), in place of less the whole spend. Reason: the band is the range of
    what the model forecasts; the other part of the spend buys growth that the model does not credit. The test keeps
    the old row as a second row. Recommended. It changes no value and no model.
(b) Model the whole spend as a lumpy draw with the growth that it buys. A large model change; it moves the value.
(c) Keep the test as it is and state the low tail as a known limit for companies with large deals.
Count of candidate runs: 1 (one rule; 2 S&P 500 runs and 7 point-in-time runs).

**Decision of the Head of Staff (15:15 UTC, 2026-11-30):** (c) as the test of record, with the like-for-like row of
(a) as a second, labelled row (a diagnostic); a known limit in the model document and A-002; a warning for large
acquirers in the output. Not (b).

**What this change does (no value and no band changes; the row of record is the same).**
- `fa dcf pit`: two rows after the free cash flow table by size: "like for like (real free cash flow less w times the
  real spend), a diagnostic" and the row of record for the companies with the warning "large acquirer".
- `fa dcf auto` (and each command that prints the warnings of the model, `fa dcf price` included): the warning "large
  acquirer" when a year of the margin history has acquisitions above 5% of revenue (`LARGE_DEAL`).
- `docs/models/auto-path-model.md` (Limits) and `docs/assumptions/A-002-acquisition-charge.md` (Known limit).
- Tests (written before their run): the warning above 5% and not at 5% or below; the like-for-like value adds back
  (1 - f) times the spend.

**Result (store 48f0b33; free cash flow below P10 / inside / above P90 at T+1, T+2, T+3).**
| Run | Row of record "all" | Like for like (diagnostic) | "Large acquirer" (row of record) |
|---|---|---|---|
| cut 2015, half 0 | 19.1/72.4/8.4, 17.6/72.9/9.5, 16.6/72.3/11.2 | 13.4/77.2/9.3, 12.4/77.0/10.6, 11.9/75.7/12.4 | n 2053: 21.7/69.8/8.6, 20.1/70.9/9.0, 17.9/70.8/11.3 |
| 2014 | 17.9/75.2/6.9, 17.4/75.0/7.6, 16.3/75.7/8.1 | 10.1/82.6/7.4, 10.2/81.3/8.5, 9.7/81.2/9.1 | n 1306: 24.0/68.6/7.4, 22.1/70.7/7.1, 20.2/72.2/7.5 |
| 2017 | 16.6/75.4/8.0, 17.2/72.7/10.1, 18.1/70.8/11.1 | 11.1/79.9/9.0, 11.6/77.2/11.2, 13.1/74.3/12.6 | n 1523: 19.9/71.9/8.2, 20.1/71.4/8.5, 20.9/69.7/9.4 |
| 2020 | 19.5/72.6/7.9, 16.0/76.2/7.8, 12.4/78.4/9.2 | 13.2/78.2/8.6, 10.9/80.5/8.6, 8.3/81.4/10.3 | n 1698: 23.4/70.1/6.4, 18.5/75.0/6.4, 14.4/77.9/7.8 |
Reading: the like-for-like low tail is near the target (8% to 13%), so the miss of the row of record is the deal years,
not the engine. The warning marks about 45% of the company-years and separates them only a little (half 0: 21.7%
below P10 against 16.7% for the others): a deal year is hard to see from the history. So the warning says what is
true (too high in a year with a large deal); it does not say that the other companies are at 10%.

Closed 2026-12-01: chain row V2 done, PR 325 (f2810d1).
