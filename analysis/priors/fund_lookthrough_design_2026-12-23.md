# Design: the look-through value of an ETF (`fa dcf fund`)

Ticket `T-20261119-evaluator-etf-fund`. No rule below is set from the price of a fund.

**Order of the work.** The agent that wrote this page wrote its first text on 2026-12-23 before the code and before the
first run. git does not show this order: one commit (`5b3dc599`) holds the design, the code and the result, and the
commit before it (`90b0dd22`) changes only the board ticket. **The limits were not registered in git before the run.**
The page was changed after the first run (items 3 and 7) and after a review (items 4, 6 and the refusal of written
options). This is a screen, not a test.

**The 75% of item 8.** It was chosen in the first text, before the IVV report was fetched and before any run, so no IVV
number was known. It was not chosen blind to the kind of fund: the writer expected that an S&P 500 fund has about 75%
to 80% covered, because banks, insurers and REITs have no model (general knowledge of their size, not measured). 80%
was also considered. The reasons against 50% and 90% in record A-054 were written after the first IVV run (covered
85.6%): read the reason against 90% as made with that result known.

## Question

What is an ETF worth if each holding is worth its model value, and how much of the fund has a model?

## Method

1. **Report.** Use the newest N-PORT report of the series whose filing date is on or before D (`--as-of`). A report
   with no filing date in its record file is not used. An amendment is used only when the original of that report date
   is not public on D. The output prints the report date, the filing date and the age in days.
2. **Lines.** An equity line is long, `assetCat` EC or EP, units NS, with a positive balance and value. A cash line is
   `assetCat` STIV or RA. A derivative line is `assetCat` DE, DCO, DCR, DFE, DIR or DO.
3. **Ticker of a line.** First the ISIN in `rust/src/market/fund_ticker_map.csv`, then the name in
   `_sec/company_tickers.json` (a normalized name, then the same words in alphabetical order, for the SEC form
   "surname first"; this second form and the other name rules came after the first run). A ticker is accepted only if its close at the report date is
   within 8% of the N-PORT price (valUSD / balance), with the splits after the report date. The 8% is the existing limit
   `MAP_PRICE_TOLERANCE` of `fa fund attribution`. This checks the identity of the line. It does not change a value.
4. **Weights.** w = valUSD / net assets. If each equity line has a ticker with a close at the report date and at D,
   the value of each equity line moves with its close, and the net assets move by the sum of the changes. Else the
   weights are those of the report date, and the output says it. A close is the last one in the 10 days to the date.
   One line with no ticker is enough to keep the old weights, so a real fund nearly always has them (IVV: yes). The
   other choice, to move the matched lines and hold the others at 1, is not used: it mixes two dates, it takes a price
   change of zero for the lines with no ticker (in URA most of the fund), and it needs one more limit.
5. **Model.** `fa dcf screen` for the tickers, with the company facts filed on or before D, 4,000 paths, seed 7,
   default rules. a = P50 / close(D). A negative model value is 0 (the owner of a share has limited liability).
6. **Fund ratio.** R = value / net asset value = 1 + sum over the modelled lines of w (a - 1). So each other line, the
   cash and the liabilities count at the market value (ratio 1). The covered share c is the sum of w of the modelled
   lines. The ratio of the covered part alone is sum(w a) / c.
7. **Range.** Two limits of the dependence between the holdings (record A-054):
   - full dependence (all holdings move together): P10 = 1 + sum w (p10 - 1), the same for P90;
   - independence: the sum of the means, minus or plus the square root of the sum of the squares of w (p90 - p10) / 2
     (the central limit of many holdings; the standard deviation of each from its P10 to P90, as for a normal value).
   p10, p50, p90 and the mean are model values over the close. The centre of the second limit is the sum of the means
   and not R, so R can be outside that limit. The lines of one company are one holding.
   **Change after the first run (2026-12-23):** the first text put the second limit around the sum of the P50. With
   many independent holdings the sum goes to the sum of the means, so that band was wrong. The run of IVV showed it
   (the sum of the means was above the band). The change uses no price.
8. **Covered share limit: 75%** (judgement). The part with no model counts at the market value. If its true ratio
   differs from the ratio of the covered part by d, the error of R is (1 - c) d. At 75% at most one quarter of the fund
   is taken from the market. Below 75% the output says "not a fund value" and prints no headline value and no range.
9. **Net asset value and premium.** N-PORT gives net assets and no share count, so it gives no net asset value per
   share. The user can give it: `--nav X --nav-date D2` (D2 on or before D). The premium is then close(D2) / X - 1.
   Without both, or with no close of D2, the output says "not known" and why. No input of a model is from the price of
   the fund.
10. **Label.** "A screen, not a reviewed valuation." The value has each fault of `fa dcf auto`.

## Refusals

| Case | Rule (share of net assets at the report date) |
|---|---|
| No report public on D | no N-PORT of the series (a commodity trust files none) |
| Leveraged fund | long lines that are not cash and not derivative above 105% |
| Fund that writes options | market value of the written options above 0.1% (added after a review) |
| Derivatives and short positions | notional of the derivatives (else their value) plus the short lines above 5% |
| Bond, loan, private or commodity fund | long lines that are not equity, cash or derivative above 10% |
| Not an equity fund | equity lines below 50% |

The limits 0.1%, 105%, 5%, 10% and 50% are judgements (record A-054).
An option line gives no notional amount, so the 5% limit does not see a covered-call fund. The market value is used and
not contracts x multiplier x strike: no option report is in the cache, so the meaning of the fields for the size of a
contract is not verified. An index fund that holds futures for its cash is far
below 5%.

## Test of acceptance

- Fixed answers on synthetic data (see the tests in `rust/src/dcf/fund_value_tests.rs`).
- A real S&P 500 ETF (SPY if the SEC fund ticker file has it, else IVV) against the sum of the S&P 500 models of
  `fa dcf screen`, with the reasons of the difference. And URA.
