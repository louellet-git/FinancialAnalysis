# Model: vintage backtest of revenue and FCF

Updated: 2026-12-22 (ticket `T-20261130-fiscal-year-label-5253`). Before: 2026-11-30, pull request 316 (ticket `T-20261121-backtest-10ka-vintage`).

## Purpose
Question: how wrong is a mechanical projection of revenue and free cash flow (FCF) when it uses only the
data that was public at a past date? The answer is a table of errors by horizon for one ticker. It is a
check of the data and of the band width. It is not a valuation.

## Inputs
| Input | Source | Note |
|---|---|---|
| Annual periods (10-K, 10-K/A) | `data/processed/<T>.json` (`fa import`) | revenue and operating cash flow must exist |
| `filed_date` of each row | the same file | can be the date of a LATER filing (trap 4 in `docs/HIDDEN-ASSUMPTIONS.md`) |

## Method (short)
0. The fiscal year of a row is `Period::fy()`: the `fiscal_year` of the store file, which `fa import` makes. It is the
   calendar year of the period end, but an end on 1 to 10 January is of the year before (a 52/53-week year), plus the
   naming of the filer (0 or -1, from the `fy` of its annual filings, `CompanyFacts::fiscal_year_offset`). A store file
   with no `fiscal_year` uses the first part only.
1. One vintage for each fiscal year end. Its date is the period end plus 90 days (`FILING_LAG_DAYS`).
2. The vintage sees the rows with `filed_date <= as_of`. This filter comes FIRST. Then, for each fiscal year,
   the row filed last among the visible rows is kept (a 10-K/A replaces the 10-K only from its own date).
   Function `annuals_filed_by` in `rust/src/dcf/backtest.rs`; `vintage_periods` calls it with the date.
3. The last 5 visible years give the revenue CAGR, its standard deviation, and the FCF margin mean and
   standard deviation (floor 0.01). At least 3 years are necessary, else the vintage is skipped.
4. Monte Carlo paths (numpy random numbers, `nprandom`) give P10, P50 and P90 for each horizon.
5. The actuals are the figures as currently reported (`clean_annuals`: no date filter). They can include
   restatements. The output says so.

## Outputs
Table of vintages (P10, P50, P90, actual, error against P50, in band), coverage of the P10 to P90 band
(nominal 80%), and the mean error by horizon (bias). Command: `fa backtest TICKER`. The report page
(`fa report`) shows the same results (figures 13 and 14).

## Assumptions
No record changes. The vintage lag (90 days), the window (5 years) and the floor (0.01) did not change.

## Change of 2026-11-30: the date filter comes before the choice of the row
Before: the row filed last was chosen first, and the date filter came after. A 10-K/A filed after the
vintage date hid the 10-K of the same year, and the vintage lost the year. Now the vintage uses the 10-K that
was public. Reason (no price used): at the vintage date the 10-K was public and the 10-K/A was not. The rule
"a vintage sees only what was public" gives the new result.

A second case has the same cause. When two rows have the same calendar year of the period end (a 52/53-week
year: JNJ periods ending 2017-01-01 and 2017-12-31), only one row can keep that year label. Before, the row
with the later period end won even when it was filed after the vintage date, and the year was lost. Now the
vintage uses the other row.

### Changed reference values (IBM fixture, `expected.json`; Python values before, Rust values after)
The IBM fixture is synthetic test data (old import data). It is not SEC data: FY2011 is $91.94B (the real value
is about $106.9B), each filed date is 15 February, and the SEC company facts have no IBM 10-K/A for FY2012 (the
real 10-K of FY2012: revenue $104.507B, filed 2013-02-26). The 10-K/A below is a row of the fixture only.

Only the vintage 2013-03-31 of the two IBM runs has other inputs. It gains FY2012 (10-K filed 2013-02-15; the
fixture 10-K/A is filed 2013-09-01). Window before: 2008 to 2011. Window after: 2008 to 2012.

| Value, vintage 2013-03-31 | Before (base FY2011) | After (base FY2012) |
|---|---|---|
| Base revenue | $91.94B | $102.18B |
| Revenue CAGR | 6.21% | 7.42% |
| FCF margin mean | 8.50% | 9.20% |
| Targets of the run `h3 n5000 s7` | 2012, 2013, 2014 | 2013, 2014, 2015 |
| Revenue error vs P50, h3 | +5.8%, +4.0%, -3.4% | -1.8%, -9.8%, -19.8% |
| FCF error vs P50, h3 | +46.8%, +56.4%, none | +36.6%, none, +9.5% |
| Targets of the run `h5 n3000 s123456789` | 2012 to 2016 | 2013 to 2017 |
| Revenue error vs P50, h5 | +5.6%, +3.7%, -3.8%, -13.6%, -12.8% | -2.0%, -10.1%, -20.1%, -20.4%, -25.5% |
| FCF error vs P50, h5 | +46.8%, +56.2%, none, +28.4%, +47.2% | +36.5%, none, +9.1%, +24.2%, +86.5% |

The base revenue of FY2012 is the 10-K value $102.18B, not the 10-K/A value $103.20B. The other 13 vintages
of each run are equal to the Python values (some floats differ by 1 unit in the last place; the tests allow 1e-9).

Totals that sum over the vintage:

| Value | Run | Before | After |
|---|---|---|---|
| Coverage of the band | h3 | 46 of 69 (67%) | 45 of 69 (65%) |
| Coverage of the band | h5 | 74 of 106 (70%) | 70 of 106 (66%) |
| Bias +1y revenue / FCF | h3 | +2.1% / +19.3% | +1.5% / +18.4% |
| Bias +2y revenue / FCF | h3 | +3.6% / +18.1% | +2.5% / +14.6% (n 12 to 11) |
| Bias +3y revenue / FCF | h3 | +3.3% / +25.0% (n 9) | +1.8% / +23.5% (n 10) |
| Bias +1y to +5y revenue | h5 | +1.9, +3.2, +2.8, +1.1, +0.1% | +1.3, +2.1, +1.3, +0.5, -1.4% |
| Bias +1y to +5y FCF | h5 | +19.2, +17.8, +24.8, -11.3, +13.3% | +18.3, +14.3, +23.2, -11.8, +17.7% |

### Changed reference values (JNJ report, `fa report`; run `h3 n10000 s7`)
The JNJ file has one 10-K for each fiscal year and no 10-K/A. The cause is the second case above (two rows with
the label 2023: period end 2023-01-01, filed 2025-02-13, and period end 2023-12-31, filed 2026-02-11). Only the
last vintage (2025-03-29) changes, and the skip text of the vintage 2019-03-30 (period 2017-01-01, filed 2019-02-20,
is now visible).

| Value | Before | After |
|---|---|---|
| Vintage 2025-03-29: base FY, window | 2022, 2017 to 2022 (no 2020) | 2023, 2018 to 2023 (no 2020) |
| Base revenue, growth, FCF margin | $78.74B, +0.59%, 23.96% | $79.99B, -0.39%, 23.60% |
| Targets | 2023, 2024, 2025 | 2024, 2025, 2026 (2026 has no actual) |
| Revenue error vs P50 | +7.6%, +11.6%, +17.7% | +11.5%, +18.8%, none |
| FCF error vs P50 | -3.7%, +4.1%, +2.8% | +5.6%, +5.3%, none |
| Skip text of 2019-03-30 | 0 usable periods | 1 usable period (still skipped) |
| Coverage of the band | 9 of 16 (56%) | 8 of 14 (57%) |
| Bias +1y revenue / FCF | +7.6% / -3.7% (n 2) | +9.5% / +0.9% (n 2) |
| Bias +2y revenue / FCF | +5.7% / +2.1% (n 3) | +8.1% / +2.5% (n 3) |
| Bias +3y revenue / FCF | +7.3% / -0.6% (n 3) | +2.1% / -2.3% (n 2) |
| Figures 13 and 14, data[2] | name v2022, x 2022 to 2025 | name v2023, x 2023 to 2026 |

The JNJ horizons are shifted by one year. The base $79.99B is FY2022 (period end 2023-01-01) with the label 2023, so
"+1y 2024" is really the second year after the base, and the +1y bias is mislabelled (the old reference had the
same fault). This stays until `T-20261130-fiscal-year-label-5253` is done; then the JNJ reference is pinned again.

Figures 13 (revenue) and 14 (FCF) have 15 changed numbers each: name, 4 x values, 4 y values, and 6 error bar values.

## Change of 2026-12-22: each annual row has its own fiscal year
Before: the label was the calendar year of the period end. Two year ends of one calendar year gave one label, and one row
was lost (Johnson & Johnson: 2016 and 2017, 2022 and 2023). Now the label is the fiscal year of the filer (step 0 of the
method). No price is used. Rows that were lost are in the window again, so more vintages have the 3 years that are
necessary, and the growth of a window is over the right number of years.

### Changed reference values (JNJ report, `fa report`; run `h3 n10000 s7`)
| Value | Before | After |
|---|---|---|
| Vintages with outcomes | 2022-04-02, 2024-03-30, 2025-03-29, 2026-03-28 | 2021-04-03, 2022-04-02, 2023-04-01, 2024-03-30, 2025-03-29, 2026-03-28 |
| Vintage 2025-03-29: label of the base row (period end 2023-01-01), targets | 2023; 2024, 2025, 2026 | 2022; 2023, 2024, 2025 (same base and same P10, P50, P90; the actuals are of the right year) |
| FY column of the fundamentals table (the period ends in January), span | 2017, 2021, 2022, 2023; FY2017 to FY2025 | 2016, 2020, 2021, 2022; FY2016 to FY2025 |
| Traces of figures 13 and 14 | 5 | 7 |
| Coverage of the band | 8 of 14 (57%) | 14 of 30 (47%) |
| Bias +1y revenue / FCF | +9.5% / +0.9% (n 2) | -1.8% / -1.7% (n 5) |
| Bias +2y revenue / FCF | +8.1% / +2.5% (n 3) | -2.7% / -4.4% (n 5) |
| Bias +3y revenue / FCF | +2.1% / -2.3% (n 2) | -2.3% / -7.2% (n 5) |

## Limits
- `filed_date` can come from a later filing (trap 4). A vintage can then see fewer rows than a real observer.
  It never sees more. JNJ has this to a high degree: its dates are 3 to 8 years after the period end, so most
  early vintages are skipped.
- A change of the fiscal calendar can give two year ends one label (L3Harris: 2019-06-28 and 2020-01-03 are both
  2019). The later row is used.
- The naming of the filer is one number for its whole history. It comes from the newest 9 years, from all filings
  of the facts (it is a name, not a value: it does not change which data a vintage sees). A filer whose `fy` tags do
  not agree with the name in its texts gets the tagged name.
- Actuals are the figures as currently reported. Survivorship: one ticker, the sample is small.
- Known data defect IBM FY2019 to FY2020 (recast), shown as a flag, not repaired.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/backtest.rs` (`annuals_filed_by`, `vintage_periods`, `clean_annuals`, `run_backtest`) |
| Command | `fa backtest IBM` |
| Tests | `dcf::tests::backtest_parity`, `dcf::tests::backtest_behavior`, `report::tests::jnj_*` |
| Fixtures | `rust/tests/fixtures/backtest/expected.json` (IBM runs: Rust values since this change), `rust/tests/fixtures/report/JNJ.*` |

## Review status
The change of 2026-12-22 (fiscal-year labels) is not reviewed yet.
Reviewed: gate of Quality and Risk, 2026-11-30, PASS-WITH-NOTES (a fresh model-validator; notes: the IBM fixture is
synthetic, the JNJ horizons are shifted, this header). Not checked: figures 13 and 14 value by value; the real SEC
history of an IBM FY2012 10-K/A.
