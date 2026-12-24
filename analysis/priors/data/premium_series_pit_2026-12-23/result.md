# Point-in-time test of the premium series on the new base (2026-12-23)

Check 7.3 of `analysis/macro/2026-11-21-premium-macro-design.md`, asked by the Head of Economics.
The series: `analysis/macro/premium-series-new-base/series.csv` (415 weeks).

## Result
**All six tests pass.** Each test file is equal byte for byte to its base file: the Friday before the date and the date, all 18 columns, and the solution file.
Each base row of the date is equal to the row of `series.csv`.

| Date | Base = `series.csv` | Truncation | Poison | S1 |
|---|---|---|---|---|
| 2020-03-20 | yes | PASS | PASS | 7.40% |
| 2022-06-17 | yes | PASS | PASS | 4.47% |
| 2025-04-04 | yes | PASS | PASS | 3.95% |

**Control.** With the false data from 2025-04-04 (one day before the limit of the test), the row changes: S1 is empty and `ret_w` is 8.11. So the false data reach the program.

## Set-up
- Code 3c688fc56283, store 2b3d5f1b24eb (a separate copy, read only), table `process_priors_cut2016.toml`, `sp500.txt`, `--rules base_roll=1 --bridge`. The commands are in `run.sh`.
- `make_cache.sh` makes the copies. The method is that of `../premium_series_pit/result.md` (2026-11-21).
- Truncation: no price, fact, 8-K, curve row or 10-K folder after the date. Poison: closes after the date times 10, facts filed after it times 1,000, curve rows after it plus 5 points, 8-K dates moved to the day after it.
- `strace` gave the files that the program reads.

## The first copies were not complete
The first copies had only the names of `sp500.txt`. Two columns of 2020-03-20 were then different by less than 0.000001 (`s2_rates`, `s2_premium`), the same in both tests. S1 was equal.
The cause was the copy: the class numbers of the utilities come from `sp500.txt` and `next500.txt` (`auto_utility.rs`, `UNIVERSE`), so 26 utilities had a different class number.
With both lists in the copy there is no difference. The two files are in `first_copies/`. No limit or date of the test changed.

## Limits
- Three dates and their Fridays before, not each week.
- The list has the names of today (survivorship).
- `prices.meta.json` and the split files are not cut, by design: the share basis needs them.
- `filed` can come from a later filing (trap #4). The filter is conservative and not exact.
- All rows use the GSW curve. The par fit is not tested.
