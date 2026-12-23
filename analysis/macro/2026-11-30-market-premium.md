# The Market Level: What a 3% Premium Means

*Why the whole US stock market looks expensive in November 2026, measured by the extra return over bonds that its price implies, with 140 years of history.*

**Correction of 2026-12-23:** the weekly S&P 500 numbers of this page come from more than one engine version. On one series with one version, the place of the reading stays (the lowest 5% of the weeks since 2019), but the level and the bridge of 2026 change. See the correction below the status line, before page 2.

You asked: "how is it that like the entire stock market is just overpriced?". The premium is the extra yearly return over government bonds that a buyer gets at today's price, if the cash flows come as our models expect. A low premium means a high price. The answer: the price implies an extra return of about 3%, lower than in about 95% of the weeks since 2019; in the past, such low readings came before lower 10-year returns on average, but with a wide spread and no date for a fall.

## The answer

1. **The price implies a low premium.** For the S&P 500 list, the price implies about 3% (2.5% to 3.1% in the last two weeks, by week and engine version), lower than in about 95% of the weeks since 2019. On the long dividend model, the reading is 1.5% to 1.6%, in the lowest quarter of the months since 1883. Our own models use 4.41%. This is one reason why half or more of the stocks look expensive in our valuations: the market accepts a smaller extra return than we assume.
2. **The market's reason is AI earnings.** The Federal Reserve says the premium is "near the lower end of the range of its historical distribution", partly from "market enthusiasm" for AI (Financial Stability Report, 2026-11-13). J.P. Morgan says that the expected earnings growth for 2026 doubled during the year, from 15% to 33% (2026-11-16). Critics compare the level with 1999 (CAPE 40.3 against 44.2 at the 1999 peak; CFA Institute, 2026-11-18). Our research agent read these three sources at their own pages on 2026-11-30; they are not in the repo.
3. **History: low readings came before lower 10-year returns, on average.** After the lowest fifth of the readings, the real return over bills in the next 10 years was 3.1% a year, against 6.2% after the other readings. The spread is wide, and the history gives no date for a fall.

**What this means for you.** "Overpriced" is a strong word. The data is consistent with two readings: returns over the next decade lower than usual, or earnings that grow faster than our models assume, as in the AI view. Both readings agree that today's price leaves less room for error than in 2017 to 2023. This is a measurement, not a forecast and not a trade view.

**Table 1: The two gauges now and in their history.** See that both are in the low part of their own range.

| Gauge | Now | Earlier readings | Rank of now |
|---|---|---|---|
| S&P 500 list, free cash flow (weekly, since 2019) | 2.50% (2026-11-13) to 3.14% (2026-11-20, a week with a change of the rate curve); 2.83% on the newest engine | 5.63% (2019-01), 7.77% (2020-03, the high), median 4.19% | lower than about 95% of weeks |
| Long dividend model (monthly, since 1883) | 1.48% (2026-09, last actual month); 1.64% (2026-11, estimate) | median of all months 3.16%; 1950s 8.25%, 1990s 1.45%, 2010s 3.85% | lowest quarter (21st to 24th percentile) |

The two gauges differ in level (dividends only against free cash flow, other rate bases), but they agree in direction: both fell from 2024 to now.

**Table 2: Earlier times with a low premium.** See that each time, a reason for the high price was given. These are selected times: Table 3 shows that some low readings came before good decades.

| Time | Reason given then | The next decade (after inflation) |
|---|---|---|
| 1929 | "a permanently high plateau" (Irving Fisher, Time, secondary) | about -3% a year (secondary) |
| 1968 to 1972 | "one-decision" growth stocks, the "Nifty Fifty" | the Dow from 1966 to 1982: about -3.6% a year (secondary) |
| 1996 to 2002 | a new economy; "the premium should be close to zero" (Hassett, 1999, Wharton interview) | about -1.4% a year, 1998 to 2008 (secondary) |
| 2026 | AI earnings growth | not known |

2021 is not on the list: prices were high then, but bond yields were near zero, so the premium was near normal. In 2026, the 10-year real yield rose from 1.77% (2025-11) to 2.79% (2026-11). In this comparison, 2026 is closer to 1999 than to 2021.

**Table 3: The next 10 years after low and other readings** (long dividend model; real return over bills, a year; start months 1883 to 2016). See the gap, and see the small number of separate periods.

| Reading at the start | Months | Mean of the next 10 years |
|---|---|---|
| Lowest fifth (1.36% or lower) | 321 | 3.1% |
| All other readings | 1,283 | 6.2% |
| Lowest tenth (0.77% or lower) | 161 | 2.8% |

The months overlap: the sample (1893 to 2016) has only 12 separate 10-year periods. After a low reading, the next decade was from about -4% a year (1999 starts) to +13% (1990 starts).

**Limits.** Page 2 lists them.

---
Status: `fa dcf market` (Robert J. Shiller, U.S. stock market data, https://shillerdata.com/, file read 2026-11-21; CPI; data store) and the weekly S&P 500 run of record (`fa dcf premium-series`); the market's reasons from the sources named in the text.

Note of 2026-12-22 (no number of this page changes): the weekly S&P 500 premium on this page is on the old base (the last fiscal year of each company). From 2026-12-22 our model commands start from the last four quarters (assumption record A-047), which gives a different level (for example 3.78% against 3.57% for the row of 2026-12-18). Do not compare a number of this page with a premium made after that date.

Correction of 2026-12-23 (rules G1 to G4 of the market gauge, `docs/QUALITY-STANDARDS.md`, section 6). The weekly numbers of this page come from more than one engine version: 2.50%, 2.83% and 3.14% are points of different versions, and the rank and the median 4.19% compare them with a series of an older version. One series with one engine version now exists: `2026-12-23-premium-series-new-base.md` (415 weeks, the new base, the table cut before 2017). Read the weekly numbers of this page with these four points:

1. **The place of the reading stays.** On the one series, the row of 2026-11-20 is 2.22% (2.13% without the 27 companies that the utility model values). Of the 412 weeks to that date, 398 (96.6%) have a higher value. So "lower than about 95% of the weeks since 2019" stays correct.
2. **The level changes.** The level of the one series is about one point below the level of this page, because its table uses only data before 2017 (Table 4 of the new page). "About 3%" is the level with the default table. Do not put a number of this page and a number of the new series in one comparison.
3. **The earlier readings change.** On the one series the median is 3.73%, the high is 7.40% (2020-03-20) and the first row is 5.44% (2019-01-04). The numbers 5.63%, 7.77% and 4.19% of Table 1 are from the older version.
4. **The bridge of 2026 changes.** On the one series, 2026 to 11-20 is: change of value +0.7, earnings facts +14.9, time +4.9, rates -14.0, premium -4.4, growth -1.4, no model +0.8 (Table 5 of the new page). So the sentence "the premium became smaller instead" is not correct on the new series: the earnings facts gave about as much value as the higher rates took. The median premium also fell in 2026 on the new series (2.84% on 2026-01-02 to 2.22% on 2026-11-20); the bridge weights companies by market value, so the two can differ. The implied real return "3.1% + 2.8%" uses the level of this page; on the one series the row of 2026-11-20 is 2.22%.

The long dividend model (Tables 1 to 3, since 1883) and the sources of the market's reasons do not change.

The PDF copy of this page (`2026-11-30-market-premium.pdf`) was removed on 2026-12-23, because it did not have this correction. This file is the page.

<div style="page-break-before: always"></div>

## The bridge of 2026 and the limits

**What moved the value of the S&P 500 list** (weekly bridge, percent of the market value of the list, summed). See that in 2026 higher rates took value away, and a lower premium gave it back.

| Period | Change of value | Earnings facts | Time | Rates | Premium | Growth | Other |
|---|---|---|---|---|---|---|---|
| 2025 | +17.6 | 0.0 | +5.0 | +10.9 | -4.0 | -0.4 | +6.0 |
| 2026 to 11-20 | +0.8 | +2.5 | +4.7 | -13.6 | +6.3 | +0.4 | +0.4 |

In 2026 the price did not fall as rates rose: the premium became smaller instead. The split between "rates" and "premium" depends on the model.

**The implied real return.** The list premium plus the 10-year real yield is about 3.1% + 2.8% = about 5.9% a year. The dividend model gives about 3.1% (dividends only). The long-run mean of the history is about 6% a year.

**Table 4: The limits of this page.** See the column "What it does to the answer".

| Limit | What it does to the answer | Who | When |
|---|---|---|---|
| (a) The list is today's S&P 500 names (survivorship) | The weekly premium can be too high or too low in the early years | Fundamental Research | open (E3.S6) |
| (b) Model choices: long growth 2%, a 10-year fade, dividends only for the long model | The level of each gauge depends on them; the rank in its own history depends less | Economics | stated |
| (c) Only 12 separate 10-year periods; the overlapping months are not independent | Table 3 is a description, not a proof | No owner (history) | not possible |
| (d) The years before 1926 come from a reconstruction; 2026-10 and 2026-11 are estimate rows | The oldest and newest points are less certain | Economics | next month |
| (e) The engine version moves the weekly premium by about 0.3 points (3.14% against 2.83%, the same date) | The level "about 3%" has a range | Fundamental Research | the weekly run (E3.S6) |
| (f) The returns after 1929, 1966 and 1999 come from press reports and books (secondary) | Table 2 is a description | Economics | stated |
