---
id: T-20261130-dual-class-shares
title: Share count of dual-class companies is 0 at a past date (CRWD, DDOG) in the implied path
area: data
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 2
story: E5.S1
branch: claude/share-count-fy-label
created: 2026-11-30
acceptance: `fa dcf implied CRWD --price-date 2020-04-17` gets a positive diluted share count from the facts of that date, the same basis as `fa dcf auto CRWD --as-of 2020-04-17` (1044.5M), or a named refusal; a test with a dual-class fixture; a count of the dual-class listings in the lists that had the same gap.
---
Reported by the Head of Fundamental Research (2026-11-30). With `fa dcf implied --price-date 2020-04-17` (store d2a5a7e)
the share count of the facts is 0 for CRWD and DDOG; since PR 361 the builder refuses "missing shares_diluted" and the two
companies leave the list (list premium 6.37% to 6.35%). Hint of the Head of Staff: two share classes, so the cover share
count (dei) can exist only with a class dimension. `fa dcf auto` gets 1044.5M shares on a different path.
