---
id: T-20261130-ew-fixed-point-low-premium
title: The fixed-point equity weight counts an engine failure at a low premium as no equity; the premium search is empty
area: engine
status: done
merged: PR 395 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.023
branch: claude/ew-fixed-point-low-premium
created: 2026-11-30
acceptance: At a trial premium where the cost of capital is too low for a value, the fixed point gives the weight 1 and the value is above any price (as for an engine failure), not 0; fa dcf implied on 2019-01-11 (cut2016 table, S&P 500) finds a list premium; the list premium of 2026-11-20 does not change (3.07%); the model-change gate passes.
---
Found by the Head of Economics (the weekly premium series is empty from 2019 to 2022 with A-039). Diagnosis of this
head, `fa dcf implied --price-date 2019-01-11 --table trading/hypotheses/data/process_priors_cut2016.toml`, store
d2a5a7e: the median value / price at the low end of the search range (premium -4%) is 0.000 with the fixed point and
3.784 with the old rule (at +20%: 0.279 and 0.190). Cause: `equity_weight_fixed_point` treats "the engine has no value"
(the cost of capital at or below 0 or the terminal growth, at a low premium and a low yield) as "no positive equity",
steps to the floor and refuses; the search counts that refusal as the value 0.

Closed 2026-12-01: merged in PR 361 (a277b2f) after the model-change gate of Quality and Risk.
