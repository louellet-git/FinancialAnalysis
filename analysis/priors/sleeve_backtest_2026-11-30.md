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
5. **Concentration.** Three years give most of the excess; the 2026 row is a partial year.

## 6. What it does

It shows that the rule can be run as written on each past date: 20 names on each of the 36 dates, the data check works
on old filings, and no date was refused. It gives the size of the risk of 20 names (a drawdown of -52% in 2020). It does
not admit the sleeve and it does not replace the T1 test ("No trades until T1 passes" stays for any claim that the
model is proven). The sleeve goes to paper only through the order task and the evaluation rule of Quality and Risk.
