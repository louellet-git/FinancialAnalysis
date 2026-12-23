# Economic conditions on 2026-12-23

**Monthly brief. What changed since the brief of 2026-11-21.** It gives context. It is not a forecast, a model input or a trade signal.

Background: the [last brief](2026-11-21-conditions-and-the-oct-nov-drawdown.md) and its [cycle models](2026-11-21-cycle-models.md) give the values of one month ago. Rates and changes are in percent or percentage points (pp). A date in brackets is the date of the data.

## The answer

1. The Federal Reserve raised its target range by 0.25 pp, to 4.00 to 4.25%, on 12-09. The vote was 12 to 0.
2. Treasury yields rose. Short yields rose more than long yields, so the curve is flatter. The rise of the 10-year yield is in the real yield. The 10-year breakeven did not change.
3. Real GDP growth for Q3 is now 4.3% (second estimate), not 3.4%. Retail sales were almost unchanged in November.
4. Headline inflation is almost the same. The 12-month core CPI rate rose, mostly because of a low base one year before.
5. The November payrolls and unemployment rate were not read. This brief cannot say if the labor market changed.

**Correction, 2026-12-23, after the first version of this page.** The first version gave the implied market premium of 12-18 as 3.54%. That value used closes to 12-15. The Head of Technology then calculated the point of Friday 12-18 with the closes of that day: 3.23% (416 of 503 names; store `series/premium/d704b4994a13/2026-12-18`, store commit `70091cf9e`). Thus the premium fell by 0.21 pp from 11-20 to 12-18 (3.446 to 3.233). The first version said that it rose by 0.10 pp. The rows and the reading with the word "corrected" have the new values. No other number of the page changed.

## Conditions

| Indicator (unit) | Latest [data date] | At the last brief (2026-11-21) | 12 months ago | Source |
|---|---|---|---|---|
| FOMC target range, % | 4.00 to 4.25 [12-09] | 3.75 to 4.00 | 3.50 to 3.75 [2025-12-22] | Fed statement; NY Fed |
| EFFR / SOFR, % | 4.14 / 4.17 [12-21] | 3.88 / 3.91 [11-19] | 3.64 / 3.68 [2025-12-22] | NY Fed |
| Treasury 3M / 2Y, % | 4.45 / 4.86 [12-21] | 4.32 / 4.63 [11-20] | 3.64 / 3.44 [2025-12-22] | Treasury |
| Treasury 10Y / 30Y, % | 5.02 / 5.41 [12-21] | 4.92 / 5.31 [11-20] | 4.17 / 4.84 [2025-12-22] | Treasury |
| 10Y less 2Y / 10Y less 3M, pp | 0.16 / 0.57 [12-21] | 0.29 / 0.60 [11-20] | 0.73 / 0.53 [2025-12-22] | calculated |
| Real yield 5Y / 10Y (TIPS), % | 2.73 / 2.87 [12-21] | 2.53 / 2.77 [11-20] | 1.46 / 1.94 [2025-12-22] | Treasury |
| Inflation gap (breakeven) 5Y / 10Y, % | 2.13 / 2.15 [12-21] | 2.18 / 2.15 [11-20] | 2.25 / 2.23 [2025-12-22] | `fa rates inflation` |
| 5y5y forward inflation gap, % | 2.17 [12-21] | 2.12 [11-20] | 2.21 [2025-12-22] | `fa rates inflation` |
| CPI / core CPI, 12-month, % | 3.68 / 2.89 [Nov] | 3.74 / 2.56 [Sep] | 2.74 / 2.63 [Nov 2025] | BLS file in store |
| PCE / core PCE price, 12-month, % | 3.8 / 3.3 [Oct] | 3.65 / 3.12 [Sep] | 2.66 / 2.71 [Oct 2025] | BEA release (latest); store copy of the BEA series (through FRED) for the older values |
| Real GDP, annualized rate, % | 4.3 [Q3, second estimate] | 3.4 [Q3, first estimate] | 3.9 [Q3 2025] | BEA release (latest); store copy of the BEA series (through FRED) |
| Retail sales, nominal, 12-month, % | 6.2 [Nov] | 6.8 [Oct] | 2.9 [Nov 2025] | Census page (latest); store copy of the Census series (through FRED) |
| Payrolls, 3-month mean change, thousand | 137 [Oct] | 137 [Oct] | -45 [Oct 2025] | BLS series, store copy (through FRED), ends October |
| Unemployment rate, % | 4.1 [Oct] | 4.1 [Oct] | 4.5 [Nov 2025; no Oct 2025 value] | BLS series, store copy (through FRED), ends October |
| Initial claims, 4-week mean | 197,750 [week to 11-14] | the same | 224,750 [week to 2025-11-15] | Department of Labor series, store copy (through FRED) |
| HQM 10Y less UST 10Y, monthly, pp | 0.89 [Oct] | 0.89 [Oct] | 0.79 [Oct 2025] | Treasury HQM |
| Market policy path, window of 2027-03 / 2027-12, mean % | 4.55 / 4.67 [11-19] | the same data | 3.13 / 3.28 [2025-12-22] | Atlanta Fed file |
| Median of FOMC participants, end 2026 / end 2027, % | 4.1 / 4.6 [12-09] | 4.1 / 4.1 [09-16] | not read | Fed projections |
| NY Fed recession probability, 12 months ahead, % | 15.7 [for Nov 2027] | 12.4 [for Oct 2027] | not read | NY Fed chart |
| Sahm rule, pp (trigger 0.50) | 0.00 [Oct] | 0.00 [Oct] | not available | calculated from the unemployment rate |
| Implied market premium, old base (fiscal year), % | 3.23 [12-18] (corrected; the first version had 3.54, the value at the anchor 12-15) | 3.45 [11-20] | not in the series used | store `series/premium`, engine `d704b4994a13` for 12-18 (closes of that day, read at run time), engine `079b22470980` for 11-20 |

Some rows were not in the last brief. For them, the middle column gives the data for that time from the store or the publisher, not a printed value. The path and the premium are prices of the market seen through a model. The participant median is their projection. None of these is a forecast of this repo. The GDP, labor, PCE and retail values are latest values, not real-time.

## What changed since 2026-11-21

| Indicator | Then | Now | Change |
|---|---|---|---|
| Top of the target range, % | 4.00 | 4.25 | +0.25 pp |
| EFFR, % | 3.88 | 4.14 | +0.26 pp |
| 2Y yield, % | 4.63 | 4.86 | +0.23 pp |
| 10Y yield, % | 4.92 | 5.02 | +0.10 pp |
| 10Y less 2Y, pp | 0.29 | 0.16 | -0.13 pp |
| Real 10Y, % | 2.77 | 2.87 | +0.10 pp |
| 10Y breakeven, % | 2.15 | 2.15 | 0.00 pp |
| 5y5y forward inflation gap, % | 2.12 | 2.17 | +0.05 pp |
| CPI 12-month, % (Sep, then Nov) | 3.74 | 3.68 | -0.06 pp |
| Core CPI 12-month, % (Sep, then Nov) | 2.56 | 2.89 | +0.33 pp |
| NY Fed probability, % | 12.4 | 15.7 | +3.3 pp |
| Implied premium, % | 3.45 | 3.23 | -0.21 pp (corrected; the first version had +0.10 pp) |

The premium change uses the unrounded values (3.446 and 3.233). From 11-20 to 12-21 the 10Y yield was between 4.84% (12-15) and 5.08% (12-03).

## Readings

**Policy and curve.** The FOMC statement says that activity expands "at a strong pace" and that inflation "remains elevated". The 1-year yield (4.76%) is above the EFFR (4.14%).
- Consistent with: a market that prices a higher policy rate.
- Against, or other reading: a yield also has a term premium. The path file ends before the 12-09 decision. It cannot show what the market priced after it.

**Real yields.** The 10-year real yield rose by 0.10 pp, and by 0.93 pp in 12 months.
- Consistent with: a tighter rate setting, or stronger expected growth.
- Against: the breakeven also has liquidity and risk parts. The data do not separate the causes.

**Inflation.** The core CPI index (not seasonally adjusted) rose 0.20% from September to November 2026. In the same months of 2025 it fell 0.11%. Therefore the 12-month rate rose.
- Consistent with: a base effect, not a new fast rise of core prices.
- Against: core PCE (3.3%) is above core CPI (2.9%) and above the 2% goal. It is one month older.

**Activity and cycle.** The second GDP estimate is 0.9 pp above the first. Retail sales were $748.7 billion in November, "virtually unchanged" on October.
- Consistent with: no recession signal now. The Sahm value is 0.00 (October data).
- Against: retail sales are nominal. The NY Fed probability rose as its spread input fell from 0.98 to 0.75 pp. The labor values are old.

**Credit and premium.** The HQM spread has no new month. The premium fell by 0.21 pp from 11-20 to 12-18 (corrected). Between these dates it was 3.33% on 12-11 and 3.57% at the anchor of 12-15.
- Consistent with: a price of risk that moved in the month and was lower on 12-18. One week does not show a direction.
- Against: the HQM spread covers only high-grade bonds, as a monthly mean. There is no current high-yield measure. The two premium points use different curve sources (fitted zero, then par) and two versions of the program; the versions give the same value for 12-11 (check of the Head of Technology), but the points are not one series.

## Limits

| Limit | Effect | Owner | Date |
|---|---|---|---|
| BLS pages refused the request (HTTP 403). November payrolls and unemployment: not read | Labor values are one release late | Head of Technology, `louellet-git` | 2026-12-23 |
| The Department of Labor page refused the request (HTTP 403). New claims: not read | Claims are 5 weeks old | Head of Technology | 2026-12-23 |
| The path file ends 11-19 | The path is 34 days old | Head of Technology | 2026-12-23 |
| November HQM is not in the store | Credit is a mean of October. No high-yield or daily spread | Head of Technology | 2026-12-23 |
| NFCI is not in the store; the value was not in the Chicago Fed page | No financial conditions index | Economics | next brief |
| BEA releases of 12-23 (GDP third estimate, November PCE) come after this run | These values can change today | Economics | next brief |
| No ALFRED vintages | Revised series are not real-time | Economics | next brief |
| Stock closes in the store end 12-16 | The premium point of 12-18 uses closes that the program read from Alpaca at run time; they are not in the store (its row has `live_closes` = yes). So the point cannot be reproduced from the store alone. The first version of this page used the point of the anchor 12-15 | Head of Technology | 2026-12-23 |
| The premium is on the old base (fiscal year) | The new version of the series (the last four quarters) is in work; its level differs by some tenths of a point | Economics | when the run ends |

Values read outside the store on 2026-12-23, 00:43 to 00:46 UTC:
- [FOMC statement](https://www.federalreserve.gov/newsevents/pressreleases/monetary20261209a.htm) and [projections](https://www.federalreserve.gov/monetarypolicy/fomcprojtabl20261209.htm)
- NY Fed rates for [the latest day](https://markets.newyorkfed.org/api/rates/all/latest.json) and [2025-12-22](https://markets.newyorkfed.org/api/rates/all/search.json?startDate=2025-12-22&endDate=2025-12-22)
- [NY Fed probability chart](https://www.newyorkfed.org/medialibrary/media/research/capital_markets/Prob_Rec.pdf), updated 04-Dec-2026
- [BEA GDP](https://www.bea.gov/news/2026/gdp-second-estimate-and-corporate-profits-3rd-quarter-2026) and [BEA PCE](https://www.bea.gov/news/2026/personal-income-and-outlays-october-2026)
- [Census retail sales](https://www.census.gov/retail/sales.html)

Status: store `louellet-git/fa-data`, commit `2b3d5f1b2`; run date 2026-12-23.
