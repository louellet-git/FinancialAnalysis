---
id: T-20261223-e7-s3-driver-values
title: "E7.S3 part B - the driver values of Table 2 of the frozen page, in one module, and as rows of fa macro state"
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S3
branch: econ/e7-s3-drivers
created: 2026-12-23
acceptance: "One module computes six of the seven drivers of Table 2 of analysis/macro/2026-12-06-e7-macro-model-design.md with the transforms and lags of that table; the dollar driver has a row that says that it waits for record R1; fa macro state --drivers prints the rows with the data month and the source of each; the tests below pass, each with a fixed answer; the real command runs on the store for two dates; no file and no page of the heads of merlan1996 changes."
---
Decision of the Head of Staff of `louellet-git`, 2026-12-23 21:03 UTC, after no answer on `T-20261222-e7-split-s3-s4` in one working day:
our side builds part B. Conditions: (1) exactly the transforms and lags of Table 2, in one module that the driver test Q1 can call, so the
repo has one implementation; (2) the dollar driver waits for a change of record R1 that is theirs (the H.10 page as the source); (3) the
decision is written on the split ticket, and they can object there; (4) no branch of theirs has these values (checked 2026-12-23 21:05 UTC:
the four folder branches of 2026-12-06 have no driver code, and main has none).

**The drivers (Table 2 of the frozen page; the value that the test uses at the end of month t).**

| Row of the output | Series | Transform | Lag | Unit |
|---|---|---|---|---|
| `driver_growth` | PAYEMS | 3-month log change: ln(P(m) / P(m-3)) | 1 month: m = t-1 | decimal |
| `driver_inflation` | CPIAUCNS | 12-month change | 1 month | decimal |
| `driver_policy_rate` | TB3MS | 3-month change | 1 month | percentage points |
| `driver_real_yield` | DFII10 | 3-month change | 0: m = t | percentage points |
| `driver_dollar` | (waits for record R1) | no value | | |
| `driver_credit_spread` | HQM 10Y less UST 10Y | 3-month change | 1 month (assumed, as the page says) | percentage points |
| `driver_energy` | Crude oil, World Bank, average | 3-month log change | 1 month | decimal |

**Reading choices where the page and R1 fix no value (each is open to an objection of the heads of `merlan1996`; none changes a fixed value).**
1. The month of a date D: t is the last month that ended on or before D. A date on the last calendar day of a month counts as the end of that month.
2. Inflation is the simple change P(m) / P(m-12) - 1. The table says "log change" for payrolls and oil, and only "change" for the CPI.
3. The monthly value of DFII10 is its last daily value of the month (as R1, item 10, does for the dollar index), not a mean of the month.
4. TB3MS is the monthly value that the H.15 release publishes.
5. The credit spread is the monthly series of `fa macro hqm-spread` (R1, section 4, item 3), with no download in this command.
6. Oil is the series of `fa commodity show oil`.
7. PAYEMS, CPIAUCNS and TB3MS: the file `macro/official/<ID>.csv` of the cache when it exists, else `macro/fred/<ID>.csv`. The row names the file.
8. DFII10: from the Treasury real curve files of the cache (the series of `fa rates derived`); for a day that those files do not have, `macro/fred/DFII10.csv`. The row names the source.
9. Payrolls are the latest values, not real-time values (a limit of the page). The row says so.

**The tests, fixed before the build (each has a fixed answer).**
1. Each transform on a small series with values that a person can compute by hand: the 3-month log change, the 12-month change, the 3-month change in points.
2. The lag: for the four drivers with a lag of 1 month, a change of the value of month t changes no output of month t; a change of the value of month t-1 changes it. For DFII10 (lag 0), a change of the last daily value of month t changes it.
3. Point in time: a row dated after the end of month t (a later month, or a later day) changes no output of month t. A cut of all later rows gives the same output.
4. The month of a date: D on the last day of a month, D one day before it, D on the first day of the next month.
5. A series with no value for a needed month gives an empty value, the row names the series and the month, and the command ends with exit code 65 (0 with `--allow-late`).
6. The dollar row is empty and its source text says that it waits for record R1.
7. One implementation: the rows of `fa macro state --drivers` are the output of the public function of the module (a test calls both).
8. Without `--drivers` the output of `fa macro state` is equal, byte for byte, to the output before this change (the Saturday step of the store does not change).

**Not in this ticket.** The dollar driver. A real-time payroll series. The driver test Q1 itself (theirs).

**Result of the build (2026-12-23).** Module `rust/src/macro_test/drivers.rs`: `drivers(cache, month)`, `month_of(day)`, and `Inputs::load(cache)`
with `Inputs::at(month)` for a long window (load one time, then one call for each month). `fa macro state --drivers` prints the 7 rows.

Real run on the store (commit 1b6bd30c5), `fa macro state --date 2026-12-23 --drivers --no-premium`: month t is 2026-11.

| Row | Value | Data to | Checked by hand against the store file |
|---|---|---|---|
| `driver_growth` | 0.002583 | 2026-10 | ln(159293 / 158882) |
| `driver_inflation` | no value | | the CPI cell of 2025-10 is empty in the file |
| `driver_policy_rate` | 0.3200 points | 2026-10 | 4.05 - 3.73 |
| `driver_real_yield` | 0.3400 points | 2026-11-30 | 2.78 - 2.44 (last daily values of November and August) |
| `driver_dollar` | no value | | waits for record R1 |
| `driver_credit_spread` | 0.0385 points | 2026-10 | 0.8890 - 0.8505 |
| `driver_energy` | 0.307227 | 2026-10 | ln(108.50 / 79.80) |

The command ends with exit code 65 and names the series and the month (`series CPIAUCNS: no value for the month 2025-10`); with
`--allow-late` it ends with 0.

**Three facts for the driver test Q1 (for the heads of `merlan1996`; no fill and no change was made).**
1. **The CPI has no value for 2025-10** in the store file (`macro/fred/CPIAUCNS.csv`, an empty cell). So the inflation driver has no value
   for t = 2025-11 (its month is absent) and for t = 2026-11 (the month 12 months before is absent). In the window 2007-05 to 2026-10,
   one month has no inflation driver. A fill rule, or a drop of that month, is a choice of the design owner.
2. **The credit spread has a value in 18 of the 234 months of the window**, because the store has the daily Treasury nominal files of 2025
   and 2026 only. `fa macro hqm-spread` downloads the absent years; the store needs them before Q1 can run (Head of Technology).
3. **From D = 2026-12-31 the run is late for more rows**: the store files of PAYEMS, the CPI, the HQM curve and oil end at 2026-10.

**More reading choices of the build (also open to an objection).** 10. A month of DFII10 whose daily values stop before the month end has
no value (the rule of the HQM spread: one weekday of slack). 11. A value of zero or below in PAYEMS, the CPI or oil is a missing value.
12. The output has 6 decimal places for decimals and 4 for percentage points; the module gives the full precision.

**2026-12-23, after the merge.** Fact 2 is solved: the Head of Technology added the daily Treasury curves to the store (nominal from 1990,
real from 2003; store commit 0fe2dd27e). Check on store db6f09ef6, one run of `fa macro state --drivers --no-premium --allow-late` for the
first day after each month of the window 2007-05 to 2026-10 (234 months): growth, policy rate, real yield, credit spread and energy have a
value in 234 months; inflation in 233 (t = 2025-11, the empty CPI cell of 2025-10); the dollar in none (it waits for record R1).
Quality and Risk (gate of pull request 670): the reading choices are accepted as choices that are open to the objection of the design
owners, not as their decisions. If they object, the module stays, but Q1 does not use it until they agree.

merged: 670
