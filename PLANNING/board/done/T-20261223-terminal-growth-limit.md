---
id: T-20261223-terminal-growth-limit
title: Study the limit that lowers the terminal growth of a path to its growth target
area: engine
status: done
merged: pull request 667 (9cba284f), 2026-12-23
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: E3.S2
branch: claude/f-terminal-growth-1223
created: 2026-12-23
acceptance: A study with the method of the skill `assumption-study` decides limit 1 of A-057 (keep, remove, or a different form) with evidence that does not use the price. The record A-057 has the decision and its reason. If the default changes, the point-in-time test runs before and after, and Quality and Risk passes the change.
---
**The question.** The automatic model draws the terminal growth with the mean L (A-001). The engine then lowers it to the growth target of the path when the
target is lower (`rust/src/dcf/paths.rs`, `cap_by_process`). It never raises it. The target is also drawn. Its mean is the company mean, and not L (`auto.rs:1828`).
For a company with a mean near L or below it, the limit works on about half of the paths or more, and the mean terminal growth of the paths is below the mean that A-001 decided.

**Size (A-057, two tickers).** The limit cuts 57.5% of the IBM paths and 47.3% of the JNJ paths. Without it, the P50 is US$175.54 and not 131.11 (IBM), and
218.87 and not 183.47 (JNJ).

**What the study must not use.** The automatic values are low against the market (the median ratio of the S&P 500 is about 0.59). That is not a reason to remove the limit.
No price, and no later return, decides this question. Base years 2012 to 2015 stay blind.

**Points for the study.**
1. The reason for the limit: a company that grows slowly for 10 years does not grow faster after year 10. The reason against it: a low drawn target then stays for all
   years after year 10, but a high drawn target does not.
2. Evidence on the growth of a company after a period of low growth: does it go back to the growth of the economy, and in how many years?
3. The alternatives: no limit; the limit on the growth of year 10 and not on the target; a terminal growth between the target and L with a measured weight.
4. The effect on a list: the P50, the width from P10 to P90, and the share of the terminal value.

**Conditions of Quality and Risk (2026-12-23).**
1. `dcf-sleeve-paper-v1` keeps its rules, whatever the study finds. A change for the sleeve is a version 2 with its own entry.
2. The study measures the effect on the rank of the names of a list, not only on the P50, because the limit lowers almost every value and the sleeve uses the rank.

**Design (2026-12-23, before the first measurement):** `analysis/priors/terminal_growth_limit_design_2026-12-23.md`.

**Second finding, from the code (2026-12-23).** For a company with a mean above L, the growth fades to L with a fixed drift (`paths.rs:857`). The limit
compares the terminal growth with the target without this drift (`paths.rs:969`). So the limit does not do what `docs/HIDDEN-ASSUMPTIONS.md` #161
says ("growth after the horizon does not pass the long-run growth of the revenue"). A correction lowers values (alternative (e) of the design). No change before the gate.

**Result (2026-12-23): not decided by data.** The standard error of the weight `w` for years 7 to 9 is 0.28. The limit of the design
is 0.18. So step 2 did not run, and no estimate was read. The default stays: limit 1 uses the target of the path, and `tg_cap_fade`
is off. Section 11 of the design page has the counts, the tests, the choices and the SHA-256 of the program. The record is A-057.

**Closed 2026-12-23.** Not decided by data. The default stays. The switch `tg_cap_fade` is on main and off.
