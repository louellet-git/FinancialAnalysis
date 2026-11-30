# Model: design of the option insurer (chain row I1)

Updated: 2026-11-30. Commit: not yet made. Ticket: `PLANNING/board/T-20261130-insurer-design.md`.

WARNING: each premium, claim and cost in this page is a model price, or a measurement on closes or on
indicative quotes. None is a tradable price. The page gives a design and a scale (design capital 200,000 USD).
Nothing assumes real money. Quality and Risk owns the capital standard and the risk appetite (I2): the
tables give a range of appetites, not a choice. The repo sends no order to a broker.

## 1. What the page answers
A person writes option contracts and receives the premium, like an insurer. This page gives: the product, the
book (lines, tenors, strikes, limits), the expected result of a normal year, and the loss in the catastrophe
scenarios. A paper record cannot show a rare large claim. So the capital comes from the scenarios (section 7).

## 2. Sources and labels
| Key | Source | Label |
|---|---|---|
| CAT | `analysis/macro/calendar/catastrophes.csv` (version 2026-11-30; 13 SPY events, price only) | history |
| CL | `analysis/macro/calendar/crash_lines.csv` (X2; price only; sector rows from 2018, equal weight of today's S&P 500 members) | history |
| VM | `analysis/macro/calendar/variance_margin.csv` (X3; VIX less realised volatility; 403 months, 1993-02 to 2026-10; look-ahead notes in its header) | history |
| SIM | The one-time awk command of section 12, on the store files `trading/SPY_1d.csv` and `trading/_IRX_1d.csv`, and each person's own local copy of the Cboe file `VIX_History.csv` (run time only; it is not in the store; aggregates only; no VIX value of a single date is on this page) | model price on real SPY closes |
| PC | `fa trade pricecheck --from 2024-02-01 --to 2026-11-27 --underlying SPY` (binary of branch `claude/quant-pricer-q1`, commit 3a26179, run 2026-11-30, no request) | model against Alpaca bar closes |
| ALP | Alpaca (feed of our plan, probably indicative), requests of 2026-11-30 (section 5) | indicative, not OPRA |
| PX | The fixed pricer of Q1 (B1 to B4): `rust/src/trading/pricing.rs` of that branch; A-140, A-141, A-146 | model |

Pricer in force for the model price of a leg (PX): Black-Scholes-Merton with dividend yield 1.04% (SPY);
ATM volatility = VIX x 0.95; skew multiplier 1 - 0.12 z + 0.03 z^2 (A-141), z = ln(K/S) / (ATM sqrt(T)),
limited 0.6 to 2.5; 24 sessions = 24/252 year (A-146); rate = ^IRX of the day; half-spread =
clip(0.5% of mid, 0.01, 0.05) USD per leg (A-142); fee 0.65 USD per contract per side (A-143).
The Q1 branch is not on main. This page waits for Q1 on main (row I1).

## 3. The nine points
| # | Insurer term | In our terms |
|---|---|---|
| 1 Product | A policy covers a loss of the buyer. The insurer takes the premium and pays the claim. A reinsurer caps the claim. | SPY put credit spread: short put (the policy) and a long put further out, same expiry (the reinsurance). Both legs in ONE order (6f). The buyer of our short put is the market: mostly a holder who hedges a fall. The buyer pays because the loss is certain to be small and the cover is a hedge. We do not choose the buyer. SPY first (K/S 0.95, 35 days, width 2% of the price). |
| 2 Pricing | Premium = expected claims (real-world measure) + risk load + expenses. | Premium = credit of the spread (market). Expected claims = mean payoff of the spread on real SPY paths (SIM). Risk load and margin = credit less claims less costs. The margin comes from the variance risk premium (VM: VIX above realised volatility in 83.9% of 403 months, median 4.29 points) and from the skew (the short put sits on the steeper part). It is thin when VIX is low (table 7.3). Rule not to write: section 8. |
| 3 Reserves | Unearned premium (UPR) and a reserve for claims, marked each day. | UPR = credit x remaining variance time / total time. Claim reserve = cost to close (short put ask less long put bid, as in 6f; the width if a quote is missing) less UPR, floor 0. Equity = cash + premium received - sum of the cost to close. Marked each day by code. |
| 4 Capital | Capital for a 1-in-200 year and for named stress events. A rule stops new business at a low capital ratio. | The worst case of the book is the sum of the largest losses of its spreads: SL = sum of (width - credit) x 100. Capital ratio R = equity / SL. R starts at 1/A (A = appetite). A 34-year paper sample cannot give a 1-in-200 loss, so the stress events set the capital (section 7.2). Rule to stop: section 8 (for I2). |
| 5 Reinsurance | The reinsurer pays above a limit. The insurer pays a ceded premium. | The long put. Its cost is large: section 6. It turns an unlimited loss (stock to zero: short strike x 100 = 69,400 USD for one SPY spread) into the width less the credit (about 1,290 USD). |
| 6 Accumulation | All policies on one index pay in the same crash. | All equity lines lose together (section 7.2: 12 of 13 SPY events take the full loss of a K/S 0.95 spread; 54 of 66 sector cells fell 5% or more). A tenor ladder does not reduce SL: every rung lost in the same fall. Names do not diversify in a crash. |
| 7 Reporting | Premium written and earned, claims, loss ratio, combined ratio, capital ratio. | Each day by code, each week in the scorecard (G3). Premium written = credit x 100 x contracts at entry. Earned = UPR run-off. Claims = loss at close or at expiry. Loss ratio = claims / earned. Expense ratio = (fees + bid/ask cost) / earned. Combined = sum of the two. Capital ratio R. Benchmarks: SPY total return and cash (^IRX). |
| 8 Evidence | A loss history and a stress test. | Here: SIM on 34 years of real SPY closes with model prices (design measure, not the I4 backtest). I4: the Technology harness, Alpaca bars from 2024-02 (label: Alpaca historical bars, feed of our plan, probably indicative) and model prices for older crashes (CAT). The paper record shows only that the daily business runs as priced. |
| 9 Envelope | The licence: what the company may write. | One SPY put credit spread, 1 contract, maximum loss = (width - credit) x 100, inside the cash (control 6f, I3; two-leg order code follows G3). `trading/algo/envelope.toml` today has `multi_leg = false` and `max_contracts = 1`: the book needs later changes (section 9). |

## 4. The book
Form of a spread on every line: put credit spread. Short put at delta about -0.17, long put at delta about -0.10,
same expiry (conventions, not fitted: the SPY case K/S 0.95 and 0.93 at VIX 17, model price). No naked put.
A single-leg short is never written.

Delta of the model at S = 730.20, 24 sessions (model price, SIM functions):
| K/S | delta at a VIX input of 17 | delta at a VIX input of 24.6 (a scenario input, no date) |
|---|---|---|
| 0.97 | -0.259 | -0.316 |
| 0.95 | -0.166 | -0.234 |
| 0.92 | -0.084 | -0.145 |
| 0.90 | -0.055 | -0.104 |
| 0.85 | -0.024 | -0.048 |

Tenor ladder: a new spread 35 days to expiry (inside 7 to 45 days of 6d). Index lines: one new rung a week,
5 rungs open (7 to 35 days left). Other lines: one new rung a month. A rung is held to the close of 6f (12:00
New York on the day before expiry). A single company: no expiry across its earnings date (`fa earnings calendar`).

| Line | Underlyings | Short strike | Width | Tenor | Share of the loss budget (limit) | Opens when |
|---|---|---|---|---|---|---|
| Index | SPY (first); QQQ | delta -0.17 | long at delta -0.10 (SPY: 2% of S, about 15 USD) | weekly ladder | SPY 40%, QQQ 10%; index lines together at most 50% | SPY: first policy 6f. QQQ: data gate passes (section 5); X4: a second index gives little diversification, so it shares the budget of SPY |
| Sector funds | 11 SPDR funds (XLK XLF XLE XLV XLY XLP XLI XLU XLB XLRE XLC) | delta -0.17 | delta -0.10 | monthly | all together 20%, each 4% | no fund passes the data gate today |
| Single companies by industry | at most 1 name for each GICS sector | delta -0.17 | delta -0.10 | monthly, no earnings date inside | all together 20%, each 2% | only a name that passes the data gate; earnings gaps are not in any number of this page |
| Rates | TLT | delta -0.17 | delta -0.10 | monthly | 5% | not now: no variance margin of TLT is on main; gate fails (4 contracts pass) |
| Gold | GLD | delta -0.17 | delta -0.10 | monthly | 5% | the gate passes; the variance margin of gold is not on main (X4: a local run waits for the store access of Economics) |
| Oil | USO | none | none | none | 0% | does not belong: oil fell with the stock market (CL) |

The limits are shares of the loss budget A x capital (conventions for Quality, not fitted). All lines count
in one sum: SL <= A x capital. The cap is on the sum, so the loss with all lines hit together cannot exceed the budget.

Which lines belong (the only lines that are not one risk with the stock market). CL, window peak to trough,
13 SPY events unless noted; price only:
| Line | Result in the equity crashes | Rows |
|---|---|---|
| TLT proxy (30-year zero from the GSW curve; a model price) | up in 10 of 13 events (up to +73%); down in 3: 2018-02 -6.5%, 2022 -43.6%, 2025-04 -2.6% | 13 |
| GLD | up in 2 of 6 events, down in 4: 2026-11 -15.5%, 2022 -7.3%, 2020-03 -3.6%, 2018-02 -2.4%; up in 2018-Q4 (+5.0%) and 2025-04 (+1.6%) | 6 |
| Gold (World Bank monthly average; a lower bound of the move) | -8.4% in 2022; at most -6.8% elsewhere | 11 |
| Oil (World Bank monthly average) | down in 9 of 11 events, 7 of them -10% or worse (2007-2009 -43.2%, 2020-03 -39.6%) | 11 |
Result: TLT and GLD are other risks than the stock market in most crashes. Their own bad case is a rate rise
(TLT 2022) or a gold fall; no number on main gives their variance margin. Oil is not a different risk in a
demand crash. For a single company, CL has only the equal-weight sector baskets (no single name): a single
company can fall more than its sector.

## 5. Data coverage in the Alpaca history (before a line enters)
Source: ALP, requests of 2026-11-30 (about 10:55 New York, market open). Puts with expiry 2026-12-14 to
2027-01-15 and strike 0.93 to 0.97 of the stock price (the band of the short leg). OI = open interest of
2026-11-25 (field of the contract list). The spread is the latest indicative quote (ask less bid) as a share of
the mid; a quote with no bid counts as no quote. "Days" = the median, over 5 sampled puts (K/S 0.97, 0.95, 0.93,
0.90, 0.85; expiry 2026-12-18), of the days with a daily bar among 41 sessions (2026-10-01 to 2026-11-27): a bar
exists only for a day with a trade in the feed. Gate (a convention, not fitted; it uses the tests of control 6c):
at least 10 puts in the band with OI >= 500 and a spread <= 10% of the mid, and at least 30 days of 41.

| Und. | Puts in band | Median OI | OI >= 500 | Median spread % of mid | Spread <= 10% | Both | Days of 41 (median) | Days (lowest of 5) | Gate |
|---|---|---|---|---|---|---|---|---|---|
| AAPL | 21 | 396 | 9 | 8.5 | 15 | 9 | 41 | 4 | no |
| AMZN | 14 | 318 | 5 | 4.7 | 11 | 5 | 41 | 4 | no |
| CAT | 25 | 47 | 5 | 17.0 | 8 | 4 | 35 | 2 | no |
| GLD | 66 | 13 | 12 | 3.8 | 64 | 12 | 31 | 4 | yes |
| JNJ | 15 | 43 | 2 | 28.8 | 1 | 1 | 4 | 1 | no |
| JPM | 13 | 114 | 3 | 6.5 | 7 | 3 | 41 | 4 | no |
| KO | 19 | 75 | 4 | 17.5 | 5 | 3 | 4 | 2 | no |
| NEE | 13 | 10 | 3 | 91.9 | 1 | 1 | 3 | 2 | no |
| QQQ | 101 | 5 | 23 | 1.6 | 101 | 23 | 34 | 4 | yes |
| SPY | 102 | 297 | 45 | 1.9 | 102 | 45 | 41 | 41 | yes |
| TLT | 28 | 362 | 14 | 16.7 | 7 | 4 | 26 | 2 | no |
| USO | 33 | 85 | 8 | 11.2 | 12 | 6 | 36 | 33 | no |
| XLB | 20 | 1 | 4 | 107.9 | 0 | 0 | 0 | 0 | no |
| XLC | 20 | 0 | 0 | 87.1 | 0 | 0 | 1 | 0 | no |
| XLE | 25 | 81 | 6 | 22.5 | 4 | 3 | 4 | 3 | no |
| XLF | 26 | 205 | 9 | 28.6 | 4 | 1 | 39 | 35 | no |
| XLI | 39 | 41 | 14 | 38.7 | 0 | 0 | 31 | 17 | no |
| XLK | 35 | 15 | 6 | 23.8 | 5 | 1 | 15 | 3 | no |
| XLP | 34 | 67 | 11 | 31.6 | 7 | 6 | 28 | 3 | no |
| XLRE | 4 | 85 | 1 | 164.8 | 0 | 0 | 7 | 0 | no |
| XLU | 20 | 42 | 9 | 28.6 | 2 | 2 | 38 | 23 | no |
| XLV | 41 | 12 | 3 | 50.0 | 1 | 1 | 4 | 0 | no |
| XLY | 29 | 2 | 6 | 47.2 | 0 | 0 | 3 | 1 | no |
| XOM | 7 | 70 | 2 | 4.8 | 5 | 2 | 40 | 4 | no |

Reading:
- Pass: SPY, QQQ, GLD. Close: AAPL (9 of 10 puts). All other 20 lines fail today: the 11 sector funds have a
  median spread of 22% to 165% of the mid and 0 to 6 puts pass both tests; most single companies have OI below 500.
- The OI figure of GLD and QQQ has a low median because the band holds many strikes with no open interest; the
  count of puts with OI >= 500 is the figure that matters (12 and 23).
- The feed is indicative: a quote of the real book can be tighter. A sector fund can pass later on a real quote.
- The bar rows have 2 patterns: a put with a bar on 31 to 41 days, or on 0 to 4 days. The count is of 5 puts a line.
- Requests: 99 of the 150 allowed, at most 1 a second, on 2026-11-30: 1 refused (401, wrong header), 1 test of the
  contract list, 1 stock snapshot (IEX, for the prices), 24 contract lists, 24 option snapshots (indicative), 24 bar
  requests refused (400, the parameter `feed` is not allowed), 24 bar requests accepted. Raw replies: `/tmp` only.
- GLD fell 15.5% in 2026-11 against SPY -11.5% (CL): the gold line is not safe in a fall of the stock market.
- Alpaca gives no past bid and ask. A past spread cannot be measured. Q1 measured closes only (section 6.3).

## 6. The spread, in USD for one spread (100 shares)
### 6.1 Unit economics, SPY, K/S 0.95, width 2% (14.6 USD), 24 sessions (SIM; model price; S = 730.20)
Mean over 8,483 daily windows, 1993-01-29 to 2026-10, price only. Windows overlap (24 of 25 days): the count of
independent windows is about 350.
| Item | USD |
|---|---|
| Short put premium (model price) | 584 |
| Short put claim, mean payoff on real SPY paths | 263 |
| Long put cost (the reinsurance, model price) | 402 |
| Long put recovery, mean payoff | 159 |
| Reinsurance cost net of recovery | 244 (76% of the short margin 321) |
| Credit of the spread (mid) | 181.5 (12.4% of the width) |
| Expected claim of the spread | 104.5 (loss ratio 57.6%) |
| Cost, model rule (A-142, A-143, exit when in the money) | 6.3 |
| Net result, model cost | 70.6 |
| Cost with the Alpaca spread (median 0.11 USD a put in the band, ALP: entry 11.0 + fee 1.30 + exit 9.5% x 11.0) | 13.35 (expense ratio 7.4%) |
| Net result per spread and roll, Alpaca cost | 63.6 (combined ratio 65.0%) |
| Windows with any loss / with the full loss | 9.5% / 5.3% |
| Maximum loss (width - credit - entry crossing) | about 1,290 |
The reinsurance costs 3 of 4 USD of the margin of the short put. It buys the cap of the loss (section 7.2).

### 6.2 The strike and width grid (SIM; model cost; USD per spread and roll; S = 730.20)
Per roll = 24 sessions, 10.5 rolls a year. Median year and worst year are per open spread, sum of rolls
(calendar years 1993 to 2026, 34 years). Add 7.0 USD to the cost for the Alpaca spread (section 6.1).
| K/S | Width | Credit | Claim | Cost | Net | Any loss | Full loss | Median year | Worst year | Negative years of 34 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.97 | 0.7% (5.1 USD) | 114.7 | 77.3 | 9.2 | 28.2 | 16.6% | 13.7% | 472 | -1,096 | 8 |
| 0.97 | 2% | 285.1 | 186.4 | 8.5 | 90.2 | 16.6% | 9.5% | 1,533 | -2,581 | 8 |
| 0.97 | 5% | 531.2 | 324.6 | 7.5 | 199.1 | 16.6% | 4.0% | 3,045 | -4,941 | 7 |
| 0.95 | 0.7% | 73.0 | 43.8 | 6.8 | 22.4 | 9.5% | 7.7% | 361 | -855 | 7 |
| 0.95 | 2% | 181.5 | 104.5 | 6.3 | 70.6 | 9.5% | 5.3% | 1,048 | -1,906 | 7 |
| 0.95 | 5% | 340.1 | 183.1 | 5.8 | 151.3 | 9.5% | 2.3% | 2,072 | -3,247 | 4 |
| 0.92 | 0.7% | 37.6 | 18.6 | 4.9 | 14.1 | 4.0% | 3.3% | 171 | -374 | 4 |
| 0.92 | 2% | 94.0 | 44.9 | 4.7 | 44.5 | 4.0% | 2.3% | 496 | -847 | 4 |
| 0.92 | 5% | 178.7 | 80.7 | 4.4 | 93.6 | 4.0% | 1.1% | 946 | -1,536 | 3 |
| 0.90 | 0.7% | 24.6 | 10.9 | 4.2 | 9.5 | 2.3% | 2.0% | 97 | -239 | 4 |
| 0.90 | 2% | 61.9 | 26.9 | 4.1 | 31.0 | 2.3% | 1.4% | 288 | -515 | 3 |
| 0.90 | 5% | 118.8 | 48.6 | 4.0 | 66.3 | 2.3% | 0.7% | 567 | -1,211 | 2 |
| 0.85 | 0.7% | 9.2 | 3.5 | 3.6 | 2.2 | 0.7% | 0.6% | 16 | -203 | 14 |
| 0.85 | 2% | 23.8 | 9.3 | 3.6 | 10.9 | 0.7% | 0.6% | 89 | -516 | 4 |
| 0.85 | 5% | 49.5 | 18.3 | 3.5 | 27.6 | 0.7% | 0.3% | 212 | -1,125 | 2 |
Rows with a net near 0 (K/S 0.85, narrow) have a median year below the cost of the model error. The width of a
spread on a narrow strike is cheap in loss, but the credit is below the model error. K/S 0.95, 2% is the case of
the book below. K/S 0.97 with 5 USD (0.7%) is the first policy (3% below the price, width 5 USD: 6f).
The 7 negative years of K/S 0.95, 2%: 2001, 2002, 2007, 2008, 2015, 2018, 2022 (worst 2008: -1,906). 2020 is a
positive year (+1,248): the spreads written after the fall earned more than the spreads of February lost.
The leaderboard bots s10 and s11 (`trading/research/`, old pricer, 1 USD spreads, 2,000 USD account) lost
money on model prices; the s11 note shows the cost, not the premium, as the cause (spreads and fees off: +98%).
A narrow spread pays the same cost for less credit. This is why the book uses a width of 2% of the price.

### 6.3 Model-error band of the premium
| Measure | Value | Source |
|---|---|---|
| Model less Alpaca bar close, all SPY options, vol points: mean / spread (sd) | +0.08 / 2.35 | PC, row ALL: `ALL 3889 +7.8 -1.1 72.2 +0.011 0.493 5 +0.08 2.35 2981` |
| Mean absolute gap of an option, USD | 0.493 (all); 0.255 (puts K/S 0.95-0.98); 0.200 (puts K/S 0.90-0.95) | PC rows ALL, put 0.95-0.98, put 0.90-0.95 |
| Puts K/S 0.95-0.98: vol points mean / sd | -0.31 / 1.72 (n = 645) | PC |
| Puts K/S 0.90-0.95: vol points mean / sd | -0.15 / 2.36 (n = 417) | PC |
| Puts K/S 0.85-0.90 (deep): vol points mean / sd | -1.65 / 4.81 (n = 98): the model is too low | PC |
| Bar closes inside the model bid and ask | 5% | PC, column in-sprd% |
| Compared / dropped bars | 3,889 compared; 3,302 dropped (798 range, 26 no input, 1,116 volume < 10, 1,114 close < 0.10, 248 stale) | PC |

Effect on the credit of the SPY K/S 0.95, 2% spread (SIM, both legs +2.35 vol points, or -2.35 vol points):
credit 181.5 -> 213.0 (+31.5) or 148.8 (-32.7) USD. This is +-17% of the credit and +-50% of the net result.
Opposite errors on the two legs (short leg -2.35, long leg +2.35) give a credit of -60.5 USD: the credit is
gone. Adjacent strikes have errors that move together, so this bound is far. PC measured the error of one strike
at a time, not of a spread: the error of the SPREAD (the slope between 2 strikes) is not measured. For the first
policy (K/S 0.97, 5 USD) the same shift gives credit 114.7 -> 126.6 or 100.7 (+-12), as large as its net result.
All bars are closes of the last trade, not a quote. PC says it measures the gap to the bar, not to the market.

### 6.4 When the premium is thin (the underwriting cycle)
SIM, K/S 0.95, 2%, model cost, by the VIX close of the day of writing (fixed round bins, not fitted; no look-ahead:
the VIX is known at the writing). USD per spread and roll.
| VIX bin | Windows | Credit | Credit / width | Claim | Net | Any loss | Full loss |
|---|---|---|---|---|---|---|---|
| below 13 | 1,533 | 73.3 | 5.0% | 27.7 | 42.2 | 3.1% | 1.0% |
| 13 to 17 | 2,431 | 123.4 | 8.4% | 46.4 | 73.1 | 5.1% | 2.1% |
| 17 to 22 | 2,115 | 190.9 | 13.1% | 156.3 | 28.2 | 14.4% | 7.8% |
| 22 to 30 | 1,699 | 265.8 | 18.2% | 159.1 | 96.9 | 13.3% | 8.5% |
| 30 and above | 705 | 385.9 | 26.4% | 185.2 | 187.9 | 15.2% | 10.4% |
VM (X3): the margin VIX less realised volatility is positive in the median of every VIX fifth (median 3.19 points
in the lowest fifth, 6.88 in the highest); the share of months with a loss over 2 times the median is 2.5% in
the lowest fifth and 6.2% in the highest. The fifth cuts of VM use the whole sample (look-ahead): use them to
describe, not to write a rule. The bin 17 to 22 holds the start of 2000 and of 2007: the premium looked normal
before those falls. The VIX does not warn.

## 7. The two numbers at 200,000 USD
Design: SPY K/S 0.95, width 2%, 35 days, 10.5 rolls a year for one open spread. All lines have the same ratio of
result to SL as the SPY spread. This is NOT measured for any other line (no variance margin of a sector, a single
company, TLT or GLD is on main; X4). Cash earns about 4.1% (^IRX 4.145% on 2026-11-18); it is NOT in the table.

### 7.1 (a) The expected result of a normal year
Per appetite A = SL / capital. The number of spreads n = floor(A x 200,000 / 1,290). SIM, model price on real
SPY paths, Alpaca spread cost. "Mean" = mean of all windows. "Median year" = median of the 34 calendar years.
| | A = 10% | A = 20% | A = 30% |
|---|---|---|---|
| Open spreads n (SPY, K/S 0.95, 2%) | 15 | 31 | 46 |
| SL, the sum of the largest losses (USD; % of capital) | 19,348 (9.7%) | 39,987 (20.0%) | 59,335 (29.7%) |
| Premium of the short legs a year (USD; % of capital) | 91,980 (46.0%) | 190,092 (95.0%) | 282,072 (141.0%) |
| Reinsurance cost a year, long legs | -63,315 | -130,851 | -194,166 |
| Premium a year, credit of the spreads (% of capital) | 28,586 (14.3%) | 59,078 (29.5%) | 87,664 (43.8%) |
| Expected claims, net of the recovery of the long legs | -16,462 | -34,021 | -50,483 |
| Fees and bid/ask cost (Alpaca) | -2,102 | -4,344 | -6,446 |
| Expected result, mean (% of capital) | 10,023 (5.0%) | 20,713 (10.4%) | 30,736 (15.4%) |
| Median year (% of capital) | 14,617 (7.3%) | 30,208 (15.1%) | 44,825 (22.4%) |
| Mean of the Alpaca period 2024-02 to 2026-10 (679 windows) | 14,190 (7.1%) | 29,326 (14.7%) | 43,516 (21.8%) |
| Model-error band on the mean, both legs +-2.35 vol points | +-5,040 (+-2.5%) | +-10,416 (+-5.2%) | +-15,456 (+-7.7%) |
| Worst calendar year of the sample (2008) | -29,693 (-14.8%) | -61,366 (-30.7%) | -91,059 (-45.5%) |
Check of the sum: 28,586 - 16,462 - 2,102 = 10,022 (rounding).
Windows by year overlap, and 34 years hold 2 deep falls (2000-2002, 2007-2009): the mean is one history, not a forecast.

Plain words on the return after costs:
- At A = 10% the expected result is 5.0% of capital a year above the cash yield (the book holds its cash, and the
  table does not count the cash yield), with a model band of +-2.5%, and the worst year is -14.8%. The band of the
  model error is half of the result. This is small for the risk.
- At A = 20% and 30% the mean is 10.4% and 15.4%. The worst year is -30.7% and -45.5%. The loss in a catastrophe
  is 20% and 30% by design (7.2). The ratio of mean to worst year stays near 1 to 3.
- The reinsurance leg takes 76% of the margin of the short put. A book with no long leg is not defined-risk.
- If the credit is 17% lower than the model (the band), the mean falls to 2.5%, 5.2% and 7.7% of capital.
- Control 6f as written (the cash covers the assignment of each short put: 69,369 USD for a SPY K/S 0.95 put)
  carries 2 SPY spreads at 200,000 USD. Then SL = 2,580 USD (1.3%) and the mean result is about 1,340 USD
  (0.7% of capital), less than the cash interest of 8,300 USD. The book of this page needs the margin of a
  defined-risk spread instead of the cash for the assignment (question 2 for I2).
- First policy (SPY, K/S 0.97, width 5 USD, one spread open, 10.5 rolls): credit 114.7, claim 77.3, Alpaca cost
  13.35, net 24.0 a roll: about 252 USD a year (0.13% of capital; median year about 429; worst year about
  -1,139). The model error (+-12 a roll) is as large as the result. It tests the pipe. It is not income.

### 7.2 (b) The loss in the catastrophe scenarios, all equity lines hit together
CAT: loss of one SPY spread, K/S 0.95, 2% width, as a share of its maximum loss. S at the expiry = 1 + the lower
of the worst 21-day and 45-day fall of the episode (CAT columns `worst_21d_pct`, `worst_45d_pct`; the fall that ends
up to 21 days after the trough). Bound: every open rung is open at the start of the fall and sees that fall.
| Event | Deepest 21/45-day fall | Share of the maximum loss, K/S 0.95 | K/S 0.97 | K/S 0.92 | K/S 0.90 | K/S 0.85 |
|---|---|---|---|---|---|---|
| 1987-10 (Dow, one day -22.6%; no SPY row) | -22.6% in 1 day | 100% | 100% | 100% | 100% | 100% |
| 1997-10 | -7.7% | 100% | 100% | 0% | 0% | 0% |
| 1998-LTCM | -15.6% | 100% | 100% | 100% | 100% | 30% |
| 2000-2002 | -27.9% | 100% | 100% | 100% | 100% | 100% |
| 2007-2009 | -37.2% | 100% | 100% | 100% | 100% | 100% |
| 2010-05-flash | -15.4% | 100% | 100% | 100% | 100% | 20% |
| 2011-08 | -16.5% | 100% | 100% | 100% | 100% | 75% |
| 2015-08 | -11.6% | 100% | 100% | 100% | 80% | 0% |
| 2018-02 | -6.2% | 60% | 100% | 0% | 0% | 0% |
| 2018-Q4 | -15.2% | 100% | 100% | 100% | 100% | 10% |
| 2020-03 | -33.1% | 100% | 100% | 100% | 100% | 100% |
| 2022 | -17.5% | 100% | 100% | 100% | 100% | 100% |
| 2025-04 | -16.9% | 100% | 100% | 100% | 100% | 95% |
| 2026-11 (open; values provisional) | -9.7% | 100% | 100% | 85% | 0% | 0% |
Counts for the 13 SPY events with a daily row (1987 not in the count), width 2%: full loss at K/S 0.97: 13;
0.95: 12 (1 of 60%); 0.92: 10 (1 partial); 0.90: 9 (1 partial); 0.85: 4 (5 partial). Computed from CAT with the
formula (K/S - S_end/S0) / 0.02, limited to 0 and 1. A fall of 6% or more in 35 days has happened in each of the 13 events.

Result: for defined-risk spreads, the loss of the book in a catastrophe is SL = the sum of the largest losses of
its spreads: 19.3k, 40.0k and 59.3k USD (9.7%, 20.0%, 29.7% of 200,000 USD). The count of full losses (12 of 13
at K/S 0.95) says that a design must expect SL, not a part. A strike far out (K/S 0.85) loses full in 4 of 13 events
and earns 13% of the credit (23.8 against 181.5 USD). SL sizes the book: n = A x capital / 1,290 USD.
- The loss of a fall that goes on (2008) comes again after the rewrite: the worst year is 1.5 x SL (-1,906 / 1,290).
  Quality: define A on SL, or on 1.5 x SL (question 1).
- All lines: sectors. CL: of 66 sector cells (6 events x 11 sectors, peak to trough) 54 fell 5% or more, 43 fell 10% or
  more, 24 fell 20% or more; 41 fell less than SPY; 7 rose (see CL). In 2020-03 all 11 sectors fell 23% or more. A
  single company moves more than its sector basket (no single name is in CL).
- SL counts every line at the full loss. So the table of lines (section 4) splits one budget: the loss with all
  equity lines hit together is SL, and it does not depend on the split.
- Gap: a loss cannot exceed width less credit while both legs are open. A stop inside the day (CAT `worst_1d_low_pct`
  down to -11.9% on 2020-03-16) cannot lose more than SL. The risk outside SL: an assignment before the expiry (the
  short put is exercised, the long put stays), a one-leg fill (6f stops), a quote that is missing at the close
  (marked at the width), and a halt.
- Number of spreads by line, A = 20% (40,000 USD), if each line were open. The largest loss L of a spread is 1.77% of
  its notional (S x 100) in the SPY case (1,290 / 73,020). This ratio is a model value and is NOT measured for other
  lines: a line with more volatility has a wider spread by delta, so its L is larger. SPY 12 spreads (S 730; L 1,290);
  QQQ 3 (S 657); each of the 11 sector funds 2 to 9 (S 44 to 183; L 78 to 325; about 54 in all); a single company 1 to 5
  (S 84 to 356; a name with L above its limit cannot enter: CAT, S 578, L about 1,020 against 800); TLT 14 (S 81);
  GLD 3 (S 333). In all about 100 spreads on 24 lines, if every line passed the gate. Today 3 lines pass (SPY, QQQ,
  GLD): they carry at most 55% of the budget. A = 20% then means SPY 12, QQQ 3, GLD 3: 18 spreads, SL about 20,700 USD
  (10.4% of capital).

## 8. Reserves, capital ratio and rules (for I2; conventions, not fitted)
| Item | Proposal |
|---|---|
| Capital ratio | R = equity / SL. At start R = 10, 5, 3.3 for A = 10%, 20%, 30%. |
| No new spread | if SL after the new spread > A x equity. After a loss the book shrinks without a person. Not simulated. |
| Rule not to write | if the natural credit < 3 x the parallel model error of the credit (3 x 32 = about 96 USD for K/S 0.95, 2%). In the table of 6.4 this stops the bin VIX below 13 (credit 73). |
| Unearned premium | credit x remaining variance time / total time. |
| Claim reserve | cost to close less UPR, floor 0. Marked each day (6f mark). |
| Stop of the line | proposal: a line stops after 2 full losses in 60 days (a convention). |
| Report | section 3, point 7. A combined ratio of the SIM mean is 65% (6.1): it is a model result on one history. |

## 9. The path
| Step | What | Gate |
|---|---|---|
| 1 | The first policy: one SPY put credit spread, 1 contract, K at least 3% below the price, width at most 5 USD, 7 to 45 days (6f). | I3 decided; code of 6f and its tests; the envelope with the spread keys; control 0 records; the Alpaca terms noted |
| 2 | I2: capital and reserving standards and the risk appetite A. | Quality and Risk |
| 3 | I4: the backtest of the insurer. Alpaca bars from 2024-02 and model prices for older crashes, with the gap between model and real prices. | I1 on main, I3, B3, X1 |
| 4 | S4: the sleeve on paper, with insurer reports. | I2, I4, G3, G4 |
| 5 | I5: the envelope for the book. It needs: `multi_leg` with more than one open position, `max_contracts` above 1, more underlyings than `SPY`, a rule for the cash against SL, a weekly ladder (6f: one new spread a week, one open). | I2, I4, the first policy ran; the manual gate of Quality and Risk |
| 6 | S5: the book on paper at the design capital. | I5 |
The book of this page is not allowed today: the envelope allows one SPY spread of 1 contract.

## 10. Questions for Quality and Risk (I2)
1. Is A the loss of one cycle (SL) or the loss of the worst year (1.5 x SL)? This changes the number of spreads by 1.5.
2. Control 6f needs cash for the assignment of the short put (2 SPY spreads at 200,000 USD). Does the book count
   its margin as the maximum loss (SL), or does it keep the cash rule? Is an index option (XSP, cash settled, no
   assignment) allowed for the index line?
3. Which A: the tables give 10%, 20% and 30%. The return after cost at 10% is 5.0% of capital a year above the cash yield (+-2.5% model band).
4. The data gate of section 5 (both tests of 6c, 10 puts, 30 of 41 days). 21 of 24 lines fail today.
5. The rule not to write, the stop rule on R, and the stop of a line (section 8).
6. The model-error band: +-2.35 vol points on both legs (PC). The error of a spread is not measured.
7. Line limits 40/10/20/20/5/5/0% of the budget.
8. Early exercise of an American ETF put: only one case is in 6f. Does the book need a rule for the dividend date?

## 11. Limits
- Every premium and claim is a model price on real SPY closes. The result is a design measure. It is not the I4 backtest.
- The paper sample has few falls (2000-2002, 2007-2009, 2020, 2022). It cannot show a rare large claim. The capital
  comes from the scenarios (7.2), and 7.2 is a bound, not a path.
- Dividend yield 1.04% in all years (A-159 on the Q1 branch). The yield was higher before 2010: puts were cheaper in the model.
- ATM = VIX x 0.95 is a fit on 2024 to 2026 (B2, A-140) used for 1993 to 2023: an extrapolation. A-141 (skew) has no source.
- No past bid and ask exists (Alpaca gives closes since 2024-02). The cost of crossing is the median indicative
  spread of one morning (2026-11-30), not an average.
- Only SPY has real-path numbers. QQQ, sector funds, single companies, TLT and GLD use the SPY ratio (no variance
  margin of them is on main: X4). The X4 conclusion: a second equity index gives little diversification; a local run for
  gold and oil waits for the store access of Economics.
- The payoff of a put is on the ETF price, which drops on the ex date. The model forward uses the yield 1.04%.
- Early exercise, pin risk and an exercise cut-off are not modelled. Fees: A-143 (0.65 USD a contract) is above the live
  Alpaca fee list (no commission on ETF options; pass-through fees about 0.04 USD a contract); paper does not charge fees.
- Windows overlap; the year sums use 34 calendar years; 2026 has 10 months.
- Not reviewed by the steps of `docs/QUALITY-STANDARDS.md`.

## 12. Code and commands
| What | Path or command |
|---|---|
| Pricer | `rust/src/trading/pricing.rs` (branch `claude/quant-pricer-q1`; A-140, A-141, A-142, A-143, A-146) |
| Model against Alpaca closes | `fa trade pricecheck --from 2024-02-01 --to 2026-11-27 --underlying SPY` |
| Scenario tables | `analysis/macro/calendar/catastrophes.csv`, `crash_lines.csv`, `variance_margin.csv` |
| Alpaca requests | 99 of 150 on 2026-11-30, see the report of the ticket (contracts, snapshots, bars; raw replies in `/tmp` only) |
| SIM | the awk below; no script file in the repo |

SIM, one-time awk. Input `joined.txt`: date, SPY close, VIX close, ^IRX close (SPY and ^IRX from the store; VIX from each person's own local copy of the Cboe file, run time only).
```bash
D=data/raw   # the private data store
awk -F, 'NR>1{split($1,a," "); print a[1], $5}' $D/trading/SPY_1d.csv > spy.txt
awk -F, 'NR>1{split($1,a," "); print a[1], $5}' $D/trading/_IRX_1d.csv > irx.txt
awk -F, 'NR>1{split($1,a,"/"); print a[3]"-"a[1]"-"a[2], $5}' $VIX_FILE > vix.txt   # VIX_FILE: your own local copy of the Cboe file
awk 'FILENAME=="vix.txt"{v[$1]=$2;next} FILENAME=="irx.txt"{r[$1]=$2;next} ($1 in v){rr=($1 in r)?r[$1]:lr; if($1 in r)lr=r[$1]; print $1,$2,v[$1],rr}' vix.txt irx.txt spy.txt > joined.txt
```
```awk
# awk -f sim.awk joined.txt  (K/S list ks, widths ww as a share of S; H = 24 sessions)
function N(x,t,p,z){z=(x<0)?-x:x;t=1/(1+0.2316419*z);p=1-0.3989422804*exp(-z*z/2)*t*(0.31938153+t*(-0.356563782+t*(1.781477937+t*(-1.821255978+t*1.330274429))));return (x<0)?1-p:p}
function bsput(S,K,T,r,q,vol,sq,d1,d2){sq=vol*sqrt(T);d1=(log(S/K)+(r-q+0.5*vol*vol)*T)/sq;d2=d1-sq;return K*exp(-r*T)*N(-d2)-S*exp(-q*T)*N(-d1)}
function ivk(S,K,T,atm,dv,z,m){z=log(K/S)/(atm*sqrt(T));if(z>6)z=6;if(z<-6)z=-6;m=1-0.12*z+0.03*z*z;if(m<0.6)m=0.6;if(m>2.5)m=2.5;return atm*m+dv}
function hs(mid,S,h,lo,hi){h=0.005*mid;lo=0.01*S/730.2;hi=0.05*S/730.2;if(h<lo)h=lo;if(h>hi)h=hi;return h}
BEGIN{H=24;T=H/252;q=0.0104;S0=730.2;fee=0.013/S0;ks[1]=0.97;ks[2]=0.95;ks[3]=0.92;ks[4]=0.90;ks[5]=0.85;ww[1]=0.007;ww[2]=0.02;ww[3]=0.05}
{d[NR]=$1;S[NR]=$2;v[NR]=$3;r[NR]=$4}
END{for(i=1;i<=NR-H;i++){y=substr(d[i],1,4);s=S[i];st=S[i+H];atm=0.95*v[i]/100;rr=r[i]/100;if(rr<0)rr=0
 for(a=1;a<=5;a++)for(b=1;b<=3;b++){c=(a-1)*3+b;k1=ks[a]*s;k2=k1-ww[b]*s
  sp=bsput(s,k1,T,rr,q,ivk(s,k1,T,atm,0));lp=bsput(s,k2,T,rr,q,ivk(s,k2,T,atm,0))   # error band: dv = +-0.0235
  h1=hs(sp,s)/s;h2=hs(lp,s)/s;cm=(sp-lp)/s;claim=(st<k1)?((k1-st>ww[b]*s)?ww[b]:(k1-st)/s):0;ex=(st<k1)?(h1+h2):0
  net=cm-h1-h2-fee-claim-ex;n[c]++;sC[c]+=cm;sK[c]+=claim;sN[c]+=net;yn[c,y]++;yN[c,y]+=net}}
 for(c=1;c<=15;c++)printf "%d n=%d credit %.1f claim %.1f net %.1f USD per spread\n",c,n[c],sC[c]/n[c]*73020,sK[c]/n[c]*73020,sN[c]/n[c]*73020}
```
The block gives the means of table 6.2 (the full run also gives the shares, the yearly sums, the +-2.35 vol point
credits, the VIX bins and the legs of 6.1, with the same functions). Check of the functions: put(100,100,1,5%,0,20%) =
5.5735 (closed form 5.5735); put-call parity holds to 4 decimals.
The awk is a one-time copy of the form of `pricing.rs` for this page only. It is not a second pricer: the
engine code is correct, and the backtest I4 uses the Rust engine. One difference: the awk scales the half-spread
limits 0.01 and 0.05 USD with the price (S / 730.2), so that a result in a share of S does not change with the
level of SPY; the engine uses the fixed USD limits.

## 13. Review status
Not reviewed. Written by the quant session, 2026-11-30.
