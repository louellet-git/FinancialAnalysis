# The idea queue

The rules are in `README.md`, section "The entry of the idea queue (row A1)". One row for each idea. The order is the
expected value for each unit of cost: `prior_real × value_if_real × power_value / cost_usd`, the best value first. A row
stays after its verdict.

Total trials of all ideas (the variants of all families, also of the ideas that failed): 4 since 2026-12-22.

| Order | Idea (hypothesis id) | Head | Entry date | power_value | Value per USD | Status | Verdict |
|---|---|---|---|---|---|---|---|
| 1 | Long or flat on GLD and URA, two trend rules (`e7-signal-b-v1`, 4 trials) | Quant | 2026-12-22 | 0.18 (permitted: the design is older than row A1) | 0.10 | `verdict` | All four tests fail, low power. The rules are removed for both funds (`analysis/macro/2026-12-22-e7-signal-b-results.md`) |

Status: `entry` (the entry is written), `run` (the run is registered), `verdict` (the result is written), `refused` (the
entry or the run was refused; the reason is in the verdict column).
