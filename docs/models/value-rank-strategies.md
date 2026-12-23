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
    `GATE: OK|BREACH breaches=<list|none> excess_pct_yr=<x> maxdd_pct=<x> cvar95_pct_day=<x> trials=<n> psr_or_dsr=<p> psr_or_dsr_kind=<psr|dsr> scope=today_members_price_returns signal=<name> shuffle=<seed|none> bench=<ew_matched|ew_whole_list>`.
    The excess is the annual return less the annual return of the headline equal-weight line: `ew-matched` for value-rank
    (item 15), the whole list for momentum (`bench=ew_whole_list`). Before 2026-12-01 it was against `ew-scored`. BREACH means
    that a check of the harness failed: `poison_failed` (a poison check), `oos_read` (a hypothesis run that ends on or
    after the start of its out-of-sample window), `registered_window_read` (an exploratory run that reads a registered
    window that the call named with `--read-window`; without the name the command refuses the run, see
    `trading/runs/README.md`), or `code_dirty` (code with changes that are not committed). OK does not say that the result is good or
    that it may be used: an exploratory run has no hypothesis file and is never used for a decision.
11. Numbers that the document quotes need their command, store commit and start date. Run A: `fa portfolio backtest
    --strategy value-rank --start 2018-01-01 --cache <store>` (no tickers file: 1005 tickers with a price file, 843
    scored), store commit d2a5a7e3, start 2018-01-01, last day 2026-11-20: value-rank +20.47% a year, equal weight on
    the scored names +21.93% (excess -1.46%), whole list +19.71%, SPY +11.20%, maximum drawdown -45.8%. Run B: the same
    with `--tickers-file rust/mapcheck/universe/sp500.txt` (502 tickers, 431 scored), store copy of 2026-11-30 (the commit
    was not printed then), start 2018-01-01: +13.94% a year, equal weight on the scored names +14.64% (excess -0.70%),
    maximum drawdown -41.5%. The two runs differ in the ticker list, so their numbers do not compare.
    Note (2026-11-30, market-gauge rule G3, a class change): Run A and Run B are from BEFORE pull request 333 (the
    utility value model, merge commit 454c9bd, 2026-11-30 17:34 UTC). That change gives the regulated utilities the
    template `utility`, and the value-rank score reads the standard template only. 22 regulated utilities left the
    scored set of the sp500 list (AEE, AEP, ATO, AWK, CMS, CNP, D, DUK, ED, EIX, ES, ETR, EVRG, EXC, FE, NI, PEG, PNW,
    PPL, SO, SRE, WEC); BF-B came in. The current sp500 set is 405 scored (store 7b43b81e): +14.83% a year, excess
    -0.81% against the scored equal weight, maximum drawdown -41.6%. The effect of the class change alone is not
    measured: the runs before and after it also differ in the store commit.
    Note (2026-12-01): each "excess" and "equal weight on the scored names" in this item is against `ew-scored` (all names
    ever scored). Before the change of item 15, that was the headline excess. From that change, the headline is against the
    date-matched line `ew-matched`. For the current sp500 set (405 scored, 0 bp, start 2018-01-01) `ew-matched` is 13.90%
    a year against 15.75% for `ew-scored` (ticket `T-20261201-matched-benchmark`). Runs A and B against `ew-matched`: not measured.
12. The signal panel (`panel.rs`, ticket `T-20261130-signal-panel`). The score of step 1 does not depend on the weights, the
    cost, the sector rule, the pick, the hold or the calendar of a variant. `fa portfolio panel --tickers-file F --start D
    --cache <store> --out FILE` computes it once for each ticker and each rebalance day of the three calendars (weekly,
    monthly, quarterly), with the same function as the backtest (`ValueRank::model_row`; no second copy of the score).
    The file has one header line (`# fa-panel v2 key=value ...`) and a CSV (columns: item 13). `fa portfolio backtest --strategy value-rank --panel FILE ...` reads the scores and runs no model. The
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
13. Panel columns for rival signals and the placebo (ticket `T-20261130-panel-ratios-shuffle`; design:
    `analysis/priors/walk_forward_design_2026-11-30.md`, step 6 (the rivals) and part H (the placebo)). The panel format is
    `fa-panel v2`. A panel of `v1` is refused with the message "build it again". The file has 17 columns: date, ticker,
    close_day, close, p50, score, accession, then these. All come from the one run of `ValueRank::model_row`: the same
    vintage, the same close and the same share count as the score. No second model run.
    - `fcf_yield` = (operating cash flow - capex) / market cap. `earnings_yield` = net income to common / market cap.
      `book_to_price` = common equity / market cap. The inputs are the standard variables of the last fiscal year of the
      vintage (`Vintages::known`), as first reported. Capex is `capex_total`, else `capex`, as in the automatic model. The
      market cap is the close times the share count of the model (`share_count` with the rule `shares_latest`). If an input
      or the share count is missing, the cell is empty. Nothing is guessed. A negative equity gives a negative
      `book_to_price`: the value stays in the file. A ranking on it puts such a company last.
      The ratios exist only for a row with a model value: P50 > 0 and a finite score (`strategies.rs`, `model_row`). So
      the rival signals are measured on the universe of the model, the same names as the score (the M2 design asks for
      this). A company that the model cannot value has no ratio either.
    - `p10`, `p25`, `p75`, `p90`, `mean`: the quantiles and the mean (over the finite paths) of the per-share value of the
      same simulation as `p50`. `base_revenue`: the revenue of the base year of the model (US$). A value that is not finite
      gives an empty cell.
    - `dollar_volume_med20`: the median of close times volume over the last 20 rows of the price file up to `close_day`.
      A row with no volume (0) is left out. With fewer than 10 rows left the cell is empty. The basis of the close
      depends on the source of the price file (`prices.meta.json`, field `adjusted`). The store files come from Nasdaq
      with `adjusted: splits`: the close is not adjusted for dividends, so the value has no dividend bias. A Yahoo file
      (adjusted close) is adjusted for dividends and the volume is not: there an old value is too low by the
      cumulative dividend factor, and a fixed US$ threshold on an old date is stricter than it reads. Use the column to
      rank liquidity inside one date. (Correction of 2026-11-30: the first text named only the Yahoo case.)
    - The fourth calendar, `sleeve` (`--rebalance sleeve`): the first trading day on or after the 20th of March, May, August
      and November. The panel holds it beside the weekly, monthly and quarterly days. The data cut is the day before (the
      close day of the row).
    - `fa portfolio backtest --strategy value-rank --panel FILE --signal NAME`. NAME is `p50_ratio` (default, the score),
      `fcf_yield`, `earnings_yield` or `book_to_price`. The rank uses that column, higher = more attractive. A ticker with
      an empty cell is not scored, so the scored count can be smaller. A name other than the default needs `--panel`.
    - `--shuffle SEED`: on each rebalance day, the score values are permuted across the scored tickers with a seeded
      generator (the stream depends on the seed and the day). The tickers keep their order and the set of values stays.
      A shuffled run is a PLACEBO: the rank has no information, so its excess return is noise. The first lines of the result
      say so. A placebo run that shows a large excess means that the harness is wrong (design, part H).
    - The run log (`results.inputs`, `config`), the inputs line and the GATE line name both options: the GATE line ends with
      `signal=NAME shuffle=SEED bench=NAME` (`shuffle=none` without the option; `bench` is item 15).
    - Times (store 7b43b81e, 4 cores, start 2018-01-01): the sp500 list (405 scored) builds in 238 s (585 days, 202,433 rows);
      each backtest with the panel takes 2 s to 5 s. The sleeve universe (`trading/hypotheses/data/dcf_sleeve_universe.txt`, 805 scored)
      with `--paths 1000 --seed 7 --table analysis/priors/process_priors_2026-11-19.toml` builds in 482 s (340,052 rows). A
      panel is refused when the tickers file, the table, the paths or the seed differ.
    - The run with 4 signals is an exploration, not a hypothesis test. It has no registered hypothesis and no pass rule. The
      trial count is in the heading rule of item 8: an exploratory run has one trial, and its value is a PSR, not a DSR.
      Do not read the best of 4 signals as a finding.
    - Note (2026-12-01): the excess of the exploration of panel v2 (4 signals, and the placebo) was against `ew-scored`, the
      equal weight of all names ever scored. The headline is now `ew-matched` (item 15). The 4 signals against `ew-matched`:
      not measured. For the placebo, see item 15.
    - The base of the sleeve is the last fiscal year (`base_roll=0`, A-047), also at the March rebalance. A change of the base needs a new
      version of the hypothesis, registered and gated before the build.
14. The report of the DCF sleeve (ticket `T-20261130-sleeve-backtest-report`, chain row S3b):
    `fa portfolio backtest --strategy dcf-sleeve --panel FILE --start D`. Code: `rust/src/portfolio/sleeve_report.rs`. It runs
    the rules 1 to 4, 6 and 7 of `trading/hypotheses/dcf-sleeve-paper-v1.toml`. The rules 5 and 8 are about paper orders and
    do not apply. It changes nothing in the rule. It is a description of the rule, not a test: the rule and its cut at
    30 billion US$ come from runs on 2017-2026 and the table is fitted on all years. The page says this in its first line.
    - Method. The calendar is `sleeve`. On each date D the data cut is the trading day before D. A name is eligible with a
      panel row (a model value), P50 above 0, `base_revenue` below 30 billion, a close on the cut day (the `close_day` of the
      row), a close of 5 US$ or more, and `dollar_volume_med20` of 10 million US$ or more. The rank is P50 / close, the
      highest first, a tie by ticker. The engine holds the first 20 names at 1/20, long only, and brings each name back to
      1/20 on each trade date, with the cost of 10 bp on each traded value (from the rule file).
    - Rule 7 uses the code of `fa dcf sleeve` (`dcf::sleeve`: `select_with_notes`, `check_ticker`, `check_facts`,
      `log_rows`): the limits 0.1 to 1.25 for the price basis, 0.8 to 1.25 and 15 months for the share change, "not checked"
      for a part with no data. A flagged name is skipped and the next name takes its place. More than 3 skips, more than 10
      picks with the price basis not checked, or fewer than 20 names: REFUSE. On a REFUSE date the engine does not trade
      (`Strategy::keep_positions`): the positions stay, the weights drift, no cost. The SEC facts and the prices come from
      the cache with the data of the cut only. The close of the price file is taken back to the basis of the filed shares
      with the split table (`as_traded`), as the share counts of the covers are as filed.
    - The benchmark of rule 6: the equal weight of all eligible names (a to e, no data check) on the same dates with the
      same cost. SPY: the close of the price file, so a price return (no dividends). The excess of the sleeve over the
      benchmark measures the stock choice; the excess of SPY over the benchmark measures the size and the equal-weight tilt.
    - Inputs. The panel must have the paths, the seed, the table and the tickers file of the rule file (1000 paths, seed 7,
      `analysis/priors/process_priors_2026-11-19.toml`, `trading/hypotheses/data/dcf_sleeve_universe.txt`). A panel with other
      inputs is refused with the name of the field (`check_use`). The options `--paths`, `--seed`, `--table`,
      `--tickers-file`, `--cost-bp` and `--hypothesis` are not allowed with this strategy.
    - Window. The windows of the same signal apply (`value-rank-weekly` from 2018-01-01, `value-rank` from 2023-01-01, the sleeve
      from 2026-12-01). With no `--end`, the report ends on 2017-12-31. A run that reaches a window needs `--read-window` and `--read-reason` (`trading/runs/README.md`).
    - No `--hypothesis`. The harness takes the file with the strategy `value-rank` and an out-of-sample window from
      2026-12-01. It cannot run this rule, and the file is not changed. The page says: "a report of the rule
      dcf-sleeve-paper-v1, not a run of the hypothesis". The command writes no run log.
    - Output. The page: the first four lines (NOT BLIND, the universe, the price returns, the dollar volume note), the
      return, volatility, maximum drawdown and risk outputs of the sleeve, the benchmark and SPY, the two excess figures, a
      table by year, the turnover and the cost, the REFUSE dates, the skips by reason and the picks with a part not checked.
      `--checks-out FILE`: the log of the data check of each date (the columns of the log of the paper sleeve, in another
      file). `--names-out FILE`: the names held after each date. `--page FILE`, `--out FILE`: the page and the daily value.
    - Limits. The names are today's names. The 20-day dollar volume of the panel needs 10 days with a volume (the live command
      needs 20 rows). A held name with no fresh close on a REFUSE date is sold at its last close. Item 13 says the close is
      adjusted for dividends, and `prices.meta.json` of the store says "splits" only. The page prints the second text for
      the price line; the dollar volume line of the page keeps the warning of item 13. The report does not decide which is true.
15. The date-matched equal-weight line `ew-matched` (ticket `T-20261201-matched-benchmark`). Cause: the placebo test of
    2026-11-30 (sp500 list, 405 scored, 0 bp, 50 seeds) lagged `ew-scored` by -1.75 %/yr (sd 1.11). A random pick should have
    excess 0. The old line held all 405 names that were scored on any date. The strategy can choose only among the names
    scored on each date (313 to 372). Against the date-matched line, the same placebo gives +0.09 (standard error
    0.16). So the lag was a wrong benchmark, not a fault in the engine.
    - `ew-matched`: on each rebalance date, equal weight over all names that the strategy could choose on that date. These
      are the names scored on the date by the same filters (P50 > 0, filing age, fresh close). For `--signal` other than
      `p50_ratio`, they are the names with a value in that column. It runs through the same `run_mode` as the strategy (same
      calendar, costs, hold mode and first position). The code is a pick rule, `Pick::All` (`all_equal`), on a copy of the
      strategy (`ValueRank::all_names_twin`): the same score function, so no second copy of the filters. With fewer than
      `MIN_SCORED` scored names it holds cash, as the strategy does.
    - The text prints these lines: `ew-matched` (HEADLINE), `ew-scored (all names ever scored)`, `ew-whole-list`, and
      "cost of the model filters: ew-matched minus ew-scored = X %/yr". The headline excess, the cost note and
      `excess_pct_yr` of the GATE line use `ew-matched`. The GATE line has the new last field `bench=ew_matched`. The run log has
      `results.equal_weight_matched`.
    - Momentum: the headline stays the whole list (`bench=ew_whole_list`). Momentum scores nearly every name, so the matched
      and the whole-list lines are almost the same. The twin is a ValueRank method; momentum has no score filter, so the whole list is its matched set.
    - `value-rank-weekly` (the A-009 rule): the matched line is a fully invested equal weight of all scored names. The strategy
      starts with 3 of 39 positions, fills over 13 weeks and leaves each name after 91 days. So the weekly excess includes the
      ramp and the 13-week roll, which `ew-matched` does not have. The line is a fair benchmark for the choice of names only.
      Until a weekly placebo against `ew-matched` is run, the weekly excess is not a measure of skill. Measured example (10 bp,
      with `--hold`): +1.63% from 2018-01-01 against -0.15% from 2019-01-01. The GATE line of this strategy has the label
      `weekly_ramp_not_in_bench=1`, and the text has a NOTE line under the headline.
    - Cost: without `--panel`, the run makes the model scores one more time for the matched line. Use `--panel`.
    - Tests (`strategies.rs`, `cli.rs`): a fixture strategy with `Pick::All` and a random score has excess exactly 0 against
      `ew-matched`, with and without costs (it checks the `run_mode` symmetry only). Only the second test, where the scored set
      changes by date, covers the filter match. `matched_report` equals the twin run at 10 bp with `--hold`. The GATE excess
      uses the matched line, and the weekly label is only on `value-rank-weekly`.
    - Real check (2026-12-01; sp500 list, 405 scored, store `/home/user/fa-data`, start 2018-01-01, panel v2, 0 bp): `ew-matched`
      +13.90% a year, `ew-scored` +15.75%, `ew-whole-list` +14.18%; cost of the model filters -1.85 %/yr. The real score: +15.15%
      a year, excess +1.25% against `ew-matched` (-0.60% against `ew-scored`). Placebo, seeds 101 to 150: mean excess +0.09%
      (sd 1.11, standard error 0.16), so about 0 as expected. 43 of the 50 placebo runs are below the real +1.25%: the
      real score is at about the 86th percentile of the placebo, near 1 sd above it, not a clear signal. At the default
      10 bp: value-rank +14.83%, `ew-matched` +13.80%, excess +1.03%.
15. The share count check of `fa dcf sleeve` (ticket `T-20261222-march-targets-build`, step 2). Code: `dcf::sleeve`
    (`share_check`, `cover_counts`, `select_share_checked`). It is a data check, not a rule of the selection. The command
    always runs it. There is no option. The band is from Quality and Risk (2026-12-22).
    - Ratio: the diluted share count that the model uses, divided by the cover count
      (`dei:EntityCommonStockSharesOutstanding`) of the filing of the balance sheet. Both are on the split basis of the price
      file. A ratio from 0.5 to 2.0 passes, with both ends.
    - A name with no model count, with no cover count in that filing, or with more than one, is refused. There is no fill
      from an older filing. The SEC facts give no cover count for most companies with more than one class of shares. These
      names cannot enter the list.
    - A refused name is not a flag of rule 7. The next name takes its place. stderr shows each refused name with the two
      counts and the ratio, and the list without the check. The log has the same rows.
    - Limits: the report of item 14 does not run this check. The pinned engine of `dcf-sleeve-paper-v1` (commit b6109ad)
      does not have it, and a later build refuses that rule file. Thus this check does not control a list of v1.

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
| Trade level | The trades of a rule grid on the panel and the walk-forward choice: `docs/models/trade-level-backtest.md` (`fa portfolio trades`, `fa portfolio walkforward`) |

## Review status
Not reviewed as a valuation. The weekly rule has no review. A-009 is INVALID until the reruns (see its header).
