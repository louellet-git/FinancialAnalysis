---
id: T-20261231-ended-sleeves-in-limits
title: The account limits count only the sleeves with a task that still runs
area: trading
status: done
merged: pull request 689
owner: louellet-git
head: quant
story: E4.S7
order: 2
branch: claude/quant-ended-sleeves
created: 2026-12-31
requested_by: louellet-git
acceptance: "The sum of the capitals in the account gross limit and in the account daily loss stop has only the sleeves whose order task has not ended on the date of the check (test with a task that ends the day before, on the day, and later). A sleeve that still holds a position after its task ended stays in the sum and gives an ALERT. The report of a past date gives the same verdict as before (`fa algo gate`). Gate of Quality and Risk."
---
The tasks of `spy-a` and `spy-opt-b` ended on 2026-12-31 (`trading/research/2026-12-31-old-spy-sleeves-closing.md`). `RUNNING_SLEEVES` (`rust/src/trading/algo/paper/account.rs`) is a fixed list of three sleeves, so the sum stays 40% of
the equity. Only `dcf-stocks` (20%) has a task. The account gross limit and the account daily loss stop are thus two times too wide from 2027-01-01.

Quality and Risk reads it as a control error (controls 3 and 4) and accepts the correction with four terms (2026-12-31):

1. No firing of a sleeve is switched on, and no person sends an order by hand, before the correction is on main with the gate of Quality and Risk.
2. The list of the sleeves that run comes from the order tasks that are active on the date. A task file that is not readable, or empty, refuses the start.
3. Tests with a fixed answer: a sleeve whose task ended the day before is out of both limits; a sleeve whose task starts later is out; with
   `dcf-stocks` alone the account limits use its 20%.
4. The start gate prints the sleeves and the percent that it uses, and the daily report shows them.
