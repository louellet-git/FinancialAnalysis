# Cheap Stocks Over 75 Years: Was 2017 to 2025 a Good or a Bad Time?

*The return spread of stocks that are cheap on cash flow, earnings or book value against expensive stocks, from 1951 (book value from 1926) to 2026, with the free Kenneth R. French data library. This tests the class of signal (cheap on cash flow against the price), not our model: our P50 / price is a different measure.*

The answer: over the long run the class of signal had a positive mean spread, but 2017 to 2025 was one of its weakest periods. In the French portfolios of large companies (value weight), the cheapest 30% on cash flow to price beat the most expensive 30% by 3.0% a year from 1951 to 2026 (t = 2.5; three signals were looked at). In 2017 to 2025 the spread was -6.8% a year: 11 of 796 overlapping 9-year windows since 1951 were lower. For earnings to price, only one window was lower. The value-weight cash-flow spread has been in one drawdown since 2008 (-60% at its low in 2025-10), with no recovery yet. So our test years fall in a weak period for this class, and a test of these years says little about the long run.

## The spread over time

These are the returns of the French portfolios (all NYSE, AMEX and NASDAQ stocks, NYSE breakpoints, a June rebalance), not of our own universe. Spread = the monthly return of the high 30% less the low 30%; a mean a year = 12 x the arithmetic monthly mean (the compounded return is lower after deep drawdowns); t = the mean over its standard error, with months taken as independent (no autocorrelation adjustment); a drawdown compounds the monthly spread (a long-short rebalanced each month).

**Table 1: High minus low 30%, value weight, percent a year, by decade.** See that the spread was positive in each decade to the 1980s and in the 2000s, negative in the 1990s and the 2010s for all three signals, and negative from 2020 for cash flow and earnings.

| Decade | Cash flow / price | Earnings / price | Book / market |
|---|---|---|---|
| 1950s (CF/P and E/P from 1951-07) | +6.3 | +9.3 | +4.2 |
| 1960s | +5.5 | +7.7 | +4.0 |
| 1970s | +9.1 | +8.1 | +9.4 |
| 1980s | +3.4 | +3.3 | +4.2 |
| 1990s | -2.9 | -0.9 | -2.7 |
| 2000s | +8.1 | +8.8 | +7.8 |
| 2010s | -3.3 | -0.9 | -3.0 |
| 2020 to 2026-09 | -3.7 | -4.1 | +1.3 |
| All (t-statistic) | +3.0 (2.5) | +4.1 (3.4) | +3.9 from 1926 (2.7) |

**Table 2: The window 2017 to 2025 against all 9-year windows (overlapping).** See that value weight, the closer match to a test of large companies, was near the bottom; equal weight (smaller companies count more) was weak but not extreme.

| Signal | Value weight, 2017-2025 | Windows lower | Equal weight, 2017-2025 | Windows lower |
|---|---|---|---|---|
| Cash flow / price | -6.8 | 11 of 796 | +1.6 | 101 of 796 |
| Earnings / price | -5.0 | 1 of 796 | +0.2 | 109 of 796 |
| Book / market | -3.6 | 37 of 1,096 | +2.4 | 134 of 1,096 |

**Regimes** (labelled after the fact: a recession is known only at its NBER announcement, a crash window runs from a peak to a low known only later). In the months of the NBER recessions from 1980 (`analysis/macro/calendar/regimes.csv`), the value-weight spread was negative for all three signals (-5.4 to -5.8% a year). In the expansions from 1980 it was positive but small (+1.4 to +2.4). From the peak to the low of the crashes of the catastrophe set (1997 to 2025) it was positive (+2.6 to +7.4). None of the recession or crash means is significant (each |t| is at most 1.6): they are signs, not findings. With equal weight the mean was positive in each regime group.

**Drawdowns.** For value weight, the deepest fall of the cumulative spread was -60% for cash flow to price (2008-06 to 2025-10), -50% for earnings to price (2006-07 to 2025-10) and -64% for book to market (2006-12 to 2020-09); none had recovered by 2026-09. The value-weight 10% against 10% fell further (-71% to -83%). For equal weight, the 30% against 30% falls were -33% to -40%; they recovered about 2 to 6 years after the low, which is about 5 to 11 years after the peak.

**Our own result.** The company test of record gives, for 2018 to 2025, a value rank -1.46% a year against equal weight and a rank correlation of +0.066 at 1 year and +0.112 at 3 years (message of the Head of Staff, 2026-11-30; not checked here). Our signal and our universe differ from the French portfolios, so this page does not say that the two results agree. It says only that the class of signal was in a weak period in those years. A test of 8 or 9 years inside such a period cannot show that a signal of this class works or fails. This is a description of past portfolios, not a forecast and not a trade view.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) The French portfolios hold all NYSE, AMEX and NASDAQ stocks with NYSE breakpoints (library detail pages), not the S&P 500 | Value weight is close to large companies, but not the same set | Economics | stated |
| (a2) Book to market before about 1951 uses Compustat firms plus firms hand-collected from the Moody's manuals (file header) | A survivorship risk in the early years of that column | Economics | stated |
| (b) The portfolio returns are gross: no trading costs, no taxes, a June rebalance each year | A real portfolio earns less, more so for the extreme 10% | Economics | stated |
| (c) Our signal (P50 / price of the automatic model) is not CF/P, E/P or BE/ME; our result is from a message | The comparison is of the class, not of the model | Economics | stated |
| (d) Three signals were looked at; the window 2017 to 2025 was chosen after the fact; about 7 decade-sized regimes; one long drawdown | The long-run t of 2.5 to 3.4 is modest, and the drawdown length rests on one episode | Economics | stated |
| (e) Regime groups: NBER recessions only from 1980 (the rows of `regimes.csv`); crash windows only from 1997; both are labelled after the fact (`known_from`) | Earlier recessions are not in a regime group; no group can be used live | Economics | with more regime rows |
| (f) The library revises recent months each year | The 2025 and 2026 numbers can move a little | Economics | each update |
| (g) Aggregates only: no monthly or yearly series of the portfolios is in the repo (the portfolios rest on licensed CRSP and Compustat data) | The reader runs `run.sh` on a copy of the files to check | Quality and Risk | stated |

Sources: Kenneth R. French data library, Dartmouth (retrieved 2026-11-30): Portfolios Formed on Cashflow/Price, Earnings/Price and Book-to-Market, monthly, value and equal weight (CRSP database 202609; https://mba.tuck.dartmouth.edu/pages/faculty/ken.french/data_library.html and its detail pages). The calculation: `analysis/macro/data/value-history-2026-11-30/run.sh` and `spread.awk`.
