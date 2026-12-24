# The base sleeve: the market, with one risk control rule (design)

Head of Quant Research (louellet-git), 2026-12-23. Ticket `T-20261223-base-sleeve`. Order of the Head of Staff on the route of the firm. Gate of Quality and Risk: PASS with conditions A to D,
2026-12-23 (PR 614); the conditions are in sections 1, 4, 5 and 6. No strategy was run for this page.

**Answer first.** Hold SPY at a fixed share of the sleeve, and hold the rest in cash or Treasury bills. The fixed share is the risk control. Do not use a rule that follows volatility: in the live
record of such an index, a fixed mix with the same risk had the same return and needs no model. This sleeve has no edge and claims none. It gives the market return for the risk that the owner accepts.

**One number is necessary from the owner: L, the largest fall of the base sleeve, from its peak, that is acceptable.** The share follows from L.

## 1. The rule
| Item | Definition |
|---|---|
| Holding | The share w in SPY, 1 - w in cash (paper) or a Treasury bill fund (real money) |
| Choice of w | The largest of 100%, 90%, ... 40% whose largest fall is not larger than L on both series of section 4: the month ends from 1963 and the daily returns from 1993 of the daily French file (changed before the run, 2026-12-23 (Quality): the daily French file in place of the SPY closes of Yahoo; dividends are in it) |
| Trade | On the first trading day of a month: if the share of SPY is more than 5 points away from w, trade back to w. If not, no order |
| In a fall | No sale. The rule buys when the share is too low |
| Change of w | Only with a new L from the owner, not after a fall or a rise |

**Frozen (condition A):** the band (5 points), the day (first trading day of a month), the cost (0.10%) and the list of w (40% to 100% by 10). A change after the table is seen makes the run a trial, and a trial needs an entry.

**Size of the numbers.** The price of SPY fell 56% from 2007-10 to 2009-03, and had a new high in 2013-03. A share of 60% had a fall of about one third. So L = 30% to 35% points to a share of about 60%. The
run gives the exact table.

## 2. Why not a volatility target (the live record, part 5 of the entry)
The S&P 500 Daily Risk Control 10% Index moves between the S&P 500 and cash to hold a volatility of 10%. It is live since 2009-05-13. A bank filing prints its months [1]. I compared them with the US market of the
French library [2], both as the return above cash.

**Table 1: 2017-01 to 2026-09, 117 months, above cash, a year**

| | Return | Volatility | Largest fall (month ends) | Worst 12 months |
|---|---|---|---|---|
| Risk control index | 7.7% | 9.9% | -13% | -11% |
| Fixed mix, 61% market | 7.7% | 9.9% | -16% | -13% |
| Market, 100% | 12.3% | 16.1% | -25% | -21% |

- The mean difference between the index and the mix is 0.0% a year, with a standard error of 1.6%. The fall of the index was smaller by 3 points, in one sample.
- The 61% was set after the fact to give the same volatility. This is correct for a comparison of risk, but nobody knew it in 2017. The index has no trading cost in it.
- A study of 103 stock strategies says the same: portfolios managed by volatility "do not systematically outperform" the plain ones [3].
- Not found: a readable live record of a fund with a trend rule (PTLC) against SPY for the same dates.

**A test cannot decide it.** The tracking error of the index against the mix is 4.9% a year. With 17.6 live years, the power is 0.13 for an edge of 1% a year, and 0.40 for 2%. An edge of 1% needs 92 years for an
even chance. So row A1 refuses a test, and the simple rule stays.

## 3. What "better than buy and hold" means here
1. **Risk:** the largest fall of the sleeve is at most L. Buy and hold of SPY does not give this.
2. **Price of the risk control:** the return is lower than SPY by about (1 - w) x the return of SPY above cash. At w = 60% and the 12.3% of table 1, this is about 5 points a year. In a weaker decade it is less. The
   page of results must show this cost next to the fall.
3. **A more complex rule replaces the fixed mix only if** it beats the mix of the same volatility by 1% a year or more, with z of 1.96 or more, on data after its publication.

## 4. The entry (row A1) and the run
| Field | Value |
|---|---|
| Edge and who pays | No edge. The holder of stocks gets a premium for the risk of a fall |
| Evidence class | (b), a live record, for the choice between the two rules |
| Power | Not applicable: the run is a measurement and it has no test, so no trial is added |
| Data | French monthly market and bill returns, 1963-07 to 2026-09 (store) [2]. Daily French market and bill returns from 1993 (store) [2], because month ends hide a part of a fall (condition B); changed before the run, 2026-12-23 (Quality): the daily French file in place of the SPY closes of Yahoo; dividends are in it. A stress line from 1926 to 1962 with the Shiller file: monthly means, so it shows falls that are too small |
| Output | For each w from 40% to 100%: return, volatility, largest fall, months below the peak, worst 12 months, number of trades. Cost 0.10% of each trade |
| Choice after the run | None. L is written before the run, and w follows from the table |
| Cost | About 15 USD of tokens, one small Rust command |

**Changed before the run, 2026-12-24 (ruling of Quality and Risk, asked by the Head of Staff).** The owner can see the table before L. The run makes one row for each limit of a registered list
(`trading/runs/base-sleeve-limits-v1/registration.toml`), and the page shows each row and marks none. Nobody recommends a row. L is still a value that the owner types. The rule, the frozen values and the data do not change.

**The stress line does not choose w (condition C).** The page of results prints its fall for the chosen w next to L, with this sentence: the past gives no upper limit. The owner sees it when L is confirmed.

**What a pass is (condition D).** The sleeve claims no edge, so a pass is a pass of the implementation:
1. L is in a committed file with the word of the owner, before the run.
2. After each monthly check of the paper sleeve, the share of SPY is within 5 points of w.
3. The yearly return of the paper sleeve is within 0.5 points of the mix of SPY and cash for the same days, after the fee and the cost.
4. The largest fall stays below L. A fall to L is not a fail of the idea. It is a breach that stops the sleeve (section 6).

## 5. Cost of the sleeve
- Fee a year: SPY 0.0945%, VOO and IVV 0.03%, SPYM 0.02% [4]. For 200,000 USD the difference between SPY and VOO is about 130 USD a year. Paper uses SPY, because our programs and the benchmark use it. The fee is
  information only: no program sends a live order, and that needs a new owner approval.
- Trades: a few each year. Work: one check each month.

## 6. Two controls (the decision of Quality and Risk)
1. **The sleeve stop (control 4: a fall of 10% from the peak).** At w = 60%, SPY gave a fall of this size 7 times since 1993; at 80%, 8 times. The stop blocks new orders, so the sleeve cannot buy near a low
   point, which is the opposite of the rule. Accepted in principle for this sleeve only: (a) only for a fixed mix of SPY and
   cash in the envelope, with no option, no short and no leverage; (b) at 10% there is an ALERT, and the monthly trade goes on; (c) at a fall of L, on daily marks, the sleeve sends no new order and writes an ALERT,
   and only the owner starts it again. Quality and Risk writes this into section 8 after L is set. Until then control 4 does not change.
2. **The daily stop (2% of the sleeve).** At w = 60% it comes on about 2 days a year; at 80%, 5 to 6. The rule trades on 12 days a year at most, so a stop for one day does no harm. No change.

The cap of 5% of the sleeve for each order and 10 orders a day means that the first build at 60% needs 12 orders, on two days. No change.

## 7. Order of the work
1. Gate of this page (Quality and Risk). 2. L from the owner. 3. The run. 4. The sleeve in the envelope, with its stop. 5. Orders only when the rules on trades permit it: this page does not change them.

## Sources
1. JPMorgan, "S&P 500 Daily Risk Control 10% Index, performance update", December 2026, filed at the SEC: https://www.sec.gov/Archives/edgar/data/19617/000121390026127785/ea0314917-01_424b3.htm . The months compound to the
   printed years within 0.02 points. The filing gives 7.34% a year and a daily volatility of 10.23% for 2016-11 to 2026-11.
2. Kenneth R. French data library, five factors, monthly, file of 2026-11-30.
3. Cederburg, O'Doherty, Wang and Yan (2020), abstract: https://ideas.repec.org/a/eee/jfinec/v138y2020i1p95-117.html
4. https://www.nerdwallet.com/investing/learn/spy-etf (SPY, April 2026) and the page of State Street (SPYM), search text.
5. SPY prices: daily closes of the store, 1993-01 to 2026-11-18, without dividends.
