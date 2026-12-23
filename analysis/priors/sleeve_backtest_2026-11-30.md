# Backtest Report of the DCF Sleeve Rule (S3b)

*The page of the run: `analysis/priors/sleeve_backtest_2026-11-30_page.txt`. The rule `dcf-sleeve-paper-v1` (trading/hypotheses/dcf-sleeve-paper-v1.toml) on the signal panel, 2018 to 2026, with
no change to the rule. Chain row S3b, ticket `T-20261130-sleeve-backtest-report`. Author: the Head of Fundamental
Research, 2026-11-30.*

**Read this first.** This is a description of the rule, not a test. The rule and its 30 billion US$ revenue cut were
chosen with runs on 2017 to 2026, and the parameter table of the rule is fitted on all years. The universe is the list
of today (survivor bias). The returns are price returns (no dividends). The test of the rule is the paper record after
the first order, read with the evaluation rule of Quality and Risk. Do not use the numbers below as an expected return.
The survivor bias works FOR the sleeve: cheap companies against the model fail more often, and the failed ones are not in
the list of today, so the excess below is an upper value of unknown size until M1. In sample and not blind: this report
makes no claim of an edge.

## 1. The run

| Item | Value |
|---|---|
| Command | `fa portfolio backtest --strategy dcf-sleeve --panel PANEL --start 2018-01-01 --cache STORE --checks-out F --names-out F --page F --out F` |
| Panel | `fa portfolio panel --tickers-file trading/hypotheses/data/dcf_sleeve_universe.txt --start 2018-01-01 --table analysis/priors/process_priors_2026-11-19.toml --paths 1000 --seed 7`; 339,467 rows, 804 tickers with a standard-template model, 585 days; build 823 s on 4 threads. The header of the panel holds the build time and the thread count, so a panel built again has another hash (the page of record names 933a1036fed1; an earlier build had a06ed9922ae5 and a rebuild of the validator 7c904cbcd9f6) and gives the same results (the validator of Quality and Risk reproduced each number from its own build) |
| Code | branch `claude/sleeve-backtest-report`, commit e524050 (the head of the run of record of the page; main 82d749c merged) |
| Store | 48f0b333 |
| Run time | 22 s (the panel is read; no model is run) |
| Sleeve dates | 36 (the first trading day on or after the 20th of March, May, August and November; first 2018-03-20, last 2026-11-20) |

## 2. Result (price returns, after a cost of 10 basis points on each traded value)

| Line | Annual return | Total | Volatility | Maximum drawdown |
|---|---:|---:|---:|---:|
| Sleeve (20 names) | +23.04% | +503.6% | 27.3% | -52.0% (2020-01-16 to 2020-03-23) |
| Benchmark (all eligible names, equal weight) | +14.77% | +230.3% | 21.7% | -39.4% |
| SPY (price only, no dividends) | +11.38% | +154.6% | 19.1% | -34.1% |

The excess of the sleeve over the benchmark (the measure of the stock choice) is +8.27% a year, an upper value: the survivor bias works for the sleeve (section 5). The excess of SPY over
the benchmark is -3.39% a year (the size and the equal-weight tilt of the list of today).

**By year** (calendar years; 2018 starts on 2018-03-20 and 2026 ends on 2026-11-20):

| Year | Sleeve | Benchmark | Sleeve - benchmark |
|---|---:|---:|---:|
| 2018 | -10.47% | -9.29% | -1.17 |
| 2019 | +37.72% | +35.18% | +2.55 |
| 2020 | +22.10% | +24.29% | -2.19 |
| 2021 | +46.30% | +29.92% | +16.37 |
| 2022 | +3.13% | -11.77% | +14.89 |
| 2023 | +25.63% | +25.31% | +0.32 |
| 2024 | +29.16% | +18.16% | +11.00 |
| 2025 | +18.93% | +14.51% | +4.41 |
| 2026 | +37.71% | +11.49% | +26.21 |

The sleeve is above the benchmark in 7 of 9 years. Three years (2021, 2022, 2026) give most of the total excess.

**Monthly excess** (printed by the command; calendar months): 105 months, mean +0.74% a month, above 0 in 62 months;
Newey-West t 2.35 with 12 lags.

**Deflated Sharpe ratio** (printed by the command): Sharpe 0.90 a year over 2,181 days; at least 23 trials (the 22 prior
variants of the rule file and the 30 billion US$ cut, chosen on these years; the signal, the universe and the 20 names
were choices too, so the true count is higher). With no other logged result, SR0 uses the variance of the estimate of this
Sharpe ratio as the variance of the trials (a convention of risk.rs); the best Sharpe of 23 trials by chance is 0.66 a
year; the probability that the true Sharpe is above it is 0.757. That is below 0.95: the result can come from the search
that chose the rule.

**Placebo of the harness** (printed by the command with `--placebo-seeds 20`; the gate of Quality and Risk asked for it):
the same rule with P50 / close shuffled among the eligible names inside each date, seeds 1 to 20, the same dates, cost,
data check and benchmark. The excess over the benchmark has a mean of -1.21% a year (standard error 0.56%, standard
deviation 2.49%, from -5.31% to +4.70%). The rule's +8.27% is above all 20 seeds. The page says that the placebo is not
centred (2.2 standard errors below 0). The drag is the cost of a random portfolio, not a fault of the harness:
- turnover: a random set of 20 changes almost all names at each date: 3.8 a year one way (seeds 1 and 7) against 0.37 for
  the benchmark; at 10 basis points on each traded value that is about 0.69 points a year more cost;
- volatility: 20 random names have a volatility of about 23.2% against 21.7% for the benchmark; the lower compound return
  of a more volatile portfolio is about (0.232^2 - 0.217^2) / 2 = 0.34 points a year.
Together about 1.03 points a year, inside one standard error of the measured 1.21. The validator of Quality and Risk tested
this directly: the same 20-seed placebo at a cost of 0 gives -0.41% a year (standard error 0.56; the estimate above was
-0.34), and the ARITHMETIC mean excess at a cost of 0 is -0.11% (standard error 0.48). So the harness is centred, and the
drag is cost plus compounding. The measured split: cost about 0.80 points a year, volatility about 0.27 points (22.9%
against 21.7%); the same sum as the estimate (0.69 + 0.34). The rule itself has a turnover of 1.35
a year and a volatility of 27.3%, and its +8.27% is after its own cost and volatility.
The placebo reading depends on the store. On store 5db94b0 (closes to 2026-11-25) the validator of Quality and Risk got
sleeve +23.16%, benchmark +14.99%, excess +8.17%, and a 20-seed placebo mean of -0.31% a year (centred), against -1.21%
(not centred) on 48f0b33. Store 48f0b33 stays the page of record.

## 3. Risk and cost

- 20 names at 5% each; the sleeve has more risk than the benchmark: volatility 27.3% against 21.7%, worst day -12.0%
  (2020-03-09), worst 5 days -26.9%, CVaR 95 -3.78% a day. In 2020-03 the sleeve lost 26.2% (the benchmark 18.0%).
- Maximum drawdown (QUALITY-STANDARDS section 8): sleeve -52.0%, benchmark -39.4%; 1.5 times the benchmark is -59.1%,
  so the sleeve is within the limit, with a margin of 7 points.
- Turnover 1.35 a year (one way), 904 trades, cost 5.6% of the start value over the run.

## 4. The data check (rule 7)

No date was refused. There were 53 skips (47 for the price basis, 8 for the share count since the last 10-K). The price
basis was not checked for 4.1 picks a date on average (at most 6, below the limit of 10): companies with more than one
class of shares have no plain cover count. The check reads the closes with the splits taken out (as traded) and the
SEC covers as filed. The live command `fa dcf sleeve` gives the same list, the same log and the same output with this
code as with main on 2024-08-20, 2025-11-20, 2026-08-20 and 2026-11-23 (store 48f0b33; the data check functions are now
shared). The split correction of the closes is in the backtest only; the live command reads the closes of its own date.

## 5. What this does not show

1. **In sample.** The signal (P50 / price), the 30 billion US$ cut and the table were chosen or fitted with these
   years. A result of this size is what a rule chosen on its own sample can show; the deflated Sharpe ratio (0.757) does
   not exclude it.
2. **Survivor bias, in the direction of the sleeve.** The universe is the list of today. A company that failed or was
   removed is not in it. Cheap companies against the model fail more often than others, so the missing failures are more
   likely to be sleeve names than benchmark names. The excess of +8.27% is too high by an amount that this run cannot
   measure. M1 (the universe of each date with the companies that left) is needed to measure it.
3. **Price returns.** No dividends on any line. The sleeve and the benchmark hold similar kinds of companies, so the
   effect on the excess is probably small; it is not measured.
4. **The liquidity floor.** The prices of the store are adjusted for splits only (prices.meta.json), so the close x the
   volume is the traded dollars of each date, and the 10 million US$ floor is in the dollars of each date (no inflation
   change). The 20-day volume of the panel needs 10 days with a volume (the live command needs 20).
5. **Concentration.** Three years give most of the excess; the 2026 row is a partial year. Section 7 gives the names.
6. **The engine is not the engine of v1.** Rule 2 fixes the engine of the commit of the rule file (b6109ad). The panel of
   this run uses the engine of main. Since PR 333 (b23fadc) main gives the regulated utilities the template `utility`,
   and only the template `standard` is eligible. So the backtest has no utilities, and v1 has them. Found on 2026-12-01
   with the live command: on 2024-08-20, 2025-11-20, 2026-08-20 and 2026-11-23 main has 10 to 12 fewer eligible names
   than b6109ad, and on 2024-08-20 one of the 20 names differs (b6109ad: UGI; main: BJ). The other three dates have the
   same 20 names. The effect on the numbers of this report is not measured; the benchmark of the backtest has no utilities either.

## 6. What it does

It shows that the rule can be run as written on each past date: 20 names on each of the 36 dates, the data check works
on old filings, and no date was refused. It gives the size of the risk of 20 names (a drawdown of -52% in 2020). It does
not admit the sleeve and it does not replace the T1 test ("No trades until T1 passes" stays for any claim that the
model is proven). The sleeve goes to paper only through the order task and the evaluation rule of Quality and Risk.

## 7. Factor exposure and contributions by name (added 2026-12-01)

*Asked by the Head of Staff after reading this report (ticket `T-20261201-s3b-additions`): how much of the excess is a
factor tilt that an index fund gives at a lower cost, and how much comes from a few names. The page of this run:
`analysis/priors/sleeve_backtest_2026-12-01_factors_page.txt`. Command: the command of section 1 with
`--placebo-seeds 20 --factors DIR`, on a panel built again (sha256 0147cbade673) with the code of the branch
`claude/s3b-additions`. All the numbers of sections 2 to 4 are the same on this page. This section is a description,
not a pass rule.*

**Factor exposure.** The monthly excess of the sleeve over the benchmark, on the five factors of Fama and French and
the momentum factor, with an intercept. Ordinary least squares; Newey-West standard errors with 12 lags. 103 months,
2018-03 to 2026-09 (the factor files stop at 2026-09; the run has 105 months of excess).

| Term | Value | t |
|---|---:|---:|
| Intercept (alpha) | +0.66% a month (+7.92% a year, times 12) | 3.10 (2.95 with 4 lags) |
| Mkt-RF (market, relative to the benchmark; not a beta) | +0.109 | 0.90 |
| SMB (small minus big) | +0.352 | 3.42 |
| HML (value) | +0.183 | 1.49 |
| RMW (profitability) | +0.076 | 0.46 |
| CMA (low investment) | +0.362 | 1.86 |
| Mom (momentum) | -0.314 | -4.87 |

The six factors explain 51% of the variance of the monthly excess (R-squared 0.510).

What this shows:
- **Size.** The sleeve holds smaller companies than the benchmark (SMB +0.35, t 3.42). The 30 billion US$ revenue cut
  and a ratio to the price may push to smaller names; this is not tested.
- **Against momentum.** The sleeve holds names after a fall of the price (Mom -0.31, t -4.87). A value against the price
  is high when the price fell. This tilt cost the sleeve in the months when momentum was strong.
- **Value and low investment.** Both loadings are positive (HML +0.18, CMA +0.36) but neither has a t above 2.
- **The intercept stays.** After the six factors, +0.66% a month remains (t 3.10 with 12 lags; the t depends on the
  lags: 2.95 with 4 lags). In this run, the size tilt does not explain the excess, and the momentum tilt works against
  it. This is a description of the run, not a claim of an edge.

Read the intercept with the limits of section 5. The survivor bias (section 5, item 2) is in the excess before the
factors: the sleeve and the benchmark both hold only the companies of today's list. The factors take the part of the bias
that moves with them, and the intercept keeps the rest. So the intercept is not a clean measure of skill, and the size
and the sign of the bias in it are unknown. In sample and not blind: no claim of an edge.

**Contributions by name.** The contribution of a name in one period is its weight at the start of the period times its
price return less the benchmark return in that period. A period runs from one rebalance date to the next. The sum of the
periods is ARITHMETIC: it is not the compounded excess of section 2. The contributions use price returns, so they are
before the cost of the sleeve (the benchmark return is after its own cost).

| Item | Value |
|---|---|
| Names held in the run | 112 |
| Sum of all contributions (before the cost of the sleeve) | +90.70% |
| The same periods from the NAV (after the cost of the sleeve) | +88.28% |
| Difference | +2.42 points: the cost of the sleeve trades. Check: a turnover of 1.35 a year one way is about 2.7 a year of traded value; at 10 basis points over 8.7 years that is about 2.3 points |
| The 5 largest | CZR +10.85%, PBF +8.30%, OVV +5.70%, BJ +5.12%, FANG +4.36%; together +34.33%, 38% of the sum |
| The sum without the 5 largest | +56.37% |
| The 5 smallest | ADT -6.45%, CPB -3.91%, VTRS -3.37%, VIRT -3.03%, CAG -3.00% |
| Periods that start in 2026 (29 names) | sum +14.08%; OSCR +3.81% and CROX +3.50% give 52% of it |

What this shows: five names give 38% of the arithmetic sum, and the sum stays positive without them (+56.37%). So the
excess does not come from one or two names. Three of the five largest are energy names (PBF, OVV, FANG). In 2026, two
names give half of the sum. The 2026 row of section 2 (+26.21 points) is a different measure: it is compounded, and it
starts on 2026-01-01, inside the period that starts on 2025-11-20.

---

**Note of 2026-12-23 (the result above stays as it ran).** ConocoPhillips (COP) tagged its diluted shares 1,000 times too small for 2017 to
2019. On the model dates 2019-02-22 to 2022-02-11 the value of COP was thus much too high, and the rule could select it. The mapping corrects
this from 2026-12-22 (pull request 587).
- Where it can have an effect: 4 of the 36 rebalance dates (2021-03-22 to 2021-11-22), the dates that use the revenue of 2020. On the other dates in
  the period, the revenue of COP was above the 30 billion US$ cut of the rule, so the rule left COP out.
- Size, if the sleeve held COP on all four dates: about +4.0 points of the arithmetic sum of +90.7 points, or 0.4 to 0.5 points a year
  (over 8.7 years) of the excess return of +8.27%. The file of the names is not in the repo, so I did not see if COP was held.
- Method: 5% (one of 20 names) times the price return of COP in each of the four periods: +6.0%, -4.7%, +36.2% and +42.9% (rebalance dates
  2021-03-22, 05-20, 08-20, 11-22 and 2022-03-21). The sum is +4.02 points. Less the return of SPY in the same periods, it is +3.4 points.
- Limit: this is the part of COP only. The true effect is this part less the part of the name that would take its place. That name is not
  known, so +4.0 is an estimate of the size and not a proven upper limit.
- The data check of rule 7 does not find this fault: it reads the cover share count and not the diluted shares. The new check
  `fa dcf sleeve --share-check` finds it before a new list.
