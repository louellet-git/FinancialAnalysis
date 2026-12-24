---
id: T-20261222-sleeve-start-safe
title: A held name with no trade yet today is marked at its last close, and STOP NOT CHECKABLE of a sleeve stops that sleeve only
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-start-safe
merged: pull request 562
created: 2026-12-22
requested_by: louellet-git
acceptance: (1) A held stock with no daily bar on a date, when SPY has its bar and no price read failed, uses its fill price of the date, else its close of the session just before; the report names it (A-119). An option and an older close have no such rule. (2) A sleeve whose stop is NOT CHECKABLE is a STOP of that sleeve only: the start gate refuses that sleeve until the price is there or the date is cleared, and the other sleeves start. Each part has a test with a fixed answer (the form of 2026-12-17, 09:38 New York, starts every sleeve). The real report of each date since 2026-11-30 keeps its verdict.
---
Order of the Head of Staff, 2026-12-22 (item 1, before any sleeve gets an admitted start again). Found on 2026-12-17: firings spy-a A and option A
were refused at 09:38 New York with "STOP NOT CHECKABLE on 2026-12-17: no close for the held name(s) ADT,KNTK,NXST" (sleeve dcf-stocks). SPY had a
part bar of the day, so today was checkable; three thin names had no IEX trade yet. One sleeve with no close stopped every sleeve. Quality and
Risk, 2026-12-17: after PR 545 the worst case of an unknown sleeve value is a STOP of that sleeve.

2026-12-22: the first text of the acceptance made a buy on a NOT CHECKABLE date a BREACH. It is removed: with it, one failed price read stops every
sleeve again, because the past order days of the sleeve are then not checkable too.
