---
id: T-20261223-e7-s3-state-market
title: E7.S3, part A - `fa macro state`, what the market prices of a date imply (curve, forwards, real yields, inflation gap, credit spread level, market premium), with the date and the source of each value
area: cli
status: done
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S3
branch: econ/e7-s3-state
created: 2026-12-23
acceptance: The real command `fa macro state --date D --cache STORE` runs on the store and prints one row for each measure with its value, unit, data date and source. The four tests below pass, both test suites pass, and the gate of Quality and Risk passes. The command reads files only, claims no direction and gives no forecast. It does not compute the 7 driver values of Table 2 of the E7 page (part B, after the answer of the heads of `merlan1996`).
---
Order of the Head of Staff, 2026-12-23 00:39 UTC: do not wait for the answer on `T-20261222-e7-split-s3-s4`;
start the parts of S3 that do not overlap with the work of the heads of `merlan1996`; do not change their files.

**Scope of part A (no overlap).** The measures that market prices of the date give, from data and functions that
are on main: Treasury par yields (3 months, 2, 10 and 30 years), the slopes (10 years less 2 years, 10 years less
3 months), the forward rates that the code already gives, the real yields (5 and 10 years), the inflation gap
(nominal less real: 5 years, 10 years, and 5 years in 5 years), the level of the HQM 10-year spread
(`macro_test::hqm_spread`), and the weekly market premium of the last Friday in the store on or before the date
(with its engine id, its count of names and the label "old base (fiscal year)").

**Not in part A (overlap; part B).** The 7 driver values of Table 2 of
`analysis/macro/2026-12-06-e7-macro-model-design.md` (growth, inflation, policy rate, real yield, dollar, credit
spread, energy: the transforms and the lags). The driver test Q1 of the heads of `merlan1996` computes the same
values, so one place must compute them, or an equality test must join the two. That choice is theirs.

**The tests, fixed before the build.**
1. Point in time. For a date D, a row dated after D in any input file changes no byte of the output.
2. Late input. Each input has a maximum age in days, fixed in the code and printed in the help. An input that is
   older than its maximum at D makes the exit code not zero and the message names the series. This is the
   condition of `T-20261222-e7-monthly-run` ("a series that is late makes the run red and names it").
3. Equality. For the same date, each value is equal to the value of the command that exists (`fa rates`,
   `fa rates inflation`, `fa macro hqm-spread`, the premium file of the store). The new code calls the functions
   that exist; it has no second copy of a formula.
4. The output has a fixed header, and a value that does not exist is empty, never 0.

Entry form (row A1): not a hypothesis run. This is a measurement for a date; no test of an edge, no trial count.

**Result, 2026-12-23.** `fa macro state --date D [--cache DIR] [--out FILE] [--allow-late]` is in `rust/src/macro_test/state.rs`.
- Real run for 2026-12-22 on the store (commit 2b3d5f1b2): 18 rows, exit code 0, the store not changed. For 2027-01-05 the exit code is 65
  and the message names the five late series.
- Maximum ages (days): Treasury nominal 7, Treasury real 7, GSW 14 (the Board file comes into the store one time a week and lags some
  days), HQM 75 from the month end, premium 14 from the anchor date.
- Tests: the four of this ticket and one for the base label. Mutants run by the head: a premium folder after the date is read (test 1
  fails); no age check (test 2 fails). The build agent ran six more mutants before its last change of the reader.
- Changes from the ticket text: the forward rates are the three one-year forwards that the Board file gives (in 1, 4 and 9 years); no
  nominal 5-years-in-5-years rate exists in the code, so it has no row. When two engine folders have the same Friday, the folder whose run
  started last is taken (the rule of the ticket, "the newest Friday overall", was not point in time). An HQM month is used from its
  publication day (record A-203). The base label of the premium comes from the command line of the run record (`meta.json`).
- Limit: point in time means selection by the data date. The store holds the version of today of each file.

**After the code review of Technology (2026-12-23, four points, all taken).**
- The run of a Friday: the latest run that started on or before the Friday plus 7 days (or on or before the date, if it is later); if
  none, the earliest run. The start day of the run is in the source text. So a later rerun does not change the output of a past date.
  This replaces the rule above ("the folder whose run started last").
- An empty value is named and gives exit code 65 without `--allow-late`.
- `--out` makes its folder and writes by a temporary file and a rename.
- The tests have literal expected values for each family. Nine tests now. Mutants of the agent: no run window (two tests fail); empty
  values not counted (one test fails).
- Seen by the head on the merged branch: `rust/` 2212 + 17 + 5 + 4 + 1 + 1 passed, mapcheck 202 passed, 0 failed. Real runs: 2026-12-04
  and 2026-12-08 give the run that started 2026-12-05; 2026-12-22 gives the run that started 2026-12-19.
- Limit: two dates can have runs of two engine versions (for example 2.995% from engine f89d5c62eebe and 3.544% from 079b22470980). A
  series of state files must not join them as one series (rule G2); each row names its engine.
- In the same pull request, two follow-ups of the gate of pull request 629: `fa rates nyfed --from` writes its source note before the
  data file; one line in the inventory of the FRED files.

**After the gate of Quality and Risk (2026-12-23, one change, taken).** The rule of the premium run is now stricter and replaces the two
rules above: a run is usable at the date D only if its Friday is on or before D and its start day (`started` of `meta.json`) is on or
before D. Of the usable runs: the newest Friday, then the latest start, then the lowest engine id. No window after D and no "earliest
run". A batch that is computed later gives no row for a date before its run. With no usable run, the three premium rows are empty and the
message names the premium (exit code 65 without `--allow-late`). Real runs on the store: 2026-12-04 has no usable run (the first stored
run started 2026-12-05); 2026-12-05 and 2026-12-08 give the run of Friday 12-04 that started 12-05; 2026-12-22 gives the run of Friday
12-18 that started 12-19. Mutant of the agent: with runs after D usable again, three tests fail.
