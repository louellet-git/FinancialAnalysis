# Volatility study: the data and the plan (2026-11-20)

2026-12-23: the numbers from Alpaca and Cboe data are removed (rulings of Quality and Risk, 2026-11-30 and 2026-12-23). The method and the conclusions stay.

Ticket `T-20261120-volatility-study`. This is a study. It builds no model. It answers two questions. Is the option
data good enough to calibrate the stochastic volatility models? What do the 5-minute bars show about roughness?
Then it gives the plan as seven board tickets and a study guide.

**Words.** A "series" is one root and one expiry date (for example SPXW 2026-12-24). "k" is the log-moneyness
ln(K / F), with F the forward of the series. "Vol point" is 0.01 of implied volatility. "Live chain" is the Alpaca
indicative chain with bid and ask. "History" is the surface of daily closes from `fa options history`. "Pass" means
that a quote passes the filter of section A.0. All times are New York time (ET) unless the text says UTC.

**Data and commands.** All data commands ran on 2026-11-20 with the Alpaca key variables in the environment of the
command (never in a file). The cache was a scratch folder, not the repo. The cost was 284 Alpaca requests in this task
(34 + 62 + 50 + 10 for the SPX and VIX history, 33 for the wide SPX history of 2026-11-19, 77 for the 5-minute bars,
18 for the 1-minute bars). The live chains of the same day were made before this task (about 50 requests).

| Data | Command | Result |
|---|---|---|
| SPX, SPY, VIX live chains | `fa options snapshot SPX --source alpaca` (and SPY, VIX); made 2026-11-20 about 16:23, 15:58, 16:22 UTC | 32,046, 12,500, 1,510 quotes |
| SPX history, calm day | `fa options history SPX --date 2024-06-07 --max-days 100 --moneyness 0.92,1.08 --refresh` | 24,282 contracts listed, 3,737 with a close, 50 requests |
| SPX history, stressed day | `fa options history SPX --date 2024-08-05 --max-days 100 --moneyness 0.9,1.1` | 30,222 listed, 5,984 with a close, 62 requests |
| SPX history, recent day | `fa options history SPX --date 2026-11-19 --max-days 120 --moneyness 0.9,1.1` | 14,768 listed, 9,647 with a close, 34 requests |
| SPX history, wide strikes | `fa options history SPX --date 2026-11-19 --max-days 36 --moneyness 0.6,1.2` (second cache) | 14,286 listed, 8,692 with a close, 33 requests |
| VIX history, three dates | `fa options history VIX --date D --moneyness 0.7,1.6 --refresh` | 458 to 2,482 listed, 148 to 327 with a close |
| VIX futures | `fa futures curve VX` | worked for 2026-11-19. `--date 2024-06-07` and `--date 2024-08-05`: no Cboe file (one try each) |
| 5-minute bars | `fa prices intraday SPY --interval 5m --from 2020-07-27 --to 2026-11-19` | 123,389 rows, 77 requests |
| 1-minute bars | `fa prices intraday SPY --interval 1m --from 2025-06-01 --to 2026-11-19` | 143,853 rows, 18 requests |
| Daily files (read only) | `data/raw/trading/SPY_1d.csv` (1993 to 2026-11-18), `_VIX_1d.csv` (1990 to 2026-11-18), Cboe VIX history file | no request |

The dates. The calm day is 2024-06-07. The stressed day is 2024-08-05. The recent day is 2026-11-19. The live day 2026-11-20 was also
in a stressed period. No request gave HTTP 401 or 403.

The scratch code (Python with numpy, no scipy) is in the scratch folder `vol/` and is not in the repo. Section 7 lists it.
It reads the JSON snapshot files and uses its own Black-76 solver. It does not use the `fa` volatilities.

## 1. Conclusion in ten lines

1. The live SPX chain is good for calibration: 25,175 quotes with bid and ask in 52 expiries from 3 days to 5 years. The spread near the money is small.
2. The live forward from put-call parity is smooth in the expiry. The split of the carry into rate and dividend is not identified. Use the carry r - q as one curve.
3. After the filter, static arbitrage in the live mids is small. No calendar violation is beyond the spread. Butterfly violations remain at wide strikes; they come from quote noise.
4. The history of closes is not a surface of quotes. Many tests of monotony, convexity and calendar fail on it, more on the active days than on the calm day. A volume filter helps but does not remove this.
5. The history cannot give a VIX within 5%. The main cause is that the wings are cut.
6. The VIX options are enough for a joint fit on the live chain (12 expiries, 1,329 quotes). On 2026-11-19 their parity forwards agree closely with the VX settlements of the monthly expiries.
7. The ATM skew term structure of the live SPX chain supports a small H under the rough model. It is not one power law.
8. The 5-minute SPY realized variance gives a small H, near the literature value. The result depends on the lags.
9. A smooth model reproduces this. The scaling estimate alone does not show roughness. The option skew exponent and the 1-minute check support a small H, but they do not prove it either.
10. The sequence is possible with live chains from today on (steps 1 to 6). The history of closes supports only the coarse tests. The step 5 model of Guyon and Lekeufack needs no option history (daily SPY and VIX files are enough). The seventh ticket (a daily copy of the chains) makes the history of bid and ask.

## 2. Part A: the quality of the option data

### A.0 The filters (used in all tables)

The filters are the result of the study. Section A.7 repeats them as a list.

- **Series.** Each (root, expiry) is one series. The 2026 chains list the SPX monthly (AM-settled, 9:30) and the SPXW (PM-settled, 16:00) on the same date for 6 dates (2026-11-20, 12-18, 2027-01-15, 02-19, 03-19, 04-16). The tables keep one series for each date (SPXW when both exist). The time to expiry is counted in minutes from the snapshot time to the settlement time, divided by 365 days.
- **Rate.** The Treasury par curve of the last published day (2026-11-19: 4.20% at 1 month, 4.30% mean over the expiries). The history uses the curve of its date.
- **Forward.** For each series: the median of K + (C - P) / df at the 5 strikes where |C - P| is smallest. C and P are mids (live) or closes (history).
- **Side.** Out-of-the-money only: calls for K at or above F, puts below F. The implied volatility is Black-76 on the forward of the series.
- **Live filter.** Bid above 0, ask above bid, and spread of at most 1 vol point (SPX, SPY) or 5 vol points (VIX; its lognormal volatilities are about 80%).
- **History filter.** Close above 0, volume at least 1, and 0.05 / vega at most 1 vol point (the tick of 0.05 may not move the volatility by more than one point).

### A.1 Quotes, strike range and spread, by expiry

Script: `rep1.py` (scratch). Counts of the live chains are after the removal of the series with a time to expiry under 0.5 day and of the second
root of a date. "Quotes" are the quotes with bid and ask (live) or with a close (history).

| Live chain, 2026-11-20 | Series | Contracts | Quotes | Pass |
|---|---|---|---|---|
| SPX (16:23 UTC) | 52 | 25,444 | 25,175 | 11,145 |
| SPY (15:58 UTC; American options, Black-76 on the out-of-the-money side only) | 30 | 12,026 | 11,541 | 4,706 |
| VIX (16:22 UTC; the series of 2026-11-25 has no call-put pair) | 12 | 1,410 | 1,329 | 377 |

| SPX history of closes | Series | Contracts with a close | Pass | Selection (days) |
|---|---|---|---|---|
| 2024-06-07 (calm) | 29 | 3,464 | 2,423 | 100 |
| 2024-08-05 (stressed) | 33 | 5,678 | 3,403 | 100 |
| 2026-11-19 (recent) | 33 | 7,541 | 4,509 | 120 |

- The strike range of the history is the range that the command asked for. It is not a result.
- Only a part of the listed contracts has a close: 3,737 of 24,282 (2024-06-07), 5,984 of 30,222 (2024-08-05), 9,647 of 14,768 (2026-11-19).
- The history has no bid, no ask and no spread. It has no expiries beyond the selection.
- The live spreads near the money are small. The series with more than 1,000 days to expiry are poor: 5 to 17 passing quotes near the money, with wide spreads.

### A.2 The forward from put-call parity

Method: for each chain, fit ln F = a + b T over the series with at most 400 days (`rep1.py`). The intercept is a spot estimate. The slope b is
the carry r - q. The implied q is the mean Treasury rate minus b.

- The live forward is smooth in the expiry. The 5 parity estimates of one series agree well for short series and less well for long series.
- The implied q is not reliable. SPY and SPX give different values, and the difference is not explained. Possible causes are the funding rate (the par curve is not the rate of box spreads) and quote noise. Early exercise of the American puts lowers the SPY forward. The calibration needs the carry, not q.
- The history forward is much noisier. A close of a call and a close of a put at one strike can be 4 hours apart. The calm day is acceptable. The two other days are not, and their implied q is not plausible.

### A.3 Static arbitrage on mids and closes

Tests (code `an.py`, function names `arb_checks` and `cal_checks`): (a) monotony and slope of the call-equivalent price C(K) (puts are converted with C = P + df (F - K)): C decreases in K, and the fall is at most df per point of strike; (b) butterfly convexity on triples of
neighbouring strikes; (c) calendar: the total variance w = sigma^2 T does not fall from one expiry to the next at the same k (k from -0.10 to 0.06 in steps of 0.01, linear interpolation in k, only where both smiles have a quote within 0.015).
A violation is any breach of more than 0.001 index points (monotony, butterfly) or any fall of w (calendar). A "beyond-spread" violation is larger than the sum of the half-spreads
of the points that it uses (live) or than the tick 0.05 for each point (history). For the calendar test, a violation counts when sqrt(w) of the later expiry is 1 vol point
(scaled to its time) below the earlier one. "Wide" means that the strikes are at least 0.35% of F apart (25 points on SPX): the test is less sensitive to the price tick.

What the tests show.

- The filter does not remove the violations. It removes the quotes with a wide spread, but a violation beyond the spread has another cause: the quotes of one snapshot are not at one time.
- The live chain has no calendar violation beyond the spread and almost no monotony violation at wide strikes. Butterfly noise remains. The calibration must therefore use weights and a smooth model, not a test that rejects the surface.
- The history is much worse in each test, most on the two active days.
- A volume filter helps the history, but slowly.
- Possible reason (not measured): a close that is some hours old is wrong by delta times the move of the index, which can be more than the price difference of two near strikes.

### A.4 The smile by expiry and the term structure of the at-the-money skew

Method (code `an.py`, function `smile_fit`): a quadratic fit of the implied volatility on k for the quotes that pass, in the window |k| at most c sigma sqrt(T) with c = 1 (floor 0.01),
with at least 6 quotes and 2 on each side. The ATM level is the constant, the skew is the slope d sigma / d k at k = 0.

**The term structure of the skew.** The model of the rough volatility literature is |skew(T)| = A T^(H - 1/2) (Gatheral, Jaisson, Rosenbaum 2018; Fukasawa 2021).
The study regressed ln |skew| on ln T over all series between 5 days and 2 years.

- The ATM level of the live chain is not monotone for short expiries (the calendar of events).
- The live SPX and SPY chains agree. Their slopes support a small H under the rough model.
- The regression error is not the real error. The slope changes much more with the choices of the analyst: the window c and the range of expiries.
- The curve is not a straight line in ln T. The skew falls more slowly at short expiries than at long expiries. The data therefore do not show one power law over the whole range.
- The history of closes is not usable for this estimate. The closes of different times and the small range (to 120 days) give a flat and noisy skew.
- The SPY skew has an American-option error and a shorter list of expiries. It is a check, not a second source.

### A.5 The SPX chain against the VIX index

The method is the official one of Cboe. The Cboe documents that I read on 2026-11-20 (text taken from the PDF with `pdftotext`):

- Cboe, "Cboe Volatility Index Methodology" (the current one): `https://cdn.cboe.com/resources/indices/Volatility_Index_Methodology_Cboe_Volatility_Index.pdf`. The universe: AM-settled SPX options and PM-settled SPXW options that expire at the end of the week, without the SPXW of the date of an AM-settled SPX. The option price is the mid of bid and ask. Once two puts (or calls) with consecutive strikes have a bid of zero, no lower (higher) strike is used. SPX expires at 9:30, SPXW at 16:00. The constant maturity is 30 days with the "30 day bracket method".
- Cboe, "Cboe Volatility Index Mathematics Methodology" (the formulas): `https://cdn.cboe.com/resources/indices/Cboe_Volatility_Index_Mathematics_Methodology.pdf` (listed by the first document; I did not read it. I used the formula of the first document: sigma^2 = (2/T) sum (dK / K^2) e^(RT) Q(K) - (1/T) (F/K0 - 1)^2, and the combination of two terms with the minutes N30 = 43,200 and N365 = 525,600).

My implementation is in `vixf.py`. The terms: the last eligible expiry up to 30 days and the first one after 30 days. The strike sets are those of the quotes that exist (for the closes there is no zero-bid rule: every strike with a close counts, and dK is the half distance of the neighbours).
It uses the Treasury curve with linear interpolation (Cboe uses a bounded cubic spline). The test of the method itself on the Cboe example was not run (the sample data of the document is a picture in the PDF).

The study compared the VIX from the live chain and from the closes of three dates with the published VIX. It also cut the strike range of the live chain.

- The live chain agrees with the VIX as far as the test goes. This is not a proof: the VIX of the snapshot time is not in any file. To close the test, one more live snapshot at the close, with the VIX close of the same day, is needed. The study did not make it.
- The history of closes gives a VIX that is too low on all three dates, most on the stressed day. The main cause is the strike range (the wing is cut): a narrower range on the live chain gives a lower VIX. The rest is the time mismatch of the closes and the missing strikes.
- Rule for a history that must give a VIX: keep strikes from 0.5 to 1.3 and only the expiries up to 40 days. The cost on 2026-11-19 was 33 requests.

### A.6 The VIX options and the VIX futures

**Live chain, 2026-11-20 16:22 UTC (code `vixopt.py`).** 13 expiries, 1,377 quotes with bid and ask. The series VIXW 2026-11-25 has 48 quotes and no
call-put pair. The live VIX forward curve is in backwardation, and its shape in ln F is not linear. The spreads near the money are much smaller
for the monthly options than for the weeklies.

**History and futures, 2026-11-19.** The only date for which the VX settlement file exists. The weekly contracts in the file have the price of the
neighbouring monthly (HIDDEN-ASSUMPTIONS #73), so only the monthly expiries are compared. The VX settlements agree closely with the parity
forwards of the VIX options (closes only, a stressed day). The history of the options reaches less far than the VX file (the selection of the
study and the thin trading). For 2024-06-07 and 2024-08-05 the Cboe site gave no settlement file (the file of a past date is not kept), so the
check is not possible there. The parity forward of 2024-08-05 is too noisy to use.

**Quote counts for a joint fit.**

| Date | VIX series | Quotes | Pass (5 vol points) |
|---|---|---|---|
| 2026-11-20 live | 12 | 1,329 | 377 |
| 2026-11-19 closes | 8 | 306 | 165 |
| 2024-08-05 closes | 7 | 260 | 111 |
| 2024-06-07 closes | 5 | 121 | 36 |

The live chain is enough for a joint fit (7 monthly expiries, to 8 months). The history has only 5 to 8 series with few strikes: enough for a coarse test of a fit, not for the stability study of the wings.

### A.7 Conclusion of Part A

**Which step the live chain supports.**

| Step | Live chain | History of closes |
|---|---|---|
| 1. Heston, Bates (Fourier) | Yes. 46 SPX series from 5 days to 5 years, 11,145 passing quotes. Fit by expiry, weights 1 / spread. | Only a coarse fit of the ATM level and the skew. Not for parameter stability. |
| 2. SABR, local volatility | SABR for each expiry: yes. Local volatility: yes after an arbitrage-free smoothing (SVI or Andreasen-Huge); the butterfly noise needs it. | SABR by expiry: coarse. Local volatility: no (convexity and calendar fail too often). |
| 3. Two-factor Bergomi | Yes. The forward variance curve comes from the VIX strip of each expiry. The ATM skew curve is clean to 2 years. | No. The VIX from closes is too low (A.5). |
| 4. Rough Bergomi | Yes for the skew power law (A.4) and the VIX options for the check. | No for the skew. The 5-minute bars (Part B) are the history that exists. |
| 5. Quintic OU, Guyon-Lekeufack | Quintic: yes (SPX and VIX smiles at one time). Guyon-Lekeufack: needs the daily SPX return and an at-the-money volatility history. The files `SPY_1d.csv` (1993) and `_VIX_1d.csv` (1990) are enough (the paper uses the VIX as the volatility); no option history is needed. | Not needed for the Guyon-Lekeufack fit (the daily files are enough). |
| 6. Joint SPX and VIX fit | Yes. The VIX chain has 7 monthly expiries with usable spreads; the VX settlement files exist for the recent days only. Same-time SPX and VIX quotes are needed (A.5). | Only 5 to 8 VIX series with few strikes. A coarse test only. |

**The filters that a calibration must use.**

1. Keep the root and the expiry together (series). Separate the SPX AM series from the SPXW PM series, and drop the SPX monthly on its own expiry date. Count the time in minutes from the snapshot time to the settlement time.
2. Save the time of the snapshot in the file (it is missing now). The VIX test of A.5 needs it.
3. The forward of each series: parity median over the 5 strikes with the smallest |C - P|. Then fit a smooth carry curve and drop a series whose forward is more than 10 points from the curve.
4. Out-of-the-money quotes only.
5. Live: bid above 0, ask above bid, spread at most 1 vol point (VIX options: 5 vol points). This keeps 11,145 of the SPX quotes. Weight the quotes with 1 / spread in volatility.
6. History: close above 0, volume at least 50 (at least 1,000 on a stressed day), and 0.05 / vega at most 1 vol point. Do not test arbitrage on closes of different times: it fails by construction.
7. Do not reject a surface for butterfly violations of the live chain. Smooth it, or fit a model that has no arbitrage by construction.
8. Cut the expiries beyond 2 years (5 to 17 quotes near the money, wide spreads). Keep the strikes where the quote exists.
9. Request wide strikes (0.5 to 1.3) for the SPX history when a VIX must be built from it.

## 3. Part B: roughness from the 5-minute bars

### B.1 Data and method

Data: the SPY 5-minute bars from Alpaca (IEX feed), 2020-07-27 to 2026-11-19. Each day has 78 bars (the median; the minimum is 72): 1,588 days in the file, 1,575 with at least 60 bars, 1,574 in the daily file. The 1-minute bars: 2025-06-02 to 2026-11-19, 368 days, a median of 390 bars each day.

The daily realized variance RV is the sum of the squared log returns of the bars of the session (the first return is from the open of the first bar). The overnight return is not in it. The log volatility proxy is x(t) = 0.5 ln RV(t).

The estimator of Gatheral, Jaisson and Rosenbaum (2018): m(q, D) = mean of |x(t + D) - x(t)|^q. In a model with Hurst exponent H, m(q, D) is proportional to D^(q H). I regress ln m(q, D) on ln D for D = 1 to 20 days and
q in 0.5, 1, 1.5, 2, 3, then take H from zeta(q) = q H (the table gives zeta(2) / 2, and the slope through the origin of all q: they differ by at most 0.01). The standard error is the standard deviation of 300 block bootstraps (blocks of 60 days; 30 days for the 1-minute sample).
I also fitted the noise-aware form m(2, D) = a + b D^(2H) over D = 1 to 30 (a is twice the variance of the measurement noise of x; grid search for H). This is the idea of the critics; it is not their estimator.

### B.2 Results

Code: `hb.py`, `hb2.py` to `hb7.py` in the scratch folder.

The bars gave H for these cases: the 5-minute RV (lags 1 to 20, other lag ranges, one year each, and the noise-aware fit), and the 1-minute RV against
5-, 15- and 30-minute RV on the same days. The estimators from the daily files are in this table.

| Measure of the volatility (daily files) | Period | Days | H, lags 1 to 20 | Standard error | Other lags |
|---|---|---|---|---|---|
| Parkinson range estimator (daily high and low) | 1993-01-29 to 2026-11-18 | 8,510 | 0.076 | 0.008 | since 2020-07-27: 0.097 (0.013); 1993 to 2009: 0.049 |
| Garman-Klass | same | 8,510 | 0.081 | 0.009 | since 2020-07-27: 0.106; 1993 to 2009: 0.054 |
| Rogers-Satchell | same | 8,510 | 0.027 | 0.008 | since 2020-07-27: 0.066 |
| ln absolute close-to-close return | 1993 to 2026 | 8,509 | 0.007 | 0.003 | |

What the results show.

- The 5-minute estimate is small and close to the old literature value (0.1). Its sampling error is small, but the estimate depends on the lags: it falls at longer lags. A rough process would give the same H at all lags. The lines of the log-log regression are curved.
- The 1-minute RV gives nearly the same H as the 5-minute RV on the same days. Coarser sampling gives a slightly smaller H. So the measurement noise of RV in this sample is small. The signature plot supports this.
- The less precise the daily estimator, the smaller H. The range estimators and the absolute return (almost white noise) are in the table. This is the effect that Cont and Das describe. An estimate of H is a property of the estimator and the sample, not only of the process.
- The VIX, which is a 30-day average, gives a much larger H. It is smoother by construction. It is not comparable to the RV estimate.

### B.3 The problem of the estimate

The critique. Cont and Das (2024) show that a volatility with H = 1/2 can look rough in the realized volatility, because of the estimation error of RV. Fukasawa, Takabatake and Westphal (2022) say that the scaling method suffers from the estimation error of the latent volatility, and they propose a corrected estimator; their result is that volatility is rough, even rougher than 0.1. The two groups disagree on the data. I did not implement either corrected estimator.

My tests with simulations (code `hb5.py`, `hb6.py`; 100 paths of 1,574 days each, the same estimator).

| True process of x | Noise sd of x | Mean H estimate | Spread |
|---|---|---|---|
| fractional Brownian motion, H = 0.5 | 0 / 0.08 / 0.25 | 0.497 / 0.484 / 0.406 | 0.025 |
| H = 0.3 | 0 / 0.08 / 0.25 | 0.301 / 0.287 / 0.216 | 0.02 |
| H = 0.1 | 0 / 0.08 / 0.25 | 0.100 / 0.093 / 0.058 | 0.01 |
| AR(1), rho = 0.5 (smooth) | 0 / 0.08 | 0.081 / 0.080 | 0.01 |
| AR(1), rho = 0.7 (smooth) | 0 / 0.08 | 0.168 / 0.163 | 0.015 |
| AR(1), rho = 0.85 | 0 / 0.08 | 0.294 / 0.272 | 0.02 |
| 2-factor AR(1) (rho 0.4 and 0.97, half of the variance each) | 0.08 | 0.114 | 0.011 |
| 3-factor AR(1) (rho 0.3, 0.8, 0.98) | 0.08 | 0.097 | 0.012 |

- A small white measurement noise (0.08 in the simulation) lowers H by 0.01 to 0.02 only. It does not turn H = 0.5 into a small H. Noise of 0.25 (the size of a range estimator) lowers it by 0.09. So the pure noise story explains the range estimators but not the 5-minute RV result.
- A smooth AR(1) and a smooth multi-factor model, with a persistence like that of the data, give values of H like those of the data. So the scaling regression on daily data cannot separate a rough process from a smooth process that mean-reverts fast. The scaling in D is not a power law in the data either (the curvature above).
- One daily step of x is large against its level. This is the mark of fast mean reversion, but also of jumps in the news.

### B.4 What the IEX feed does to the realized variance

- The free plan gives the IEX exchange only. It is a small part of the consolidated volume of SPY. The 5-minute bars have 78 of 78 bars on the usual day, so each interval has an IEX trade. A bar close is the last IEX trade, not the last trade of the market.
- The study compared the IEX return and the IEX RV with the official daily prices. The return of the day agrees closely. The level of RV is a little low, and its ratio to the Parkinson estimator is stable over the years.
- A constant factor does not change H. A factor that changes in time does. The IEX share changes over the sample, but the ratio to Parkinson does not. I take the effect on H as small, but I did not test it with the consolidated bars (Yahoo refused earlier, #90).
- The 1-minute and 5-minute results agree. This does not prove that the IEX sampling is harmless: both are IEX. A different source of bars (consolidated) is needed for that.

### B.5 What the data can show and what it cannot

- It shows that the daily realized variance of SPY has short-lag increments that scale with a small exponent, with a small sampling error, in each year of the sample, and with the 1-minute and 5-minute data.
- It shows that the option skew term structure, which is independent data, also gives a small H under the rough model.
- It does not show that the process is rough. A smooth two- or three-factor model gives a similar estimate with the same method. The estimate changes with the lag range. The corrected estimators of the literature disagree on the answer.
- It does not give a precise H.
- It does not give the overnight part and does not give the true spot volatility. Daily data of 6.3 years has only one regime of stress (2022, 2025 spring, 2026).
- Consequence for the plan. The rough models (steps 4 to 6) fit the SPX smile and are worth the test. The choice between a rough and a smooth model must be made on the smile and the VIX, not on the RV scaling. Ticket 4 includes the comparison with a smooth two-factor model.

## 4. Study guide

All entries were checked by a web search on 2026-11-20 (title, authors, year, journal, pages as the search result gave them). I read the full text of none of them, except the parts that I name in sections A.5 and the Heston values (Chan 2018). The Wilmott and Risk papers are behind a paywall: for these the page numbers come from a catalogue record. Where a detail was not confirmed it says so.

You know the SOA INV-201 level: Black-Scholes, Ito, risk-neutral pricing, short-rate models, Heston basics. The prerequisites below are what is missing.

**Step 1. Heston and Bates with Fourier pricing.** Prerequisites: the characteristic function of a log price, the Riccati equations of an affine model, the Fourier inversion formulas, the branch problem of the complex logarithm.

1. S. L. Heston (1993), "A closed-form solution for options with stochastic volatility with applications to bond and currency options", Review of Financial Studies 6(2), 327-343. The model and the pricing formula.
2. H. Albrecher, P. Mayer, W. Schoutens, J. Tistaert (2007), "The little Heston trap", Wilmott 2007(1), 83-92. The stable form of the characteristic function. And R. Lord, C. Kahl (2010), "Complex logarithms in Heston-like models", Mathematical Finance (volume and pages not confirmed by my search; a 2006 Tinbergen working paper TI 2006-065 exists).
3. P. Carr, D. Madan (1999), "Option valuation using the fast Fourier transform", Journal of Computational Finance 2(4), 61-73. And D. S. Bates (1996), "Jumps and stochastic volatility: exchange rate processes implicit in Deutsche Mark options", Review of Financial Studies 9(1), 69-107 (the jumps of the Bates model). Book: J. Gatheral (2006), "The Volatility Surface: A Practitioner's Guide", Wiley, chapters 1 to 3 (stochastic and local volatility, Heston, the implied volatility surface; the chapter list is from the Wiley catalogue).

**Step 2. SABR and local volatility.** Prerequisites: Dupire's equation, the implied volatility as an expansion in the expiry, arbitrage-free interpolation of a smile.

1. P. S. Hagan, D. Kumar, A. S. Lesniewski, D. E. Woodward (2002), "Managing smile risk", Wilmott Magazine, July 2002, 84-108. The SABR model and its formula. And J. Oblój (2008), "Fine-tune your smile: correction to Hagan et al.", arXiv:0708.0998.
2. B. Dupire (1994), "Pricing with a smile", Risk 7(1) (the volume is from a Wikipedia citation of one source; the Risk page confirms the title and January 1994).
3. J. Gatheral, A. Jacquier (2014), "Arbitrage-free SVI volatility surfaces", Quantitative Finance 14(1), 59-71. And J. Andreasen, B. Huge (2011), "Volatility interpolation", Risk 24(3), 76-80 (the issue and pages are from one catalogue record).

**Step 3. Two-factor Bergomi (forward variance).** Prerequisites: variance swaps and the forward variance curve, the log-contract replication (the VIX formula), Gaussian factors and their moments.

1. L. Bergomi (2005), "Smile dynamics II", Risk 18 (October 2005), 67-73. The two-factor model.
2. L. Bergomi (2016), "Stochastic Volatility Modeling", Chapman and Hall/CRC. The chapters on forward variance models, the two-factor model and the calibration to VIX futures and options (the chapter list is from the publisher page).
3. The Cboe VIX methodology documents (section A.5) for the strip formula.

**Step 4. Rough Bergomi, simulation, and the roughness estimate.** Prerequisites: fractional Brownian motion and the Volterra kernel, the Hurst exponent, the hybrid simulation scheme, Monte Carlo variance reduction.

1. J. Gatheral, T. Jaisson, M. Rosenbaum (2018), "Volatility is rough", Quantitative Finance 18(6), 933-949 (arXiv:1410.3394). The estimate of H from the moments of the increments.
2. C. Bayer, P. Friz, J. Gatheral (2016), "Pricing under rough volatility", Quantitative Finance 16(6), 887-904. The rough Bergomi model.
3. M. Bennedsen, A. Lunde, M. S. Pakkanen (2017), "Hybrid scheme for Brownian semistationary processes", Finance and Stochastics 21(4), 931-965 (arXiv:1507.03004). And R. McCrickerd, M. S. Pakkanen, "Turbocharging Monte Carlo pricing for the rough Bergomi model" (arXiv:1708.02563; the journal is not confirmed by my search). For the critique: R. Cont, P. Das (2024), "Rough volatility: fact or artefact?", Sankhya B 86(1), 191-223 (arXiv:2203.13820); M. Fukasawa, T. Takabatake, R. Westphal (2022), "Consistent estimation for fractional stochastic volatility model under high-frequency asymptotics", Mathematical Finance 32(4), 1086-1132 (arXiv:1905.04852, first titled "Is volatility rough?"); M. Fukasawa (2021), "Volatility has to be rough", Quantitative Finance 21(1), 1-8.

**Step 5. The quintic Ornstein-Uhlenbeck model and the path-dependent volatility of Guyon and Lekeufack.** Prerequisites: polynomial functions of a Gaussian process and their moments, the VIX as the square root of a conditional expectation, the linear regression of volatility on past returns.

1. E. Abi Jaber, C. Illand, S. Li (2023), "The quintic Ornstein-Uhlenbeck volatility model that jointly calibrates SPX and VIX smiles", Risk (arXiv:2212.10917; the date of the Risk issue is from a search summary).
2. J. Guyon, J. Lekeufack (2023), "Volatility is (mostly) path-dependent", Quantitative Finance 23(9), 1221-1258.
3. Background for the existence and positivity of the Guyon-Lekeufack model: R. Andres, B. Jourdain (arXiv:2408.02477, as listed by the search). I did not read it.

**Step 6. The joint fit to SPX and VIX smiles.** Prerequisites: the VIX as a function of the SPX path, the joint calibration problem, the fit measure in vol points.

1. J. Guyon (2020), "The joint S&P 500/VIX smile calibration puzzle solved", Risk, April 2020 (SSRN record).
2. J. Gatheral, P. Jusselin, M. Rosenbaum (2020), "The quadratic rough Heston model and the joint S&P 500/VIX smile calibration problem", Risk (arXiv:2001.01789).
3. A. Jacquier, C. Martini, A. Muguruza (2018), "On VIX futures in the rough Bergomi model", Quantitative Finance 18(1), 45-61. And S. E. Rømer (2022), "Empirical analysis of rough and classical stochastic volatility models to the SPX and VIX markets", Quantitative Finance 22(10), 1805-1838. Rømer reports that classical two-factor models fit the joint SPX and VIX data well without roughness: it is the comparison that ticket 6 makes.

**Reference values for the tests.** The Heston call price of the test in ticket 1 (S = 100, K = 100, r = q = 0, v0 = 0.0175, theta = 0.0398, kappa = 1.5768, vol of variance 0.5751, rho = -0.5711): 5.785155450 for T = 1 and 22.318945791 for T = 10.
Source: T. L. Chan, "Singular Fourier-Pade series expansion of European option prices", arXiv:1706.06709v3 (November 2017; the PDF says "To appear in Quantitative Finance"; the published volume was not checked), equation 105 and appendix B. I read these numbers in the PDF.

## 5. Defects, doubts and what was not done

- **Defect (not corrected): roots are mixed.** `fill_from_mids` (`rust/src/market/option_history.rs`) groups the quotes of a chain by the expiry date only. In the 2026 chain 6 dates have two roots (SPX AM and SPXW PM), and the quotes of the second root replace the first in the same strike slot. The forward and the volatility of the snapshot for those dates mix two settlement times. The same code is used for the history. The study did not use the snapshot volatilities; it grouped by (root, expiry) in its own code. Ticket 7 includes the correction (group by root; a test with two roots on one date). I did not correct it because it does not block the commands.
- **Defect to know: no snapshot time.** The snapshot has the date only. The study used the time of the file. The VIX test (A.5) and the time to expiry need the time.
- **The rate.** The par Treasury curve is used as a continuously compounded rate. The carry r - q of the chains shows that it is not the rate of the options (A.2). I did not test the SOFR curve (`fa rates nyfed`).
- **The VIX test of the live chain is open** (A.5). One more snapshot at the close with the VIX close would close it. The market was open for the rest of the task.
- **The VIX method is my reading of the Cboe document.** The 30-day bracket detail (the last expiry up to 30 days and the first after) and the days that count as end of week (Friday, or Thursday before a closed Friday) are my reading. The check on the official sample data was not run.
- **The tolerance of the arbitrage tests is my choice** (0.001 index points; the tick of 0.05; 1 vol point). The counts depend on it. The order of the results does not.
- **Part B uses one symbol and one source.** The IEX effect on the roughness is not tested against consolidated bars. The corrected estimators of Fukasawa and co-authors and of Cont and Das were not implemented. The "noise-aware" fit is my simple version.
- **The 400 request limit.** The task used 284 requests, and the earlier live chains about 50. No 401 or 403 occurred. One Cboe request for each past VX date was refused by the missing file, not by the host.
- **Not done:** SPY history; NDX, RUT or other index chains; any model; the VIX futures history of single contracts (`fa futures history` was not tried).

## 6. The tickets

The seven tickets are in `PLANNING/board/T-20261120-vol-<n>-<slug>.md` (status `backlog`):

| File | Title |
|---|---|
| `T-20261120-vol-1-heston-bates.md` | Price and fit the Heston and Bates models with Fourier methods |
| `T-20261120-vol-2-sabr-localvol.md` | Fit SABR smiles and a local volatility surface |
| `T-20261120-vol-3-bergomi-2f.md` | Fit a two-factor Bergomi forward variance model |
| `T-20261120-vol-4-rough-bergomi.md` | Simulate rough Bergomi and estimate the roughness |
| `T-20261120-vol-5-quintic-pdv.md` | Fit the quintic OU model and the path-dependent volatility model |
| `T-20261120-vol-6-joint-spx-vix.md` | Fit SPX and VIX smiles together and compare the models |
| `T-20261120-vol-7-chain-copy.md` | Copy the option chains each day to keep bid and ask |

## 7. Scratch code (not in the repo)

Folder `vol/` of the scratchpad of this session. `vc.py` (load, Black-76, forward, treasury), `an.py` (filter, arbitrage tests, smile fit), `rep1.py` (tables A.1 to A.4; `python3 -I rep1.py SPX_live`),
`vixf.py` (the VIX formula), `vixtrunc.py`, `vixwide.py`, `vixopt.py` (A.6), `volmin.py` (volume filter), `hb.py` and `hb1.py` to `hb7.py` (Part B), `PROGRESS.md`.
A person who wants the numbers again needs the same Alpaca key, the commands of the first table, and these files.
