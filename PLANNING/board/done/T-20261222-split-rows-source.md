---
id: T-20261222-split-rows-source
title: "Find a public source for the 15 split rows of the store that rest on Alpaca alone"
area: importer
status: done
merged: pull request (the next one of Technology)
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
story: E5.S2
branch: claude/split-rows-source
created: 2026-12-22
acceptance: "Each of the 15 rows cites a public source (an 8-K at the SEC, or a later SEC share count that confirms the ratio), or the row is out of the shared store and the program reads that split from Alpaca at run time; before a row leaves, a run shows that no value of record changes."
---
Decision of the Head of Staff, 2026-12-22, from the review of PR 559 by Quality and Risk (point 3b): under the strict reading of the
Alpaca terms, a row that rests on Alpaca alone must not be in a store that a second person reads. Not before B3 and the macro
readers. The file is `_corporate/splits.csv` of the store. The rows are those with the source text "alpaca corporate actions; no SEC
fact" (store commit f2883da4d). This public ticket names the tickers only, not the Alpaca values:

BF-B, COGT, ENHA, HEI, HEI, IESC, MARA, ONDS, ORKA, RUSHA, RUSHA, RUSHA, SENEA, SF, SNDK

In the same pull request, one line for `docs/DATA-SOURCES.md` (Quality and Risk, point 3a): a cache in one session that only the
sessions of the key holder read, and that is never pushed, is permitted.

## Result, 2026-12-23 (the store is not changed)

13 of 15 rows have a public SEC source. 2 are open. Proposed file: the store file with a new `source` text in 13 rows; no
date and no ratio changes. The proposed file is not in this repo and not in the store.

The evidence has two kinds. **Text:** a filing states the ratio and a date. **Count:** the company facts of the store give the
same period two times, in a filing before the ex date and in a filing after it, and the values differ by the ratio. A count
confirms the ratio only, not the ex date: the ex date of those rows still comes from Alpaca. This table has no value of
Alpaca. The order of the lines of one ticker is the order of its rows in the store.
Address of a filing: `https://www.sec.gov/Archives/edgar/data/<CIK>/<accession without the dashes>/`.

| Ticker (CIK) | Ratio and date as the SEC source states them | Accession | Confirmed |
|---|---|---|---|
| BF-B (14693) | 5-for-4, new shares distributed 2018-02-28; no ex date stated | 0000014693-18-000016 | yes, text; count 36 of 36 periods |
| COGT (1622229) | 1-for-4, post-split trade from 2020-11-09 | 0001193125-20-288493 | yes, text; count 8 of 11 |
| ENHA (1956439) | 1-for-10, post-split trade from 2026-10-29 | 0001628280-26-069496 | yes, text; count 1 of 1 |
| HEI (46619) | ratio 1.25; no date read | 0000046619-17-000032 | ratio yes, count 40 of 43 |
| HEI (46619) | ratio 1.25; no date read | 0000046619-18-000073 | ratio yes, count 14 of 16 |
| IESC (1048268) | ratio tag 2, tag date 2026-08-21 | 0001048268-26-000175 | yes, ratio tag; count 21 of 23 |
| MARA (1507605) | ratio 0.25; no date read | 0001493152-17-013526 | ratio yes, count 5 of 8 |
| ONDS (1646188) | ratio 1/3; no date read | 0001213900-21-013984 | ratio yes, count 9 of 12 |
| ORKA (907654) | 1-for-12, effective 2024-09-03 | 0001213900-26-026929 | yes, text |
| RUSHA (1012019) | ratio 1.5; no date read | 0001437749-20-022943 | ratio yes, count 30 of 31 |
| RUSHA (1012019) | ratio 1.5; no date read | 0001437749-23-031173 | ratio yes, count 25 of 30 |
| RUSHA (1012019) | ratio 1.5; no date read | 0001437749-26-035599 | ratio yes, count 8 of 9 |
| SENEA (88948) | 5-for-1, amendment filed with the state on 2026-11-16; no ex date stated | 0001437749-26-037390 | yes, text |
| SF (720672) | ratio 1.5; no date read | 0001193125-26-202795 | ratio yes, count 21 of 28 |
| SNDK (2023554) | 8-for-1, post-split trade from 2026-11-20 | 0001628280-26-075127 | yes, text |

**SEC stop.** Request 19 got HTTP 429 (2026-12-23 04:15:54 UTC). No request came after it.

**SENEA and SNDK: keep the rows for now.** Read the two 8-K documents (2 requests) first. If a row must leave: no code reads a
split from Alpaca at run time. Each reader of `splits::load_splits` (share basis of the DCF models, walk-forward, float
studies, sleeve report, portfolio) then uses the factor 1. SNDK is in `sp500.txt` and its price file (to 2026-12-15) is
adjusted, so its value per share would be wrong by the split ratio. SENEA has no price file in the store. The run of the
acceptance ("no value of record changes") is not done.

**The new texts do not stay.** `fa splits get` writes the whole file again. Its recast rule counts only the weighted average
tags and ratios of 1.8 or more (or 0.55 or less), so it cannot confirm a 5-for-4 or 3-for-2 split. A change of the rule or of
the correction file is necessary before the next run.

2026-12-23, later: the 13 new source texts are in the store (commit ba2e0dd73); `fa dcf auto` of HEI, RUSHA, SF, IESC and BF-B gives the same output before and
after. Open: SENEA and SNDK (two 8-K documents, when the SEC limit permits), and the rule of `fa splits get`, which would write the old texts again.

2026-12-23, 11:36 UTC: SENEA and SNDK are read (two requests, 10 seconds apart, both answered) and their texts are in the store (commit 1b6bd30c5). All 15 rows cite a
public source, so no row leaves. The status of SNDK is `applied` now, because its prices go past the ex date; no program reads the status, and `fa dcf auto SNDK`
gives the same share count before and after (1,216.0M). The rule of `fa splits get` has its own ticket: `T-20261223-splits-get-keeps-sources`.
