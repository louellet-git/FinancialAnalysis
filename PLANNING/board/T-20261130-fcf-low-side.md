---
id: T-20261130-fcf-low-side
title: The low end of the free cash flow range - a spend draw with the mean of the charge (chain V2)
area: engine
status: in-progress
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
