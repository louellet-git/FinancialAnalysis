---
id: T-20261231-ended-sleeves-in-limits
title: The account limits count only the sleeves with a task that still runs
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S7
order: 2
branch:
created: 2026-12-31
requested_by: louellet-git
acceptance: "The sum of the capitals in the account gross limit and in the account daily loss stop has only the sleeves whose order task has not ended on the date of the check (test with a task that ends the day before, on the day, and later). A sleeve that still holds a position after its task ended stays in the sum and gives an ALERT. The report of a past date gives the same verdict as before (`fa algo gate`). Gate of Quality and Risk."
---
The tasks of `spy-a` and `spy-opt-b` ended on 2026-12-31 (`trading/research/2026-12-31-old-spy-sleeves-closing.md`). `RUNNING_SLEEVES` (`rust/src/trading/algo/paper/account.rs`) is a fixed list of three sleeves, so the sum stays 40% of
the equity. Only `dcf-stocks` (20%) has a task. The account gross limit and the account daily loss stop are thus two times too wide from 2027-01-01.

Why it is not urgent: no firing is on, and `dcf-stocks` has its own limits (gross at most its own capital, daily stop 2%, stop at 10%), which act before the account limits.
**Do it before the first order of the March rebalance or of the base sleeve, whichever is first.**
