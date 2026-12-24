---
id: T-20261209-start-replay-fixtures
title: A replay test of the start gate and the report over each traded day, from recorded broker replies
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 2
branch: claude/quant-targets-batch
merged: pull request 679
created: 2026-12-09
requested_by: louellet-git
acceptance: The journals and the broker replies of 2026-11-30 to the last traded day become fixtures (no key, no account number, no network). A test runs the start gate, the start day cash flow and the report over each day from an empty state, and compares the verdict of each day with the known correct verdict. Each new false stop adds its day. Before a broker reply goes into the public repo, Quality and Risk check the privacy and the terms; if it cannot go there, the fixtures go to the private store.
---
Requested by the Head of Staff on 2026-12-09. Start after T-20261209-evening-rehearsal and PR 526.

2026-12-22, a cheaper way: the gate reads each date again from the history of the broker, so the replay needs no stored broker reply, no privacy check and no private file. `trading/algo/gate-record.csv`
holds the correct verdict of each date (our own words only), and `fa algo gate` fails when a verdict changes. Limit: it does not show a state that existed only during the day. The cases of that kind
(a held name with no trade yet, a second container) have their own unit tests.
