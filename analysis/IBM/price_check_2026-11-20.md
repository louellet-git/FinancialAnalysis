# IBM Price Check

*Our own value and the market value of IBM against its close of 2026-11-20, from the newest filing, rate and prices. The first page of the new command `fa dcf price`.*

You asked what IBM is worth. Our engine made one model of IBM from its newest filing and gave its value two times:
at our own equity risk premium (4.41%), and at the premium for which the median S&P 500 company is worth its price.

**The answer.** At US$224.44, IBM is near its market value (US$234.06) and 28% above our own value (US$174.98).
**What it means.** If investors value IBM as they value the median S&P 500 company, IBM is fairly priced (4% below
that value). It is expensive only against our own, higher premium, and at that premium the median S&P 500 company is
expensive too. So the price of IBM is consistent with the market, not a sign that IBM alone is overpriced.

**Table 1: The two values and the price (US$ a share).**
See: the price is between the two values, near the market value (position 0.84 of the way from our value).

| | Premium | Value |
|---|---:|---:|
| Our value (internal) | 4.41% (ours) | 174.98 |
| Market value (mark-to-market) | 3.06% (the S&P 500 without IBM, 429 companies) | 234.06 |
| Price, close of 2026-11-20 | | 224.44 |

**Table 2: IBM against the median of the list, and the range of our model.**
See: 1.00 is the median S&P 500 company at the market premium; above 1.00 is cheaper than the median.

| Measure | Number |
|---|---:|
| IBM: market value / price | 1.04 |
| The median of its sector (business equipment, 96 companies) | 0.59 |
| Our model at our premium: P10 / P50 / P90 | 7.58 / 135.11 / 453.15 |

**Limits**
- The date: 2026-11-20 is the last day with the closes of all S&P 500 companies in our data store (IBM closed at
  US$248.03 on 2026-11-27). The prices of the store end on 2026-11-20 until the store is private.
- IBM's own price enters both values through the weight of its equity in the cost of capital (an engine rule under
  study): at three times its price our value would be 14% lower (US$151.13), at one third 33% higher (US$232.94).
- This is the automatic model of the engine, not a reviewed valuation; its P10 to P90 is the range of its paths, not
  a value. The test of its range (T1) is not passed. Not a trade view.

Status: facts of the fiscal year to 2025-12-31 and the 10-Q of 2026-09-30 (the debt correction of 2026-11-30 is in);
curve GSW 2026-11-20 (10-year zero 4.96%); engine c6c4471; data store 48f0b33; `fa dcf price IBM --price-date
2026-11-20`. No review of the model validator or the auditor.
