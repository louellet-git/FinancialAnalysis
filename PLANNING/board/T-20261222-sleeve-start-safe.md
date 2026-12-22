---
id: T-20261222-sleeve-start-safe
title: A held name with no trade yet today is marked at its last close, and STOP NOT CHECKABLE of a sleeve stops that sleeve only
area: trading
status: in-progress
owner: louellet-git
head: quant
story: E4.S7
order: 1
branch: claude/quant-start-safe
created: 2026-12-22
requested_by: louellet-git
acceptance: (1) On today's date, a held name with no daily bar yet (no trade today) uses its close of the session before, if that close exists, and the report names it. (2) A sleeve whose stop is NOT CHECKABLE on a date is a STOP of that sleeve only (the other sleeves start), unless the sleeve sent a buy on that date (then a BREACH, as before). (3) A start of that sleeve on that day is refused. Each part has a test with a fixed answer; the real report of 2026-12-17 at the 09:38 data shape gives no BREACH.
---
Order of the Head of Staff, 2026-12-22 (item 1, before any sleeve gets an admitted start again). Found on 2026-12-17: firings spy-a A and option A
were refused at 09:38 New York with "STOP NOT CHECKABLE on 2026-12-17: no close for the held name(s) ADT,KNTK,NXST" (sleeve dcf-stocks). SPY had a
part bar of the day, so today was checkable; three thin names had no IEX trade yet. One sleeve with no close stopped every sleeve. Quality and
Risk, 2026-12-17: after PR 545 the worst case of an unknown sleeve value is a STOP of that sleeve.
