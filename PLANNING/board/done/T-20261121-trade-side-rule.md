---
id: T-20261121-trade-side-rule
title: A dated, reviewed rule for the side of a fundamental trade recommendation
area: engine
status: done
merged: the pull request of 2026-12-22 that closed 7 owner tickets (replaced by a named result)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 1.5
story: E1.S3
branch:
created: 2026-11-21
acceptance: A record in `docs/assumptions/` (or a rule in `PLANNING/RULES.md`) defines the band and its reason, a tie rule (the rank of the close and its interval over seeds), the sims and the seed, the statistic, the named ranges of the judgment inputs, and the frame of the list test; it passes a review and is committed before the next ticker recommendation; it is not tuned on NVDA.
---
Condition of the gate of the NVDA trade recommendation (Head of Quality and Risk, 2026-11-21, REVISE of
caa0082). The rule in `analysis/NVDA/TRADE-RECOMMENDATION.md` was written after the price was known and has no
test power. The backtest of the DCF engine (`T-20261121-dcf-engine-backtest`) is the evidence for a band: a band
that the backtest selects is measured on years after its cut, not on the years that choose it.

**Closed 2026-12-22: replaced by V5.** Decided by the Head of Staff on 2026-12-22 (owner word of the same day on owner tickets).
- V5 (PR 388, `analysis/priors/trade_walkforward_2026-12-01.md`) tested a grid of 144 trade rules: total FAIL. No rule of
  the grid has the evidence for a side or a band.
- Not done from the acceptance: no band, tie rule or named ranges are on record. A new rule starts in the idea queue (row A1).
