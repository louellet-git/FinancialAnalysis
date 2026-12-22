---
id: T-20261121-share-count-scale-guard
title: Flag a share count that is about 1000 times its neighbors in the mapping
area: importer
status: review
owner: louellet-git
requested_by: louellet-git
head: technology
order: 2
story: E5.S1
branch: claude/share-scale-guard
created: 2026-11-21
acceptance: `mapcheck WAT --detail` flags the 10-Q filed 2026-08-11 (diluted shares 98,204,000,000 against about 59.5M in the other periods), the value is not given to the models for that period, and a fixed-answer test covers the rule.
---
Found by the attribution review of the Head of Fundamental Research (2026-11-21): WAT reports
`WeightedAverageNumberOfDilutedSharesOutstanding` = 98,204,000,000 in the 10-Q filed 2026-08-11, a scale
error of the filer. Each user of `shares_diluted` (and of the basic count, if the same error occurs)
gets a count 1000 times too large for that period.

Rule to test: compare the share count with the next period, the period before, and
`dei:EntityCommonStockSharesOutstanding` of the same filing. A ratio near 1000 (or 1/1000) is a scale
error: flag it, and drop the value or divide it by 1000 only when the cover-page count agrees. Measure the
rule on the 2,003 tickers of the mapping test before the merge (how many periods it flags).

From the data audit (2026-11-21): the same scale family in the weighted average or the cover count: MCD (S&P 100; weighted 194K, in millions), ERIE, FOX, FOXA (cover count 57 and 64 shares), WMG, SEI, NTNX, CYTK, LOAR. Order raised to 2.

**Built, 2026-12-22** (one rule for this ticket and for `T-20261125-bwxt-lease-scale`; `rust/mapcheck/src/scale.rs`). Cause in both: the filer tagged the value
1,000 times too large; the tag and the period of the mapper are correct. Measured on 2,484 tickers, before the merge of main:

| | Before | After |
|---|---|---|
| Mapped values about 1,000 times away from the median of their ticker | 812 | 201 |
| PASS / WARN / FAIL | 169 / 1943 / 175 | 166 / 1947 / 174 |

- 2,287 facts of 237 tickers are flagged; 708 mapped values of 189 tickers change. 2,088 facts are rescaled (the cover count of the same
  filing agrees) and 199 facts of 23 tickers are not used (all about 1,000 times wrong).
- Check of the head against the later filings: 727 rescaled values agree with a later filing; 384 do not, and there the later filing repeats
  the wrong number (sample read: A, AAPL, COP, GRMN, NVDA, PEG, SYK); 977 have no later filing in the store.
- Errors that stay: some values of BRK-B, INOD, MDU, LFST and others. A value that the rule cannot prove stays as it is.

**Effect on the values, 2026-12-22** (main against this branch, 1,003 tickers of sp500 and next500, store f2883da4 for the past dates):

| Check | Result |
|---|---|
| `fa dcf screen`, today | no value changes; BWXT gets a value (it was a mapping FAIL); 14 names get a warning or a WARN |
| `fa dcf calibrate` | the same file |
| Panel of past dates (382,896 rows) | 829 rows of 9 names change |

COP: P50 US$39,733 before and 39.73 after (196 dates, 2019-02-22 to 2022-02-11; it was rank 1 on 165 of its 319 dates). YUMC: 0.033 before and 31.75 after (64 dates of
2017). AM -9%, GEN +1.6%, TER +1.5%, WSM +1.2%, ROP, AMKR and WAT below 0.4%: a balance in thousands was not read before, now it is.
The results of record that can hold COP: `trading/runs/*/NOTES.md`. Follow-up: `T-20261222-share-fault-follow-up`.
