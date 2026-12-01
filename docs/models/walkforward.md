# Model: walk-forward test of the automatic model

Updated: 2026-11-30 (design version 4). Commit: set by the orchestrator at the merge.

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
