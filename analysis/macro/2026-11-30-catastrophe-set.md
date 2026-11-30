# Stock Market Catastrophes: What the Insurer Must Survive

*The named US stock market falls from 1987 to 2026: how far, how fast, how high volatility went, and how long the recovery took. Data for the capital standard of the option insurer.*

The option insurer writes protection against falls of the stock market. Its capital must survive the worst falls. This page and the file `analysis/macro/calendar/catastrophes.csv` give the falls that history shows, with no smoothing of the worst days. The answer: since 1993 the worst day was -10.9% (-11.9% at the low of the day), the worst month -33.1% and the worst fall from a peak -56.5%; in 1987 the Dow Jones Industrial Average fell 22.6% in one day, about twice the worst day of the S&P 500 fund since 1993.

## The worst observed values

**Table 1: The worst falls by holding period** (S&P 500 fund SPY, price only, close to close; 1993-01-29 to 2026-11-20). See that each period has a different worst episode.

| Period | Worst fall | Episode |
|---|---|---|
| 1 day (close) | -10.9% | 2020-03-16 |
| 1 day (low of the day against the prior close) | -11.9% | 2020-03-16 |
| 5 days | -19.8% | 2008 |
| 10 days | -26.8% | 2008 |
| 21 days (about 1 month) | -33.1% | 2020 |
| 45 days (the longest policy) | -37.2% | 2008 |
| Peak to low (close) | -56.5% (355 trading days) | 2007-10-09 to 2009-03-09 |
| Peak to low (low of the day) | -57.1% | 2007-10-09 to 2009-03-06 |
| VIX close, highest | 82.7 (from 14.4 on the peak day) | 2020 |
| Before the daily data: one day | -22.6% (Dow) | 1987-10-19 |
| Monthly averages from 1871: 1 month / 2 months | -26.5% / -34.2% | 1929-11 |

The monthly averages of the long series smooth the worst days: they are a lower bound of the true fall, not an equal.

**Table 2: The episodes** (from the file; percent; days are trading days). See the speed: the 2020 fall took 23 days, the 2000 fall 637 days.

| Episode | Peak to low | Days | Worst day | Worst 21 days | VIX before / highest / 21 days after the low | Days to the old peak |
|---|---|---|---|---|---|---|
| 1987-10 | Dow -22.6% in one day | - | -22.6% (Dow) | - | no VIX | under two years (Federal Reserve History) |
| 1997-10 | -11.2% | 14 | -7.2% | -7.7% | 20.3 / 31.1 / 28.9 | 42 |
| 1998 | -19.0% | 31 | -7.1% | -14.1% | 16.2 / 44.3 / 41.0 | 90 |
| 2000-2002 | -49.1% | 637 | -5.7% | -19.5% | 23.3 / 45.1 / 31.4 | 1,805 |
| 2007-2009 | -56.5% | 355 | -9.8% | -30.5% | 16.1 / 80.9 / 40.4 | 1,366 |
| 2010 (flash crash in May) | -16.1% | 49 | -3.8% (low of 2010-05-06: -10.1%) | -11.6% | 16.6 / 45.8 / 22.6 | 136 |
| 2011 | -19.4% | 108 | -6.5% | -16.5% | 14.8 / 48.0 / 34.8 | 204 |
| 2015 | -12.3% | 66 | -4.2% | -9.4% | 12.1 / 40.7 / 23.5 | 287 |
| 2018-02 | -10.1% | 9 | -4.2% | -6.2% | 11.1 / 37.3 / 15.8 | 146 |
| 2018-Q4 | -20.2% | 65 | -3.2% | -11.6% | 11.8 / 36.1 / 17.4 | 150 |
| 2020 | -34.1% | 23 | -10.9% | -33.1% | 14.4 / 82.7 / 42.0 | 126 |
| 2022 | -25.4% | 195 | -4.3% | -13.2% | 16.6 / 36.5 / 23.5 | 513 |
| 2025 | -19.0% | 34 | -5.9% | -12.4% | 15.3 / 52.3 / 22.5 | 89 |
| 2026-11 (open) | -11.5% to 2026-11-20 | 33 | -4.4% | -9.7% | 15.0 / 28.4 / - | not yet |

The VIX stays high after the low: 21 days after the low it was still 1.3 to 2.9 times its level on the peak day in every episode with data. This ratio and the episode counts below describe this set of hand-chosen episodes; they are not frequencies. A 1-month policy written after a crash is priced in that high volatility.

**Table 3: How often a fall of each size came** (SPY 1993-01-29 to 2026-11-20, 8,512 days, about 34 years). See the small number of separate episodes.

| Fall | Days | Separate episodes (gap of more than 21 trading days) |
|---|---|---|
| 1 day, 5% or more | 22 | 10 |
| 1 day, 7% or more | 9 | 5 |
| 1 day, 10% or more | 1 | 1 |
| 21 days, 10% or more | 162 | 18 |
| 21 days, 20% or more | 22 | 2 |
| 21 days, 30% or more | 3 | 2 |

In the monthly series from 1871, 30 months fell 10% or more (from one month average to the next), 3 fell 20% or more (1929-11, 1932-04, 2008-10), and none fell 30% or more.

**The 1-in-200-year level.** About 10 separate episodes in 34 years cannot give a 1-in-200-year fall: the sample is one US path of 34 years, it has no daily data of a 1929-type fall, and the price-only basis makes the falls a little larger. Any 1-in-200 level for the capital standard is a judgment above the observed worst values of Table 1, not an estimate from this data.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) Price only: the store has no SPY dividends | The falls are a little larger than total-return falls | Economics | stated |
| (b) The SPY bars come from Yahoo; the low of the day has the same source limits | One bad bar changes a worst value | Economics | stated |
| (c) No daily index before 1993 and no VIX before 1990 in the store | 1987 has only the published one-day Dow fall; 1929 only monthly averages | Economics | with a longer daily series |
| (d) Each episode has a search window for its peak and low (`analysis/macro/data/catastrophes-2026-11-30/eps.txt`) | Another window can move a peak or a low | Economics | stated |
| (e) The 2026 fall is open | Its low and VIX values can change | Economics | each update |
| (f) A row is known only 21 trading days after its low (`known_from`), and its recovery only on the recovery date (`recovery_known_from`) | Never an input of a strategy before those dates | Quant Research | the rule of the file |
| (g) The 2026 fall is open, and the VIX file of the store ends 2026-11-19 | Its VIX maximum is a lower bound | Economics | each update |

Sources: SPY daily bars and the Cboe VIX history of the data store (only derived values here, no series); Robert J. Shiller, U.S. stock market data (shillerdata.com; file retrieved 2026-11-21, store fa-data 0bdfc65, macro/shiller/shiller_monthly.csv; the page states no license; the monthly values come from `shiller.awk` in the data folder); Federal Reserve History, "Stock Market Crash of 1987" (read 2026-11-30). The calculation: `analysis/macro/data/catastrophes-2026-11-30/cat2.awk`; the counts of Table 3: `freq.awk` in the same folder.
