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

Done (2026-11-30): the study `analysis/priors/equity_weight_study_2026-11-30.md`; the record
`docs/assumptions/A-039-equity-weight-fixed-point.md`; the two rules `ew_fixed_point` (proposed default) and `ew_value`
(an option) with a test; the register row; the two model documents; the limit line of `fa dcf price`; the golden case
`dcf_attribute_panel32` updated (store 2a0d1f2; the parts move by up to 0.16 point). The test helper `plain_rules`
keeps the old rule, so the hand-calculated tests of the builder do not change. Tests 1217 + 17 + 1, mapcheck 159;
clippy clean. The model-change gate decides.
