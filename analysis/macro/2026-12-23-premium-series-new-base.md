# The weekly market premium on the new base: one series, 2019 to 2026

*Research note of the Head of Economics (louellet-git), 2026-12-23. A measurement. It is not a forecast and not a trade view.*

The premium of the list is the extra yearly return over government bonds for which the median value / price of the
S&P 500 companies with a model value is 1.0. A low premium means a high price.

## The answer

1. **The series is complete and has one engine version.** It has 415 Fridays, from 2019-01-04 to 2026-12-11, with no
   gap and no empty value. One program, one store commit, one table and one rule set made all rows (rule G2 of
   `docs/QUALITY-STANDARDS.md`, section 6). The base is the last four quarters of each company (`base_roll=1`,
   assumption record A-047).
2. **The last value is low in the history of the series.** The row of 2026-12-11 is 2.33%. Of the 415 weeks, 395
   (95.2%) have a higher value. The 19 weeks with a lower value are all the weeks from 2026-07-31 to 2026-12-04. The
   median of the series is 3.73%, the high is 7.40% (2020-03-20) and the low is 1.81% (2026-11-13).
3. **The utility-model companies do not make the low reading.** Without the 27 companies that the utility
   excess-return model values (a labelled screen, rule G4), the row of 2026-12-11 is 2.12%. The difference is 0.20
   points, below the 0.25 points of the convention. **On one quoted date the difference is above the convention:**
   2019-01-04, 5.44% with these companies and 5.08% without them (0.35 points). Table 3 has each quoted date.
4. **111 of the 415 weeks have a flag.** In such a week, one or two companies (three in no week) have no fixed point
   of the equity weight at the solution (assumption record A-039) and count as a value of 0. The flagged weeks are 16
   weeks of 2020, 77 weeks from 2024-05 to 2025-10 and 18 weeks from 2026-08 to 2026-12. The effect on a median of
   about 400 companies is small, but it is not zero, so the flag stays on each such row (`solution.csv`).
5. **Do not compare the level of this series with the weekly points of the store.** The store points of December
   (3.0% to 3.5%) use the default parameter table and the old base. This series uses the table that was cut before
   2017, so that a past week does not use later data. For 2026-12-11 the table moves the premium by about -1.1 to -1.2
   points and the base by about +0.1 to +0.2 points (Table 4). Use this series for the place of a week in its own
   history.
6. **In 2026 the earnings facts gave about as much value as the higher rates took** (Table 5: +16.0 against -12.8, in
   percent of the market value of the list). This differs from the page of 2026-11-30, which used an older engine
   and the old base.

## Table 1: The run record (rules G1 and G2)

| Item | Value |
|---|---|
| Command | `fa dcf premium-series --tickers-file rust/mapcheck/universe/sp500.txt --start S --end E --cache STORE --table trading/hypotheses/data/process_priors_cut2016.toml --rules base_roll=1 --bridge --out FILE --values-out FILE --less-out FILE --solution-out FILE` |
| Engine (code commit) | 3c688fc56283 (main 7dcb5b5 and one ticket file); the same for all rows |
| Program file | SHA-256 fd84a387b3a6a90875d56e8ad377f15e17dbf3e3a107a77bb727ee91535648a6 (one build for all chunks) |
| Store commit | 2b3d5f1b24eb (not changed during the run) |
| Table | `trading/hypotheses/data/process_priors_cut2016.toml` (estimated on fiscal years before 2017) |
| Rules | `base_roll=1` (the last four quarters); `bank_model=0` (the default of this command: banks have no value) |
| List | `rust/mapcheck/universe/sp500.txt`, 503 lines, the companies of today |
| Chunks | Six chunks (the first in two parts after a restart of the container). Each of the six boundary rows is equal in the two chunks (`s1`, `n_value`, `zero10`) |
| Rate curve | The Federal Reserve Board GSW curve in all 415 rows (no change of the curve source) |
| Companies in the median | 349 to 413 of 503 by week; 412 on 2026-12-11 |
| Not in the median on 2026-12-11 (91) | No model for the class: REIT 27, bank 23, insurer 19, new company 2. No fixed point of the equity weight: 19. History too short: 1 |
| Files | `analysis/macro/premium-series-new-base/`: `series.csv` (18 columns), `less.csv`, `solution.csv`, the files and the log of each chunk, `README.md` (the record of the run), `stats.awk` |

The line "Not in the median" is from `fa dcf implied` for the same date, store commit, table and rules. That command
gives the same premium as the row of the series (2.33%).

Each column of the files is a value of the list: no file has a name, a price or a return of a named company. The
column `ret_w` is the median of the weekly price returns of the companies of the list. In 180 of the 414 weeks with a
return the count of returns is odd, so that median is the return of one company; the file does not name it.

A second build of the same code commit (SHA-256 49392e8985282a50..., made in a different folder) gives the same value
as the row of the series, to the last digit, on six dates (the five dates of Table 3 and 2025-01-24).

## Table 2: The series by year

See the fall of the yearly mean from 2020 to 2026, and the flagged weeks in 2020 and from 2024.

| Year | Weeks | Mean | Low | High | Companies in the median (mean) | Flagged weeks |
|---|---|---|---|---|---|---|
| 2019 | 52 | 4.77% | 4.45% | 5.44% | 353 | 0 |
| 2020 | 52 | 5.12% | 4.33% | 7.40% | 362 | 16 |
| 2021 | 53 | 3.90% | 3.58% | 4.38% | 364 | 0 |
| 2022 | 52 | 4.07% | 3.52% | 4.53% | 374 | 0 |
| 2023 | 52 | 3.50% | 2.71% | 4.08% | 379 | 0 |
| 2024 | 52 | 2.94% | 2.51% | 3.40% | 382 | 34 |
| 2025 | 52 | 2.92% | 2.43% | 3.95% | 383 | 43 |
| 2026 (to 12-11) | 50 | 2.49% | 1.81% | 3.02% | 405 | 18 |

The largest change of a row when one company is taken out (the company with the highest, or the lowest, value / price)
is 0.075 points (`less.csv`, 2020-02-21). So no single company makes a reading.

The count of companies changes when companies file. The largest step is in the week of 2026-02-27: 12 companies come
into the median (393 to 405) after their annual report: the data of 8 passes the mapping check, and the others get a
fixed point or a model class. The premium of that week is 3.02%, after 2.82% the week before. The 12 companies can explain a part of that change;
this page does not measure which part.

## Table 3: The quoted dates with and without the utility-model companies (rule G4)

For each date: the companies that the utility excess-return model values on that date (`fa dcf implied`: a row with a
value and no 10-year model growth), then the premium of the list without them. Same store commit, table and rules as
the series. Each value "With" is equal to its row of the series, to the last digit.

| Date | Why it is quoted | With | Without | Difference (points) | Utility-model companies | Flag of the week |
|---|---|---|---|---|---|---|
| 2019-01-04 | the first row | 5.44% | 5.08% | 0.35 | 28 | no |
| 2020-03-20 | the high | 7.40% | 7.40% | 0.00 | 26 | no |
| 2026-11-13 | the low | 1.81% | 1.62% | 0.18 | 27 | yes |
| 2026-11-20 | the date of the page of 2026-11-30 | 2.22% | 2.13% | 0.09 | 27 | yes |
| 2026-12-11 | the last row | 2.33% | 2.12% | 0.20 | 27 | yes |

On 2020-03-20 the two values are equal to the last digit: the premium is a median, and the companies that go out are
in equal numbers above and below it.

## Table 4: The last date on both bases and on both tables

Rule G3 is for a change of a model class. A-047 is not such a change, but this new version of the series records its
last date on both bases. Each cell is one run of the same code commit on the same store commit, for 2026-12-11.

| Table | Base | Premium | Companies in the median | Without the utility-model companies |
|---|---|---|---|---|
| cut before 2017 (this series) | new: the last four quarters | 2.33% | 412 | 2.12% (385 companies) |
| cut before 2017 | old: the last fiscal year | 2.16% | 411 | 1.97% (384 companies) |
| default (the weekly points of the store) | new: the last four quarters | 3.47% | 419 | not run |
| default | old: the last fiscal year | 3.33% | 417 | not run |

The last line is equal, to the last digit, to the stored weekly point of 2026-12-11 (engine 079b22470980). So the
code of this series gives the stored point again when it has the same table and base.

This table is a comparison of single points. A change between two versions never goes into a series (rule G2).

## Table 5: What moved the value of the list, by year (the weekly bridge)

Each number is the sum of the weekly parts, in percent of the market value of the list at the start of each week
(`series.csv`, the columns `s2_*`). See 2026: the earnings facts gave about as much as the higher rates took.

| Year | Change of value | Earnings facts | Time | Rates | Premium | Growth | No model |
|---|---|---|---|---|---|---|---|
| 2019 (51 weeks) | +26.5 | +11.3 | +4.5 | +8.5 | -0.5 | -1.9 | +4.6 |
| 2020 | +22.8 | +11.4 | +4.1 | +8.8 | -1.4 | -3.8 | +3.7 |
| 2021 | +26.4 | +24.7 | +4.0 | -4.0 | -3.8 | -0.6 | +6.1 |
| 2022 | -20.7 | +8.6 | +5.0 | -17.8 | -8.3 | -2.2 | -6.0 |
| 2023 | +24.9 | +3.4 | +5.2 | +3.7 | +4.4 | +1.8 | +6.3 |
| 2024 | +25.3 | +5.8 | +4.9 | -10.6 | +15.1 | +0.8 | +9.3 |
| 2025 | +17.5 | +1.9 | +4.7 | +11.5 | -5.1 | -0.1 | +4.6 |
| 2026 to 12-11 (50 weeks) | +3.2 | +16.0 | +5.2 | -12.8 | -5.1 | -1.2 | +1.1 |
| 2026 to 11-20 | +0.7 | +14.9 | +4.9 | -14.0 | -4.4 | -1.4 | +0.8 |

The residual column of the file is 0.0 in each year and is not shown. "No model" is the price change of the companies
with no model value. The sums are simple sums of weekly parts, not compound returns.

Two cautions. First, the split between "rates" and "premium" depends on the model. Second, the bridge weights each
company by its market value, and the premium of Tables 2 to 4 is a median of companies. They can move in different
directions: in 2026 the median premium fell (2.84% on 2026-01-02 to 2.33% on 2026-12-11), and the "premium" part of
the bridge is negative (-5.1). This is consistent with large companies whose reported earnings grew faster than their
price, while the price of the median company grew faster than its earnings. This page does not test that reading.

## Limits

| Limit | What it does to the answer |
|---|---|
| The list is the S&P 500 of today (survivorship) | An early week has only companies that are in the index today. The premium of an early week can be too high or too low |
| The table is estimated on fiscal years, and the base of the run is the last four quarters | Fundamental Research accepted this (ticket `T-20261222-premium-series-new-base`, 2026-12-23). No table is estimated on rolled years. A new estimate needs a new version of the full series |
| The table moves the level by more than one point (Table 4) | The level is not a fact about the market alone. The place of a week in the series depends less on the table, but this page does not measure that |
| No single test runs the whole command with `base_roll=1` at a past date | The point-in-time property comes from two tests of the parts (`the_chain_uses_only_the_filings_up_to_the_date`, `filed_up_to_drops_the_later_filing_and_the_fact_with_no_date`) |
| The premium is a residual of the model | A growth or cash-flow error of the model goes into it |
| Banks, insurers and REITs have no value in this series | 69 companies of the list are not in the median on the last date |
| The count of companies in the median changes (349 to 413) | A step of the count, as on 2026-02-27, can move the premium with no change of prices |
| The closes of the store stop at 2026-12-16 | The last row is 2026-12-11. A later row needs a permitted source of closes |
| The value of each company is not published | The `values` files hold closes and values of each ticker. They are not in this repo |

## How to get the numbers again

- The series: the command of Table 1 for each chunk, with the store at commit 2b3d5f1b24eb. The record is `README.md` in the data folder.
- The answer, Table 2 and Table 5: in the data folder, `awk -f stats.awk series.csv solution.csv less.csv`.
- Table 3: `fa dcf implied --tickers-file rust/mapcheck/universe/sp500.txt --price-date D --cache STORE --table <table> --rules base_roll=1 --out FILE`; then the series command for the one date D (no `--bridge`) with the list without the utility-model rows.
- Table 4: the series command for 2026-12-11 with `--rules base_roll=1` or `--rules base_roll=0`, with and without `--table`.

Sources: SEC company facts and the daily closes of the private data store at commit 2b3d5f1b24eb (the closes came from
the Nasdaq site; they end on 2026-12-16); the Federal Reserve Board GSW curve for the 10-year zero rate. No number of
this page comes from Alpaca data.
