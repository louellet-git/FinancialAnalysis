---
id: T-20261202-float-level-rank
title: "Level-bias test of the float proxy: Spearman of P50/proxy against P50/close inside each float-date cut, 2017-2023"
area: engine
status: done
merged: PR 436
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/float-level-rank
created: 2026-12-02
acceptance: "A command gives, for each float date year 2017 to 2023 (seen cuts only), the Spearman inside the year between P50/proxy and P50/close (no return), its n, and the mean over the years; P50 from the last 10-K filed before the float date (the walkforward points of the seen cuts). Fixture test with fixed answers. Quality and Risk validates."
---
Condition of Quality and Risk on section 3b of the version 6 proposal (gate YES with 5 conditions, Fundamental Research
fea03a7): before any blind point, the level bias of the float proxy must not change the ranks of P50 / price. No return is read.
