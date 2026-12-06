# E7 macro model for gold and uranium: design page

Head of Economics (merlan1996), 2026-12-06. Ticket `T-20261206-e7-design-page` (story E7.S1, chain row X5). Status: draft for the gate of the Head of Quality and Risk and the approval of the Head of Staff. After the gate the page is frozen. A later change is a dated record at the end of the page.

No data was read for this page. The session could not read the private data store (`louellet-git/fa-data`). The facts come from repo documents (`docs/DATA-SOURCES.md`, `PLANNING/board/EPICS.md`, `chiefs/merlan1996/staff/RECORD.md`, the macro pages named below). Each fact that the page did not read at a primary source is marked "secondary". The page gives measurements and tests. It gives no forecast, no price target and no trade view.

Rule of the page: a test is fixed before the data is read. A result that fails a rule is reported as "not shown". It is not hidden and not tuned.

## 1. Questions, series, drivers

**Questions.**
- Q1. Which outside variables moved the price of gold and of uranium, and by how much?
- Q2. Which 1-month range holds the next month of each series, and is the range calibrated?
- Q3. (signal A) Is the range of the engine better than the range of the option market for GLD and URA?
- Q4. (signal B) Does a long-or-flat rule on GLD and URA beat buy and hold, after costs?

**Table 1: The series.** See the column "Read": uranium is never stored.

| Series | Source | Unit, frequency | Data from | Read |
|---|---|---|---|---|
| Gold | World Bank Pink Sheet, column "Gold" (`fa commodity get`) | USD per troy ounce, monthly average | 1960-01 (802 months to 2026-10; store copy of 2026-11-26) | From the store. Break of the source in 2025-06 (LBMA fixing to spot average): stated on each result |
| Uranium | IMF PCPS `G001.PURAN.USD.M` | USD per pound, monthly average | 1992-01 (418 months to 2026-10; read 2026-11-30) | At each run. No copy anywhere (decision of 2026-11-26). Third-party origin (NUEXCO and TradeTech) |
| GLD | Daily closes (Tiingo or Nasdaq; the store) | USD, daily | 2004-11-18 (fund start, secondary) | The store start of the fund closes is 2016-11 (`2026-11-30-margin-by-line.md`). Open point 1 |
| URA | The same | USD, daily | 2010-11-04 (fund start, secondary) | The same |

The monthly prices are averages of daily prices. They lag a month-end return by about half a month and have a positive link between neighbour months (`docs/models/fund-drivers.md`, Limits). A range for the average is a different object from a range for a month-end close. Each result names its object.

**The drivers.** The set has **7 drivers**, one for each variable of E7.S1. There are no alternates and no lags to choose. The set is fixed now. Reason: the driver test of the monthly series has N = 286 months (2003-01 to 2026-10, the start of the real-yield data). Each driver needs about 30 months at least, so 8 parameters (7 drivers and the intercept) need 240 months. The set fits. A longer list overfits. The fund tests of `fa macro fund-drivers` have 36 months and keep 2 or 3 drivers (frozen design of 2026-11-25).

**Table 2: The drivers.** See the column "Terms": a series that the store cannot hold has a read rule.

| Variable | Driver (transform) | Source | Terms status (`docs/DATA-SOURCES.md`) |
|---|---|---|---|
| Growth | Nonfarm payrolls PAYEMS (3-month log change) | BLS | Class "store" (public domain, citation). Revised: latest values, not real-time (ALFRED not in the store) |
| Inflation | CPIAUCNS (12-month change) | BLS | Class "store". Lag about 1 month. Not revised |
| Policy rate | TB3MS, 3-month bill (3-month change in points) | Fed H.15 | Class "store". The bill is the proxy for the fed funds rate |
| Real yield | DFII10 (3-month change in points) | Treasury real curve, computed by `fa rates derived` | Computed from the Treasury files in the store. From 2003 |
| Dollar | UUP close (3-month log change) | Nasdaq closes, store | In the store. It starts 2007-02 (secondary). The Fed broad dollar index (H.10) is the better series; it needs a row in `DATA-SOURCES.md` first (open point 2) |
| Credit spread | Treasury HQM corporate curve less the Treasury curve, same maturity (3-month change in points) | Treasury | In the store (`bonds/`). ICE BofA, Moody's and NFCI are not kept (terms) |
| Energy | Crude oil, World Bank Pink Sheet, same file as gold (3-month log change) | World Bank | Same terms as gold. The column is not read by `fa commodity get` today (open point 3) |

Reading, not fact: these 7 stand for the E7.S1 list. A driver can stand for a wider force (the dollar for global liquidity). The other reading is that the choice of one proxy for each variable misses the part that the proxy does not carry.

**What the driver test does (Q1).** OLS of the monthly log change of each series on the 7 drivers, Newey-West lag 3, the placebo of `fund-drivers` (circular shifts of all drivers together; p = (1 + count) / (1 + shifts)), and the out-of-sample R2 on the test months of section 2. Words: "consistent with the drivers" only if the out-of-sample R2 is above 0 and p is below 0.10. This is the rule of the frozen fund-drivers design. A fit is not a cause. No cycle model is read on this page (no recession or conditions claim). If a later page makes one, it gives the Sahm rule and the NY Fed probability. NFCI is a data gap (Chicago Fed terms).

## 2. The 1-month ranges (Q2)

**Method (primary, one only).** For month t, the range is the interval from the 10% quantile to the 90% quantile (the 80% range), and from the 25% to the 75% quantile (the 50% range), of the next 1-month log return.
- Centre: zero. No drift, unless signal B passes (section 4).
- Scale: sigma(t) from an exponentially weighted variance. Funds: daily log returns, weight 0.94, scaled by the square root of 21 trading days. Monthly series: monthly log changes, weight 0.97.
- Shape: the empirical quantiles of the standardised return (return divided by sigma of the month before), taken from the calibration window. No normal assumption.
- Parameters fitted: none. The weights 0.94 and 0.97 are the RiskMetrics conventions (secondary), fixed now.

**Challenger (reported, not adopted).** The same scale times exp(b x z), where z is the 60-month z-score of the credit-spread driver. One parameter b. The calibration window for b is 2003-01 to 2009-12 (gold and funds) and 2003-01 to 2012-12 (uranium). The challenger is scored once on the test months. The primary stays the product whatever the result. A good challenger result is the reason for a new design page with drivers in the range. Reason: the test months cannot both choose and score.

**Benchmark.** The static range: the quantiles of the calibration window returns, with no state.

**Table 3: Windows (dates fixed now).** See the column "N": N is the count of non-overlapping months in the test window.

| Series | Calibration | Test | N (test) | Note |
|---|---|---|---|---|
| Gold (World Bank) | 1975-01 to 2009-12 (420) | 2010-01 to 2026-10 | 202 | 1975 is the first full free-market year (secondary). Source break 2025-06 |
| Uranium (IMF) | 1992-01 to 2012-12 (252) | 2013-01 to 2026-10 | 166 | Thin spot market. Monthly values can stay flat for months (secondary): count the flat months and say so |
| GLD | 2004-11 to 2014-12 (122) | 2015-01 to 2026-10 | 142 | If the store has closes from 2016-11 only: test 2016-12 to 2026-10, N = 119 |
| URA | 2010-11 to 2017-12 (86) | 2018-01 to 2026-10 | 106 | |

One range is made at each month end with data to that day. One window is one calendar month. The test windows do not overlap.

**What "calibrated" means (numbers).**
1. Coverage of the 80% range: the share of test months inside the range.
2. Coverage of the 50% range.
3. The proper score: the pinball loss at the 9 deciles (0.1 to 0.9), averaged over months and deciles. It is about half of the CRPS (secondary, a standard link). A low value is better. The score compares the primary, the challenger, the static range and, in section 3, the option range.
4. Pass for "calibrated": both coverages inside the band nominal +/- 1.96 standard errors, and the primary score below the static score (paired, one-sided p < 0.10).

**Power (the arithmetic).** Standard error of a coverage = sqrt(p(1-p)/N). The smallest miscoverage that the test finds with 80% power at the two-sided 5% level is about (1.96 + 0.84) x SE = 2.8 x SE.

**Table 4: Power of the coverage test.** See the last two columns: the test sees a miscoverage of 8 to 14 points. It does not see a smaller one.

| Series | N | SE at 80% | Band at 80% | SE at 50% | Band at 50% | Smallest miscoverage found, 80% / 50% |
|---|---|---|---|---|---|---|
| Gold | 202 | 0.028 | 0.745 to 0.855 | 0.035 | 0.431 to 0.569 | 7.9 / 9.9 points |
| Uranium | 166 | 0.031 | 0.739 to 0.861 | 0.039 | 0.424 to 0.576 | 8.7 / 10.9 points |
| GLD | 142 | 0.034 | 0.734 to 0.866 | 0.042 | 0.418 to 0.582 | 9.4 / 11.7 points |
| URA | 106 | 0.039 | 0.724 to 0.876 | 0.049 | 0.405 to 0.595 | 10.9 / 13.6 points |

Example: gold at 80%: SE = sqrt(0.8 x 0.2 / 202) = sqrt(0.000792) = 0.0281; band = 0.80 +/- 1.96 x 0.0281 = 0.745 to 0.855; 2.8 x 0.0281 = 0.079.

Limits of this arithmetic. The binomial form assumes independent months. Volatility clusters and the monthly average links neighbour months, so the true SE is larger and the true N is smaller. Four series make four range tests; one false pass or fail in four is not rare. The page states the count next to each result. A pass says "no miscoverage above about 8 to 14 points was found". It does not say "exact".

## 3. Signal A: engine range against the option range (Q3)

**Why an edge can exist, and who pays.** The implied volatility is usually above the volatility that follows. For the S&P 500 the VIX was above the next realised volatility in a large majority of months, by a small margin, with large losses in a few crash months (X3, `2026-11-30-variance-margin.md`; numbers are local, Cboe terms). For gold (GVZ) the margin was positive in about 3 of 4 months (X4, `2026-11-30-margin-by-line.md`, 10 years). This is the prior that an option range is too wide on average. The seller of an option earns the margin. The buyer pays it as the price of insurance. So the margin is a known premium. It is not an edge of the engine. A fair benchmark must remove it (below).

**Where the implied range comes from.**

Table 5: Sources of the implied range. See "Terms" before any use.

| Source | Covers | From | Terms and limits |
|---|---|---|---|
| GVZ, Cboe Gold ETF Volatility Index (30-day, from GLD options; secondary) | GLD only | 2008 (secondary; check) | Cboe terms: no Cboe file in the store, no automatic read, no value in the public repo. A personal local copy, a local run, and words only on the page (the method of X4). Quality reproduces from its own copy |
| Alpaca historical option bars (daily closes of each contract) | GLD and URA | 2024-02 (`DATA-SOURCES.md`) | The feed of our plan is probably indicative, not OPRA. Label "indicative". Read at run time into the session cache. No copy in the repo or the store. Results only. Bars exist for GLD and URA contracts: not checked (open point 4) |
| URA vol index | none | - | URA has no index. Alpaca only |

From the Alpaca bars: the implied volatility is a model result. Use the contracts nearest the money, with the two expiries around 30 calendar days, and invert the repo pricer. Interpolate to 30 days. The thin URA chain can give noisy values.

**The implied range.** Zero drift, log-normal: the quantile z x sigma_imp x sqrt(1/12). Two benchmark versions:
- raw: sigma_imp as read;
- adjusted: sigma_imp times a constant k, where k = (the mean realised volatility) / (the mean implied volatility) over the calibration months. The adjusted version removes the known premium.

**The rule (fixed now).**
1. Same months, same score (the pinball loss at 9 deciles), same horizon.
2. Test statistic: the paired difference d(t) = loss(implied adjusted) - loss(engine). Paired t-test on d, one-sided.
3. **Signal A passes for a series** only if: the engine range is calibrated (section 2, rule 4), AND the mean of d is above 0, AND the one-sided p is below 0.10, AND the mean loss of the engine is at least 5% below the mean loss of the adjusted implied range.
4. The raw implied range is reported too. If the engine beats raw but not adjusted, the result is the known premium and the verdict is "not shown".

**Table 6: Windows and power of signal A.** See the last column: only GLD with GVZ can decide.

| Test | Months for k | Test months N | Smallest gain found (80% power, one-sided 5%) | Verdict of power |
|---|---|---|---|---|
| GLD with GVZ | 2008-06 to 2014-12 (about 79) | 2015-01 to 2026-10 = 142 | 4.2% of mean loss | Enough for 5% |
| GLD with Alpaca | 2024-02 to 2025-01 (12) | 2025-02 to 2026-10 = 21 | 10.8% | Too low |
| URA with Alpaca | 2024-02 to 2025-01 (12) | 2025-02 to 2026-10 = 21 | 10.8% | Too low |

Arithmetic. The smallest gain = (1.645 + 0.84) x s / sqrt(N), where s is the standard deviation of d(t) divided by the mean loss. The page assumes s = 0.20. This is an assumption, not a measurement. The calibration months give the real s, and the run reports it with the table. N = 142: 2.485 x 0.20 / 11.92 = 0.042. N = 21: 2.485 x 0.20 / 4.58 = 0.108. A gain of 5% needs N = (2.485 x 0.20 / 0.05)^2 = 99 months. The fund options in Alpaca cannot give 99 months before 2032.

**What the page does when the power is too low.** URA: no decision on past data. The verdict is "not decided". The build stops at the range test of URA. No signal A order is placed for URA. A forward paper record does not change this: 12 months of record find a gain of 0.20 x 2.485 / sqrt(12) = 14% at best. So the forward record is a control of the process (the data arrives, the ranges are logged before the month, the result is scored). It is not a test, and no claim comes from it. GLD: the decision uses the GVZ test (N = 142). The Alpaca test of GLD is a check of the same ranking and is reported beside it. If the two disagree, the GVZ result is the decision and the page says so.

The P&L of a trade is not in this rule. The rule tests the range. The trade (for example the sale or the purchase of a spread, sized by the envelope) is the work of Quant after a pass, with model prices and the label "indicative" (`trading/` rule: all backtest option prices are model prices).

## 4. Signal B: direction, long or flat (Q4)

**Base rate: expect failure.** The long-run premium score failed (JST, `2026-11-30-jst-score.md`: slope p = 0.27, out-of-sample R2 -0.11, 3 countries, a weak test). The blind test of the stock model failed (row M6, 2026-12-03: V1 and B fail, power 85.5% at the target 2.0% a year; `analysis/priors/v6_blind_read_2026-12-03.md`). Earlier runs of the family also failed. The repo has no direction result that passed. The engine claims no direction until a test shows one.

**Why an edge can exist, and who pays.** Gold and uranium prices can trend, because supply is slow and the demand shifts are persistent (a reading, not shown). If the trend is real, the one who pays is the one who trades against it late. The other reading is that the trend of the last 15 years (gold up 123% in 3 years to 2026-09, GLD page) is one path. A rule fitted to one path gives a result that does not repeat.

**The rule family (fixed now, 2 rules, no fitted parameter).**
- R1: long if the log return of the last 12 months is above 0, else flat.
- R2: long if the month-end close is above the mean of the last 10 month-end closes, else flat.
Flat earns the 3-month bill (TB3MS, store). The decision is taken at the month end, with data to that day, and it holds the next month. The trial count is 2 rules x 2 funds = 4.

**Benchmarks.** Buy and hold of the same fund. Flat (the bill).

**Costs.** One side cost per switch: 10 basis points of the traded value for GLD and 20 for URA (assumptions, not measured; the example hypothesis file uses 10). The run also shows the result at double cost.

**Periods.**
- Seen-history test: GLD 2005-11 to 2026-10 (the first 12 months give the first signal), URA 2011-11 to 2026-10. The rules have no fitted parameter, so the whole span is the test. The span is **not blind**: the heads know that gold rose. This test can only remove a rule.
- Blind period: forward, from the first month end after the gate. Paper only. The decision to claim a direction needs both periods.

**Metric and threshold.**
1. The Sharpe ratio of the rule minus the Sharpe ratio of buy and hold, after costs, annual, monthly returns, flat at the bill rate.
2. Pass on the seen-history test: the difference is at least +0.20, AND the one-sided p of a paired block bootstrap (block 6 months, 10,000 draws, seed 20261206) is below 0.0125 (5% divided by the 4 trials).
3. The maximum drawdown and the share of months long are reported. They do not decide.
4. The forward record: at least 24 months, the same metric, p below 0.10. Until then no claim.

**Power (the arithmetic).** The standard error of an annual Sharpe ratio over T years is about sqrt((1 + 0.5 x S^2) / T). With S = 0.5 and T = 16: sqrt(1.125 / 16) = 0.265. The rule and buy and hold share months when the rule is long. Take a correlation of 0.8 (an assumption). Then SE of the difference = 0.265 x sqrt(2 x 0.2) = 0.168. The threshold of p < 0.0125 needs a difference of 2.24 x 0.168 = 0.38. The smallest true gain found with 80% power is 3.08 x 0.168 = 0.52. A true gain of 0.30 passes with a power of about 33% (z = 0.30 / 0.168 - 2.24 = -0.45). So the test is weak. A pass is rare even when a gain exists. A fail does not show that no gain exists. The page accepts this because a wrong claim of direction costs more than a missed one.

**Remove rule.** If a rule fails the seen-history test, the rule is removed for that fund. If all rules fail on a fund, signal B is removed for it, the engine claims no direction for it, and the range stays centred on zero. No new rule is added after a result is seen. A new rule is a new design page and a new trial count. A rule that passes the seen-history test goes to the forward record. It is paper only. It stops at the first month with a drawdown of the paper sleeve beyond the envelope of section 8 of `docs/QUALITY-STANDARDS.md`.

## 5. The entry form of chain row A1 (fields)

**Table 7: Signal A.** See that the power line is the limit.

| Field | GLD (GVZ test) | URA (Alpaca test) |
|---|---|---|
| Why an edge can exist | The option market prices a margin above the realised volatility (X3, X4). The engine range can price the state better in some months | The same, with a thin chain and noisy implied values |
| Who pays | The option buyer pays the margin. The seller earns it and pays in crash months | The same |
| Target edge | Mean pinball loss of the engine at least 5% below the adjusted implied range | The same |
| Power on our data | N = 142; smallest gain found 4.2% (s = 0.20, assumed) | N = 21; smallest gain 10.8%. Too low: "not decided" |
| Cost of the test | One local run; GVZ copy by hand (no download); one ticket for Quant | One ticket for the Alpaca bars reader; the same run |

**Table 8: Signal B.** See that the power for a true gain of 0.30 is about 33%.

| Field | GLD | URA |
|---|---|---|
| Why an edge can exist | Persistent trend of a slow-supply asset (a reading) | The same, with a high volatility and a small fund history |
| Who pays | The late trader against the trend | The same |
| Target edge | Sharpe gain at least +0.20 after costs, p < 0.0125 | The same |
| Power on our data | T about 20 years GLD, 15 years URA. Smallest gain found at T = 16: 0.52. Power at 0.30: about 33% | Lower than GLD (T = 15) |
| Cost of the test | One backtest, daily and monthly closes from the store; a paper record of at least 24 months | The same |

The cost of the test is not given in USD here. The Head of Staff sets the budget (about 50% of the weekly limit of merlan1996 for the whole of E7).

## 6. Build order, owners, dependencies

1. **Gate of the page** (Quality and Risk), then approval (Staff). Nothing below starts before this.
2. **Dependency: the store.** The heads of merlan1996 need read access to `louellet-git/fa-data`. Without it, no run below can start. Owner: the Head of Technology of `louellet-git`. This session had no access.
3. **Technology.**
   - Check of the store: the start of the GLD and URA closes (open point 1); the WB crude oil column; the HQM history start.
   - One ticket for each new stored series (Fed H.10 dollar index, a crude oil reader). Each series gets its row in `DATA-SOURCES.md` first.
   - Loader of the IMF uranium series at run time (it exists for `fund-drivers`; confirm).
   - Loader of the Alpaca option bars of GLD and URA into the session cache (no copy in the repo or store).
4. **Economics** (E7.S3 and E7.S4): the driver test (Q1), the range engine with the primary, the challenger and the static range, and the calibration run (Q2). One run of record. One page of results. Output: coverage, the score, N and power next to each number.
5. **Quant:** signal A on GLD (the GVZ test, then the Alpaca check), then B on both funds. Each backtest has a hypothesis file in `trading/hypotheses/` before the first run, with a power line. URA signal A stops at "not decided".
6. **Quality** (the gate, E7.S5): the model-validator reproduces each number; the Head of Quality and Risk samples the runs; the auditor calculates again. Order code, if it exists, passes the gate "Order code (paper only)" of section 5.
7. **Paper orders.** Only after a pass and the gate. Only the own Alpaca paper account of merlan1996. Inside the envelope `trading/algo/envelope.toml`. No live order.

## 7. Limits

**Table 9: Limits.** See that each limit has an owner.

| Limit | Effect | Owner |
|---|---|---|
| The history is seen. The heads know the path of gold | A passing result on past data is weaker than a blind result | Quality |
| Monthly averages, not month-end closes (gold and uranium) | Range of an average, with a link between months. The fund tests use month-end closes | Economics |
| Break of the gold source in 2025-06 | One break in 202 months; the run reports the result without 2025-06 onward | Economics |
| Uranium spot is thin and lags | Wide errors. Flat months are counted | Economics |
| Coverage test sees only 8 to 14 points | "Calibrated" means no large miscoverage found | Quality |
| 4 range tests, 4 trials in signal B | One false result in four is not rare. The count is next to each result | Quality |
| Implied volatility from indicative bars (model) | A noisy implied range, mainly for URA | Quant |
| Cboe terms: GVZ words only | The GVZ numbers are not in the repo; a reader must trust Quality's local reproduction | Quality |
| Revised series (payrolls) are latest values, not real-time | The driver test is not a real-time test | Economics |
| s = 0.20 and the correlation 0.8 are assumptions | The power numbers move with them. The run reports the measured values | Quant |
| This page names no trade and no price | Readings, not forecasts | All |

## 8. What would make us stop

- The ranges of a series are not calibrated (rule 4 of section 2): no signal A for it, and the range is shown with the word "not calibrated".
- The engine range is not better than the adjusted implied range (rule of section 3) or the power is too low: signal A is not built for that fund.
- A rule of signal B fails the seen-history test: remove it. If the forward record shows a negative Sharpe difference at 12 months: remove it.
- The data terms change, or a series needs a key or a paid source: stop and ask the Head of Technology of `louellet-git`.
- The E7 work reaches about 50% of the weekly limit of merlan1996: no new head run until the weekly reset.
- Any step needs a live order or a new owner decision: stop. Only paper orders exist.

## 9. Open points (nobody settled them from the repo)

1. Start of the GLD and URA closes in the store (2016-11 per X4 page) and the source of the older closes (Tiingo is keyed). Decides N of the fund tests. Owner: Technology (louellet-git).
2. Fed H.10 broad dollar index: terms row and store. Owner: Technology and Quality and Risk.
3. World Bank crude oil column: is it parsed and stored? Owner: Technology.
4. Alpaca bars of GLD and URA option contracts: do they exist for 2024-02 onward, and how thin is the URA chain? Owner: Quant.
5. GVZ: the start date (2008, secondary) and a personal local copy for the run. Owner: Quality and Risk (reproduction).
6. HQM history start for the credit-spread driver. Owner: Technology.
7. Assumptions: s = 0.20, correlation 0.8, the costs of 10 and 20 basis points, the weights 0.94 and 0.97. Owner: Quant (measure on the calibration window, and write the assumption records in `docs/assumptions/` before the build).
8. The cost of the test in USD. Owner: Head of Staff.

## 10. Records

None yet. A record gets a date, the reason, and the proof that no data of the tests was read.
