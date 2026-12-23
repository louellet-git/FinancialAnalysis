# Design: the debt at market value in the step from company value to equity value

2026-12-23, Head of Fundamental Research. Ticket `T-20261121-rates-balance-sheet`, item 3. Written before a ratio of fair value to book value was read for this work. I read counts only:
207 companies of the S&P 500 list have 1,612 fiscal years with the reported fair value, the book value and the maturity ladder of the debt (about 100 a year, 2010 to 2025). The measurement of
2026-11-21 used the ratio of 21 companies as an input.

**Why.** The model subtracts the book value of the debt. When yields rise, an old debt with a low coupon is worth less than its book value, and the shares are worth more. The model does not see this.
On the week to 2026-11-20 the effect was more than 0.25 points of the equity value for 29 of 86 companies.

## The rule
The debt in the step to the equity value = book debt x R, where R is the ratio of the market value to the book value on the model date.

1. **The estimate M(d)** for a date d, from the facts filed by the model date:
   - The ladder of the last 10-K: principal in years 1, 2, 3, 4, 5 and after year 5, at 0.5, 1.5, 2.5, 3.5, 4.5 and 15 years. If the tail is missing, it is the book debt less the five amounts, not below 0.
     The time from the 10-K to d is not taken off the maturities (at most about one year).
   - The coupon c = interest expense of the last fiscal year / the mean of the book debt at its start and its end.
   - The yield for each maturity = the zero yield of the Federal Reserve curve (GSW) on d + the spread of the model (A-011, 1.5%).
   - Each part is a bond with the coupon c, paid each half year. M = the sum of the present values / the sum of the principal. M is kept in 0.6 to 1.4.
2. **R on the model date d:**
   - The last 10-K gives a fair value and a book value of the same date e, and their ratio F is in 0.6 to 1.4: R = F + M(d) - M(e).
   - No fair value, but a ladder with 3 or more of the 6 amounts, and a coupon of 0.5% to 15%: R = M(d).
   - Else: R = 1 (the book value, as today). The output says which of the three cases it is.
3. The interest and the discount rate do not change. The free cash flow of the model is before interest, and the cost of debt of the model is the yield of today, so a debt at market value fits them.

Not in this version: a split of fixed and floating debt (no company tags it), leases, pensions, the securities that a company holds, and the shape of the curve in the discount rate. Floating debt has a value near its book
value, so M is too far from 1 for a company with much floating debt. The test measures this.

## The test: against the fair value that the companies report, no stock price
Data: the S&P 500 list, each fiscal year end e with a reported fair value and a book value of the same date in a 10-K. A row counts if F is in 0.6 to 1.4 (outside: the two tags have a different scope; the page gives the count).
All facts are those of the filing for e or earlier filings. There is one run and no fitted number.

| Test | Estimate for the year end e | Compare with | Pass |
|---|---|---|---|
| D1, no fair value known | M(e) | 1 (book) | The mean absolute error is at least 20% lower than that of the book value, over all rows |
| D2, the fair value of the year before known | F(e-1) + M(e) - M(e-1) | the better of 1 (book) and F(e-1) (no change) | The mean absolute error is at least 20% lower than that of the better one |
| D3, not one year only | D1 and D2 | the same | The error is lower in at least two thirds of the years with 50 rows or more, for each of D1 and D2 |
| D4, no wrong lean | D1 and D2 | - | The mean error (with its sign) is between -0.03 and +0.03 over all rows |

- **D1 fails:** case 2 of the rule goes out (R = 1 with no reported fair value). **D2 fails:** R = F for case 1, with no change for the curve. D3 and D4 count for each of D1 and D2: a part goes on only if it passes its rows in all tests.
- **Both fail:** no change of the model. The result page says so.
- The page also gives, with no pass rule: the errors by year; the rows of 2022 and 2023; the error by the size of the coupon; and the count of each case for the S&P 500 list on 2026-12-15.

## If a part passes
- It is on by default, with a switch (`--rules debt_market=0`) that gives the old values byte for byte. A record A-048 or the next free number.
- The page gives the change of the value for the list on the four dates (2019-01-11, 2020-04-17, 2023-10-20, 2026-12-15): median, quartiles, the ten largest, and the premium of the list.
- The sleeve `dcf-sleeve-paper-v1` and `fa dcf premium-series` keep the old rule.
- Gate: `model-validator` and `code-reviewer`, run by Quality and Risk.

## Readings fixed before the run (2026-12-23)
Seen: the counts only. 1,885 fiscal years have a fair value and a book value; 149 have F outside 0.6 to 1.4; 1,736 count (216 companies). The first count (1,612) asked for a ladder also.
1. **Filing.** For each year end, the first 10-K that gives the book value. Fair value, book value, ladder and interest come from that one filing.
2. **Fair value**, the first tag with a value: `LongTermDebtFairValue`, `DebtInstrumentFairValue`, `DebtLongtermAndShorttermCombinedAmountFairValue`.
3. **Book value**, the first tag with a value: `LongTermDebt`, `DebtLongtermAndShorttermCombinedAmount`, `DebtInstrumentCarryingAmount`, `LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities`,
   `DebtAndCapitalLeaseObligations`, `LongTermDebtNoncurrent`, `LongTermDebtAndCapitalLeaseObligations`.
4. **Interest**: `InterestExpense`, `InterestExpenseNonoperating`, `InterestExpenseDebt`, `InterestAndDebtExpense`, `InterestPaidNet`, `InterestPaid` (a period of 350 to 380 days).
5. **Test D2** uses the ladder and the coupon of the 10-K of the year before for M(e) and for M(e-1): this is what the model knows on the date e. Its rows need F(e-1) in 0.6 to 1.4 and 3 or more ladder amounts.
6. **Test D1** uses the ladder and the coupon of the filing for e.
7. A row of D1 or D2 is out when M has no value. The page gives the counts. Banks and insurers stay in the test, although the model gives them no value.

## Correction after the gate of Quality and Risk (2026-12-23, written before the code and before the second run)
Quality and Risk found that the rule in the model was not the rule that D2 measured, and that `min(note, long-term debt + short-term borrowings)` can bring back a pair of two scopes (TMO). This section replaces the book value rule.

**The book value in F.** NB is the book value of the note (the registry pair). B is long-term debt + short-term borrowings of the balance sheet of the same filing. D is the issue discount and cost of the same filing
(`DebtInstrumentUnamortizedDiscountPremiumAndDebtIssuanceCostsNet`, else `DebtInstrumentUnamortizedDiscountPremiumNet`).
1. NB is not more than 1% above B, or the filing has no B: F uses NB. This is the pair of one scope, with no change.
2. NB is more than 1% above B, D is above 0, and NB - D is within 1% of B or of the long-term debt alone: the note gives the principal, and F uses NB - D (UNP: 33.49 - 1.68 = 31.81).
3. In each other case the note and the balance sheet have two scopes that the facts do not explain: R = 1, so the debt stays at its book value.

The 1% is a judgement: about one point of F moves the value of a company with normal debt by less than its P50 noise. It was not fitted on a value.

**One code path.** `fa dcf debt-check` uses the registry pairs, the note and the functions of the model. D1 and D2 run one time more with this rule. The pass rule of D2 does not change (median error at least 20% below the better simple rule).
The page gives the first run and this run next to each other, also for the split "same scope" and "same scope without 2022". **If D2 fails with this rule, `debt_market` is off by default.**
