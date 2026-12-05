---
id: T-20261130-miner-model-nexgen
title: Build the miner value model for one company (NexGen, Rook I) with the tests T1, T2 and T4 of the design
area: engine
status: done
merged: PR 333 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.019
branch: claude/miner-nexgen
created: 2026-11-30
acceptance: A command gives the value of NexGen for each share as a range from uranium price paths, and the uranium price that the stock price needs; T1 (the after-tax value of the technical report on its own price, rate and tax, within 2%), T2 (point in time) and T4 (the blocks add to the total; no input reads a stock price) pass; Quality and Risk gate it.
---
Design: `analysis/priors/miner_value_model_design_2026-11-25.md` (Quality PASS, PR 231). Words of the person:
"Build, after the T1 work (Recommended)" (NexGen first; `chiefs/louellet-git/staff/RECORD.md`, 2026-11-25) and "Full
steam" (2026-11-30, relayed by the Head of Staff). Size: 115 to 150 USD (accepted). Stop point of the design: a T1
failure after one correction of the typed inputs. T3 (price sensitivity on a hold-out of 5 names) is later.

**Merged:** PR 313 (6e3ad5b), 2026-11-30, after the model-change gate (PASS-WITH-NOTES, conditions met). A note of the
gate for the next update of the page: the scaled early works (about C$267 million) are not in the flows, as in the
economic analysis of the study; if a part of them is spent after the valuation date, the value is a little high.
