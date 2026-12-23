---
id: T-20261222-split-rows-source
title: "Find a public source for the 15 split rows of the store that rest on Alpaca alone"
area: importer
status: in-progress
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
