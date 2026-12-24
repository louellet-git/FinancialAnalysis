---
id: T-20261223-base-sleeve
title: The base sleeve, the market with one risk control rule: the design page, then one measurement
area: trading
status: in-progress
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-base-sleeve-limits
created: 2026-12-23
requested_by: louellet-git
acceptance: The design page passes the gate of Quality and Risk. The owner gives L. One run prints the table of the page for each share, and the share follows from L.
---
Order of the Head of Staff, 2026-12-23. Page: `trading/research/2026-12-23-base-sleeve-design.md`. The run waits for the gate and for L.

2026-12-23: `fa trade base-sleeve` is built (`docs/models/base-sleeve.md`). It was not run on the real data. The run waits for L in the committed file `trading/sleeves/base-sleeve.toml` with the words of the owner (condition D); the command refuses without it. The daily series is the daily French file (gate of PR 621). After
the run, a second calculation with different code checks the table.

2026-12-23: PR 621 is on main (PASS of Quality and Risk). Order of the next steps: the owner types L; a pull request with the file of L, which Quality and Risk merges; the run; the second calculation.

2026-12-23, Quality and Risk, condition D: the page gives only "within 0.5 points: yes or no", with the French daily series as the index. The return of the sleeve with its fixed share stays out of the repo, because it gives the return of SPY again (a price from Alpaca data).

2026-12-24, ruling of Quality and Risk: one registered run for a list of limits, before L, with no file of L. `fa trade base-sleeve --limits` does it. Order: the code and the registration, the gate, the run, the page with each row, the
second calculation with different code. The owner then types L, and Quality and Risk merges the file of L.

2026-12-24: the run is done (`trading/research/2026-12-24-base-sleeve-limits.md`), and a second calculation agrees. Next: the owner types L, and Quality and Risk merges the file of L.
