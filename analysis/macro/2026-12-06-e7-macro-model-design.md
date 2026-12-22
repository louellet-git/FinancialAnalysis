# E7 macro model for gold and uranium: design page

Head of Economics (merlan1996), 2026-12-06, revision 1 (after the Quality verdict REVISE, cycle 1). Ticket `T-20261206-e7-design-page` (story E7.S1, chain row X5). Status: draft for the gate of the Head of Quality and Risk and the approval of the Head of Staff. The page freezes only after condition C1 (section 3). A later change is a dated record in section 10.

No data was read for this page. The session could not read the private data store (`louellet-git/fa-data`). The facts come from repo documents. A fact that the page did not read at a primary source is marked "secondary". The page gives tests and measurements. It gives no forecast, no price target and no trade view.

Rule of the page: a test is fixed before the data is read. A result that fails a rule is reported as "not shown". It is not hidden and not tuned.

**Narrowing of the epic (deliberate, for version 1).** The epic text says "a range calibrated to the history and to the market prices of the day". The primary range of this page uses no driver and no market input. The drivers go into the driver test (Q1) and into a challenger. The market price enters only in signal A, as a benchmark. Reason: a range with no driver has no fitted parameter, so it has the least room for overfitting. The Head of Staff (merlan1996) approves this narrowing with the page.

## 1. Questions, series, drivers

**Questions.**
- Q1. Which outside variables moved the price of gold and of uranium, and by how much?
- Q2. Which 1-month range holds the next month of each series? Is the range calibrated?
- Q3. (signal A) Is the range of the engine better than the range of the option market for GLD and URA?
- Q4. (signal B) Does a long-or-flat rule on GLD and URA beat buy and hold, after costs?

**Table 1: The series.** See the column "Read": uranium is never stored.

| Series | Source | Unit, frequency | Data from | Read |
|---|---|---|---|---|
| Gold | World Bank Pink Sheet, column "Gold" (`fa commodity get`) | USD per troy ounce, monthly average | 1960-01 (802 months to 2026-10; store copy of 2026-11-26) | From the store. The source changes in 2025-06 (LBMA fixing to spot average). Primary: the series as published, to 2026-10. Check: the same run to 2025-05 |
| Uranium | IMF PCPS `G001.PURAN.USD.M` | USD per pound, monthly average | 1992-01 (418 months to 2026-10; read 2026-11-30) | At each run. No copy. Each run prints the read time and the SHA-256 of the bytes, because the IMF can revise the values. Third-party origin (NUEXCO, TradeTech) |
| GLD | Daily closes | USD, daily | Fund start 2004-11-18 (secondary) | Store or Tiingo. Branch rule in section 3 |
| URA | Daily closes | USD, daily | Fund start 2010-11-04 (secondary) | The same |

The monthly prices are averages of daily prices. They lag a month-end return by about half a month. Neighbour months have a positive link (`docs/models/fund-drivers.md`, Limits). A range for an average is a different object from a range for a month-end close. Each result names its object.

**The drivers.** The set has **7 drivers**, one for each variable of E7.S1. There are no alternates and no lags to choose. The set is fixed now.

Window of the driver test: 2007-05 to 2026-10. UUP starts 2007-02 (secondary), and each driver is a 3-month change. So the first month with all 7 drivers is 2007-05. The window 2007-05 to 2026-10 has **N = 234 months**. The model has 8 parameters (7 drivers and the intercept). So N gives 29 months for each parameter. This is just below the usual rule of about 30 (secondary). The page accepts it. The guards against overfit are the placebo and the out-of-sample R2, not the count. A list longer than 7 is not allowed.

**Table 2: The drivers.** See the column "Lag": the value that the test uses at the end of month t.

| Variable | Driver (transform) | Source | Lag | Terms status (`docs/DATA-SOURCES.md`) |
|---|---|---|---|---|
| Growth | Nonfarm payrolls PAYEMS (3-month log change) | BLS | 1 month | Class "store". Revised: latest values, not real-time (ALFRED not in the store) |
| Inflation | CPIAUCNS (12-month change) | BLS | 1 month | Class "store". Not revised |
| Policy rate | TB3MS, 3-month bill (3-month change, points) | Fed H.15 | 1 month | Class "store". The bill stands for the fed funds rate |
| Real yield | DFII10 (3-month change, points) | Treasury real curve (`fa rates derived`) | 0 | From the Treasury files in the store. From 2003 |
| Dollar | UUP close (3-month log change) | Nasdaq closes, store | 0 | In the store. No row in `DATA-SOURCES.md` (open point 1). The Fed H.10 broad index is better; it needs a terms row first |
| Credit spread | Treasury HQM corporate curve less Treasury curve, same maturity (3-month change, points) | Treasury | 1 month (assumed) | In the store (`bonds/`). ICE BofA, Moody's and NFCI are not kept (terms) |
| Energy | Crude oil, World Bank Pink Sheet, same file as gold (3-month log change) | World Bank | 1 month | Same terms as gold. `fa commodity get` does not read this column today (open point 1) |

Reading, not fact: the 7 stand for the E7.S1 list. A driver can stand for a wider force (the dollar for global liquidity). The other reading: one proxy for each variable misses what the proxy does not carry.

**The driver test (Q1).** The outcome is the monthly log change of the series (gold, uranium).
1. Fit scheme: expanding window. The first fit uses 2007-05 to 2016-12 (116 months). The model predicts month t+1, then refits with month t+1 added. The scored months are 2017-01 to 2026-10 (118 months).
2. Method: OLS, Newey-West lag 3.
3. Placebo: all 7 drivers shift together on a circle, by 12, 18, ..., 114 months. That gives **18 shifts**. The in-sample R2 of the true fit is compared with the R2 of each shift. p = (1 + count of shifts with R2 at or above the true R2) / 19. The smallest p is 0.053.
4. Words: "consistent with the drivers" only if the out-of-sample R2 is above 0 and p is below 0.10 (the rule of the frozen fund-drivers design).
5. A fit is not a cause. The page reads no cycle (no recession or conditions claim). A later page that does gives the Sahm rule and the NY Fed probability. NFCI is a data gap (Chicago Fed terms).

## 2. The 1-month ranges (Q2)

**Method (primary, one only).** For month t, the 80% range is the 10% to 90% quantile interval of the next 1-month log return. The 50% range is the 25% to 75% interval.
- Centre: zero. No drift, unless signal B passes (section 5).
- Scale sigma(t): an exponentially weighted variance. Funds: daily log returns, weight 0.94, times the square root of 21 trading days. Monthly series: monthly log changes, weight 0.97. These weights are the RiskMetrics values (secondary), fixed now.
- Shape: the empirical quantiles of the standardised return (return divided by the sigma of the month before). The quantiles use all months from the start of the calibration window to month t (expanding, point in time). The start of the test window does not change the scheme.
- Fitted parameters: none.

**Challenger (reported, not adopted).** The same scale times exp(b x z). z is the 60-month z-score of the credit-spread driver (with its lag). One parameter b. b minimises the mean pinball loss (defined below) on the calibration months, on a grid from -1.0 to 1.0 in steps of 0.05. The driver data starts 2007-05, so the calibration months for b are 2007-05 to the end of the calibration window (gold and funds: see Table 3; uranium: to 2012-12). The challenger is scored once on the test months. The primary stays the product whatever the result. A good result is the reason for a new design page. Reason: the test months cannot both choose and score.

**Benchmark.** The static range: the quantiles of the calibration returns, with no state.

**Table 3: Windows (dates fixed now).** See the column "N": N is the count of non-overlapping test months. Fund rows show branch 1. Branch 2 is in section 3.

| Series | Calibration | Test | N (test) | Note |
|---|---|---|---|---|
| Gold (World Bank) | 1975-01 to 2009-12 (420) | 2010-01 to 2026-10 | 202 | 1975 is the first full free-market year (secondary). Source change in 2025-06 |
| Uranium (IMF) | 1992-01 to 2012-12 (252) | 2013-01 to 2026-10 | 166 | Thin spot market. Prices can stay flat for months (secondary). The run counts the flat months |
| GLD, branch 1 | 2004-11 to 2014-12 (122) | 2015-01 to 2026-10 | 142 | |
| URA, branch 1 | 2010-11 to 2017-12 (86) | 2018-01 to 2026-10 | 106 | |

Why these cut years. No tuning. Each series gets at least 7 years of calibration and about 100 months or more of test. The share of calibration is 67% for gold (420 of 622), 60% for uranium, and 46% and 45% for the funds. The test windows hold the gold fall of 2013, 2020 and the uranium rise of 2021 to 2024 (secondary). The calibration windows hold 2008 for gold and the 2011 fall for uranium (secondary). The cut years have no other reason.

One range is made at each month end, with data to that day. One window is one calendar month. The test windows do not overlap.

**What "calibrated" means (numbers).**
1. Coverage of the 80% range: the share of test months inside the range.
2. Coverage of the 50% range.
3. The proper score: the pinball loss, averaged over the 9 deciles (0.1 to 0.9) and over the months. It is about half of the CRPS (secondary). A low value is better.
4. Pass: both coverages inside the band (nominal +/- 1.96 standard errors) AND the primary score below the static score (paired block bootstrap, one-sided p below 0.10).

**Power (the arithmetic).** The standard error of a coverage is SE = sqrt(p(1-p)/N). The smallest miscoverage that the test finds with 80% power (two-sided 5%) is about (1.96 + 0.84) x SE = 2.8 x SE.

**Table 4: Power of the coverage test.** See the last column: the test finds a miscoverage of 8 to 17 points. It does not find a smaller one.

| Series, branch | N | SE at 80% | Band at 80% | SE at 50% | Band at 50% | Smallest miscoverage found, 80% / 50% (points) |
|---|---|---|---|---|---|---|
| Gold | 202 | 0.028 | 0.745 to 0.855 | 0.035 | 0.431 to 0.569 | 7.9 / 9.9 |
| Uranium | 166 | 0.031 | 0.739 to 0.861 | 0.039 | 0.424 to 0.576 | 8.7 / 10.9 |
| GLD, branch 1 | 142 | 0.034 | 0.734 to 0.866 | 0.042 | 0.418 to 0.582 | 9.4 / 11.7 |
| URA, branch 1 | 106 | 0.039 | 0.724 to 0.876 | 0.049 | 0.405 to 0.595 | 10.9 / 13.6 |
| GLD, branch 2 | 82 | 0.044 | 0.713 to 0.887 | 0.055 | 0.392 to 0.608 | 12.4 / 15.5 |
| URA, branch 2 | 70 | 0.048 | 0.706 to 0.894 | 0.060 | 0.383 to 0.617 | 13.4 / 16.7 |

Example (gold, 80%): SE = sqrt(0.8 x 0.2 / 202) = 0.0281. Band = 0.80 +/- 1.96 x 0.0281 = 0.745 to 0.855. 2.8 x 0.0281 = 0.079.

Limits of this arithmetic. The binomial form assumes independent months. Volatility clusters, and the monthly average links neighbour months. So the true SE is larger and the true N is smaller. A pass says "no miscoverage above about 8 to 17 points was found". It does not say "exact".

## 3. Branches for the funds, and condition C1

The store snapshot of 2026-11-20 lists daily prices only for the S&P 500 list, next500 and SPY, 10 years (secondary, from the coordinator). The GLD and URA close start dates are not checked.

**Condition C1 (before the freeze).** Technology reads the first close date of GLD and URA in a source that the heads may use, with the terms checked. Technology also reads the first date of the GVZ personal copy (secondary: 2008). The Head of Economics then writes record R1 in section 10. R1 names the branch of each fund. The page does not freeze before R1. R1 is written before any data of the tests is read.

**The branch rule (fixed now, for each fund).**
- Branch 1 for GLD: the closes start on or before 2004-12-31. For URA: on or before 2010-12-31.
- Branch 2 for the fund otherwise (the closes start 2016-11 per `2026-11-30-margin-by-line.md`).
- For signal A on GLD with GVZ: branch 1 only if the GVZ copy starts on or before 2008-12-31. Else the GLD windows of branch 2.

**Table 5: Branch 2 windows.** See that the tests are weaker: N is lower.

| Fund | Calibration | Test | N (test) | Signal B seen-history span (T) |
|---|---|---|---|---|
| GLD | 2016-12 to 2019-12 (37) | 2020-01 to 2026-10 | 82 | 2017-12 to 2026-10 (T = 8.9 years) |
| URA | 2016-12 to 2020-12 (49) | 2021-01 to 2026-10 | 70 | 2017-12 to 2026-10 (T = 8.9 years) |

## 4. Signal A: engine range against the option range (Q3)

**Why an edge can exist, and who pays.** The implied volatility is usually above the volatility that follows. This gap is the variance margin. For the S&P 500, the VIX was above the next realised volatility in a large majority of months, by a small margin, with large losses in a few crash months (X3, `2026-11-30-variance-margin.md`; the numbers are local, Cboe terms). For gold (GVZ), the margin was positive in about 3 of 4 months (X4, `2026-11-30-margin-by-line.md`, 10 years). This is the reason to expect that an option range is too wide on average. The option seller earns the margin. The option buyer pays it as the price of insurance. So the margin is known. It is not an edge of the engine. The benchmark must remove it.

**Table 6: Sources of the implied range.** See "Terms" before any use.

| Source | Covers | From | Terms and limits |
|---|---|---|---|
| GVZ, Cboe Gold ETF Volatility Index (30 days, GLD options; secondary) | GLD only | 2008 (secondary) | Cboe terms: no Cboe file in the store, no automatic read, no value in the public repo. A personal copy that the person downloads is permitted. Use it in a local run only. The page gives words only (the method of X4). Quality reproduces the run from its own copy |
| Alpaca historical option bars (daily closes of each contract) | GLD and URA | 2024-02 (`DATA-SOURCES.md`) | The feed of our plan is probably indicative, not OPRA. Label each value "indicative". Read at run time into the session cache. No copy in the repo or the store. Results only. Bars for GLD and URA contracts are not checked (open point 4) |
| Volatility index of URA | none | - | Alpaca only |

**Alpaca contract choice (fixed now).** At each month end, take the call and the put with the strike nearest to the close. Take the two expiries on each side of 30 calendar days (the last before and the first after). A contract counts only if its bar has volume above 0 on that day. Invert the repo pricer for each contract (a model result). Use the mean of the call and put values. Interpolate to 30 days. If no contract qualifies, drop the month and count it.

**The benchmarks.**
- Decision benchmark D: the implied-sigma range with the SAME shape method as the engine. The standardised return is the return divided by the implied sigma for one month (sigma_imp x sqrt(1/12)). The quantiles are empirical and expanding, from the start of the shape window. This removes the margin (the quantiles absorb it) and removes any gain from shape. The shape window starts at the first implied value.
- Report only: the plain log-normal range with the implied sigma as read (raw), and the range with sigma_imp times a trailing constant k (point in time, last 60 months, k = mean realised variance over mean implied variance; realised variance = the sum of the squared daily log returns over the next 21 trading days, annualised).

**The rule (fixed now).**
1. Same months, same score (the pinball loss at 9 deciles), same horizon.
2. d(t) = loss(D) - loss(engine) in the month t. The test is a paired block bootstrap of the mean of d (block 3 months, 10,000 draws, seed 20261206, one-sided).
3. **Signal A passes for a series** only if all four hold: the engine range is calibrated (section 2, rule 4); the mean of d is above 0; the one-sided p is below 0.10; the mean loss of the engine is at least 5% below the mean loss of D.
4. If the engine beats raw or k but not D, the verdict is "not shown". The result is the known margin or the shape.

**Power of the full rule.** Let G be the observed gain (the mean loss of D less the mean loss of the engine, as a share of the mean loss of D). G has the standard error SE = s / sqrt(N). s is the standard deviation of d(t) divided by the mean loss. The rule passes when G is at least max(5%, 1.2816 x SE). The value 1.2816 is the z of p = 0.10. So a TRUE gain g passes with the power Phi((g - threshold) / SE). The true gain for 80% power is threshold + 0.8416 x SE. The page assumes s = 0.20. This is an assumption.

**Table 7: Power of signal A (s = 0.20, assumed).** See the column "g80": a true gain of 5% passes only about half the time.

| Test | Shape months | N (test) | SE | Threshold | Power at a true 5% | g80 (true gain for 80% power) |
|---|---|---|---|---|---|---|
| GLD, GVZ, branch 1 | 2008-06 to 2014-12 (79) | 142 | 1.68% | 5.0% | 50% | 6.4% |
| GLD, GVZ, branch 2 | 2016-12 to 2019-12 (37) | 82 | 2.21% | 5.0% | 50% | 6.9% |
| GLD, Alpaca | 2024-02 to 2025-01 (12) | 21 | 4.36% | 5.6% | 45% | 9.3% |
| URA, Alpaca | 2024-02 to 2025-01 (12) | 21 | 4.36% | 5.6% | 45% | 9.3% |

Arithmetic, GLD branch 1: SE = 0.20 / sqrt(142) = 0.0168. Threshold = max(0.05, 1.2816 x 0.0168 = 0.0215) = 0.05. Power at 5% = Phi(0) = 0.50. g80 = 0.05 + 0.8416 x 0.0168 = 0.0641.

**Trigger for "not decided" (numeric, fixed now).** Before the test months are scored, compute s from the shape months only (engine and D on the shape months). Compute g80 from the measured s and the N of the test. If g80 is above 8.0%, the verdict is "not decided". The rule of 3 does not run. If g80 is 8.0% or less, the rule of 3 decides, and a fail is a fail. The run prints s, g80 and the verdict of the trigger before it opens the test months. With s = 0.20 the trigger gives: GLD GVZ decided (6.4%, 6.9%); GLD Alpaca and URA Alpaca not decided (9.3%). The trigger passes at N = 21 only if the measured s is 0.163 or less. At N = 21 and s near 0.16, 1.2816 x SE is below 5%, so the threshold is the 5% floor and g80 = 5% + 0.8416 x s / sqrt(21) <= 8.0% gives s <= 0.163. With 12 shape months, s is noisy. The Alpaca tests are checks. They do not decide.

**What the page does when the verdict is "not decided".** URA: no decision on past data. The build stops at the range test of URA. No signal A order for URA. A forward paper record does not change this. 12 months of record find a gain of about 2.485 x 0.20 / sqrt(12) = 14% at best. A gain of 5% needs N = (2.485 x 0.20 / 0.05)^2 = 99 test months. With 12 shape months, that is 111 months from 2024-02, so about 2033. So the forward record is a control of the process. The data arrives, the ranges are logged before the month, and the result is scored. It is not a test, and no claim comes from it. GLD: the GVZ test decides. The Alpaca test of GLD is reported beside it. If the two disagree, the GVZ result decides, and the page says so.

The P&L of a trade is not in this rule. The rule tests the range. Quant builds the trade after a pass, with model prices, labelled "indicative" (rule of `trading/`: all backtest option prices are model prices).

## 5. Signal B: direction, long or flat (Q4)

**Base rate: expect failure.** The long-run premium score failed (JST, `2026-11-30-jst-score.md`: slope p = 0.27, out-of-sample R2 -0.11, 3 countries, a weak test). The blind test of the stock model failed (row M6, 2026-12-03: V1 and B fail; power 85.5% at the target of 2.0% a year; `analysis/priors/v6_blind_read_2026-12-03.md`). Earlier runs of that family also failed. The repo has no direction result that passed. The engine claims no direction until a test shows one.

**Why an edge can exist, and who pays.** Gold and uranium prices can trend, because supply is slow and a shift of demand lasts (a reading, not shown). If the trend is real, the late trader who trades against it pays. The other reading: the recent rise is one path (gold rose 123% in 3 years to 2026-09-30, `2026-11-26-gld-decomposition.md`). A rule that is chosen with a known path gives a result that does not repeat.

**The rule family (fixed now: 2 rules, no fitted parameter).**
- R1: long if the log return of the last 12 months is above 0. Else flat.
- R2: long if the month-end close is above the mean of the last 10 month-end closes. Else flat.
Both are textbook trend rules. They were chosen while the heads knew the path of gold. The page says so and counts them (section 6, trial count). Flat earns the 3-month bill (TB3MS, store). The decision is taken at the month end with data to that day. It holds the next month.

**Benchmarks.** Buy and hold of the same fund. Flat (the bill).

**Costs.** One side, per switch: 10 basis points of the traded value for GLD, 20 for URA (assumptions, not measured; the example hypothesis file uses 10). The run also gives the result at double cost.

**Periods.**
- Seen-history test, branch 1: GLD 2005-11 to 2026-10 (T = 21 years). URA 2011-11 to 2026-10 (T = 15 years). Branch 2: both 2017-12 to 2026-10 (T = 8.9 years). The first 12 months give the first signal. The rules have no fitted parameter, so the whole span is the test. The span is **not blind**: the heads know that gold rose. The test can only remove a rule.
- Forward record (the blind period): from the first month end after the gate, paper only. One read, at the end of the 24th forward month. No claim before it.

**Metric and threshold.**
1. The Sharpe ratio of the rule less the Sharpe ratio of buy and hold. After costs. Annual, from monthly returns. Flat earns the bill rate.
2. Pass on the seen-history test: the difference is at least +0.20 AND the one-sided p of a paired block bootstrap is below 0.0125. (Block 6 months, 10,000 draws, seed 20261206. 0.0125 = 5% divided by the 4 trials of signal B.)
3. The maximum drawdown and the share of months long are reported. They do not decide.
4. Pass on the forward record: the difference is above 0 AND the one-sided p of a paired block bootstrap (block 3 months, 10,000 draws, seed 20261206) is below 0.10, at the one read.

**Power (the arithmetic).** The standard error of an annual Sharpe ratio over T years is about sqrt((1 + 0.5 x S^2) / T). Take S = 0.5. The rule and buy and hold share the months when the rule is long. Take a correlation of 0.8 (an assumption). Then SE(difference) = sqrt(1.125 / T) x sqrt(2 x 0.2) = 0.671 / sqrt(T). The threshold is max(0.20, 2.241 x SE). The z 2.241 is for p = 0.0125, one-sided. g80 is the threshold + 0.8416 x SE.

**Table 8: Power of signal B (S = 0.5, correlation 0.8, assumed).** See the last column: a true gain of 0.30 passes in only 18% to 42% of cases.

| Case | T (years) | SE | Threshold | g80 | Power at a true gain of 0.30 |
|---|---|---|---|---|---|
| GLD, branch 1 | 21 | 0.146 | 0.33 | 0.45 | 42% |
| URA, branch 1 | 15 | 0.173 | 0.39 | 0.53 | 31% |
| GLD or URA, branch 2 | 8.9 | 0.225 | 0.50 | 0.69 | 18% |

Example, GLD branch 1: SE = 0.671 / sqrt(21) = 0.146. Threshold = 2.241 x 0.146 = 0.33. g80 = 0.33 + 0.8416 x 0.146 = 0.45. Power at 0.30 = Phi((0.30 - 0.33) / 0.146) = Phi(-0.19) = 42%.

So the test is weak. A pass is rare even when a gain exists. A fail does not show that no gain exists. The page accepts this, because a wrong claim of direction costs more than a missed one.

The forward record at 12 months has SE = 0.671 / sqrt(1) = 0.67 for the Sharpe difference. A sign at 12 months is close to a coin flip. So the page does **not** remove a rule on the sign of the difference at 12 months. Only two things stop the forward record early: a breach of the paper envelope, and the stop rules of section 9.

**Remove rule.** A rule that fails the seen-history test is removed for that fund. If all rules fail on a fund, signal B is removed for it. The engine claims no direction for it, and its range stays centred on zero. No rule is added after a result is seen. A new rule is a new design page and a new count. A rule that passes the seen-history test goes to the forward record. A rule that fails at the one read is removed.

## 6. The entry form of chain row A1 (fields)

`trading/hypotheses/README.md` has no A1 form yet. These fields are the form until A1 exists.

**Trial count (one count for the page).** Coverage and score tests: 4 series x 2 coverages = 8, and 4 primary-against-static score tests = 4. Challenger against primary: 4. Driver test: 2. Signal A: 3 (GLD GVZ, GLD Alpaca, URA Alpaca). Signal B: 4 (2 rules x 2 funds). **Total: 25 tests.** The count is a warning for the reader. It is not a multiple-testing control. `prior_variants` line for the hypothesis files: signal A = 0 runs read; signal B = 2 (R1 and R2 are textbook rules that the heads chose with the path of gold known; no run was read). The other families of the repo (value rank, walk-forward, M6) are different families. They do not add to this count. Each result on the page names the count next to its p value.

**Table 9: Signal A.** See that the URA power line gives "not decided".

| Field | GLD (GVZ test) | URA (Alpaca test) |
|---|---|---|
| Why an edge can exist | The option market prices a margin above the realised volatility (X3, X4). The engine can price the state better in some months | The same, with a thin chain and noisy implied values |
| Who pays | The option buyer pays the margin. The seller earns it and pays in crash months | The same |
| Target edge | Mean pinball loss of the engine at least 5% below D | The same |
| Power on our data | N = 142 (branch 1) or 82 (branch 2). Power 50% at a true 5%. 80% at 6.4% or 6.9% (s = 0.20, assumed) | N = 21. g80 = 9.3%. "Not decided" unless the measured s is 0.163 or less |
| Cost of the test | One local run. One personal GVZ copy. One ticket for Quant | One ticket for the Alpaca reader. The same run |
| Expected value for each unit of cost (queue order) | Power at the target (50%) x target (5%) / 1 ticket. First in the queue | Power at the target (45%) x 5% / 2 tickets, and the trigger probably stops it. Last in the queue |
| Trial count | 25 for the page; 3 in signal A | The same |

**Table 10: Signal B.** See that the power for a true gain of 0.30 is 18% to 42%.

| Field | GLD | URA |
|---|---|---|
| Why an edge can exist | Persistent trend of an asset with slow supply (a reading) | The same, with high volatility and a short fund history |
| Who pays | The late trader against the trend | The same |
| Target edge | Sharpe gain at least +0.20 after costs, p below 0.0125 | The same |
| Power on our data | T = 21: threshold 0.33, g80 0.45, power at 0.30: 42%. Branch 2 (T = 8.9): 18% | T = 15: threshold 0.39, g80 0.53, power at 0.30: 31%. Branch 2: 18% |
| Cost of the test | One backtest on monthly closes; a paper record of 24 months | The same |
| Expected value for each unit of cost (queue order) | 42% x 0.30 / 1 ticket. Second in the queue | 31% x 0.30 / 1 ticket. Third |
| Trial count | 25 for the page; 4 in signal B | The same |

The cost of the test is not given in USD here. The Head of Staff sets the budget (about 50% of the weekly limit of merlan1996 for E7).

## 7. Build order, owners, dependencies

1. **Gate of the page** (Quality and Risk), then approval (Staff). The approval includes the narrowing of the epic. Nothing below starts before this.
2. **Dependency: the store.** The heads of merlan1996 now have access to `louellet-git/fa-data` (fact, from the coordinator). Nobody has checked the series that this page needs. Owner: Technology of `louellet-git`, with the heads of merlan1996.
3. **Technology.**
   - Condition C1: the first close dates of GLD and URA, with their terms. Then record R1.
   - The World Bank crude oil column, and the HQM history start.
   - One ticket for each new stored series (Fed H.10, a crude oil reader, UUP row). Each series gets its row in `DATA-SOURCES.md` first.
   - The IMF uranium reader (it exists for `fund-drivers`; confirm).
   - The Alpaca option bars reader for GLD and URA, into the session cache. No copy in the repo or the store.
4. **Economics** (E7.S3, E7.S4): the driver test (Q1), the range engine (primary, challenger, static), and the calibration run (Q2). One run of record. One page of results. Each number has its N and its power.
5. **Quant:** signal A on GLD (GVZ test, then the Alpaca check), then signal B on both funds. Each backtest has a hypothesis file in `trading/hypotheses/` before the first run, with a power line and the `prior_variants` of section 6. Signal A on URA stops at "not decided" unless the trigger passes.
6. **Quality** (the gate, E7.S5): the model-validator reproduces each number. The Head of Quality and Risk samples the runs. The auditor calculates again. Order code, if it exists, passes the gate "Order code (paper only)" of `docs/QUALITY-STANDARDS.md` section 5.
7. **Paper orders.** Only after a pass and the gate. Only the own Alpaca paper account of merlan1996. Inside the envelope `trading/algo/envelope.toml`. No live order.

## 8. Limits

**Table 11: Limits.** See that each limit has an owner.

| Limit | Effect | Owner |
|---|---|---|
| The history is seen. The heads know the path of gold | A pass on past data is weaker than a blind pass | Quality |
| Monthly averages, not month-end closes (gold, uranium) | The range is for an average, with a link between months. The fund tests use month-end closes | Economics |
| Source change of gold in 2025-06 | Primary: the series as published. The run also gives the result to 2025-05 | Economics |
| IMF uranium can be revised | Each run prints the read time and the SHA-256. A result names the read | Economics |
| Uranium spot is thin and lags | Wide errors. The run counts the flat months | Economics |
| The coverage test finds 8 to 17 points only | "Calibrated" means no large miscoverage found | Quality |
| 25 tests on the page | One false result in 25 tests at 10% is not rare. The count is next to each p value | Quality |
| The driver test has 29 months for each parameter | The placebo and the out-of-sample R2 guard it | Economics |
| Implied volatility from indicative bars (model) | A noisy implied range, mostly for URA | Quant |
| Cboe terms: GVZ gives words only | A reader trusts the local run that Quality reproduces | Quality |
| Payrolls are revised: latest values, not real-time | The driver test is not a real-time test | Economics |
| s = 0.20, correlation 0.8, S = 0.5 are assumptions; the costs and the EWMA weights are fixed values, not measured | The power numbers move with s, the correlation and S. The run prints their measured values. The costs and the weights do not change after the data. For signal A the measured s feeds the trigger of section 4 | Quant |
| The page names no trade and no price | These are readings, not forecasts | All |

## 9. What would make us stop

- The ranges of a series are not calibrated: no signal A for it. The range is shown with the words "not calibrated".
- The trigger of section 4 gives "not decided", or the engine does not beat D: signal A is not built for that fund.
- A rule of signal B fails the seen-history test: remove it. A rule that fails at the one forward read: remove it.
- A breach of the paper envelope: the forward record stops.
- The data terms change, or a series needs a key or a paid source: stop and ask the Head of Technology of `louellet-git`.
- The E7 work reaches about 50% of the weekly limit of merlan1996: no new head run until the weekly reset.
- A step needs a live order or a new owner decision: stop. Only paper orders exist.

## 10. Open points, and records

**Open points (not settled from the repo).**
1. Technology: the GLD and URA close start dates (condition C1); a terms row for UUP (Nasdaq closes); the Fed H.10 dollar index; the World Bank crude oil column; the HQM history start.
2. Quality and Risk: the GVZ start date and the personal copy for the reproduction.
3. Quant: measure only s, the correlation and S on the calibration months, for the disclosure and the trigger of section 4. The EWMA weights (0.94, 0.97) and the costs (10 bp GLD, 20 bp URA) stay fixed at the values of this page; the run only reports the result at double cost. Write the records in `docs/assumptions/` before the build (condition C-Q1 of Quality, 2026-12-06).
4. Quant: do the Alpaca bars of GLD and URA contracts exist from 2024-02, and how thin is the URA chain?
5. Settled by the Head of Staff (merlan1996), 2026-12-06, with the approval of the page:
   - Narrowing for v1: approved. The primary range has no driver and no market input. The drivers go to Q1 and to the challenger. If the challenger beats the primary on the test months, that is the reason for a v2 design page (drivers in the range).
   - Cost of the test: at most 120 USD at list price (the sum of the increase of `cost_usd` of the FA-M heads after the merge of this page), from the merge to the verdicts of signal A (GLD and URA) and of signal B on seen history. The 24-month forward record is outside this cap. At 80% (96 USD), the head that sees it tells the Head of Staff. At the cap: stop; the Head of Staff decides. The limit of 50% of the weekly limit of the person stays.
6. The "secondary" marks (GVZ start, fund start dates, RiskMetrics weights, the rule of 30 for each parameter, gold free-market from 1975, the shape of the 2013, 2020 and 2021 to 2024 moves) are not read at a primary source.
7. Record R1 settles these notes of Quality (cycle 2, 2026-12-06) before the freeze. R1 is written before any test month is scored:
   - C1 also checks UUP and the GLD and URA daily closes in the store. If UUP is missing, the dollar driver is the Fed H.10 index after its terms row, or the driver test waits.
   - R1 fixes the windows for each fund start, Alpaca start and GVZ start that the two branches do not cover. It uses the same shares as section 3.
   - The minimum count of shape months for the trigger of section 4.
   - The b window of the challenger (the later of the fund start and the spread start). The block, the draws and the seed of the bootstrap of the calibrated rule. The consequence of a forward pass.
   - The window of the in-sample R2 of the true fit.
8. Limits that this page accepts: circular shifts are weak placebos for persistent drivers (for example CPI). The cut years come from known history; the rule "at least 7 years, about 100 test months" does not fix them alone. The "secondary, from the coordinator" facts are settled by C1, not by this page.

**Records.** A record has a date, the reason, and the proof that no data of the tests was read.
- R1, 2026-12-06: `analysis/macro/2026-12-06-e7-r1.md` (condition C1; both funds are branch 2; the items of open point 7).
- Page record, 2026-12-14 (notes of Quality on R1; no test data read):
  - R1 makes two rules that this page did not give to it: the shift of the driver window when H.10 starts after 2007-02, and the floor of 200 months for the driver test. This record accepts both.
  - Section 2, "No drift, unless signal B passes": a pass of signal B puts no drift in the range. A drift needs a new design page. The forward record is paper orders, not a shadow record (R1, item 4).
  - Limit: the static benchmark comes from 34 calm months (2017 to 2019) for GLD. A pass against it is easy. The decision of signal A is against D, not against the static range.
