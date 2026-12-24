---
id: T-20261208-one-sided-quote-blocks-day
title: A one-sided quote of one name does not block the order day of the targets run
area: trading
status: done
branch: claude/quant-targets-batch
owner: louellet-git
head: quant
story: E4.S7
order: 4
merged: pull request 679
created: 2026-12-08
requested_by: louellet-git
acceptance: The first order of a chunk of the order day waits only for the names that have no price at all (a held name may use its fill price of the day), and the plan leaves out a name with no fresh mid. The cap stays 2 x the names off target + 4. A test with one held name whose quote has ask 0: the other names get their orders. Quality and Risk agree (control 6 g). Done before the next order day.
---
On 2026-12-08 the IEX quote of VIRT had no ask until about 11:09 and again from 13:45 to about 14:24. The cap gate (`targets_run.rs`, about line 584) waits for a quote of each name, and each chunk is a new process. So chunks 1 to 10 of firing A and chunks 1 to 3 of firing C sent no order. The build still got 18 of 20 names, but a longer one-sided quote would have cost the whole order day (6 g: no new name on an extra day).
