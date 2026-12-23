# Premium series on the new base: run record

Ticket `T-20261222-premium-series-new-base`. Run on 2026-12-23. It is a measurement on all weeks.

**Rule G2:** one engine and one rule set from the first row to the last. No row of the old base is in these files.

| Item | Value |
|---|---|
| Code commit | 3c688fc56283efd3a73e1e5729effe963fd01e2b (main 7dcb5b5 and the ticket file) |
| Binary `fa` SHA-256 | fd84a387b3a6a90875d56e8ad377f15e17dbf3e3a107a77bb727ee91535648a6 (one build for all chunks) |
| Store commit | 2b3d5f1b24eb (no change in the run) |
| Table | `trading/hypotheses/data/process_priors_cut2016.toml` |
| Rules | `--rules base_roll=1`, with `--bridge` |
| Tickers | `rust/mapcheck/universe/sp500.txt` (503) |
| Weeks | 415 Fridays, 2019-01-04 to 2026-12-11, no gap, no duplicate (checked by date) |

## Files

- `series.csv` (415 rows, 18 columns), `less.csv` (415 rows), `solution.csv` (415 rows): the merged files.
- `seg-<S>*.csv` and `seg-<S>.log`: the files of each command.

## Chunks

| Chunk | S | E | Rows | Wall time |
|---|---|---|---|---|
| 1, part a | 2019-01-04 | stopped after 2020-01-10 | 54 | not recorded (sum of the week times in the log: 6378 s) |
| 1, part b | 2020-01-10 | 2020-05-01 | 17 | 1305 s |
| 2 | 2020-05-01 | 2021-08-27 | 70 | 5671 s |
| 3 | 2021-08-27 | 2022-12-23 | 70 | 6007 s |
| 4 | 2022-12-23 | 2024-04-19 | 70 | 6188 s |
| 5 | 2024-04-19 | 2025-08-15 | 70 | 6337 s |
| 6 | 2025-08-15 | 2026-12-11 | 70 | 6197 s |

A restart of the container stopped part a. Part b started at the last finished Friday (chunk rule, point 2).
The store commit and the binary SHA-256 were the same after the restart.

## Checks

The row of each boundary Friday is equal in `s1`, `n_value` and `zero10`. The boundary rows of the less and
solution files are fully equal.

```
overlap 2020-01-10 SAME
overlap 2020-05-01 SAME
overlap 2021-08-27 SAME
overlap 2022-12-23 SAME
overlap 2024-04-19 SAME
overlap 2025-08-15 SAME
```

- Weeks with an empty `s1`: 0.
- Weeks with `FLAG` in `solution.csv`: 111 of 415.
- Par fit: not used. All 415 rows have `curve_source` = gsw. Each log prints "switch week: none".

## Limits

- The list holds the names of today (survivorship).
- The table comes from fiscal years before 2017. No table is estimated on rolled years.
- The values files are not published. They hold closes and values of each ticker.
