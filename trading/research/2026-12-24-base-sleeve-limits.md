# The base sleeve: one row for each limit of the largest fall (measurement)

Head of Quant Research (louellet-git), 2026-12-24. Ticket `T-20261223-base-sleeve`. Design: `2026-12-23-base-sleeve-design.md`. Registration, committed before the run: `trading/runs/base-sleeve-limits-v1/registration.toml`.
Run record: `trading/runs/base-sleeve-limits-v1/20261224T191246Z.json`. It is a measurement of a fixed rule: no test, no trial, no order.

**What the owner decides.** L is the largest fall from the peak that is acceptable. The share of the market, w, follows from L. This page shows each registered limit. It marks no row, and no agent recommends one.
L goes into the file only as a value that the owner types. A limit that is not in the list needs a new registered run first.

## One row for each limit
w is the largest of 100%, 90%, ... 40% whose largest fall was not larger than L on series 1 (months from 1963) and on series 2 (days from 1993). "Cost vs 100%" is the return a year that the sleeve gave up against 100% in the market.

| L | w | largest fall, series 1 | largest fall, series 2 | return a year, series 1 | return a year, series 2 | cost vs 100%, series 1 | cost vs 100%, series 2 | worst 12 months, series 1 | worst 12 months, series 2 | longest below peak, months, series 1 | longest below peak, months, series 2 | trades, series 1 | trades, series 2 | largest fall, stress line |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 20% | none | - | - | - | - | - | - | - | - | - | - | - | - | - |
| 25% | 40% | 22.5% | 24.3% | 7.4% | 6.2% | 3.5% | 4.7% | -18.0% | -19.7% | 51 | 50 | 39 | 22 | 45.0% |
| 30% | 40% | 22.5% | 24.3% | 7.4% | 6.2% | 3.5% | 4.7% | -18.0% | -19.7% | 51 | 50 | 39 | 22 | 45.0% |
| 35% | 50% | 27.1% | 30.1% | 8.1% | 7.1% | 2.8% | 3.9% | -22.3% | -24.6% | 52 | 63 | 43 | 22 | 53.3% |
| 40% | 60% | 32.2% | 35.5% | 8.6% | 8.0% | 2.2% | 3.0% | -26.6% | -29.3% | 59 | 64 | 35 | 23 | 61.1% |
| 45% | 70% | 37.0% | 41.0% | 9.3% | 8.8% | 1.5% | 2.2% | -30.4% | -34.1% | 63 | 69 | 35 | 18 | 67.5% |
| 50% | 90% | 47.1% | 49.9% | 10.4% | 10.4% | 0.5% | 0.5% | -39.4% | -42.2% | 73 | 79 | 5 | 6 | 77.7% |
| 55% | 100% | 50.3% | 54.6% | 10.9% | 10.9% | 0.0% | 0.0% | -42.6% | -46.7% | 73 | 79 | 1 | 1 | 81.8% |
| 60% | 100% | 50.3% | 54.6% | 10.9% | 10.9% | 0.0% | 0.0% | -42.6% | -46.7% | 73 | 79 | 1 | 1 | 81.8% |

- **"None" at 20%:** the smallest share of the rule, 40%, fell more than 20%.
- **A row can change with a small change of L.** On the daily series, the largest falls for 40%, 50%, ... 100% are 24.3%, 30.1%, 35.5%, 41.0%, 45.7%, 49.9% and 54.6%. For example, L = 30% gives 40%, because the fall of the 50% share was 30.1%.
- **The past gives no upper limit of a fall.** The stress line (1926 to 1962) does not choose w. In it, each share fell more than its L: the 40% share fell 45.0% and the full market 81.8%, on monthly means, which show falls that are too small.
- **Correction of the design page.** Its section 1 wrote, from rough numbers, that L = 30% to 35% points to a share of about 60%. The table gives 40% for L = 30% and 50% for L = 35%.

## The three series for each share
**Series 1: French US market (Mkt-RF + RF) and RF, monthly**
1963-07 to 2026-09, 759 returns

| w | return a year | volatility | largest fall | peak | trough | back at peak | longest below peak, months | worst 12 months | trades | cost vs 100% |
|---|---|---|---|---|---|---|---|---|---|---|
| 100% | 10.9% | 15.4% | 50.3% | 2007-10 | 2009-02 | 2012-02 | 73 | -42.6% | 1 | 0.0% |
| 90% | 10.4% | 14.1% | 47.1% | 2007-10 | 2009-02 | 2012-02 | 73 | -39.4% | 5 | 0.5% |
| 80% | 9.9% | 12.4% | 41.5% | 2007-10 | 2009-02 | 2011-04 | 65 | -34.5% | 23 | 0.9% |
| 70% | 9.3% | 10.8% | 37.0% | 2007-10 | 2009-02 | 2011-02 | 63 | -30.4% | 35 | 1.5% |
| 60% | 8.6% | 9.2% | 32.2% | 2007-10 | 2009-02 | 2011-02 | 59 | -26.6% | 35 | 2.2% |
| 50% | 8.1% | 7.8% | 27.1% | 2007-10 | 2009-02 | 2011-01 | 52 | -22.3% | 43 | 2.8% |
| 40% | 7.4% | 6.3% | 22.5% | 2007-10 | 2009-02 | 2010-12 | 51 | -18.0% | 39 | 3.5% |

**Series 2: French US market (Mkt-RF + RF) and RF, daily; the dividends are in it**
start 1993-01-29, first return 1993-02-01, last 2026-09-30, 8474 returns

| w | return a year | volatility | largest fall | peak | trough | back at peak | longest below peak, months | worst 12 months | trades | cost vs 100% |
|---|---|---|---|---|---|---|---|---|---|---|
| 100% | 10.9% | 18.5% | 54.6% | 2007-10-09 | 2009-03-09 | 2012-02-28 | 79 | -46.7% | 1 | 0.0% |
| 90% | 10.4% | 16.7% | 49.9% | 2007-10-09 | 2009-03-09 | 2011-02-16 | 79 | -42.2% | 6 | 0.5% |
| 80% | 9.6% | 14.8% | 45.7% | 2007-10-09 | 2009-03-09 | 2011-02-16 | 72 | -38.3% | 12 | 1.4% |
| 70% | 8.8% | 12.9% | 41.0% | 2007-10-09 | 2009-03-09 | 2011-02-07 | 69 | -34.1% | 18 | 2.2% |
| 60% | 8.0% | 11.0% | 35.5% | 2007-10-09 | 2009-03-09 | 2011-01-12 | 64 | -29.3% | 23 | 3.0% |
| 50% | 7.1% | 9.2% | 30.1% | 2007-10-09 | 2009-03-09 | 2010-12-21 | 63 | -24.6% | 22 | 3.9% |
| 40% | 6.2% | 7.4% | 24.3% | 2007-10-09 | 2009-03-09 | 2010-12-03 | 50 | -19.7% | 22 | 4.7% |

**Series 3, stress line: Shiller monthly mean price and dividend (monthly means show falls that are too small); bills: FRED TB3MS / 12 from 1934-01, 0% for 1926 to 1933 (no bill rate in the store)**
1926-01 to 1962-12, 444 returns

| w | return a year | volatility | largest fall | peak | trough | back at peak | longest below peak, months | worst 12 months | trades | cost vs 100% |
|---|---|---|---|---|---|---|---|---|---|---|
| 100% | 9.9% | 19.5% | 81.8% | 1929-09 | 1932-06 | 1945-01 | 184 | -62.3% | 1 | 0.0% |
| 90% | 9.4% | 17.7% | 77.7% | 1929-09 | 1932-06 | 1944-06 | 177 | -57.3% | 8 | 0.5% |
| 80% | 8.5% | 15.7% | 73.5% | 1929-09 | 1932-06 | 1944-06 | 177 | -52.6% | 17 | 1.4% |
| 70% | 7.8% | 13.7% | 67.5% | 1929-09 | 1932-06 | 1937-01 | 88 | -47.3% | 26 | 2.1% |
| 60% | 6.9% | 11.8% | 61.1% | 1929-09 | 1932-06 | 1936-10 | 85 | -42.0% | 31 | 3.0% |
| 50% | 6.1% | 9.8% | 53.3% | 1929-09 | 1932-06 | 1936-08 | 83 | -36.0% | 34 | 3.8% |
| 40% | 5.2% | 7.8% | 45.0% | 1929-09 | 1932-06 | 1936-04 | 79 | -29.6% | 35 | 4.7% |

## Rule, data and limits
- Check on the first trading day of a month; trade back to w if the share is more than 5 points away; cost 0.10% of the traded value. No fund fee and no tax.
- Data: French library (US market and bills), Shiller file, FRED TB3MS, by sha256 in the registration. No value from Alpaca, Yahoo or Nasdaq.
- The largest falls of the two series come from one event (2007 to 2009). So the table is one bad period and not many.
- The mix has no edge: it gives a part of the market return for a part of the risk.
- Known before the run: quant recommended 35% to the owner on 2026-12-23 and 2026-12-24, before the ruling that no agent recommends a row. That recommendation came from the rough numbers of the design page, and it is withdrawn.

## Checks
- A second calculation with different code (a one-time script, written from the text of the design, with decimal numbers of 40 digits) gave the same printed value in each cell of the first table. In the tables for each share, it gave the same return, largest fall, peak,
  trough, longest time below the peak, worst 12 months, trades and cost for the 21 rows. It did not calculate the volatility or the date "back at peak".
- The code of the command: commit b31c5d10. Its gate is the pull request of this page. If the gate finds a defect that changes a number, the table runs again as `base-sleeve-limits-v2`, and v1 stays with the defect named.
