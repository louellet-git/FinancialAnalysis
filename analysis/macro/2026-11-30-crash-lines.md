# Crashes: Which Lines Did Not Fall With Stocks

*What long Treasury bonds, gold, oil, the dollar and the stock sectors did in each of the 13 US stock market falls of the catastrophe set, 1997 to 2026.*

The option insurer wants to sell protection across many lines. Its capital depends on the falls in which all lines lose together. This page and the file `analysis/macro/calendar/crash_lines.csv` give the evidence. The answer: long Treasury bonds rose in most falls, but not in 2022 and 2018-02 (and the 30-year bond not in 2025-04), when they fell with stocks; the dollar fund and the consumer staples stocks fell less than the index in all 6 falls since 2016 (a period with no 2000-2002 or 2007-2009 event); the chip stocks, energy and materials usually fell more. With 6 to 13 events, each statement is a description, not a rule.

## The answer

**Table 1: How often each line rose while the stock index (SPY) fell** (number of events). See the 2022 exception for bonds in the text below.

| Line | Worst day | Month to the low | Peak to low |
|---|---|---|---|
| 10-year Treasury zero (proxy) | 11 of 13 | 10 of 13 | 11 of 13 |
| 30-year Treasury zero (proxy of TLT) | 12 of 13 | 9 of 13 | 10 of 13 |
| Gold, monthly average (World Bank) | - | 3 of 12 | 6 of 11 |
| Oil, monthly average (World Bank) | - | 3 of 12 | 1 of 11 |
| Gold fund GLD (from 2016) | 3 of 6 | 3 of 6 | 2 of 6 |
| Dollar fund UUP (from 2016) | 4 of 6 | 3 of 6 | 5 of 6 |

- **Bonds failed in 2022 and 2018-02.** In 2022 the 30-year zero fell 43.6% and the 10-year zero 17.7% from the stock peak to the low, while SPY fell 25.4%: stocks and bonds fell together because rates rose. In 2018-02 both zeros fell too (30-year -6.5%). In 2025-04 the 30-year zero fell over the month to the low (-4.9%) and from the peak to the low (-2.6%).
- **Gold is mixed.** By the monthly average, gold rose in 6 of 11 falls (for example +22.4% in 2007-2009), but the gold fund fell with stocks in 2020-03 (-3.6%) and fell more than stocks in 2026-11.
- **Oil fell with stocks** in 9 of 11 falls (2020-03: -39.6%); it was flat in 2000-2002 and rose only in 2022. A flat value (0.0%) counts as "did not rise" in Table 1.

**Table 2: The sectors against the index, peak to low** (equal-weight baskets of today's S&P 500 members; 6 falls since 2016; "better" = fell less than SPY). See that the defensive sectors held, and that the falls of 2022 and 2026 differ from the others. All "6 of 6" counts cover only the falls since 2016: the deepest falls (2000-2002, 2007-2009) are not in them.

| Group | Fell less than SPY | Notes |
|---|---|---|
| Consumer staples | 6 of 6 | also 6 of 6 on the worst day |
| Health care, utilities | 5 of 6 | health care 6 of 6 on the worst day |
| Dollar fund UUP | 6 of 6 | +18.1% in 2022 |
| Gold fund GLD | 5 of 6 | not in 2026-11 |
| Energy | 2 of 6 | -60.6% in 2020-03; +39.5% in 2022 |
| Information technology, materials | 2 of 6 | technology fell more in 2022, 2025 and 2026 |
| Chip fund SMH (from 2016); Nasdaq-100 fund QQQ (from 1999, Yahoo bars before 2016) | 1 of 6; 5 of 10 | SMH -44.4% in 2022 against SPY -25.4%; QQQ -82.9% in 2000-2002 against SPY -49.1%; QQQ has no 2026-11 row (its files end before 2026-11-20) |

**What this means for the book.** In most falls since 1997 a long-bond line and the defensive sectors lost less than the index, so a book across lines had some protection. That protection failed when the fall came from rising rates (2022): then bonds and stocks fell together, and only energy stocks, oil and the dollar rose. A diversification credit in the capital standard that rests on bonds must survive a 2022-type event. This is a description of 13 events (6 for sectors), not a forecast and not a trade view.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) The sector rows are today's S&P 500 members (survivorship), equal weight against a cap-weighted SPY | Sector falls are understated, and part of a gap is the weighting; never use a sector row alone in the capital standard | Economics | until sector fund bars exist |
| (b) The Treasury rows are 10-year and 30-year zero-coupon returns from the fitted Federal Reserve curve (priced at the remaining maturity) | The 30-year zero overstates the move of a real long-bond fund: a fund of coupon bonds has a much shorter duration, so it rises and falls roughly in proportion less (for example, less than the -43.6% of 2022); the 30-year end of the fit is unstable (a +1.7% day on 2022-09-13 looks like fit noise) | Economics | stated |
| (c) Gold and oil from the World Bank are monthly averages | A lower bound of the worst value; not comparable with the daily rows (no gap to SPY is given) | Economics | stated |
| (d) The daily lines start on 2016-11-21 (QQQ on 1999-03-10 from the Yahoo bars) | 2000-2002 and 2007-2009 (the deepest falls) have no sector, dollar, GLD or SMH row | Economics | with older fund bars |
| (e) Price only; 6 to 13 events | No dividends or coupons; each count is a description, not a frequency | Economics | stated |
| (f) The 2026-11 fall is open | Its rows can change | Economics | each update |

Sources: the data store (commit 48f0b33): SPY daily bars; the Federal Reserve GSW zero curve (a staff research product, not an official statistical release); World Bank Commodity Price Data (the Pink Sheet), CC BY 4.0, monthly averages changed here into percent changes by Economics, Nasdaq closes of GLD, UUP, QQQ, SMH and the S&P 500 members. The calculation: `analysis/macro/data/crash-lines-2026-11-30/run.sh`.
