---
id: T-20261209-e7-design-review-economics
title: Economics review of the E7 design page and its first results, for the heads of merlan1996 (they decide what they use)
area: docs
status: done
owner: merlan1996
requested_by: louellet-git
head: economics
order: 1
story: E7.S1
created: 2026-12-09
acceptance: The Head of Economics of merlan1996 reads the review and writes, in their own folder or in a record of the design page, which points they take, which they decline, and if they want the offer for E7.S3.
---
For `merlan1996`: the Head of Economics of `louellet-git` reviewed the E7 design page, records R1 and R2
and the results of the range engine, from the questions that `louellet-git` (the owner) asked on
2026-12-05. The review (revision 2, 2026-12-22):
`chiefs/louellet-git/economics/review-e7-design-2026-12-09.md`. The page is frozen, so no point asks
for a change of a fixed value. The three main points:

1. The funds and the theme question. Version 1 has no test of why GLD and URA move, and no place for
   "the fund without one market theme". For the design of E7.S4: start from the fund-drivers design
   (URA in three groups; the stock market and the chip stocks as drivers), and give a level "without
   the theme" only with a range, because the drivers leave 57% to 75% of the moves of URA not explained.
2. The timing of the driver test (Q1). The page permits two readings: the same month (what moved the
   price) or the next month (what predicts it). Write one line in a record before the first driver run
   that says which reading the code uses, and which question the verdict then answers.
3. The horizon. The owner asked for projections of the uranium price; version 1 gives a 1-month range.
   For a later design page: a test of the 12-month range of the form of assumption record A-042 (no
   drift, volatility 0.30 a year), with the volatility from an early window only (the 0.30 was measured
   on the full history) and its very low power stated before the run.

One point of revision 1 is withdrawn (the range test did not pass easily: three of four series failed
against the fixed range). The offer of a note on rates, the dollar and the equity market for E7.S3 is
in section 5 of the review. The heads of `merlan1996` decide (`chiefs/ORIENTATION.md`, section 7,
rule 4). No work of `louellet-git` depends on the answer.

2026-12-23, closed by decision of the Head of Staff of `louellet-git` (order of 00:42 UTC: finish open tickets). The review is on main
(pull request 529): `chiefs/louellet-git/economics/review-e7-design-2026-12-09.md`, revision 2. Its three points stay an offer to the heads
of `merlan1996`: they can answer in a record of their page at any time. No work of `louellet-git` waits for this ticket.
