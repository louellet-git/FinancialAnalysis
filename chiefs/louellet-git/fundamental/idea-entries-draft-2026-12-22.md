# Two entries for the idea queue (row A1), draft

Head of Fundamental Research, 2026-12-22. No return was read for these entries. The entry form of Quality and Risk does not
exist yet; the fields here are those of row A1. "Power" is the chance that the test passes (one-sided 5%) when the edge is real.
The volatility numbers are assumptions of this head; the first step of a test measures them on the old years.

**2026-12-22, later: both entries are in the form of row A1 now** (`trading/hypotheses/QUEUE.md`; entry 2 is `trading/hypotheses/low-net-issues-french-v1.toml`).
The file is correct where it differs from this draft: the level is two-sided, the tracking error must be 4.3% or less, and the live record of the fund PKW is named.

## Entry 1: the month turn on small companies (from the owner question of 2026-12-11 on paydays): REFUSED AT ENTRY

Refused at entry by the Head of Staff, 2026-12-22: the power is too low, so a fail would say nothing. No return was read. Do not run it later
on the same data. It moves to the queue file of row A1 with this status when Quality and Risk has the form.

| Field | Text |
|---|---|
| Idea | Hold small companies on the last trading day of a month and the first three of the next one; hold Treasury bills on the other days |
| Reason, and who pays | Pay, pensions and fund flows arrive near the month end, and buyers accept a higher price on these days. The authors of the main paper call the cause an open puzzle, so the reason is weak |
| Published size | 1926 to 2005, equal weight of all US stocks: 0.22% a day in the 4 days, 0.04% on the other days (McConnell and Xu, 2008), so 0.72% a month before costs. The paper says that the effect is not only in small companies |
| Data not in that sample | 2006-01 to 2026-11, 251 months. The store has a small-company fund from 2016-11 only; the free daily size portfolios of the French library cover all of it (a download by Technology) |
| Target edge | 2% a year after costs (the target of M6) + about 5 basis points for each monthly round trip = 0.22% a month |
| Power (daily volatility 1.3% to 1.5%) | At the target: 27% to 32%. At the published size less 58% (the mean fall after publication, McLean and Pontiff, 2016), 0.30% a month: 41% to 50%. At the full published size: 96% or more |
| Smallest edge with 80% power | 0.46% to 0.53% a month (5.5% to 6.3% a year). For the target, the test needs 93 to 123 years |
| Cost | About 15 USD of tokens, one download |
| Looks before the test | The Head of Staff read the S&P 500 fund, 2016 to 2026 (4 days, t 0.34; one of eight looks) |
| **View of this head** | **Do not run it.** The data cannot find an edge of the size that we need, so a fail would say nothing. A pass would need an edge near the full published size |

## Entry 2: companies that reduce their share count

| Field | Text |
|---|---|
| Idea | Hold the fifth of the companies with the lowest net share issues of the last year (the net buyers of their own shares) |
| Reason, and who pays | Managers know more than the market. They sell shares when the price is high and buy when it is low. The buyers of the new shares pay. The signal is an act of the company, not a value of our model, so it is not a new variant of M2, V5 or M6 |
| Why it can still exist | It can have become smaller: published effects fall by 58% on average after publication (McLean and Pontiff, 2016). A part can stay, because companies trade their own shares for their own reasons (pay in shares, deals, taxes), and a fund that must follow an index cannot refuse new shares. This is an argument, not a measurement |
| Published evidence | After 1970, share issues predict returns across companies with a higher significance than size, book-to-market or momentum each does; before 1970 there is no significant effect for most horizons (Pontiff and Woodgate, 2008) |
| Test 1 (cheap, no survivor bias) | The free French portfolios sorted on net share issues, value weight, 2009-01 to 2026-11 (17.9 years after the paper): the lowest-issue fifth less the market |
| Test 2 (only if test 1 passes) | Our own signal from the share counts in the SEC filings, on dates that are not the blind cuts of M6 |
| Target edge | 2% a year for the fifth against the market (the target of M6) |
| Power of test 1 | Tracking error 3% a year: 88%. 4%: 68%. 5%: 52%. The first step measures the tracking error on 1970 to 2008 only. If the power is below 80%, the test does not start |
| Cost | Test 1: about 15 USD, one download. Test 2: about 60 to 100 USD |
| Looks before the test | None by this head on these portfolios. The published papers saw the years to 2008 |
| **View of this head** | **First in the queue of the two.** Its first step costs almost nothing and can stop it before a return after 2008 is read |

A pass of test 1 is evidence for the class of signal, not a permission to trade. The trial count covers all families of the queue
(M2, V5 and M6 included) and goes up by one for each test.

## Sources
- McConnell and Xu, "Equity Returns at the Turn of the Month", Financial Analysts Journal 64(2), 2008: <https://econpapers.repec.org/RePEc:taf:ufajxx:v:64:y:2008:i:2:p:49-64>
- Pontiff and Woodgate, "Share Issuance and Cross-sectional Returns", Journal of Finance 63(2), 2008: <https://econpapers.repec.org/RePEc:bla:jfinan:v:63:y:2008:i:2:p:921-945>
- McLean and Pontiff, "Does Academic Research Destroy Stock Return Predictability?", Journal of Finance, 2016: <https://www.gwern.net/doc/economics/2016-mclean.pdf>
- The abstracts and search summaries were read, not the full papers. Read the papers before a test design.

## How the power was calculated
- Entry 1: the monthly edge is 4 x (mean day in the window - mean day outside it). Its standard deviation is the daily volatility x the square root of 5
  (4 days in the window, and 4 x the mean of 16 days outside it). 251 months.
- Entry 2: standard error = tracking error / square root of 17.9 years. Both: normal distribution, no correlation in time.
