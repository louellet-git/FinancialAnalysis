# Result: the test of the debt at market value

2026-12-23, Head of Fundamental Research. Ticket `T-20261121-rates-balance-sheet`. Design and readings: `debt_market_value_design_2026-12-23.md`. Store 385e6c48e.
There are two runs. The **first run** used its own selection of tags. The gate of Quality and Risk found that the rule in the model was not the rule that the run measured.
**This run** measures the rule of the model, which the section "Correction after the gate" of the design fixed before the code (commit 59182cc4).

**Result.** The model can move the fair value that a company reports with the yield curve (D2 passes with the fixed rule). It cannot make a fair value for a company that reports none
(D1 fails, so D1 stays out). **But `debt_market` is off by default:** D3 cannot be judged for D2, because no year now has 50 rows, and
the design says that a part goes on only if it passes its rows in all tests (ruling of Quality and Risk, 2026-12-23). No value of the model changes. The option is `--rules debt_market=1`.
With the option, 36 of 420 values of the list change on 2026-12-15 (P50).

| Test | First run | This run | Pass rule | Result of this run |
|---|---|---|---|---|
| D1, rows (companies) | 1,251 (171) | 705 (108) | - | - |
| D1, error: estimate / book value | 0.0832 / 0.0813 | 0.0770 / 0.0764 | 20% lower | **FAIL** |
| D2, rows (companies) | 1,073 (149) | 588 (94) | - | - |
| D2, error: estimate / no change / book value | 0.0380 / 0.0543 / 0.0786 | 0.0369 / 0.0551 / 0.0752 | 20% lower than the better one | **PASS** (33.1% lower) |
| D2, same scope (all rows of this run) | 545 (87): 0.0385 / 0.0553, gain 30.4% | 588 (94): 0.0369 / 0.0551, gain 33.1% | as D2 | PASS |
| D2, same scope without 2022 | 506 (87): 0.0385 / 0.0474, gain 18.7% | 545 (93): 0.0370 / 0.0467, gain 20.8% | as D2 | above 20%, by little |
| D3, years with 50 rows or more | D1: 8 of 15. D2: 11 of 14 | D1: 1 of 3. D2: **no such year** | two thirds of the years | D1 **FAIL**, D2 **not judged** |
| D4, mean error: D1 / D2 | -0.019 / -0.001 | -0.005 / -0.003 | -0.03 to +0.03 | **PASS**, both |

The error is the mean absolute difference of the ratio "fair value / book value", so 0.037 is 3.7% of the debt. The design table says "mean absolute error", and the correction says
that the pass rule of D2 does not change, but it names a "median error". The mean decides. The median absolute error gives the same answer:

| D2, median absolute error | Estimate | No change | Book value | Gain |
|---|---|---|---|---|
| All rows | 0.0247 | 0.0379 | 0.0605 | 34.9% |
| Without 2022 | 0.0247 | 0.0356 | 0.0588 | 30.6% |

## D3 for D2
The design counts the years with 50 rows or more. The fixed rule keeps only pairs of one scope, so D2 has at most 48 rows in a year and D3 has no year to count.
With years of 30 rows or more, the estimate is better than both simple rules in 10 of 14 years (71%). The limit of 30 is **not** in the design; it was used after the first run for the split by scope.
So this number is information and decides nothing. To turn the option on, a new design with a D3 for the pairs of one scope and a fresh test are necessary, not these rows again.

## How strong is the pass of D2?
- **It is moderate.** The rows of one year move together, so the evidence is the years, and not 588 rows. The mean yearly gain over "no change" has a t value of 2.04 (14 years with 30 rows or more; 2.05 for all 16 years).
- **2022 gives much of the gain.** In 2022 the "no change" rule had an error of 0.162 and the estimate had 0.036. Without 2022 the gain is 20.8%, which is 0.8 points above the pass rule.
  This is the use that we want: the correction is for a year in which the curve moves.
- The list is of today's names (survivor bias). The store keeps the last filing date of a fact (trap #4), so the point-in-time cut is safe but not exact.

## Why D1 fails
The error depends on the coupon, that is, interest expense / book debt. For a coupon below 3% the estimate is too low; above 6% it is too high. The probable cause is that this number is not the coupon of the bonds:
it has interest on other items, floating debt and swaps in it. In D2 the same fault is in the two dates and goes out in the difference. This cause is not tested.

| Coupon | Rows | Estimate | Book value | Mean error of the estimate |
|---|---|---|---|---|
| below 3% | 104 | 0.111 | 0.074 | -0.092 |
| 3% to 4.5% | 307 | 0.064 | 0.077 | -0.036 |
| 4.5% to 6% | 222 | 0.054 | 0.075 | +0.027 |
| 6% to 20% | 72 | 0.153 | 0.084 | +0.152 |

## The tables that the design asks for (this run)
Error by year (mean absolute error of the ratio). The tables of the first run are in this file at commit a6d6a117.

| Year | D1 rows | D1 estimate | D1 book | D2 rows | D2 estimate | D2 no change | D2 book |
|---|---|---|---|---|---|---|---|
| 2010 | 9 | 0.0971 | 0.0759 | - | - | - | - |
| 2011 | 38 | 0.0980 | 0.0910 | 7 | 0.0428 | 0.0465 | 0.1303 |
| 2012 | 45 | 0.0930 | 0.1050 | 31 | 0.0355 | 0.0437 | 0.1067 |
| 2013 | 45 | 0.0741 | 0.0557 | 38 | 0.0434 | 0.0628 | 0.0550 |
| 2014 | 44 | 0.0742 | 0.0730 | 38 | 0.0388 | 0.0312 | 0.0695 |
| 2015 | 50 | 0.0736 | 0.0562 | 41 | 0.0429 | 0.0462 | 0.0567 |
| 2016 | 49 | 0.0664 | 0.0610 | 43 | 0.0388 | 0.0462 | 0.0583 |
| 2017 | 50 | 0.0933 | 0.0578 | 43 | 0.0228 | 0.0275 | 0.0544 |
| 2018 | 46 | 0.0649 | 0.0247 | 44 | 0.0351 | 0.0560 | 0.0250 |
| 2019 | 46 | 0.0648 | 0.0770 | 41 | 0.0344 | 0.0671 | 0.0721 |
| 2020 | 51 | 0.0779 | 0.1299 | 43 | 0.0416 | 0.0610 | 0.1252 |
| 2021 | 47 | 0.0810 | 0.0932 | 48 | 0.0451 | 0.0591 | 0.0977 |
| 2022 | 47 | 0.0650 | 0.1071 | 43 | 0.0359 | 0.1619 | 0.1071 |
| 2023 | 42 | 0.0616 | 0.0799 | 41 | 0.0364 | 0.0354 | 0.0822 |
| 2024 | 41 | 0.0802 | 0.0839 | 39 | 0.0323 | 0.0264 | 0.0861 |
| 2025 | 46 | 0.0817 | 0.0576 | 41 | 0.0323 | 0.0425 | 0.0551 |
| 2026 | 9 | 0.0963 | 0.0476 | 7 | 0.0332 | 0.0342 | 0.0532 |

The counts of the cases for the list on 2026-12-15 are in the section "The book value in F".

## The book value in F
The first run selected the tag of the fair value and the tag of the book value separately. A mixed pair can compare the total debt with the noncurrent debt. D2 does not see this fault, because it is in both years.
In the first run, against the same-scope pairs of the same year, the ratio with the book tag `LongTermDebtNoncurrent` was 0.04 to 0.05 higher, and with `LongTermDebtAndCapitalLeaseObligations` 0.07 higher.
The model uses the three pairs of `[[pair]]` in `standard_variables.toml` only. A note can also have a different scope from the balance sheet. The fixed rule:

| Case | When | Book value in `F` |
|---|---|---|
| 1 | the book value of the note (NB) is not more than 1% above B (long-term debt + short-term borrowings of the same filing), or there is no B | NB |
| 2 | NB is more than 1% above B, the issue discount D is above 0, and NB - D is within 1% of B or of the long-term debt | NB - D |
| 3 | each other filing | none: `R = 1` |

One reading was necessary and was made before the run: a filing with no tag of the total long-term debt gets it from its noncurrent line plus its current part (the formula of the variable `long_term_debt_total`).

| Fiscal years of the test | Count |
|---|---|
| with a pair | 970 |
| case 1 / case 2 / case 3 | 936 / 21 / 13 |

On 2026-12-15 (the last fiscal year of each company in the facts filed by then; 503 tickers):

| | Case 1 | Case 2 | Case 3 |
|---|---|---|---|
| Companies with a fair value and a book value of a pair | 61 | 2 (PLD, UNP) | 0 |
| of these, at market value (ladder, coupon and range are good) | 46 | 2 | 0 |
| of these, with a value in the screen | 43 | 1 | 0 |

379 companies have no fair value, and 59 have a fair value and no book value of its scope. Of the 44 companies at market value with a value in the screen, 36 values change. The other 8 do not: seven utilities (their model does not use this rule) and NDSN (its last 10-K was filed after 2026-12-15, so `screen --as-of` gives `R = 1`).

The companies that the two earlier versions of the rule changed (billions of US$; `F` and the case from the last fiscal year on the date):

| Company | Date | Year end | NB | B | Gap NB/B - 1 | D | Case | Book value in F | F |
|---|---|---|---|---|---|---|---|---|---|
| UNP | 2026-12-15 | 2025-12-31 | 33.492 | 31.814 | +5.27% | 1.678 | 2 | 31.814 | 0.8330 |
| TMO | 2026-12-15 | 2025-12-31 | 39.459 | 39.172 | +0.73% | 0.094 | 1 | 39.459 | 0.9277 |
| MSCI | 2026-12-15 | 2025-12-31 | 6.250 | 6.202 | +0.77% | 0.053 | 1 | 6.250 | 0.9693 |
| DAL | 2026-12-15 | 2025-12-31 | 13.308 | 13.308 | 0.00% | - | 1 | 13.308 | 1.0069 |
| DAL | 2019-01-11 | 2017-12-31 | 8.539 | 8.440 | +1.17% | 0.099 | 2 | 8.440 | 1.0308 |
| TEL | 2026-12-15 | - | - | - | - | - | no pair of one scope: `R = 1` | - | - |
| TEL | 2019-01-11 | 2018-09-28 | 4.021 | 4.000 | +0.52% | 0.021 | 1 | 4.021 | 1.0318 |
| EXE | 2026-12-15 | 2025-12-31 | 5.025 | 5.009 | +0.32% | 0.008 | 1 | 5.025 | 1.0076 |
| FDS | 2026-12-15 | 2026-08-31 | 1.375 | 1.370 | +0.36% | 0.005 | 1 | 1.375 | 0.9595 |

## Rows that are out: first run
149 of 1,885 fiscal years had a ratio outside 0.6 to 1.4. Of the 216 companies with a ratio inside, 67 had no row in D2 (no year before, no ladder or no interest).

## Rows that are out: this run
Of 970 fiscal years with a pair, 13 are case 3 and 85 have a ratio outside 0.6 to 1.4. This leaves 872 rows of 136 companies. 42 of these companies have no row in D2.

## What goes into the model
R = F + M(d) - M(e) for a company with F and M; else R = 1. Two points that the design did not say at first. This head decided them after the first test and before a value was calculated (a statement only: the commit does not prove it):
1. A company with a fair value but no ladder keeps the book value, because no test covers it.
2. The correction in dollars is (R - 1) x the book value of the debt in F, and that book value is not more than the total debt of the model. So short-term debt and leases stay at book value.

**Limit: other currencies.** The ladder and the fair value are totals in US dollars, so debt in euros or yen moves with the US dollar curve in this rule (for example TMO, which has much euro debt).

## The runs
- First run: 2026-12-23, after the commit 68217faf. Program: a one-time script outside the repo (SHA-256 44cb8c0b22fa1b10e7e19e2e4501f77c2335e4cf965a39b07f38bf4837c8cbb2); `fa dcf debt-check` at commit a6d6a117 makes its numbers in Rust.
- This run: one time on the list, `fa dcf debt-check --tickers-file rust/mapcheck/universe/sp500.txt --cache <store> --as-of 2026-12-15`. Program SHA-256 98abbce45aa96829479a98838c4411213a3d557f67ae1e701ca2d0ffc264f3a5.
  No rule changed after the run. Before it, the command ran on four tickers (UNP, TMO, MDLZ, IBM) as a smoke test. After it, runs on one or two tickers gave the rows of MDLZ, TEL and DAL at past dates.
- Data: store 385e6c48e; curve `rates/gsw_feds200628.csv`. No price is an input of the test.

## Effect on the values
2026-12-23. The option on against off, the same program as the run (in that program the option was on by default). List `rust/mapcheck/universe/sp500.txt` (503 tickers). No backtest of a stock strategy was run.
The command is `fa dcf implied --price-date D`, which reads only facts filed up to D. The number that changes is the value at the means. For the last date, `fa dcf screen --as-of 2026-12-15 --seed 7` gives the P50.
(In the program of this run, `screen --as-of` did not remove later filings, so it is not used for a past date. PR 654 changed this: with the program of today, 37 and not 36 P50 values
change on 2026-12-15. The new name is NDSN: its 10-K came after that date, and the model now uses the filing before it.)

| Model date | Tickers with a value | Changed | Up / down | Change: first quartile, median, third quartile | Premium of the list: before, after | Median value / price: before, after |
|---|---|---|---|---|---|---|
| 2019-01-11 | 356 | 34 | 15 / 19 | -0.21%, -0.05%, +0.11% | 6.08%, 6.08% | 1.337, 1.335 |
| 2020-04-17 | 371 | 35 | 3 / 32 | -3.47%, -2.17%, -1.10% | 6.42%, 6.42% | 1.473, 1.473 |
| 2023-10-20 | 384 | 37 | 36 / 1 | +1.83%, +2.85%, +4.45% | 3.64%, 3.65% | 0.870, 0.873 |
| 2026-12-15 (value at the means) | 420 | 37 | 35 / 2 | +0.33%, +0.97%, +2.11% | 3.65%, 3.65% | 0.874, 0.874 |
| 2026-12-15 (P50) | 420 | 36 | 34 / 2 | +0.45%, +1.43%, +2.35% | - | 0.714, 0.714 |

- No company gains a value and no company loses a value on any date. No value changes its sign.
- With `--rules debt_market=0` the CSV files are byte for byte equal to the files of the program before the change (four dates of `implied`, one `screen`).
- `fa dcf pit` and `fa dcf returns` give the same output with the default rules and with `debt_market=0` (the CSV of `returns` byte for byte; the text of both except the lines of the command, the rules and the run time).
- The direction follows the yields: up in 2023 (higher yields than on the date of the 10-K), down in April 2020 (lower yields).

The ten largest changes of the P50 on 2026-12-15:

| Company | P50 before | P50 after | Change |
|---|---|---|---|
| Charter Communications (CHTR) | 422.01 | 539.28 | +27.8% |
| Thermo Fisher Scientific (TMO) | 120.43 | 132.15 | +9.7% |
| Union Pacific (UNP) | 154.73 | 165.46 | +6.9% |
| Equifax (EFX) | 128.80 | 136.96 | +6.3% |
| Archer-Daniels-Midland (ADM) | 64.66 | 68.20 | +5.5% |
| Blackstone (BX) | 42.55 | 44.60 | +4.8% |
| S&P Global (SPGI) | 246.95 | 254.63 | +3.1% |
| Starbucks (SBUX) | 46.61 | 47.90 | +2.8% |
| Martin Marietta (MLM) | 346.97 | 356.10 | +2.6% |
| Altria (MO) | 62.77 | 64.19 | +2.3% |

The largest changes of the value at the means on the past dates:
- 2019-01-11: ZBRA +3.7%, EFX +3.5%, IBM +2.8%, MGM -2.6%, BRO +2.4%.
- 2020-04-17: OKE -26.4%, MGM -12.1%, WY -11.3%, BX -8.3%, DOW -5.4%.
- 2023-10-20: INTC +58.5% (a small value: 2.46 to 3.90), BX +15.7%, CHTR +14.9%, EFX +13.6%, UNP +9.2%.

A large change is a company with much debt and a small equity value (CHTR: the debt changes by -13.7 billion US$ on 94.8 billion).

## The fault of the first two versions of the book value
- **Version 1** compared the fair value with the book value of the note. UNP: the note gives 33.49 billion US$ (the principal), and the balance sheet has 31.81 (after the issue discount of 1.68).
  The model takes 31.81 off, so the discount came off a second time.
- **Version 2** took the smaller of the note and "long-term debt + short-term borrowings". The gate of Quality and Risk found that this was not the rule that D2 measured, and that it can bring back a pair of two scopes (TMO).
- **The rule now** is the table of the section "The book value in F". Tests with fixed answers hold the cases of UNP, MDLZ 2019 and TMO.
- Against version 2, the value at the means changes on these dates: 2019-01-11 TEL; 2020-04-17 UNP and TMO; 2023-10-20 UNP, TMO and MSCI; 2026-12-15 TMO, MSCI, EXE and FDS. Each change of the value at the means is 0.5% or less. The largest change of a P50 is TMO on 2026-12-15 (+0.6%).
- The corrections came from the filings and not from a price.
