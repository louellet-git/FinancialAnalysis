# Three candidates for the idea queue, with the power first

Head of Quant Research (louellet-git), 2026-12-22. Ticket `T-20261222-queue-candidates`. No test on our data was run for this page. All numbers are
published numbers, or calculations from them.

**Answer first.** None of the three is worth a run now. The best one (momentum) has enough power only on the full history from 1927. That test says that the edge
existed, and published work says that already. It does not say that the edge is there now. For the combined rule, an index with almost the same rule has a live
record since 2015, and it is behind the plain index. My advice: write no entry for these three, and choose the next idea by the two filters of section 4.

## 1. The rule for the target
Target: 2% a year above the US market after costs. At the design capital of 200,000 USD this is 4,000 USD a year. A smaller edge does not pay for the work and the
risk of a model error. Power = Φ(d·√years / tracking error − 1.96), two-sided 5%, one trial. More trials make it lower.

## 2. The three candidates
| Field | A. Momentum, large US stocks | B. Momentum of US sectors | C. Value, momentum and quality together |
|---|---|---|---|
| Rule | Hold the large stocks with the best return of months 2 to 12 | Hold the best 3 of 10 sectors, by past return | Hold large stocks with a good rank on all three |
| Why the edge can exist, and who pays | Slow reaction to news; the late buyers pay | The same, for an industry | Three edges that fall at different times; the sellers of cheap, rising and good companies pay |
| Published size | MSCI World Momentum: +2.76% a year above MSCI World, before costs, 1973 to 2018 [1] | "300 to 600 basis points" a year, before costs, 1928 to 2009, a rough estimate of the author [2] | MSCI USA Diversified Multiple-Factor: +1.60% a year, 1998 to 2026, mostly a back-test [3] |
| Evidence against | Half of the momentum profit is on the short side, which we cannot trade [4] | With stocks and a one-month rank, costs turn +0.93% a month into -0.29% [5] | **The same index, 10 years to 2026-11-30: -1.84% a year against MSCI USA [3]** |
| Tracking error | 8.5% [1] | 9% (assumption) | 4.7% [3] |
| Power, full free history | 0.65 (from 1927) | 0.60 (from 1927) | 0.93 (from 1963) |
| Power, 1994 to 2026 | 0.27 | 0.25 | 0.69 |
| Probability that the edge is real at the target, before a test (my judgement) | 0.10 | 0.07 | 0.03 |
| Value if real, USD a year | 4,000 | 4,000 | 4,000 |
| Cost of the test, USD (estimate) | 60 | 60 | 60 |
| Value per USD (full history) | 4.3 | 2.8 | 1.9 |
| Data | French library: one more file | French library: one more file | French library: three more files |
| Order code | None new: stocks, or one fund | The stock code; funds not checked | None new: stocks |

Momentum entered the published literature in 1993. So only the years from 1994 test if the edge stayed after people knew it. On average, published edges are 26% smaller
outside the first sample and 58% smaller after publication [6].

## 3. What the numbers say
- **C is almost decided with no run.** The index is live since 2015-02-17. With a tracking error of 4.7%, the standard error of its 10-year result is 1.5% a year. The 95%
  range is -4.7% to +1.1%. The target of 2% is above it. Two limits: an index of MSCI is not our exact rule, and it also has a tilt to small companies.
- **A and B cannot be decided for today.** From 1994 the power is below 0.5, and row A1 refuses that. A forward record of A needs about 69 years for a power of 0.5.
- **If A is real, the cheapest trade is one fund that follows a momentum index.** Our own code adds cost and no edge.
- The DCF sleeve holds stocks that fell (momentum loading -0.31, `analysis/priors/sleeve_backtest_2026-11-30.md`). A momentum part can make its result smoother.
  That is a question of risk, not of an edge, and it is not in this table.

Not in the table: the turn of the month and the drift before the meetings of the central bank. Our own notes (`s12`, `s13`) saw them on our data, and both got smaller in the
later years. A rule that holds stocks only above a long average: the published evidence is called "weak" [7] and "highly overstated" [8].

## 4. Two filters for the next idea (proposal)
1. **Look for a live record first.** If a fund or an index already follows the rule, its live result is a test that other people paid for. Write it in the entry.
2. **The power of 0.5 or more must hold on the years after the idea was published.** The full history can be added as information.

With a target of 2% and 33 years, filter 2 needs a tracking error of 5.8% or less. One rule on one market does not reach it. An idea with many small independent
positions can. This is the direction of my next search, together with the Head of Fundamental Research, because the data for many companies is theirs.

## Sources
1. MSCI, "The MSCI Momentum Indexes", table "Historical Gross Performance", May 1973 to May 2018: https://www.msci.com/documents/10199/43a8f9da-ba1e-4802-905a-90db7ea999f8
2. Faber (2010), "Relative Strength Strategies for Investing": https://mebfaber.com/wp-content/uploads/2018/12/SSRN-id1585517-Relative-Strength-Strategies-for-Investing.pdf
3. MSCI USA Diversified Multiple-Factor Index, fact sheet of 2026-11-30, gross returns: 12.81% against 14.65% (10 years), 10.24% against 8.64% (from 1998-11-30):
   https://www.msci.com/documents/10199/255599/msci-usa-diversified-multi-factor-index-usd-gross.pdf
4. Israel and Moskowitz (2013), abstract: https://ideas.repec.org/a/eee/jfinec/v108y2013i2p275-301.html
5. Novy-Marx and Velikov (2015), the table of gross and net returns, long and short sides together: https://mysimon.rochester.edu/novy-marx/research/ToAatTC.pdf
6. McLean and Pontiff (2016), abstract: https://www.gwern.net/doc/economics/2016-mclean.pdf
7. Huang, Li, Wang and Zhou (2020), abstract, on time series momentum: https://ideas.repec.org/a/eee/jfinec/v135y2020i3p774-794.html
8. Zakamulin (2014), abstract: https://ideas.repec.org/a/pal/assmgt/v15y2014i4d10.1057_jam.2014.25.html

Only the abstracts of 4, 7 and 8 were read.
