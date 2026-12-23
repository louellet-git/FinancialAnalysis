# Result: the test of the debt at market value

2026-12-23, Head of Fundamental Research. Ticket `T-20261121-rates-balance-sheet`. Design and readings: `debt_market_value_design_2026-12-23.md` (commit 68217faf, before the run). Store 385e6c48e.

**Result.** The model can move the fair value that a company reports with the yield curve (D2, D3 and D4 pass). It cannot make a fair value for a company that reports none (D1 fails, so D1 stays out).
So the change applies only to a company with a reported fair value, a book value of the same scope and a maturity ladder: 39 of the 503 companies of the list today (84 without the scope rule; count on the last 10-K with a year end from 2025-09-30). The others keep the book value.

| Test | Rows (companies) | Error of the estimate | Error of the simple rule | Pass rule | Result |
|---|---|---|---|---|---|
| D1, no fair value known | 1,251 (171) | 0.0832 | book value 0.0813 | 20% lower | **FAIL** (2% higher) |
| D2, the fair value of the year before known | 1,073 (149) | 0.0380 | no change 0.0543; book value 0.0786 | 20% lower than the better one | **PASS** (30% lower) |
| D3, years with 50 rows or more | - | D1: better in 8 of 15 years. D2: better in 11 of 14 | - | two thirds of the years | D1 **FAIL**, D2 **PASS** |
| D4, mean error | - | D1: -0.019. D2: -0.001 | - | -0.03 to +0.03 | **PASS**, both |

The error is the mean absolute difference of the ratio "fair value / book value", so 0.038 is 3.8% of the debt.

## How strong is the pass of D2?
- **It is moderate.** The rows of one year move together, so the evidence is the 14 years with 50 rows or more, and not 1,073 rows. The mean gain of these years has a t value of 1.96 (1.85 with the two small years 2011 and 2026). The design has no rule for t.
- **2022 gives much of the gain.** In 2022 the curve moved much and the "no change" rule had an error of 0.168; the estimate had 0.040. Without 2022 the error is 0.0379 against 0.0461 (18% lower, which is below the pass rule of 20%).
  This is the use that we want: the correction is for a year in which the curve moves.
- 11 of the 14 years show a gain, so the pass does not rest on 2022 only. But the 20% margin does.
- The list is of today's names (survivor bias).

## Why D1 fails
The error depends on the coupon, that is, interest expense / book debt. For a coupon below 3% the estimate is 0.117 too low; above 6% it is 0.141 too high. The probable cause is that this number is not the coupon of the bonds:
it has interest on other items, floating debt and swaps in it. In D2 the same fault is in the two dates and goes out in the difference. This cause is not tested.

## The tables that the design asks for
Error by year (mean absolute error of the ratio):

| Year | D1 rows | D1 estimate | D1 book | D2 rows | D2 estimate | D2 no change | D2 book |
|---|---|---|---|---|---|---|---|
| 2010 | 32 | 0.0945 | 0.1 | - | - | - | - |
| 2011 | 80 | 0.1031 | 0.1052 | 30 | 0.0741 | 0.0561 | 0.119 |
| 2012 | 82 | 0.0889 | 0.1122 | 65 | 0.0379 | 0.0431 | 0.11 |
| 2013 | 77 | 0.0759 | 0.0604 | 71 | 0.0412 | 0.0596 | 0.0628 |
| 2014 | 80 | 0.0796 | 0.0829 | 70 | 0.0380 | 0.0341 | 0.0761 |
| 2015 | 82 | 0.0811 | 0.0547 | 73 | 0.0438 | 0.0468 | 0.0548 |
| 2016 | 84 | 0.0754 | 0.0658 | 74 | 0.0357 | 0.0383 | 0.0613 |
| 2017 | 80 | 0.0934 | 0.0638 | 72 | 0.0240 | 0.0293 | 0.0634 |
| 2018 | 77 | 0.0734 | 0.0307 | 73 | 0.0359 | 0.0559 | 0.0303 |
| 2019 | 75 | 0.0755 | 0.0837 | 70 | 0.0374 | 0.0696 | 0.0809 |
| 2020 | 84 | 0.0791 | 0.1303 | 71 | 0.0433 | 0.0596 | 0.1239 |
| 2021 | 77 | 0.0909 | 0.0975 | 82 | 0.0389 | 0.0514 | 0.099 |
| 2022 | 82 | 0.0743 | 0.1019 | 73 | 0.0397 | 0.1676 | 0.1037 |
| 2023 | 78 | 0.0680 | 0.0797 | 77 | 0.0396 | 0.041 | 0.0803 |
| 2024 | 79 | 0.0849 | 0.0805 | 76 | 0.0353 | 0.0311 | 0.0812 |
| 2025 | 83 | 0.0873 | 0.0585 | 79 | 0.0264 | 0.0342 | 0.0574 |
| 2026 | 19 | 0.1350 | 0.0828 | 17 | 0.0457 | 0.058 | 0.0895 |

Error of D1 by the coupon (interest / mean book debt):

| Coupon | Rows | Estimate | Book value | Mean error of the estimate |
|---|---|---|---|---|
| below 3% | 213 | 0.133 | 0.086 | -0.117 |
| 3% to 4.5% | 518 | 0.067 | 0.077 | -0.045 |
| 4.5% to 6% | 383 | 0.056 | 0.080 | +0.014 |
| 6% to 20% | 137 | 0.145 | 0.094 | +0.141 |

## The scope of the two tags (added after the early read of Quality and Risk)
The design selects the tag of the fair value and the tag of the book value separately. A mixed pair can compare the total debt with the noncurrent debt. D2 does not see this fault, because it is in both years.

| D2 on | Rows (companies) | Estimate | No change | Gain | Mean error |
|---|---|---|---|---|---|
| Pairs of the same scope | 545 (87) | 0.0385 | 0.0553 | 30.4% | -0.002 |
| Mixed pairs | 528 (92) | 0.0376 | 0.0534 | 29.5% | -0.001 |
| Same scope, without 2022 | 506 (87) | 0.0385 | 0.0474 | 18.7% | -0.001 |

The level shows the fault. Against the same-scope pairs of the same year, the ratio with the book tag `LongTermDebtNoncurrent` is 0.04 to 0.05 higher, and with `LongTermDebtAndCapitalLeaseObligations` 0.07 higher.
**New rule, stricter than the design:** F counts only for these pairs: `LongTermDebtFairValue` with `LongTermDebt`; `DebtInstrumentFairValue` with `DebtInstrumentCarryingAmount`;
`DebtLongtermAndShorttermCombinedAmountFairValue` with `DebtLongtermAndShorttermCombinedAmount`. Each other pair gives R = 1.
Also in this group the better years are 10 of 14 (years with 30 rows or more).

**The 45 companies that leave today (84 less 39)**, by pair. The reason is the same for each: the two tags do not have the same definition, so their ratio is not a price.
- `DebtInstrumentFairValue` with a book tag of another family: 29 (`LongTermDebt` 19, the combined debt 5, the tags with leases 3, noncurrent 2).
- `LongTermDebtFairValue` with a book tag of another family: 16 (`DebtInstrumentCarryingAmount` 8, the tags with leases 5, the combined debt 2, noncurrent 1).

## Rows that are out
149 of 1,885 fiscal years have a ratio outside 0.6 to 1.4. Of the 216 companies with a ratio inside, 67 have no row in D2 (no year before, no ladder or no interest).

## What goes into the model
R = F + M(d) - M(e) for a company with F and M; else R = 1. Two points that the design did not say. This head decided them after the test and before a value was calculated (a statement only: the commit does not prove it). Both make the change smaller, and neither can change D1 or D2:
1. A company with a fair value but no ladder (27 companies today) keeps the book value, because no test covers it.
2. The correction in dollars is (R - 1) x the book value of the debt in F, and that book value is not more than the total debt of the model. So short-term debt and leases stay at book value.

## The run
- One run of the test, 2026-12-23, after the commit 68217faf. Before it, one run gave the counts only. After it, two more runs gave the split without 2022, the counts of today and the split by scope.
- Program: a one-time script outside the repo (SHA-256 44cb8c0b22fa1b10e7e19e2e4501f77c2335e4cf965a39b07f38bf4837c8cbb2). The command `fa dcf debt-check` of this branch makes the numbers again in Rust.
- Data: store 385e6c48e; list `rust/mapcheck/universe/sp500.txt`; curve `rates/gsw_feds200628.csv`.

## Effect on the values
2026-12-23. The rule of the branch `claude/debt-market-value`, on against `--rules debt_market=0`. Store `/home/user/fa-data`, list `rust/mapcheck/universe/sp500.txt` (503 tickers). No backtest of a stock strategy was run.
The command is `fa dcf implied --price-date D`, which reads only facts filed up to D. The number that changes is the value at the means. For the last date, `fa dcf screen --as-of 2026-12-15 --seed 7` gives the P50.
(`screen --as-of` does not remove later filings, so it is not used for a past date.) The dollar change for one share is the same for the P50 and for the value at the means.

| Model date | Tickers with a value | Changed | Up / down | Change: first quartile, median, third quartile | Premium of the list: before, after | Median value / price: before, after |
|---|---|---|---|---|---|---|
| 2019-01-11 | 356 | 34 | 15 / 19 | -0.21%, -0.05%, +0.11% | 6.08%, 6.08% | 1.337, 1.334 |
| 2020-04-17 | 371 | 35 | 3 / 32 | -3.47%, -2.17%, -1.10% | 6.42%, 6.42% | 1.473, 1.473 |
| 2023-10-20 | 384 | 37 | 36 / 1 | +1.83%, +2.85%, +4.27% | 3.64%, 3.65% | 0.870, 0.873 |
| 2026-12-15 (value at the means) | 420 | 37 | 35 / 2 | +0.32%, +0.97%, +2.11% | 3.65%, 3.65% | 0.874, 0.874 |
| 2026-12-15 (P50) | 420 | 36 | 34 / 2 | +0.43%, +1.35%, +2.35% | - | 0.714, 0.714 |

- No company gains a value and no company loses a value on any date. No value changes its sign.
- With `--rules debt_market=0` the CSV files are byte for byte equal to the files of the program before the change (four dates of `implied`, one `screen`).
- The direction follows the yields: up in 2023 (higher yields than on the date of the 10-K), down in April 2020 (lower yields).
- One company more changes in `implied` than in `screen` (NDSN): its last 10-K was filed after 2026-12-15, so `screen` gives R = 1.
- The count of 39 above is from the script of the test. The model has 36 on 2026-12-15 (P50). The causes: 10 of the 39 have no changed value (seven utilities, PSA, INTC, NDSN),
  and 7 companies have a pair of the same scope in the model and not in the script (AZO, BX, EXE, FDS, MSCI, TMO, UNP), because the model takes the first pair that has both values.

The ten largest changes of the P50 on 2026-12-15:

| Company | P50 before | P50 after | Change |
|---|---|---|---|
| Charter Communications (CHTR) | 422.01 | 539.28 | +27.8% |
| Thermo Fisher Scientific (TMO) | 120.43 | 131.34 | +9.1% |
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
- 2023-10-20: INTC +58.5% (a small value: 2.46 to 3.90), BX +15.7%, CHTR +14.9%, EFX +13.6%, UNP +9.4%.

A large change is a company with much debt and a small equity value (CHTR: the debt changes by -13.7 billion dollars on 94.8 billion).

## A fault found in the read of the head, before the gate
The head compared the debt of the six largest changes with the SEC facts. UNP: the note gives 33.49 billion US$ (the principal), and the balance sheet has 31.81 (after the issue discount of 1.68). The model takes 31.81 off,
but the first version compared the fair value of 26.50 with 33.49, so it took the discount off a second time.
- First correction: not more than the long-term debt of the balance sheet. It made a new fault for MDLZ (2019): that note also holds 2.6 billion US$ of short-term debt, so `F` was too high (value -8.9%, now -4.3%).
- **The rule now:** the book value in `F` is the smaller of the note and "long-term debt + short-term borrowings" of the balance sheet of the same filing. Tests hold the two cases.
- Changed by this correction: UNP on the four dates; TMO on three; MSCI on two; DAL, TEL, EXE and FDS on one, by less than 0.2%. The tests D1 to D4 use the tag pairs as before and do not change.
- The two corrections came from the filings and not from a price. The tables above are of the last version.
