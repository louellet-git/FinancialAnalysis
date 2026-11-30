# The Margin of an Option Seller

*How much the implied volatility of the S&P 500 (VIX) paid above the volatility that then came, month by month from 1993 to 2026, by regime, by VIX level and around each crash.*

An insurer that sells index options is paid the implied volatility and pays the volatility that comes. This page and the file `analysis/macro/calendar/variance_margin.csv` give that margin in history. The answer: in 82% of 403 months the VIX was above the volatility of the next month, by 4.2 points at the median; but the margin turned deeply negative in the crash months (-52.8 points in March 2020, -51.5 in October 2008), and it was negative around the worst day of 12 of 13 crashes. This is the shape of an insurance business: a small gain most of the time and a large loss in a few months.

## The answer

**Table 1: The margin in all months and by regime** (VIX at the start less the realised volatility of the next 21 trading days, in volatility points). See the column "Worst": the tail is 10 times the median.

| Group | Months | VIX above realised | Median | Mean | Worst 5% | Worst (month) |
|---|---|---|---|---|---|---|
| All, 1993 to 2026 | 403 | 82% | +4.2 | +3.7 | -6.6 | -52.8 (2020-03) |
| Calm, from 2016 | 90 | 84% | +4.4 | +3.6 | -7.6 | -13.5 (2018-02) |
| VIX stress windows (from 2016) | 33 | 79% | +5.1 | +3.3 | - | -52.8 (2020-03) |
| After a crash (63 days after the low) | 36 | 89% | +8.1 | +7.4 | - | -2.2 (2020-06) |

In all months, 13 of 403 had a margin of -10 points or worse; the 7 worst were -52.8, -51.5, -29.6, -27.5, -23.2, -18.2 and -16.0 points.

**Table 2: The margin by the level of the VIX at the start** (fifths of all months). See that a high VIX paid more in a normal month and lost far more in the worst month.

| VIX fifth | Months | VIX above realised | Median | Worst 5% | Worst |
|---|---|---|---|---|---|
| 1 (lowest) | 80 | 83% | +3.0 | -3.4 | -14.7 (2015-08) |
| 2 | 81 | 84% | +4.1 | -4.5 | -13.5 (2018-02) |
| 3 | 80 | 86% | +4.8 | -5.3 | -11.6 (2020-02) |
| 4 | 81 | 82% | +5.1 | -9.8 | -29.6 (2025-04) |
| 5 (highest) | 81 | 78% | +6.8 | -18.2 | -52.8 (2020-03) |

**The rule seen in the data** (a description, not a strategy): when the VIX was in its lowest fifth, the margin was small (median +3.0 points) and its worst month was -14.7; when the VIX was in its highest fifth, the margin was the largest (median +6.8) but the worst 5% of months lost 18 points or more, and the worst lost 52.8.

**Table 3: The margin around the crashes** (one 21-day window each). See that the margin was usually rich before the peak, negative around the worst day, and rich again after the low.

| Window | Rich (VIX above realised) | Range |
|---|---|---|
| Ending at the peak | 11 of 13 | -1.1 (2020) to +14.2 (2007) |
| Starting 10 days before the worst day | 1 of 13 (2022) | -52.8 (2020) to +3.9 (2022) |
| Starting the day after the low | 12 of 12 | +2.5 (2022) to +18.0 (2018-02) |

**What this means for the insurer.** The margin is real in most months, and it is largest just after a crash, when volatility stays high. A crash is not announced by a thin margin: before 11 of 13 peaks the VIX was still above the volatility that followed. So the capital must carry the loss of a crash month (up to about -53 points) from a margin of about +4 points a month. The slow fall of 2022 is the exception: the margin stayed positive through it.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) The VIX is a 30-day implied volatility of the S&P 500 index; the realised volatility is of SPY over 21 trading days, close to close | Not one exact option: a gap of the two clocks and of index against fund | Economics | stated |
| (b) The margin is in volatility points, not in money | A seller's profit also depends on the strike, the hedge and the costs | Quant Research | the pricing part of I1 |
| (c) Months from 1993 only (SPY daily); the VIX stress rows only from 2016 | The 2008 crash is in "All" and in the events, not in a stress group | Economics | stated |
| (d) 403 months, 13 crashes | The tail numbers rest on a few months; the shares describe these months, not a forecast | Economics | stated |
| (e) The monthly table is not committed (Cboe terms) | Only aggregates are public; `run.sh` makes the table from the private store | Economics | stated |
| (f) The groups are chosen by hand (63 days after a crash, the window of each event) | Other choices give other numbers | Economics | stated |

Sources: the private data store: SPY daily bars (Yahoo, Nasdaq), the Cboe VIX history (derived values only); `analysis/macro/calendar/regimes.csv` and `catastrophes.csv`. The calculation: `analysis/macro/data/variance-margin-2026-11-30/run.sh` and `margin.awk`.
