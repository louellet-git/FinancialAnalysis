---
id: T-20261208-held-closes-first
title: A symbol that Alpaca refuses does not hide the close of a held name
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 3
merged: pull request 679
created: 2026-12-08
requested_by: louellet-git
acceptance: The closes of the held names (the names that the stop check needs) come from their own request, before the benchmark names; or a request that gets HTTP 400 is split and asked again, so that a bad symbol hides only its own close. A test with a mock that refuses one symbol: each held name still has its close, and the stop stays checkable.
---
Quality's finding 4 on PR 520 (high after the build window of 12-08 to 12-11). Today one refused symbol (a delisted, renamed or unknown benchmark name) still empties its whole chunk of 100 names. Then each held name in that chunk has no close, and the gate stops every sleeve (fail closed: safe, but no trading).
