# The idea queue

The rules are in `README.md`, section "The entry of the idea queue (row A1)". One row for each idea. The order is the
expected value for each unit of cost: `prior_real × value_if_real × power_value / cost_usd`, the best value first. A row
stays after its verdict.

Total trials of all ideas (the variants of all families, also of the ideas that failed): 8 since 2026-12-22.
Two of the 8 are information runs of the family `dcf-sleeve` on 2026-12-23 (the past list with and without the companies with outside owners, `analysis/priors/outside_owners_design_2026-12-23.md`, section 11). They test no idea and give no verdict.

| Order | Idea (hypothesis id) | Head | Entry date | power_value | Value per USD | Status | Verdict |
|---|---|---|---|---|---|---|---|
| 1 | One SPY put credit spread at a time, control 6f (`insurer-put-spread-v1`, 1 run; trial 21 of its family; a later test of the family uses 21 or more earlier trials) | Quant | 2026-12-22 | 0.22 (permitted as a measurement) | 0.53 | `verdict` | Measurement, no verdict on the edge: -8.4 USD a spread after costs in the model (`analysis/options/2026-12-22-insurer-measurement.md`) |
| 2 | Long or flat on GLD and URA, two trend rules (`e7-signal-b-v1`, 4 trials) | Quant | 2026-12-22 | 0.18 (permitted: the design is older than row A1) | 0.10 | `verdict` | All four tests fail, low power. The rules are removed for both funds (`analysis/macro/2026-12-22-e7-signal-b-results.md`) |
| - | One SPY put credit spread at a time, no distance exit, widths 5, 15 and 37 USD (`insurer-put-spread-hold-v1`, no run; would be trials 22 to 24 of its family) | Quant | 2026-12-22 | 0.09 (0.08 to 0.14 for the three widths) | 1.9 | `refused` | No run: the power is below 0.5 at a target that pays for the capital and the work. A forward record needs 358 years or more. Next idea: a test with less noise |
| - | One new SPY put credit spread a week, no distance exit, width 37 USD, after its share of the SPY move (`insurer-put-spread-hedged-v1`; would be trial 22 of its family) | Quant | 2026-12-22 | 0.80 for the significance part, about 0.50 for the whole rule at the target (WARNING band; the two blind steps: standard error 9.20 USD of the result and 6.88 USD of the credit cut) | 11.2 | `verdict` | FAIL: M = -23.9 USD a spread after the credit cut, standard error 11.49, target 44.7. The premium is not shown. The credit cut decides: without it the result is +67.6 (`analysis/options/2026-12-22-insurer-hedged-result.md`) |
| - | US companies with the lowest net share issues against the market by value, French portfolios (`low-net-issues-french-v1`, stopped at step 1; no trial) | Fundamental | 2026-12-22 | 0.43 (tracking error 4.75% a year, measured on 1963-07 to 2008-12; the entry assumed 4%) | - | `refused` | No run on the test years: the power is below 0.5 at the target of 2% a year (stop rule of the entry, 2026-12-23) |
| - | The turn of the month on small US companies (no file; no trial) | Fundamental | 2026-12-22 | 0.27 to 0.32 (one-sided 5%) | - | `refused` | No run: the power is below 0.5 at the target, so a fail says nothing (`chiefs/louellet-git/fundamental/idea-entries-draft-2026-12-22.md`, entry 1) |

Status: `entry` (the entry is written), `run` (the run is registered), `verdict` (the result is written), `refused` (the
entry or the run was refused; the reason is in the verdict column).
