---
id: T-20261130-two-values-test
title: Test the position of the price between the two values against later returns (Table 3 of the design)
area: engine
status: done
merged: the pull request of 2026-12-22 that closed 7 owner tickets (replaced by a named result)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.017
story: E3.S6
branch:
created: 2026-11-30
acceptance: The test of Table 3 of `analysis/priors/mark_to_market_design_2026-11-30.md` runs one time with its written pass rule, or this ticket records why it waits.
---
Story E3.S6. The design fixed a check before the run: if the rank correlation of the two ratios (mark-to-market value /
price and internal value / price) is above 0.95 for 3 base years, the ranks are almost the same as in pull request 136
and the test waits.

The check (2026-11-30, a one-time script in the scratch folder on the output of `fa dcf premium-series --values-out`,
S&P 500 list, store 2d4619d, engine of branch `claude/two-values` 46c3602):
| Date | Stocks with both values | Market premium s1 | Rank correlation |
|---|---:|---:|---:|
| 2017-04-07 | 352 | 5.01% | 0.9991 |
| 2020-04-10 | 378 | 6.27% | 0.9966 |
| 2023-04-07 | 399 | 4.87% | 0.9996 |

Result: above 0.95 on each date. **The test waits.** At one date the market premium is common to all stocks, so the
mark-to-market value gives almost the same order of the stocks as our value; pull request 136 tested that order and
found no edge. The band shows the level of the price against the market, not a new signal for the choice of stocks.
Also: on the three dates the market premium was above our 4.41%, so the mark-to-market value was the LOWER of the two
values (the order of the design, decision 1, with its condition of the gate).

What can start this test again: a signal that is not the rank of one date (for example the change of the position of
one stock in time), with its own design and pass rule.

**Closed 2026-12-22: replaced by a named result.** Decided by the Head of Staff on 2026-12-22 (owner word of the same day on owner tickets).
- What the check measured: only the ORDER of the stocks. For 3 dates it compared the order by mark-to-market value / price
  with the order by internal value / price (rank correlation 0.9966 to 0.9996). The two orders are almost the same, and
  pull request 136 tested the order by internal value / price against later returns: no edge.
- What was NOT tested: the position of the price between the two values, (price - lower value) / (higher value - lower
  value). Table 3 of the design reports the position and does not score it. No statement about its use is possible.
- It opens again only as a new entry of the idea queue (row A1), with its own design, pass rule and power.
