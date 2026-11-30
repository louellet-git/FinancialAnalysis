# Two Values for a Stock: Design

*The internal value and the mark-to-market value from one engine and one set of company inputs: what they measure, how a price request uses them, how we test them, and the cost. Nothing is built before this page is fixed.*

Background: you asked for two values for each stock: our internal value and a mark-to-market value, as the two ends
of a band. Each price request uses the engine with the newest filing, rate and price, on one page.

**The design in one sentence.** For a stock, our engine makes one model from the newest data. It gives the value two
times: with our own equity risk premium (4.41%: the **internal value**), and with the premium at which the median
S&P 500 company, without this stock, is worth its price on that day (the **mark-to-market value**). The price is then
placed in the band. The order of the two values depends on the market premium against 4.41%: today (2.83%) the
internal value is the lower one; with a market premium above 4.41% it is the higher one. The page says which is which.

**Table 1: The five decisions and their reasons.**
See: no decision uses the price of the stock itself.

| Decision | The choice | The reason |
|---|---|---|
| 1. Measure | The value at the means for both (each parameter at its mean, no random part); our P10 to P90 as one more line | The market premium is defined on this measure (median value / price = 1), so the median stock has a mark-to-market value equal to its price. On the P50 it is below its price |
| 2. Group of the premium | The whole S&P 500 list, without the stock itself; the sector is context only | A sector premium makes each sector worth its price, so a sector fall (the chips, week to 2026-11-20) cannot show. A sector or an industry of 11 to 40 names moves with one name |
| 3. Date rule | The premium of the price date, in the same run: the same engine, facts, closes (a stale close is out) and curve. About 40 seconds | The premium moves with the engine: on the closes of 2026-11-20 the engine of 2026-11-25 gives 2.83%, the engine of that day gave 2.32% |
| 4. Output, 5. Test | Table 2; Table 3 (the pass rule is fixed now) | |

**Table 2: The output for one ticker (one page).**
See: the position says where the price is between the two values.

| Line | Content |
|---|---|
| The two values and the price | Internal value; mark-to-market value; price; the date, the filing, the engine and store commits |
| Position in the band | (price - the lower value) / (the higher value - the lower value), with the name of each. Below 0: the price is below both values. 0 to 1: between them. Above 1: above both |
| The stock against the list | Mark-to-market value / price (1.0 = the median S&P 500 stock), and the median of the same ratio in its sector |
| The premium | The market premium of the day, and its place in its last 52 weeks (the weekly series) |

**Table 3: The test, with the pass rule written before the first run.**
See: the market premium is common to all stocks, so the test scores the stock against the list.

| Item | Rule |
|---|---|
| Data | Point in time, as `fa dcf returns`: for each company and fiscal year, the date 100 days after the year end; the facts, closes and curve of that date; the premium of the list without the company. Base years 2014 to 2024. Label "not blind" |
| Score | The rank correlation of mark-to-market value / price with the 1-year return less the median return of the list, each year; the mean over the years and its standard error (the years are the clusters) |
| Pass | The mean is above 0 and at least 2 standard errors. The position in the band is reported, not scored. A pass is "consistent with" and does not lift "No trades until T1 passes" |
| Expected | Near 0: the same test on our value / price found no stock edge (pull request 136). The test is to know, not to pass |
| Before the run | The rank correlation of the two ratios (mark-to-market value / price and internal value / price) for 3 base years. If it is above 0.95, the ranks are almost the same as in pull request 136, and the test waits |

**Rule of section 6 of the standards.** The mark-to-market value is a measurement: its premium comes from the prices
of the list. It never becomes an input of the internal value, of the T1 test, or of a model choice.

**Table 4: The size (USD of session cost; my share of this week is about 246 USD).**
See: the total is more than one week of my share, so the parts go in sequence.

| Part | Size |
|---|---:|
| This design page and its check | 8 |
| B. The correction of the middle of the model (T1; both values depend on it) | 95 to 150 |
| C. One command for both values, the one page, tests, one gate | 40 to 60 |
| The test of Table 3: an option of `fa dcf returns`, one run, one statistics gate | 30 to 45 |
| **Total** | **175 to 265** |

Status: a design only; no code. The weekly run of Technology stores what the test needs (its message has the list).
