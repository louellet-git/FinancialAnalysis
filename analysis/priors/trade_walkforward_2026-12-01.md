# Trade-Level Walk-Forward Test: Run of Record (V5)

*The hypothesis `trading/hypotheses/trade-walkforward-v1.toml` (pre-registered at afebe65; design gate and code gate of
Quality and Risk passed) on the signal panel. Chain row V5, ticket `T-20261121-trade-level-backtest`. Author: the Head of
Fundamental Research, 2026-12-01. Page of the run: `analysis/priors/trade_walkforward_2026-12-01_page.txt`; run log:
`trading/runs/trade-walkforward-v1/20261201T001440Z.json`.*

**Result: TOTAL FAIL.** The rule chosen walk-forward from the 144 rules does not earn more than the equal weight of the
same names on the same days. P1 fails (t 0.51). The placebo, the two halves and the trade count pass, and the result is
labelled SURVIVOR BIAS. This is a negative result for the trade rules of the grid, on survivors, 2018 to 2026.

## 1. The run

| Item | Value |
|---|---|
| Panel | `fa portfolio panel --tickers-file trading/hypotheses/data/dcf_sleeve_universe.txt --start 2018-01-01 --table trading/hypotheses/data/process_priors_cut2016.toml --paths 1000 --seed 7`; 328,109 rows, 804 tickers, 585 days; build 835 s on 4 threads; store 48f0b333 |
| Grid | `fa portfolio trades --rules trading/hypotheses/data/trade-walkforward-v1-rules.toml`: 297,360 trades of 144 rules on 690 tickers and 260,289 weekly rows; 2.7 s |
| Placebo grid | the same with `--shuffle 7`; 4.0 s |
| Walk-forward | `fa portfolio walkforward --trades ... --placebo-trades ... --hypothesis trading/hypotheses/trade-walkforward-v1.toml`; 2.4 s for the pass, 8.5 s in all |
| Code | branch `claude/trade-level-backtest-v5`, commit 15f1c52 |

## 2. The pass rules (pre-registered)

| Part | Value | Result |
|---|---|---|
| P1 mean excess, monthly means, Newey-West 12 lags | +0.995% a month, t 0.51, 62 months, 302 trades (the mean excess of a trade is -1.41%) | FAIL |
| P2 placebo (the whole procedure on the shuffled score) | t 0.93 | PASS (the harness is centred) |
| P3 each half above 0 | before 2022: +0.14% (37 months); from 2022: +2.26% (25 months) | PASS |
| P4 at least 200 trades | 302 | PASS |
| P5 survivor bias | the universe is today's list | NOT A PASS |
| **Total** | | **FAIL (P1)** |

## 3. What the run shows (reported, no pass rule)

- The chosen rules are almost all long. From 2021 the choice stays on one rule: buy below P10, target P50, stop 30%, 52
  weeks. The long trades have a mean return of +19.3% but a mean excess of -1.4%: they move with the market, not above
  it.
- The 60 short trades lose (mean excess -1.5%; -2.0% with a borrow fee of 300 basis points a year).
- The in-sample best rule (labelled "chosen with later data, not a result") has a mean trade return of +45.2% on 125
  trades; the walk-forward cannot find it early enough to earn it. That gap is the size of the selection error.
- Deflated Sharpe ratio of the walk-forward path with 166 trials: Sharpe 2.52 a year against SR0 6.99; probability 0.000.
  The path Sharpe uses the mean RAW trade return by signal week (rough, because holds overlap), while P1 is on the excess;
  on the excess path the Sharpe is about 0.24 a year (the validator of Quality and Risk), so the deflated Sharpe ratio
  fails in both readings.
- How to read P1: 34 of the 62 months hold 2 trades or fewer, so a few thin months lift the monthly mean (+0.995%), while
  the mean excess of a trade is -1.41% (trade-level t -0.45). P1 fails with Newey-West 0, 6 and 12 lags. The t of the
  short side alone is not quoted: it rests on 5 months.
- Worst 5% of the trades: below -30.3%; the mean of the worst 16 is -46.1%.

## 4. Limits

- Survivor bias (today's list): it flatters the longs and hurts the shorts. M1 is needed for a test of record.
- Price returns; daily bars; the borrow fee of 50 basis points a year is an assumption (A-204).
- The harness line "the parameter table was fitted on all years of the cache" is the generic text of the harness for
  value-rank. This run used the cut-2016 table, which uses only the fiscal years up to 2016 (with the facts of today, so
  a later restatement of an old year stays; the fiscal year 2016 was filed in 2017). The window is not
  clean for the other reason that the page gives (the years were seen by earlier runs).

## 5. What it means for the chain

The trade rules of this grid do not give an edge after the selection, even on survivors. The model's value range is not
a trading signal in this form. V5 is complete as a test: no rule of this grid goes to a sleeve. A new grid is a new
hypothesis file (a new id). The harness counts a family as its prior variants plus its logged runs, so a new file would
show 23: the next hypothesis file of this family must set prior_variants by hand to at least 166 (the 144 rules and the 22
prior variants of this file).
