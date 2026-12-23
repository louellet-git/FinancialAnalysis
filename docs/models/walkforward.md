# Model: walk-forward test of the automatic model

Updated: 2026-12-01 (design version 5). Commit: set by the orchestrator at the merge.

## Purpose
Design version 4 (after run 1) changed H, the shuffle group and the return measure; see Method and Limits.

`fa dcf walkforward` answers one question: does the automatic model (`fa dcf auto`) rank stocks by their later
returns, when each test year uses only what a person knew on that day? It is a measurement, not a valuation. The
design and the pass rules are in `analysis/priors/walk_forward_design_2026-11-30.md` (sections 2 to 4, phase 1). The
price measures and ranks. No price, return or value over price enters a parameter table.

## Inputs
| Input | Source | Note |
|---|---|---|
| Company facts | `<store>/<TICKER>/company_facts.json.gz` | read with the filing date of each fact (`filed`) |
| Prices | `<store>/<TICKER>/prices.json` | closes adjusted for splits only: price returns, no dividends |
| Share splits | `<store>/_corporate/splits.csv` | the share counts are on the basis of the closes |
| Market index and curve | the SPY price file, `<store>/rates/gsw_feds200628.csv` | beta and rate of the model, as `fa dcf returns` |
| Universe | `--tickers-file` (today's list) | a trait, `UniverseSource`; the universe of each date (ticket M1) plugs in here |

## Method (short)
1. Cut year Y. The table of parameters is estimated from the facts filed on or before 31 December of Y (`filed_up_to`),
   for all companies of the universe (`estimate_table`, `fade_cells`: the code of `fa dcf calibrate`). A fiscal year
   that is filed one day after the end of Y is not read.
2. Observations of the cut: the 10-K filings of the year Y + 1. The date is the filing date. The facts are those filed on
   or before that day (the vintage, `years_of_facts`). A filing that gives no new last fiscal year (an amendment) is not
   an observation. The price is the close of the first trading day after the filing.
3. Each observation (version 4: the tests read the EXCESS return, step 3b): the value model of `fa dcf returns` (`model_dist`: P10 to P90, 1,000 paths, seed 7), the rival
   ratios of the panel (`ratios`: free cash flow, earnings and book value over the market value), the price returns
   at 1 and 3 years (365 and 1,095 days), and the band row of `fa dcf pit` (`company_observations`, 2,000 paths) with
   the real values from the facts of today. Only the template `standard` has a model here.
3b. Excess return (`add_excess`): the price return of the company less the equal-weight return of all scored names of the same
   cut over the SAME window (from the entry day of the company to its end day; a name with no close at both ends is left
   out; at least 10 names). V1, V2, V3 and H read it. The raw price return is a report row.
4. Parts of the page: S (the universe has the companies that left), P (the poison run: the facts filed after the
   date times 1,000 and the prices after the date times 3 give the same rows and tables), H (the placebo, seed 7), B
   (the bands, T1 rule in 80% of the cells), V1 (mean rank correlation at 3 years, Newey-West t, two-way cluster
   t, 1,000 shuffles), V2 (top quintile against the equal weight at 1 year), V3 (the three rivals, paired
   differences cut by cut). The shuffle group of H and of V1 is the cut (version 4): P50 / price is permuted among all scored names of the cut (run 1 shuffled inside each filing date, which kept the timing, and H failed). H is read first: if the placebo has |t| of 2.0 or more (or no t), the page stops after H and prints no V row as a result. The statistics are in `rust/src/dcf/wf_stats.rs`.
5. The page. The first lines: the commits of the store and of the code, the survivorship state, the years of data,
   the counts for each base year, the share of the filings that the model can value by class, the run time, the token
   cost (0), the variant count. Then the pass table with the design commits (the merge of PR 384 and the commit that last changed the design file), the rows of run 1 (design version 3, the record) beside the version 4 rows, then the rows with no pass rule (V1 to V3 with and without the scored years 2020 to 2022, on the excess and on the raw return; the exit rows). The cuts 2017 to 2023 are labelled "design changed after a seen result; not blind" and cannot make a PASS of record. A blind table (cuts before 2014, years scored after the design date) prints only when such cuts exist. Variants of the family: 2 (run 1 and version 4). `--placebo-seeds N` adds a report-only section: the placebo of H for the seeds 1 to N (distribution of the mean and of t; share of seeds with |t| of 2.0 or more for the Newey-West t with 3 and with 0 lags, and for the plain t). It changes no verdict. `--placebo-csv FILE` writes one row a seed (V1, V2 and V3 forms under the placebo; the rival is not shuffled): `analysis/priors/walkforward_placebo_seeds_2026-12-01.md`.

## Outputs
One page (markdown) on stdout and in `--out`. The total is PASS only if S, P, H, B, V1, V2 and V3 pass. On the list of
today the page says SURVIVOR BIAS and S fails, so the total cannot pass. The exit rows say "not available until M1".

## Assumptions
No assumption of the model changes. The test has these conventions (they are not records of the model):

| Name | Value | One line |
|---|---|---|
| Cut year scores | the filings of Y + 1 | each cut scores one year; the table of the next cut includes it |
| Newey-West lags | horizon in years (1 and 3) | the windows overlap; one lag more than the overlap needs |
| Minimum for a cut | 20 points | a cut with fewer points is not counted |
| Filing lag | 0 to 400 days after the end of the last fiscal year | a later filing is an amendment of an old year |
| Shuffle seeds | 7 (placebo); 10,000 + k for shuffle k | fixed |

## Limits
- The universe is the list of today: SURVIVOR BIAS. The companies that left need ticket M1; exit rows need M1 as well.
- Price returns, no dividends (the store has none).
- The filing date of a fact can come from a later filing (trap 4 of `docs/HIDDEN-ASSUMPTIONS.md`): the cut is safe, not exact.
- The SPY file of the store starts in 2016: the beta of the filings of 2018 and of part of 2019 is the default beta (the page
  prints the count of models).
- The filings of a cut are spread over a year. The excess return and the shuffle inside the cut (version 4) take the timing out. The row "V1 inside each filing month" is a report. H uses one placebo draw (seed 7) and a Newey-West t with 3 lags on about 6 cuts: `--placebo-seeds` shows its false-fail rate.
- The band cells need three later fiscal years, so the last cuts have none.
- Phase 2 of the design (calibration change, failure rows, factor exposure, ladder, one observation at each filing) is not built.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/walkforward.rs`, `rust/src/dcf/wf_stats.rs`; shared: `years_of_facts` and `template_of_facts` in `rust/src/portfolio/strategies.rs` |
| Model or parameter file | none (the table of each cut is made in memory) |
| Command | `fa dcf walkforward --cuts 2017..2023 --cache <store> --tickers-file rust/mapcheck/universe/sp500.txt --out PAGE` (no network; about 3.5 minutes on 4 cores for the sp500 list) |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked walkforward` and `wf_stats` |

## Review status
Not reviewed. Fundamental Research reviews the code against the design, then the code gate of Quality and Risk.

## Design version 5 (2026-12-01)
The third change after a seen result. Only H and the critical values changed (design section 4, "Version 5"):
- H: 500 placebo runs of the cut (seeds 1 to 500, P50 / price shuffled inside each cut); the mean of the 500 means must be inside 2
  standard errors of 0 (standard error = standard deviation of the means over the square root of 500). The seed 7 run is a report row.
  If H fails, the page stops after H.
- Each t condition of V1 (Newey-West, two-way cluster), V2 and V3 compares the real t with the 95th percentile of the same t over the
  placebo runs. The condition on the mean of V1 uses the 95th percentile of the placebo means. The critical value is the larger of the
  95th percentiles of two placebos: the placebo of the cut and the persistent placebo (one permutation of the company identities for all
  cuts; a name with no partner in a cut drops out of that cut). The page prints both and the 5th, 50th and 95th percentile of each statistic.
- V3 has a paired null: in each placebo run, inside each cut, the score and the rival of each company swap places with probability 1/2
  (the persistent placebo: one coin for each company for all cuts). The paired t of the swapped runs gives the critical value.
- The blind table (cuts before 2014 and later years) has its own 500 placebo runs. It prints only when blind cuts exist.
- The guard of the blind table (PR 426, 2026-12-02). Before any store read, `fa dcf walkforward` refuses a blind cut (a cut before
  2014, or a cut scored after the design date). Two options let a blind cut pass the guard. `--counts-only` prints the counts table
  only (no poison run, and no B, H or V row is computed). `--blind-read-of-record` is the one read of record. It writes a line in
  `analysis/priors/blind_read_log.tsv` (date, cuts, git blob hash of the design file, code commit) before the store read, and it
  refuses a second read of the same cuts under the same design file. `fa dcf walkforward-power --real-cuts` refuses blind cuts, and
  no option lets them pass.
- Rule for the blind read of record (Quality and Risk, 2026-12-02): the log is a file in the checkout. Make the read from a checkout of
  main that holds every earlier line of the log. Put the new line on main in the same pull request as the page of the read.
- A use of the blind years that is not a blind read gets one row here. It does not get a row in the read log.
  - 2026-12-23, permitted by Quality and Risk: step 1 of the study of `T-20261223-terminal-growth-limit`. It read the company
    facts of the ticker folders and of `_cik` (store 385e6c48e) and the SIC codes. The revenue of 2012 to 2015 was history of
    the base year 2016 only. No score of a base year 2012 to 2015. No price, return or model value was read. The shared guard
    ran before the store read. It printed counts and a standard error. No estimate was printed. Step 2 did not run.
- The page prints the design merge commit (the merge of PR 394, e954025) and the file commit, the rows of run 1 and of the version 4 run, and "Variants of the
  family: 3". The placebo runs reuse the computed points: no model run (about 40 s for the sp500 list). `--placebo-seeds N` changes the
  number of runs (default 500; a smaller number is for a quick check); `--placebo-csv FILE` writes one row a seed and a placebo.
- Fixture tests (code gate): a planted score passes V1; a random score passes V1 in a few percent of 200 seeds (the rate over 1,000
  fixture seeds is 1.9%: the four conditions together are conservative); a score equal to the rival fails V3.
- Shuffle group (clarified 2026-12-01): the points that enter the statistic. V1 and H permute P50 / price inside each cut over the points
  with a 3-year return, V2 over the points with a 1-year return, V3 swaps score and rival over its pair sample (the 3-year points that
  have the rival). In the persistent placebo a name outside the sample of a cut drops out of that cut. The seed 7 row equals the row of
  the version 4 code by construction (a fixture test proves it for any data). The first v5 build (bc3d7b5) permuted over all points
  of the cut: that was a deviation from the design.

## Design version 6: the float table, counts only (H2a, 2026-12-03)
Ticket `T-20261202-v6-harness`. Code: `rust/src/dcf/wf_float.rs`. Command:
`fa dcf walkforward --version6 --counts-only --cache STORE --cuts-file analysis/priors/v6_cut_ciks_2026-12-02.csv [--out PAGE]`.
- The page has counts only. The code computes no price move, no signal statistic and no rank statistic. `--version6` without
  `--counts-only` is refused ("the v6 harness is not built past the counts; code gate pending"), also with `--blind-read-of-record`.
- One point for each CIK and start year: the first decision date f of the candidate list.
- The universe rule, in this order (a point leaves at the first rule that it fails): (a) a listing sign (a ticker folder of the store, an
  exchange in the filing list now, or a Form 8-A12B, 25, 25-NSE or 15-12B: `universe_cli::listed_sign`), then the facts (a facts file, a
  us-gaap part, a 10-K observation at f); (b) the standard template; (c) a model at f (the table of the year before f, `model_dist`); (d) a proxy
  at t0 that passes the A-205 filter (`float_proxy::rows_from_facts`; the first count with no flag).
- A company of the store loads through `load_company`; a company that left loads through `load_company_file` from
  `<store>/_cik/<CIK10>/company_facts.json.gz` under the name `CIK<10 digits>`. Both call `company_of_facts`.
- The price of the model is the proxy of t0 (public at f). A point with no clean proxy runs the model with the equity weight 1.
- The two upper float thirds: the points that pass all four rules, sorted by the float at t0, without the first n / 3. The floor is 1,000
  names in each of the 5 cuts; a cut under it prints "under the size floor; it does not decide".
- Limit: the filter rule `price_jump` of A-205 reads the proxy of the next float date, which is public after f. The page counts the points that
  only this rule removes. The code gate (point-in-time read) decides what H2b does with it.
