---
id: T-20261130-dual-class-shares
title: Share count of dual-class companies is 0 at a past date (CRWD, DDOG) in the implied path
area: data
status: done
merged: https://github.com/louellet-git/FinancialAnalysis/pull/587
owner: louellet-git
requested_by: louellet-git
head: technology
order: 2
story: E5.S1
branch: claude/share-scale-guard
created: 2026-11-30
acceptance: `fa dcf implied CRWD --price-date 2020-04-17` gets a positive diluted share count from the facts of that date, the same basis as `fa dcf auto CRWD --as-of 2020-04-17` (1044.5M), or a named refusal; a test with a dual-class fixture; a count of the dual-class listings in the lists that had the same gap.
---
Reported by the Head of Fundamental Research (2026-11-30). With `fa dcf implied --price-date 2020-04-17` (store d2a5a7e)
the share count of the facts is 0 for CRWD and DDOG; since PR 361 the builder refuses "missing shares_diluted" and the two
companies leave the list (list premium 6.37% to 6.35%). Hint of the Head of Staff: two share classes, so the cover share
count (dei) can exist only with a class dimension. `fa dcf auto` gets 1044.5M shares on a different path.

**Decision of the Head of Technology, 2026-12-22: no new tag; the refusal with a named reason is the answer** (`fa dcf implied` refuses CRWD, DDOG
and PINS at 2020-04-17 with "missing shares_diluted"; a test pins it).
- Cause: these filers tag 0 in `CommonStockSharesOutstanding`. The weighted count is only in `WeightedAverageNumberOfShareOutstandingBasicAndDiluted`,
  which no variable reads. The company facts do not hold the count of one share class.
- Why not add the tag: it makes other companies wrong. For 2019, TXG has 39.1M weighted shares and 96.2M outstanding (its IPO was in that year);
  APAM has 51.1M of one class and 77.8M of all classes. The value per share would go up by 146% and 52% at 2020-04-17.
- The 1044.5M of the ticket text is the count of a filing of 2026 after a 4:1 split: `fa dcf auto --as-of` does not cut the facts
  (`T-20261222-auto-as-of-facts`).
- Size of the hole at 2020-04-17: 40 of 1,539 companies of the universe lists have share classes and no count in the last annual row.
  A right count needs the cover page of the filing, class by class (`filing.rs`). Do it only when a study needs those companies.
