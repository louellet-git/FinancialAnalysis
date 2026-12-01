# PARTIAL, no reading: the premium series, weeks 1 to 102 (2019-01-04 to 2020-11-27)

*PARTIAL, no reading. No gauge rule (G1 to G4) is read, quoted or charted from these files until week 412 is done. This branch has no pull request, but it is public: treat these files as published.*

This folder keeps the first part of the premium series of record, so that it is not lost when the container is reclaimed. The full series runs on the same binary and store, and the merge with the later segments is checked.

| Item | Value |
|---|---|
| Command | `fa dcf premium-series --tickers-file rust/mapcheck/universe/sp500.txt --start D1 --end 2026-11-20 --cache <store> --table trading/hypotheses/data/process_priors_cut2016.toml --bridge` |
| Engine commit | 82d749c (the engine of record, rule G2); binary sha256 begins 12636d7f01225852 |
| Data store | louellet-git/fa-data at 9e263a8 |
| Table | cut2016 |
| Weeks in this folder | 102 of 412 (2019-01-04 to 2020-11-27) |

**Segments.** The container stopped the run three times. Each segment starts at the last finished Friday of the segment before it. The first row of a later segment has no previous week (empty `ret_w` and `s2_*`), so the merge drops it. The series has no random part.

**Overlap check** (the row of the start Friday in both segments: `s1`, `n_value`, `zero10`):

| Friday | Previous segment | Next segment | Result |
|---|---|---|---|
| 2019-01-18 | 0.045861751711599924, 345, 0.027697 | 0.045861751711599924, 345, 0.027697 | same |
| 2019-02-01 | 0.04560662909341772, 346, 0.026839 | 0.04560662909341772, 346, 0.026839 | same |

**Content.** Aggregates of the list only: the curve date and the 10-year zero yield, `s1` (the premium for which the median of value / price is 1), the count of members with a value, the median weekly return of the list (`ret_w`), and the bridge shares of the value of the list (`s2_*`). No column holds a value of one ticker. The files of values for each ticker stay local.

**Sources.** SEC EDGAR filings (the facts of the values); U.S. Treasury yield curves (the curve); Nasdaq daily closes from the data store (the price input of the aggregates). `s1` and the `s2_*` shares are outputs of our own model.
