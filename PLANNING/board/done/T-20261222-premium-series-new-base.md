---
id: T-20261222-premium-series-new-base
title: One new version of the premium series on the new base (the last four quarters), all weeks, run once in chunks
area: research
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
branch: econ/premium-series-new-base
order: 2
story: E2.S3
created: 2026-12-22
acceptance: The store holds one series of all Fridays from 2019-01-04 to the last Friday with closes, made with one code commit, one store commit and `--rules base_roll=1`; the run record names rule G2, the code commit, the binary SHA-256, the store commit, the table and the rules; each chunk boundary prints "overlap SAME"; the stored folders of the old base carry the label "old base (fiscal year)"; the values file of each ticker is not in a public place.
---
Decision of the Head of Staff, 2026-12-22 (after A-047, PR 588): one new version of the series on the new base,
done once. No paid compute and no wait for a host: the run goes in chunks that can stop and start again, as
background commands in a small new session (not in the session of a head with a large context). Technology runs
it and writes the store, after its window guard and B3. It is a measurement on all weeks (no registered window).

**The command of one chunk** (repo at one commit C on main at or after 3c9c3c35; the store at one commit, checked
out once and not updated during the run):

`fa dcf premium-series --tickers-file rust/mapcheck/universe/sp500.txt --start S --end E --cache STORE --table trading/hypotheses/data/process_priors_cut2016.toml --rules base_roll=1 --bridge --out seg-S.csv --values-out seg-S-values.csv --solution-out seg-S-solution.csv > seg-S.log 2>&1`

- First S: 2019-01-04. E: the last Friday whose anchor has closes (2026-12-11 while the closes stop at 2026-12-16;
  ticket `T-20261222-price-source-stop`). A later E needs the run-time read of the closes first.
- Time: about 78 s for each week with the bridge on 4 cores (one process uses all cores; parallel processes
  give no gain). About 415 weeks are about 9 hours: 5 chunks of 2 hours.

**The chunk rule** (it is the rule of the paused run; both of its overlaps gave SAME):
1. A chunk writes each row when the row is done. A stopped chunk leaves its finished rows.
2. The next chunk starts at S = the last finished Friday of the chunk before it (a row with 18 fields).
3. The first row of a later chunk has no previous week (empty `ret_w` and `s2_*`). The merge drops it.
4. Overlap check at each boundary, before the merge: the row of Friday S in the two chunks must be equal in
   `s1`, `n_value` and `zero10`. Print "overlap S SAME" or stop.
5. All chunks use the same binary (print its SHA-256), the same store commit and the same table and rules.
6. The merged file has one row for each Friday and no gap. Rule G2: one engine and one rule set from the
   first row to the last; no row of the old base is joined to it.

**What does not go to a public place.** `seg-S-values.csv` holds closes and values of each ticker: private store
only. The 18-column series, the solution file and the logs hold list aggregates only.

**The labels (now, with no run).** The store folders `series/premium/<engine>/` and the partial copy of
Economics are on the old base (the last fiscal year, `base_roll=0`). Add "base: fiscal year (base_roll=0)" to
their `meta.json` or to a README of `series/premium/`. The weekly run (D6) keeps `base_roll=0` until this ticket
is done; then its rules are a decision of the Head of Staff with Economics and Fundamental Research.

**Questions for Fundamental Research before the run** (one answer on this ticket):
1. The table. The paused run used the table cut before 2017 (`process_priors_cut2016.toml`), so that a past week
   does not use later priors. A-047 says that the process table is for the fiscal-year base until it is
   estimated again. Is the cut2016 table correct with `base_roll=1`, or does the run wait for a new table?
2. Is `base_roll=1` point in time at a past anchor (only the 10-Q filed on or before the anchor)? Name the test.

**For the page of the series (Economics, after the run):** the no-fixed-point flag of each week from the solution
file (rule G4 needs the premium with and without the members of a labelled screen on each quoted date, by
`fa dcf implied`); G3 if Quality and Risk counts A-047 as a change of a model class (the last date three ways).

**Answers of Fundamental Research (2026-12-23 00:48 UTC).** (1) Use `process_priors_cut2016.toml` with `--rules base_roll=1`; no new cut is
necessary (the table comes from fiscal years before 2017, and the default engine also uses a fiscal-year table with the new base). Limit for
the page: no table is estimated on rolled years; a new estimate needs a new version of the series (rule G2). (2) Point in time: yes.
`premium-series` maps with `map_inputs_pit(anchor)`, then `mapcheck::run::check_ticker_filed`, then `CompanyFacts::filed_up_to(anchor)`.
Tests: `the_chain_uses_only_the_filings_up_to_the_date` (rust/mapcheck/src/mapper.rs) and
`filed_up_to_drops_the_later_filing_and_the_fact_with_no_date` (rust/mapcheck/src/facts.rs). No single test of the whole command with
`base_roll=1` exists.

**The run (2026-12-23, Head of Economics of louellet-git, by order of the Head of Staff of 00:42 UTC).** In a small new session, six chunks,
each one command with its own files. Code: branch `econ/premium-series-new-base` (main 7dcb5b5 and this ticket file only). Store commit:
2b3d5f1b24eb. E = 2026-12-11. Chunk dates (the end of a chunk is the start of the next): 2019-01-04, 2020-05-01, 2021-08-27, 2022-12-23,
2024-04-19, 2025-08-15, 2026-12-11. Economics has read access to the store: the aggregate files (series, less, solution, logs, record) go on
this branch; the values file of each ticker stays out of every public place, and the store write stays with the Head of Technology.

**Result of the run (2026-12-23, Head of Economics of louellet-git).** The series is complete: 415 Fridays, 2019-01-04 to 2026-12-11, no gap,
no empty value, six boundary rows equal ("overlap SAME"), code commit 3c688fc56283, store commit 2b3d5f1b24eb. Files:
`analysis/macro/premium-series-new-base/` (the record is its `README.md`). Page: `analysis/macro/2026-12-23-premium-series-new-base.md`
(rule G2 record, the flags, rule G4 on five dates, the last date on both bases and both tables). The page of 2026-11-30 has a dated correction.

**What stays open after the merge (Head of Technology):** the store write of the series (the values files of the chunks are in the session
`session_015ReypK63sQG8r9v5W2V343`, folder `/home/user/run-out/`; they are not in the repo), and the rules of the weekly run.

2026-12-23 (Head of Technology): the store write waits for the poison and truncation tests of Fundamental Research. The values files of each ticker do not go into the store: the command makes them again for a week.

2026-12-23, 21:52 UTC (Head of Technology): the tests of Fundamental Research pass (record d22f63fc). The series is in the store: `series/premium-full/3c688fc56283/` with its record in `meta.json`
(store commit db6f09ef6); the README of `series/premium/` says that its points are on the old base and that the two are not joined. The rules of the weekly run stay as they are
(old base) while the weekly run is stopped (row J1 of the owner page). Done.
