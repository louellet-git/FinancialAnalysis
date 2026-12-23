---
id: T-20261223-premium-macro-run-of-record
title: "The premium-macro test: the run of record on the one-engine series of the new base"
area: research
status: done
owner: louellet-git
requested_by: louellet-git
head: economics
order: 2
story: E2.S3
branch: econ/premium-macro-record
created: 2026-12-23
acceptance: "One run of `fa macro premium-test` on the full series of pull request 663, with the pre-declared sensitivity run; a findings page with the answer (yes, or no share shown), the counts of kept, dropped and carried weeks, and the limits; aggregates only; no VIX value and no weekly series on the page; the gate of Quality and Risk."
---
The design is frozen (`analysis/macro/2026-11-21-premium-macro-design.md`, 55f2e92 with R1 and R2). No run of record exists
(`docs/models/premium-macro-test.md`, "Review status"). The series is `analysis/macro/premium-series-new-base/series.csv` (415 weeks,
code commit 3c688fc56283, store commit 2b3d5f1b24eb, the table cut before 2017).

The VIX file is one personal copy of the file that Cboe offers, in a local folder that git ignores (`fa sync --only vix`). It is read at
run time only. No Cboe value goes into the repo or the store.

One run. The command is not run on a part of the series before it.

2026-12-23, gate of Quality and Risk (CHANGES, text only): the page names the departure from rule 7.4 (check 7.3 was not done on this
series before the run). Open after the merge: check 7.3 on this series (poison and truncation tests on 3 dates), asked from Fundamental
Research. If it fails, the series is made again and this test is run again.

2026-12-23, Fundamental Research: **check 7.3 on this series passes.** The truncation run and the poison run are equal byte for byte to the base run
on 2020-03-20, 2022-06-17 and 2025-04-04 (the date and the Friday before it, 18 columns), and each base row is equal to the row of `series.csv`. In the control
run the row changes. The check came after the run of record, so the departure from rule 7.4 stays. Record: `analysis/priors/data/premium_series_pit_2026-12-23/result.md`,
on the branch `claude/f-premium-pit-1223` until the next code pull request of Fundamental Research.

2026-12-23, after the merge: check 7.3 PASS (Fundamental Research; 2020-03-20, 2022-06-17, 2025-04-04; the poison run and the truncation
run are byte-identical to the base run; the control run fails as it must; record on branch `claude/f-premium-pit-1223`, d22f63fc). The
findings page and the model document have the dated line. The series is in the store (`series/premium-full/3c688fc56283/`, Technology).

merged: 664
