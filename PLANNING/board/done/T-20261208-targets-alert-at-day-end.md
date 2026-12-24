---
id: T-20261208-targets-alert-at-day-end
title: The ALERT "no order of the rule on the order day" shows only when the order day is over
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
acceptance: On the order day, a chunk that ends before the last firing of the day writes no ALERT "no order of the rule on the order day" for a name that a later chunk can still order. The last chunk of the order day (and each start of an extra day) still writes it once for each name with no order. A test with two chunks of one order day.
---
On 2026-12-08 each chunk of dcf-stocks firing A (1 to 10) wrote this ALERT for all 20 names, and chunk 11 then ordered 8 of them. The text says "it is not retried on the extra days", which is correct, but before the end of the order day it is a false alarm and it hides the real ones. No order changes.
