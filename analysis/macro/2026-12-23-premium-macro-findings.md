# Premium-macro test: findings of the run of record

*Head of Economics (louellet-git), 2026-12-23. A measurement of a statistical link. It is not a cause, not a forecast,
not a trade signal and not an input of a valuation model.*

## The question

Does the weekly change of the implied market premium have a link with a macro risk measure (the change of the VIX)
that the mechanical terms (the list return and the change of the 10-year rate) do not explain? The design is frozen
(`analysis/macro/2026-11-21-premium-macro-design.md`, 55f2e92, records R1 and R2). The answer is "yes" or "no share
shown".

## The answer

**No share shown.** This does not mean "zero share".

1. **The mechanical model explains most of the weekly change.** Out of sample (310 weeks, 2021-01-08 to 2026-12-11),
   the list return, its square and the change of the 10-year zero rate give an R2 of 0.736 against a zero change.
2. **The change of the VIX adds almost nothing.** The gain of the model with the VIX over the mechanical model is
   0.005 (the rule asks for 0.05 or more). The Clark-West test gives t = 1.03 and a one-sided p of 0.151 (the rule asks
   for below 0.05). Both conditions fail.
3. **The placebo agrees.** None of the 80 shifted runs gives a "yes".
4. **The answer does not depend on the seen weeks.** Without the weeks from 2026-10-06 to 2026-11-20 (the pre-declared
   sensitivity run), the gain is 0.010 and the p is 0.068: also "no share shown".

**A departure from the design (rule 7.4).** Rule 7.4 says that no primary result is read before all checks of rule 7
pass. Check 7.3 (the poison test and the truncation test of the premium on 3 dates) was not done on this series before
the run. So the answer depends on 7.3. A failed 7.3 cannot make the answer "yes", but a corrected series can change the
gain. Check 7.1 holds by construction: the 10-year rate and the premium of a week come from the same row of the series
file (`rust/src/macro_test/data.rs`, the reader of the row and `build_weeks`), and the command printed the R2 of M0
before the primary result. Check 7.2 passed (below).

Note of 2026-12-23, after the run. Fundamental Research ran check 7.3 on this series for 2020-03-20, 2022-06-17 and
2025-04-04: the poison run and the truncation run are byte-identical to the base run, each base row is equal to the
row of the series, and a control run with false data before the date changes the row (so the test can fail). Record:
`analysis/priors/data/premium_series_pit_2026-12-23/result.md` (branch `claude/f-premium-pit-1223`, d22f63fc; the Head of
Economics did not run it again). So check 7.3 passed, after the run. The departure from rule 7.4 stays a fact.

**What a person can decide with this.** The test gives no support for a macro layer B that uses the VIX to explain
the weekly change of the premium. The test says nothing about a credit spread or a financial-conditions index: the
design has neither (records R1 and R2).

## Table 1: The primary result (design rule 5)

| Item | All weeks | Without the seen weeks |
|---|---|---|
| Weeks of the series | 415 | 415 |
| Kept weeks | 414 | 407 |
| Dropped weeks | 1 (the first week has no change) | 8 (the first week and 7 excluded weeks) |
| Carried values: VIX, SPY | 0, 0 | 0, 0 |
| Weeks with no VIX value | 0 | 0 |
| Weeks of the first fit / out-of-sample weeks | 104 / 310 | 104 / 303 |
| M0 "mechanical": out-of-sample R2 against a zero change | 0.736 | 0.726 |
| M1 (M0 and the VIX change): out-of-sample R2 against a zero change | 0.737 | 0.729 |
| Gain of M1 over M0 (the rule: 0.05 or more) | 0.005 | 0.010 |
| Clark-West t; one-sided p (the rule: below 0.05), Newey-West lag 8 | 1.03; 0.151 | 1.49; 0.068 |
| Placebo runs with a "yes" (limit 4 of 80) | 0 | 0 |
| Gain of the placebo runs: lowest, median, highest | -0.012, -0.003, 0.023 | -0.013, -0.003, 0.019 |
| Answer | no share shown | no share shown |

The run without the seen weeks drops the 7 Fridays from 2026-10-09 to 2026-11-20. It keeps the week of 2026-11-27,
and the change of that week starts from the level of 2026-11-20, which is a seen level.

The sanity check of rule 7.2 passed: the correlation of the rates part of the bridge with the change of the 10-year
zero rate is -0.93 over 414 weeks (the limit is below -0.5). The curve source did not change in the series, so no
switch week was dropped.

## Table 2: Descriptions (design rule 6; no test, and they do not change the answer)

| Description | Value |
|---|---|
| In-sample R2: M0, M1 | 0.850, 0.851 |
| In-sample coefficients of M0 (Newey-West t) | list return -5.16 (-10.8); its square -0.01 (0.0); 10-year rate change -0.77 (-13.4) |
| In-sample coefficient of the VIX change in M1 | -0.0024 points of premium for one VIX point (t -1.27) |
| Share of the out-of-sample squared error from the 5 largest weeks: M0, M1 | 0.169, 0.171 |
| In-sample R2 in the stress windows (128 weeks) and in the other weeks (286): M0 | 0.893, 0.743 |
| The same for M1 | 0.893, 0.747 |
| SPY weekly return against the list return: correlation | 0.924 |
| M0 with the SPY return in place of the list return: out-of-sample R2 | 0.625 (list return: 0.736) |
| The premium part of the bridge (S2) in place of the premium: gain of M1; Clark-West t; p | 0.050 (0.0498); 2.29; 0.011 |
| Variance of the weekly value change: shares of the parts | premium 1.06; rates 0.53; facts 0.07; no model 0.06; growth 0.02; two times the covariance of rates and premium -0.97 |

Units: the premium change is in percentage points, the list return is a decimal, the rate change is in percentage
points, the VIX change is in index points.

The S2 line is a description. It is not the registered test, and its gain (0.0498) is also below the 0.05 of the
rule. It shows that the VIX change has a link with the value-weighted premium part of the bridge that it does not have
with the median premium. A new test of that link needs a new design.

## Table 3: The run record

| Item | Value |
|---|---|
| Command | `fa macro premium-test --series analysis/macro/premium-series-new-base/series.csv --cache <local cache> --out result.json --exclude-from 2026-10-06 --exclude-to 2026-11-20 --list sp500` |
| Time of the run | 2026-12-23, 11:40 UTC. One run. A first start stopped before any calculation (a relative cache path was not found) |
| Code | The test code of main 867d30c (`rust/src/macro_test/`; the program was built from 5097d9b, and the folder does not differ between the two) |
| Series | `analysis/macro/premium-series-new-base/series.csv`, SHA-256 ce73e90be927..., 415 Fridays, 2019-01-04 to 2026-12-11; engine 3c688fc56283, store commit 2b3d5f1b24eb, the table cut before 2017, the new base (`2026-12-23-premium-series-new-base.md`) |
| VIX | Cboe; local copy; run time only. One personal copy of the history file that Cboe offers, read at run time. No VIX value is in this repo or in the store |
| SPY closes | The private data store at commit 2b3d5f1b24eb (description only) |
| Results file | `analysis/macro/data/premium-macro-2026-12-23/result.json` (results only: no weekly series and no VIX value) |

## What the run did not do

| Part of the design | State | Effect |
|---|---|---|
| The S&P 100 run (rule 6.2) | Not done: no S&P 100 series exists on the new base | One list only |
| The description with the real yield and the breakeven rate (rule 6.5) | Not run. The design (rule 4) names a store copy of T10YIE (store commit a30e47c). T10YIE is a series of the Federal Reserve Bank of St. Louis, not of a government agency: `docs/DATA-SOURCES.md` lists it as a local copy only, and this session has no local copy. The series can be computed from the Treasury curves (`fa rates derived`); this run did not do that | A description is absent; the answer does not use it |
| Check 7.3 (the poison test and the truncation test of the premium) on this series | Not done before the run: a departure from rule 7.4. Done after the run by Fundamental Research on 2026-12-23: passed on 3 dates (see "The answer") | The answer no longer waits for this check |

## Limits

- The macro block is the VIX change only. "No share shown" says nothing about credit risk or financial conditions.
- The VIX mixes risk and risk aversion.
- The premium is a residual of the model. A growth or cash-flow error of the model goes into it.
- The list is the S&P 500 of today (survivorship).
- The premium is a median of companies. A measure that moves the large companies can be absent from it (see the S2 line).
- Seen data. The design names the window 2026-10-06 to 2026-11-20. After the design, the Head of Economics also saw
  the weekly points of 2026-11-27 to 2026-12-11 and, before this run, the statistics of the full series (the yearly
  means and the bridge sums). No regression result was seen before the run. The design and its thresholds did not
  change.
- Most predictors of the premium fail out of sample (design rule 8). A "yes" would also need a second sample.

## How to get the numbers again

Get one personal copy of the VIX history file with `fa sync --only vix` (it writes the local cache only). Put the SPY
price file of the store in the same cache. Then run the command of Table 3 with the full path of the cache. The
numbers of Tables 1 and 2 are in the text output and in `result.json`.
