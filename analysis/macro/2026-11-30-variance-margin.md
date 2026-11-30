# The Margin of an Option Seller

*How much the implied volatility of the S&P 500 (VIX) paid above the volatility that then came, month by month from 1993 to 2026, by regime, by VIX level and around each crash.*

An insurer that sells index options is paid the implied volatility and pays the volatility that comes. This page and the file `analysis/macro/calendar/variance_margin.csv` give that margin in history. The answer: in 84% of 403 months the VIX was above the volatility of the next month, by 4.3 points at the median; but the margin turned deeply negative in the crash months (-51.0 points in March 2020, -50.8 in October 2008), and it was negative around the worst day of 12 of 13 crashes. In 4% of all months the loss was more than 2 times the median gain. This is the shape of an insurance business: a small gain most of the time and a large loss in a few months. The margin is in volatility points and is not the profit and loss of a seller; in variance terms (VIX squared less realised squared) the tail is much larger: the median month gained +113 and the worst lost 6,697, about 59 times the median.

## The answer

**Table 1: The margin in all months and by regime** (VIX at the start less the realised volatility of the next 21 trading days, in volatility points). See the column "Worst": in all months, the worst loss is about 12 times the median gain.

| Group | Months | VIX above realised | Median | Mean | Worst 5% | Loss over 2 x median | Worst (month) |
|---|---|---|---|---|---|---|---|
| All, 1993 to 2026 | 403 | 84% | +4.3 | +3.7 | -6.0 | 4.0% | -51.0 (2020-03) |
| Calm, from 2016 | 90 | 84% | +4.6 | +3.6 | -7.1 | 3.3% | -13.1 (2018-02) |
| VIX stress windows (from 2016) | 33 | 79% | +4.8 | +3.2 | - | 9.1% | -51.0 (2020-03) |
| After a crash (63 days after the low) | 36 | 94% | +8.0 | +7.5 | - | 0% | -1.5 (2020-06) |

In all months, 14 of 403 had a margin of -10 points or worse; the 7 worst were -51.0, -50.8, -28.4, -27.0, -22.3, -17.7 and -14.8 points. The month 2018-02 is in the "calm" group: its stress window of `regimes.csv` starts on 2018-02-02, one day after the month window starts.

**Table 2: The margin by the level of the VIX at the start** (fifths of all months; the cuts use the whole sample from 1993 to 2026, so nobody could know them at the time). See that in these months a high VIX went with a larger median margin and a far larger worst month.

| VIX fifth | Months | VIX above realised | Median | Worst 5% | Loss over 2 x median | Worst |
|---|---|---|---|---|---|---|
| 1 (lowest) | 80 | 83% | +3.2 | -3.2 | 2.5% | -14.5 (2015-08) |
| 2 | 81 | 84% | +4.2 | -4.1 | 1.2% | -13.1 (2018-02) |
| 3 | 80 | 89% | +5.1 | -5.3 | 2.5% | -12.2 (2018-12) |
| 4 | 81 | 83% | +4.9 | -9.6 | 3.7% | -28.4 (2025-04) |
| 5 (highest) | 81 | 81% | +6.9 | -17.7 | 6.2% | -51.0 (2020-03) |

**The pattern seen in the data** (a description of these months, not a strategy; the fifths use cuts known only after the sample): when the VIX was in its lowest fifth, the margin was small (median +3.2 points) and its worst month was -14.5; when the VIX was in its highest fifth, the margin was the largest (median +6.9), but the worst 5% of months lost 17.7 points or more, 6.2% of months lost more than 2 times the median gain, and the worst month lost 51.0.

**Table 3: The margin around the crashes** (one 21-day window each). See that the margin was usually rich before the peak, negative around the worst day, and rich again after the low.

| Window | Rich (VIX above realised) | Range |
|---|---|---|
| Ending at the peak | 11 of 13 (not 2000-2002, 2020) | -2.5 (2000-2002) to +13.4 (2007-2009) |
| Starting 10 days before the worst day | 1 of 13 (2022) | -51.0 (2020) to +2.9 (2022) |
| Starting the day after the low | 12 of 12 | +2.3 (2022) to +17.2 (2018-02) |

**What this means for the insurer.** In these 403 months the margin was positive in most months, and it was largest just after a crash, when volatility stayed high. The crash groups use peaks and lows that are known only later, so they describe history and cannot be used live. Before the peak the margin was positive in 11 of 13 crashes (thin in 2018-02, +1.7, and 2015, +3.1): the VIX was still above the volatility that followed. The worst month of the sample lost about 51 points against a median gain of about 4 points; this is the worst observed value, not a limit, and a later crash can lose more. 2022 was different: the margin was positive in all three crash windows, but 4 of its 12 months were negative (the worst -4.5 in 2022-04).

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) The VIX is a 30-day implied volatility of the S&P 500 index; the realised volatility is of SPY over 21 trading days, close to close, in the zero-mean form | Not one exact option: a gap of the two clocks and of index against fund | Economics | stated |
| (b) The margin is in volatility points, not in money | A seller's profit also depends on the strike, the hedge and the costs | Quant Research | the pricing part of I1 |
| (c) Months from 1993 only (SPY daily); the VIX stress rows only from 2016; 1997-02 and 2000-01 are missing (no VIX close on the day before) | The 2008 crash is in "All" and in the events, not in a stress group | Economics | stated |
| (d) 403 months, 13 crashes | The tail numbers rest on a few months; the shares describe these months, not a forecast | Economics | stated |
| (e) The monthly table is not committed (Cboe terms) | Only aggregates are public; `run.sh` makes the table from the private store | Economics | stated |
| (f) The groups are chosen by hand (63 days after a crash, the window of each event) | Other choices give other numbers | Economics | stated |
| (g) The margin is a difference in volatility points, not a profit and loss: the variance form, the convexity, the daily delta hedge and its gamma cost, the bid-ask spread, the cost of margin, and SPY against the S&P 500 index are absent | A loss over 2 x the median in volatility points understates the tail of a real seller; in variance points the worst month is about 59 times the median gain | Quant Research | the pricing part of I1 |
| (h) Look-ahead: the VIX fifths use whole-sample cuts; the stress, after-crash and event groups use end dates, peaks and lows known only later | No group can be used live as written | Economics | stated |
| (i) A 21-day window can overlap the next month by 1 to 2 days after a short month | The 403 months are not strictly independent | Economics | stated |

Sources: the private data store: SPY daily bars (Yahoo, Nasdaq), the Cboe VIX history (derived values only); `analysis/macro/calendar/regimes.csv` and `catastrophes.csv`. The calculation: `analysis/macro/data/variance-margin-2026-11-30/run.sh` and `margin.awk`. The form of the file was agreed with Quant Research (2026-11-30).
