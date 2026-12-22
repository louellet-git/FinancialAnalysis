---
id: T-20261222-sec-facts-freshness
title: "The SEC facts of the store stopped: the sync compares a filing with the time stamp of the file"
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
story: E5.S1
branch: claude/sec-facts-freshness
created: 2026-12-22
merged: #575
acceptance: "The sync compares the newest 10-K or 10-Q of the SEC filing list with the newest filing inside the facts file, not with the file time; a test with a new file time and old content asks for the facts; a filing that the SEC list has and the SEC facts do not have is counted and named, and does not look current; the store has the facts of each company that the SEC has."
---
Reported by the Head of Fundamental Research, 2026-12-22 (NVDA has no 10-Q of December; MAA stops in April).

- **Cause 1, ours.** `rust/src/sync/runner.rs` and `fresh.rs` use `file_date`, the time stamp of the facts file. The update machine makes
  a new clone for each run, so each file has the date of today. Only a filing of the same day looks newer. On 2026-12-22, 135 of
  1,249 companies were behind (81 of the S&P 500). The run still said "1003 current" and its check passed.
- **Cause 2, at the SEC.** For some companies the SEC facts file does not contain filings that the SEC filing list has. MAA, read at
  the source on 2026-12-22: 10-Qs of 2026-07-30 and 2026-10-29 in the list, newest facts of 2026-04-30.

**Data repaired** (store 385e6c48e): the facts of the 135 companies loaded again with 270 requests; 92 are complete, no file lost a fact.
For these 43 the SEC facts file does not have the last 10-Q (2026-12-22):
AEE AEP BXP C CEG CMS CNM CNP CUBE D DLR DTE DUK ES ESS ETR EVRG EXC FE FR FRT JBS KIM LAMR LNT MAA NEE OGE OMF PCG PEG
PLD PPL REG ROST RYN SO SRE SWX TXNM VMRK VNO WMB

Open, only if a user needs it: read the numbers of such a 10-Q from the filing itself.

Two small points of Quality and Risk, for later: (a) the status prints the count of companies that wait for more than 30 days (they
probably never close, for example a 10-K/A with no data for the SEC facts); (b) a foreign filer (20-F, 40-F) gets no gap check. Do (b) only if
a list that we use has such a company.

Head of Fundamental Research, 2026-12-22: do not build a reader of the filing itself for the 43 companies now. Most are utilities (the
model does not use the four quarters), REITs and banks (no model). CEG, ROST, CNM and WMB have a base that ends one quarter early, and the
page prints its date. Look again if the SEC file stays without these reports for more than one quarter, or if the bank model passes its gate.
