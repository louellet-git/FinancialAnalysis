# Model: value-rank strategies of the portfolio backtest (`fa portfolio backtest`, `fa portfolio calibrate`)

Updated: 2026-11-21. Commit: 90ed737 (base). This document is for the value strategies only.
The strategy `momentum` belongs to the Head of Quant Research. No order goes to a broker.

Backtest: the runs of record of pull request 136 (`analysis/priors/dcf_engine_backtest_rerun_2026-11-21.md`): no evidence of an edge.

## Purpose
Test whether the P50 / price of the automatic model (`docs/models/auto-path-model.md`) ranks stocks well enough
to trade: a monthly or quarterly top quintile (`value-rank`) and the weekly rule of A-009 (`value-rank-weekly`).
`fa portfolio calibrate` tests the weekly rule against what happened (tests T2 to T4 of the blind projection test).

## Inputs
| Input | Source | Note |
|---|---|---|
| Ticker list | `--tickers-file`, for example `rust/mapcheck/universe/sp500.txt` | Today's list (survivorship) |
| Prices | `data/raw/<T>/prices.json` (closes, split-adjusted, no dividends) | The strategy sees the days before the rebalance date |
| SEC facts | `data/raw/<T>/company_facts.json[.gz]` | A vintage: facts filed before the date only |
| Table | `analysis/priors/process_priors_2026-11-19.toml` (`--table`) | In sample; a cut table is `trading/hypotheses/data/process_priors_cut2016.toml` |
| Sector | The SIC code of the cache, Fama-French 12 (today's code) | For `--neutral sector` and the weekly rule |
| Split table | `<cache>/_corporate/splits.csv` | An error if missing (A-017) |

## Method (short)
1. On each rebalance day D, score each ticker: P50 / price of the automatic model with the vintage known before
   D and the curve, beta and price of the day before (`ValueRank::score`, `model_p50`).
2. `value-rank`: equal weight in the top quintile of the list (at least 10 scored names, else cash). With
   `--neutral sector`: the top (or `--pick bottom`) fifth in each sector, with the sector weights of the list.
3. `value-rank-weekly` (A-009): each Friday, the 3 best-ranked names inside their sector, not held, one for each
   sector, in the top fifth; 1/39 each; hold 13 weeks (91 days). Use `--rebalance weekly` and `--hold true`.
4. The engine trades at the close of D, marks to the close each day, charges 10 basis points of each traded value,
   and compares with SPY and with the equal-weight line of the list.
5. `calibrate` runs for each Friday. First, it ranks each name inside its sector from the data before that day.
   Then it reads the outcome: the return to 91 days later, less the equal weight of the scored list.
   - T2: the rank against the outcome. T3: the entries. T4: any time (years and halves).
   - The text gives each test with its pass rule, its value and PASS or FAIL.
6. The harness (`harness.rs`) reads a registered hypothesis file (`trading/hypotheses/<id>.toml`), writes the
   add-only run log (`trading/runs/<id>/`), the variant count, the out-of-sample flag and the poison check
   (`--poison-check D`: each close and fact from D on is changed; a target weight and the signal of each name must not move).
7. The risk outputs (`risk.rs`) come from the daily values and the holdings of the run, with no model: maximum
   drawdown with its peak, trough and length in calendar days; exposure and gross notional (the largest value held in positions, in units of the start value; it includes the gains, so it is
   not the capital that the run needs: a long-only run with no leverage and no added money needs the start capital); concentration at the rebalances (largest
   weight, share of the 10 largest, effective N = 1 / sum of squared weights); worst day and worst 5 days; CVaR 95
   and 99 (the mean of the worst 5% and 1% of the daily returns); the return in four stress windows (2008-10, 2020-03,
   2022, 2026-11; "not in the run" if the run has fewer than 5 days in the window or no day before it); trade count;
   turnover a year.
8. The deflated Sharpe ratio (Bailey and Lopez de Prado, 2014; one copy in `trading/stats.rs`, shared with the option
   bots) uses the daily Sharpe ratio of the net daily returns, their skew and kurtosis, and the number of trials. The
   trials are the variants of the family (prior variants and logged runs); an exploratory run has one trial, and the
   value is then the probabilistic Sharpe ratio (PSR). The output gives it the heading "PSR (exploratory, not deflated; not a
   control for the search)"; the heading "deflated Sharpe ratio, DSR" is only for a run with a hypothesis family. The run
   log field `results.deflated_sharpe.kind` is `psr` or `dsr`. A gate must never read a PSR as a pass. The variance of the trial Sharpe ratios comes from the logged results
   of the family (an old log: annual return / volatility / sqrt 252); with no other result it is the variance of the
   estimate of this Sharpe ratio. It is a control for the search, not a proof: the runs of one family are not
   independent trials.
9. Each result and each run log says first: "today's members (survivorship), price returns (no dividends)", until a
   source with terms exists for point-in-time members and for dividends. The headline equal-weight line is on the
   scored names (the whole list for momentum); the whole-list line is in the harness part. The equal-weight lines use the
   same mode as the strategy (`--hold`). The harness part prints the inputs: the tickers file (or "none"), the count read,
   the count with a price file, the count scored, the store commit and the start. The run log has the same in
   `results.inputs`.
10. The last line of stdout is a machine line for the gate:
    `GATE: OK|BREACH breaches=<list|none> excess_pct_yr=<x> maxdd_pct=<x> cvar95_pct_day=<x> trials=<n> psr_or_dsr=<p> psr_or_dsr_kind=<psr|dsr> scope=today_members_price_returns`.
    The excess is the annual return less the annual return of the equal-weight line on the scored names. BREACH means
    that a check of the harness failed: `poison_failed` (a poison check), `oos_read` (a hypothesis run that ends on or
    after the start of its out-of-sample window), `registered_window_read` (an exploratory run that reads a registered
    window), or `code_dirty` (code with changes that are not committed). OK does not say that the result is good or
    that it may be used: an exploratory run has no hypothesis file and is never used for a decision.
11. Numbers that the document quotes need their command, store commit and start date. Run A: `fa portfolio backtest
    --strategy value-rank --start 2018-01-01 --cache <store>` (no tickers file: 1005 tickers with a price file, 843
    scored), store commit d2a5a7e3, start 2018-01-01, last day 2026-11-20: value-rank +20.47% a year, equal weight on
    the scored names +21.93% (excess -1.46%), whole list +19.71%, SPY +11.20%, maximum drawdown -45.8%. Run B: the same
    with `--tickers-file rust/mapcheck/universe/sp500.txt` (502 tickers, 431 scored), store copy of 2026-11-30 (the commit
    was not printed then), start 2018-01-01: +13.94% a year, equal weight on the scored names +14.64% (excess -0.70%),
    maximum drawdown -41.5%. The two runs differ in the ticker list, so their numbers do not compare.
12. The signal panel (`panel.rs`, ticket `T-20261130-signal-panel`). The score of step 1 does not depend on the weights, the
    cost, the sector rule, the pick, the hold or the calendar of a variant. `fa portfolio panel --tickers-file F --start D
    --cache <store> --out FILE` computes it once for each ticker and each rebalance day of the three calendars (weekly,
    monthly, quarterly), with the same function as the backtest (`ValueRank::model_row`; no second copy of the score).
    The file has one header line (`# fa-panel v1 key=value ...`) and a CSV (date, ticker, close_day, close, p50, score,
    accession). `fa portfolio backtest --strategy value-rank --panel FILE ...` reads the scores and runs no model. The
    result is the same as the run without the panel: all numbers, the risk lines and the GATE line (a test on a fixture
    compares the two reports; the real run compares the stdout).
    - Cache key (in the header). The commit of the store; the SHA-256 and the commit of `_corporate/splits.csv`; the
      SHA-256 of the tickers file and of the parameter table; paths and seed; start and end. The store must be a git
      repository with no uncommitted change, else the panel is refused. The code key is not the commit of the
      repository: that would make each commit (a document, a risk change) invalidate the panel. `build.rs` hashes ALL of
      `rust/src` (also the random numbers, the curves and the portfolio code), `mapcheck/src`,
      `standard_variables.toml`, `Cargo.lock` and the two manifests (`Cargo.toml`, `mapcheck/Cargo.toml`), except the test files and the short list
      `rust/score_key_exclude.txt` (the reports, the risk output, the calibration, the macro and volatility models and other modules
      that the score never reaches). A test walks the `use crate::` and `super::` imports from `portfolio/strategies.rs`,
      `panel.rs`, `mod.rs` and `cli.rs` and fails if the score reaches a listed module. A new module is in the key until
      someone lists it. The key is compiled into the binary. The header also holds `rustc` (`rustc -V`); a backtest with
      another compiler prints a warning (the last digits of a score can differ).
    - Refusal. The command stops before any work, with a message that names the field (`code_key`, `store`,
      `store_dirty`, `splits_sha256`, `splits_commit`, `tickers_sha256`, `table_sha256`, `paths`, `seed`, `start`,
      `end`), if the panel differs from the run. A run that starts before the panel start or ends after the panel end is
      refused. A rebalance day of the run that is not a day of the panel is refused with the date (for example a
      monthly run that starts in the middle of a month). `--panel` is not allowed with `--poison-check` (a poison run
      must compute the models) or with a strategy that is not value-rank. Use the start and the end of the panel, or a
      start on a rebalance day.
    - The beta warning of the run is rebuilt from the count of each day, which the panel keeps in the header
      (`beta_by_day`). A run log of a hypothesis run has `panel_sha256` in its config.
    - Times (sp500 list, 431 scored of 502, start 2018-01-01, 4 cores, store d2a5a7e3): the panel has 555 days and
      198,449 rows (18 MB); it takes 232 s to build once. The backtest `--strategy value-rank --rebalance monthly`
      takes 63.7 s without the panel and 1.95 s with it. A variant (weekly, `--neutral sector`, cost 5 bp) takes 3.4 s
      with the panel. A panel for a variant that changes the paths, the seed, the table or the list is a new build.
      (A second set of runs on a busy machine: build 483 s, run without the panel 94 s, with it 1.8 s.)

## Outputs
Total and annual return, volatility, maximum drawdown, turnover and cost, against SPY and the equal-weight
lines (whole list and scored names); the risk outputs and the deflated Sharpe ratio (also in the run log, `results.risk`
and `results.deflated_sharpe`); `--out` (daily value), `--holdings`, `--trades` (CSV). The run log of a registered hypothesis.
`calibrate`: T2, T3, T4 and a headline (ALL PASS or NOT ALL PASS). It has no run log.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-009 | Weekly trade rule | 3 a week, top fifth of a sector, 1/39, 13 weeks | Decided 2026-11-21. Marked INVALID in its header (split look-ahead) until the reruns |
| A-021 | Backtest conventions | top quintile, 10 bp, 10 scored names, 300 paths | Cost 10 bp: hypothesis file; others: no source |
| A-012 | Age of a close | 10 days (`STALE_DAYS`), 7 days (`FRESH`) | Conventions |
| A-017 | Share basis | filing date rule | Backtest prices against filed shares |
| A-016 | Guard of the share count | 0.01x to 100x | A data check of the weekly rule |
| A-013, A-014 | Table and test design | see records | The table is in sample |

## Limits
- Survivorship: today's list. A failed company is not in it, and an index addition is in it for the whole test.
- Price returns (no dividends); SPY has the same limit. No tax, no short sale, no leverage, no market impact.
- The table is fitted on all years to 2025: the out-of-sample window from 2023 is not clean for `value-rank`.
- All results before `T-20261121-split-basis-fix` have a split look-ahead (A-009 header). The numbers in A-009
  (R1: +21.37% a year against +14.80%; R2) and in `analysis/priors/dcf_engine_backtest_2026-11-21.md` are not valid.
- The weekly rule is held in the backtest with a rebalance to 1/39 unless `--hold true`.
- A short side is not used before its test passes.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/portfolio/mod.rs`, `strategies.rs`, `harness.rs`, `risk.rs`, `calibrate.rs`, `cli.rs`, `panel.rs` |
| Model or parameter file | `trading/hypotheses/value-rank-sp500-v2.toml`, `a009-weekly-hold-v1.toml`, `analysis/priors/process_priors_2026-11-19.toml` |
| Command | `fa portfolio backtest --strategy value-rank --start 2018-01-01`; `--strategy value-rank-weekly --rebalance weekly --hold true`; `fa portfolio calibrate --start D`; `fa portfolio panel --tickers-file F --start D --out FILE`, then `fa portfolio backtest ... --panel FILE` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked` (tests in `portfolio/`) |

## Review status
Not reviewed as a valuation. The weekly rule has no review. A-009 is INVALID until the reruns (see its header).
