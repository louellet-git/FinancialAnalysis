---
id: T-20261121-share-count-scale-guard
title: Flag a share count that is about 1000 times its neighbors in the mapping
area: importer
status: done
merged: https://github.com/louellet-git/FinancialAnalysis/pull/587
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

**Sample of the rescaled values** (gate of Quality and Risk, pull request 587; drawn one time on 2026-12-22 with `random.Random(20261222)`; 2,088 rescaled values: 384 where a
later filing disagrees (group 1, 20 rows), 977 with no later filing (group 2, 10 rows), 727 where a later filing agrees (group 3, 10 rows)). **Result: 40 of 40 are scale errors of
the filer; the guard changed no right number.** In group 1 each later filing repeats the wrong number. With 0 errors in 30 rows of groups 1 and 2, the true rate of wrong
changes can still be up to about 10% (95% limit). Evidence: (a) net income divided by earnings per share of the same period ("NI/EPS", the value nearest to the count; rounded
earnings per share make it rough): the guard does not use it. (b) The median of the cover counts from two years before to two years after: partly independent, because the guard
uses the cover count of the same filing. A row with "no data" in (a) rests on (b) only.

| Group | Ticker | Fact | Period end | Form, filed | Filed value | After the guard | Later filing | NI/EPS | Cover median | Judgement |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | AEHR | outstanding | 2018-05-31 | 10-Q, 2019-01-14 | 2.214e04 | 2.214e07 | 2.214e04 | no data | 2.224e07 | scale error |
| 1 | AEHR | outstanding | 2019-05-31 | 10-K, 2019-08-28 | 2.267e04 | 2.267e07 | 2.267e04 | no data | 2.273e07 | scale error |
| 1 | AX | diluted | 2012-06-30 | 10-K, 2013-09-04 | 1.149e10 | 1.149e07 | 1.149e10 | 1.151e07 | 1.366e07 | scale error |
| 1 | BBVA | diluted | 2018-12-31 | 20-F, 2021-02-26 | 6636 | 6.636e09 | 6636 | no data | 6.668e09 | scale error |
| 1 | BBVA | basic | 2020-12-31 | 20-F, 2021-02-26 | 6668 | 6.668e09 | 6668 | no data | 6.668e09 | scale error |
| 1 | CNX | diluted | 2015-09-30 | 10-Q, 2015-11-03 | 2.292e11 | 2.292e08 | 2.292e11 | 2.29e08 | 2.294e08 | scale error |
| 1 | CPAC | basic | 2022-12-31 | 20-F, 2024-04-30 | 4.281e05 | 4.281e08 | 4.281e05 | no data | 4.239e08 | scale error |
| 1 | DB | basic | 2016-12-31 | 20-F, 2018-03-16 | 1555 | 1.555e09 | 1555 | no data | 2.065e09 | scale error |
| 1 | FRHC | basic | 2021-09-30 | 10-Q, 2022-11-15 | 5.922e10 | 5.922e07 | 5.922e10 | 5.918e07 | 5.953e07 | scale error |
| 1 | FRHC | diluted | 2022-09-30 | 10-Q/A, 2023-04-26 | 5.968e10 | 5.968e07 | 5.968e10 | 5.981e07 | 5.954e07 | scale error |
| 1 | HMN | diluted | 2017-09-30 | 10-K, 2018-03-01 | 4.158e10 | 4.158e07 | 4.158e10 | 4.149e07 | 4.084e07 | scale error |
| 1 | HMN | diluted | 2017-09-30 | 10-K, 2019-03-01 | 4.158e10 | 4.158e07 | 4.158e10 | 4.149e07 | 4.084e07 | scale error |
| 1 | IMAX | outstanding | 2016-01-01 | 10-K, 2017-02-23 | 6.967e04 | 6.967e07 | 6.967e04 | no data | 6.75e07 | scale error |
| 1 | LGND | diluted | 2012-03-31 | 10-K, 2014-02-24 | 1.974e10 | 1.974e07 | 1.974e10 | 1.977e07 | 1.994e07 | scale error |
| 1 | LGND | basic | 2012-09-30 | 10-K, 2014-02-24 | 1.992e10 | 1.992e07 | 1.992e10 | 1.94e07 | 1.994e07 | scale error |
| 1 | NBTX | basic | 2020-12-31 | 20-F/A, 2021-04-08 | 2.439e10 | 2.439e07 | 2.439e10 | no data | 3.463e07 | scale error |
| 1 | NMR | diluted | 2020-03-31 | 20-F, 2021-06-25 | 3.277e15 | 3.277e09 | 3.277e15 | no data | 3.063e09 | scale error |
| 1 | PRK | basic | 2019-06-30 | 10-K, 2020-02-28 | 1.656e10 | 1.656e07 | 1.656e10 | 1.654e07 | 1.625e07 | scale error |
| 1 | RDNT | basic | 2017-03-31 | 10-K, 2018-03-19 | 4.656e04 | 4.656e07 | 4.656e04 | 4.033e07 | 4.724e07 | scale error |
| 1 | RGEN | basic | 2024-03-31 | 10-Q, 2024-05-01 | 5.579e04 | 5.579e07 | 5.579e04 | 5.493e07 | 5.585e07 | scale error |
| 2 | AEHR | diluted | 2018-02-28 | 10-Q, 2019-04-12 | 2.284e04 | 2.284e07 | none | 1.685e07 | 2.224e07 | scale error |
| 2 | ALTO | outstanding | 2019-09-30 | 10-Q, 2019-11-12 | 4.978e04 | 4.978e07 | none | no data | 4.977e07 | scale error |
| 2 | ALTO | diluted | 2022-03-31 | 10-Q, 2023-05-09 | 7.139e04 | 7.139e07 | none | 7.285e07 | 7.402e07 | scale error |
| 2 | AX | basic | 2011-09-30 | 10-Q, 2012-11-08 | 1.05e10 | 1.05e07 | none | 1.086e07 | 1.282e07 | scale error |
| 2 | CNA | outstanding | 2013-09-30 | 10-Q, 2013-10-29 | 2.697e14 | 2.697e08 | none | no data | 2.697e08 | scale error |
| 2 | GNK | basic | 2014-12-31 | 10-K, 2016-03-15 | 6.042e10 | 6.042e07 | none | 6.033e07 | 4.446e07 | scale error |
| 2 | MKSI | outstanding | 2011-12-31 | 10-K, 2013-02-26 | 5.249e10 | 5.249e07 | none | no data | 5.252e07 | scale error |
| 2 | NVDA | diluted | 2010-08-01 | 10-Q, 2011-08-25 | 5.7e05 | 5.7e08 | none | 3.367e08 | 5.958e08 | scale error |
| 2 | SHW | basic | 2007-12-31 | 10-K, 2010-02-24 | 1.272e11 | 1.272e08 | none | 1.272e08 | 1.148e08 | scale error |
| 2 | SUI | outstanding | 2014-12-31 | 10-K, 2016-02-23 | 4.857e04 | 4.857e07 | none | no data | 4.075e07 | scale error |
| 3 | AMT | outstanding | 2019-12-31 | 10-Q, 2020-07-30 | 4.429e05 | 4.429e08 | 4.429e08 | no data | 4.424e08 | scale error |
| 3 | AXS | outstanding | 2010-09-30 | 10-Q, 2010-11-02 | 1.2e05 | 1.2e08 | 1.2e08 | no data | 1.283e08 | scale error |
| 3 | BFC | diluted | 2020-03-31 | 10-Q, 2020-05-11 | 7.128e09 | 7.128e06 | 7.128e06 | 7.124e06 | 7.525e06 | scale error |
| 3 | COLM | outstanding | 2019-12-31 | 10-K, 2020-02-27 | 6.756e04 | 6.756e07 | 6.756e07 | no data | 6.788e07 | scale error |
| 3 | FRHC | basic | 2020-03-31 | 10-K, 2021-06-15 | 5.816e10 | 5.816e07 | 5.816e07 | 5.824e07 | 5.84e07 | scale error |
| 3 | HCI | diluted | 2020-12-31 | 10-K, 2022-03-10 | 9694 | 9.694e06 | 9.694e06 | 7.903e06 | 8.605e06 | scale error |
| 3 | LOB | diluted | 2022-06-30 | 10-Q, 2022-08-03 | 4.502e10 | 4.502e07 | 4.502e07 | 4.505e07 | 4.434e07 | scale error |
| 3 | STAA | diluted | 2011-12-30 | 10-K, 2013-03-12 | 3.688e04 | 3.688e07 | 3.688e07 | 3.37e07 | 3.655e07 | scale error |
| 3 | TER | outstanding | 2019-12-31 | 10-Q, 2020-08-03 | 1.664e05 | 1.664e08 | 1.664e08 | no data | 1.707e08 | scale error |
| 3 | TS | basic | 2021-12-31 | 20-F, 2022-03-31 | 1.181e06 | 1.181e09 | 1.181e09 | no data | 1.181e09 | scale error |

The effect table above was measured before A-047 (the base revenue of four quarters, pull request 588) came to main.
