# The Margin of an Option Seller

*How much the implied volatility of the S&P 500 (VIX) paid above the volatility that then came, month by month from 1993 to 2026, by regime, by VIX level and around each crash. Words only: the numbers are VIX-derived and stay in a local run (Cboe terms; owner decision 2026-11-30, no consent).*

An insurer that sells index options is paid the implied volatility and pays the volatility that comes. The answer: the VIX was above the realised volatility of the next month in most months, by a small margin. The worst months were crash months, with losses many times a typical gain. The margin was negative around the worst day of almost every crash in the set. This is the shape of an insurance business: a small gain most of the time and a large loss in a few months.

An earlier version of this page (pull request #319) gave the numbers and a file of aggregates. Git history keeps them; this version removes them from the public repo. The numbers go to Quant Research and the Head of Staff in messages, or come from a local run of the script.

## The answer, in words

- **All months.** The VIX was above the realised volatility in a large majority of months. A small share of months lost more than 2 times the median gain. The worst months were the crash months of 2020 and 2008, with losses many times the median gain. In variance terms (VIX squared less realised squared) the tail is much larger again.
- **By regime.** The calm months from 2016 had a margin near that of all months, with a smaller worst month. The VIX stress windows had a wider spread, and they contain the worst month. The months just after a crash low had the largest and most regular margin, because volatility stays high after a low.
- **By the level of the VIX at the start** (fifths of all months; the cuts use the whole sample, so nobody could know them at the time). The pattern seen in these months, a description and not a strategy: when the VIX was low, the margin was thin and its worst month was moderate. When the VIX was high, the median margin was the largest, but its worst months lost far more.
- **Around the crashes** (one 21-day window each, with peaks and lows known only later). Before the peak the margin was positive in most crashes, sometimes thin. Around the worst day it was negative in almost every crash; the slow fall of 2022 was the exception. After the low it was positive in every crash with a known low.

**What this means for the insurer.** The margin was positive in most months and largest after a crash. A crash month can lose many times the margin of a normal month; the worst observed month is not a limit, and a later crash can lose more. The margin is in volatility points and is not the profit and loss of a seller.

## Method

For each month from 1993-02: the VIX close of the trading day before the first SPY trading day of the month, less the realised volatility of SPY over the next 21 trading days. Realised = sqrt(252/21 x the sum of the 21 squared daily log returns) (the zero-mean form, agreed with Quant Research), in percent. Groups: all months, each year, the regimes of `analysis/macro/calendar/regimes.csv`, the fifths of the VIX at the start, and three windows around each crash of `catastrophes.csv`. The script gives, for each group, the share of months with the VIX above realised, the mean, the median, the worst 5%, the worst month, the mean in variance points, and the share of months with a loss over 2 times the median gain.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) No number on this page (Cboe terms; owner decision 2026-11-30, no consent) | The reader cannot check the words without a local run | Quality and Risk | permanent |
| (b) The VIX is a 30-day implied volatility of the S&P 500 index; the realised volatility is of SPY over 21 trading days, close to close, in the zero-mean form | Not one exact option: a gap of the two clocks and of index against fund | Economics | stated |
| (c) The margin is a difference in volatility points, not a profit and loss: the variance form, the convexity, the daily delta hedge and its gamma cost, the bid-ask spread, the cost of margin, and SPY against the S&P 500 index are absent | A loss over 2 x the median in volatility points understates the tail of a real seller | Quant Research | the pricing part of I1 |
| (d) Look-ahead: the VIX fifths use whole-sample cuts; the stress, after-crash and event groups use end dates, peaks and lows known only later | No group can be used live as written | Economics | stated |
| (e) Months from 1993 only (SPY daily); the VIX stress rows only from 2016; two months are missing (no VIX close on the day before) | The 2008 crash is in "all" and in the events, not in a stress group | Economics | stated |
| (f) About 400 months and 13 crashes; a 21-day window can overlap the next month by 1 to 2 days | The tail rests on a few months, and the months are not strictly independent | Economics | stated |
| (g) The groups are chosen by hand | Other choices give other numbers | Economics | stated |

Sources: SPY daily bars of the data store (Yahoo, Nasdaq); a personal copy of the Cboe VIX history (local run only); `analysis/macro/calendar/regimes.csv` and `catastrophes.csv`. The calculation: `analysis/macro/data/variance-margin-2026-11-30/run.sh` and `margin.awk`. They write `monthly.csv` and `variance_margin.csv` to a local folder only.
