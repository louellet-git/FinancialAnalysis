---
id: T-20261130-equity-weight-study
title: Study the equity weight of the cost of capital so that the price of a stock does not set its own value
area: engine
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.018
branch: claude/equity-weight-study
created: 2026-11-30
acceptance: A study (skill `assumption-study`) compares four rules for the equity weight on the S&P 500 with `fa dcf assumptions --effect` and with the own-price test (the value at one third and at three times the close), and gives the record and the proposal for the model-change gate.
---
Story E3.S6. Found at the gate of `fa dcf price` (PR 275, condition 1): the close of a stock enters both of its values
through the equity weight (price x shares against the gross debt). IBM, 2026-11-20: value at the means 232.94 at one
third of its close, 174.98 at the close, 151.13 at three times the close. Section 6 of the standards: no input is set
from the price. Decision of the Head of Staff (system decisions), 2026-11-30: study it; size 30 to 45 USD accepted.
Candidates: (a) the fixed point (the weight from the model's own equity value at the means); (b) one weight from the
other companies (the median weight of the list); (c) `equity_weight_one=1`; (d) the rule of today, the base.
