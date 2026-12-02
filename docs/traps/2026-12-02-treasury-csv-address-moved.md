# The Treasury moved its rate files on 2026-12-01; the old CSV address gives HTTP 404

*Trap:* The old address `.../interest-rates/daily-treasury-rates.csv/{year}/all?type=...&_format=csv` (nominal, real and bill
curves) gives HTTP 404 since 2026-12-01. The store kept the old file (newest curve 2026-11-30), so the end check
"Treasury at most 4 days old" would fail from about 2026-12-05. The new Treasury site (page `.../interest-rates/TextView`)
reads `https://home.treasury.gov/api/rates/manifest.json`. The manifest lists the files. There is one CSV file for each
year from 2024 and range files before (nominal 1990-1999, 2000-2009, 2010-2019, 2020-2023; real 2003-2009, 2010-2019,
2020-2023; bills 2002-2009, 2010-2019, 2020-2023). The columns are the same as before. The XML feeds also moved.

*What to do:* Use `treasury_csv_url` and `treasury_rows_of_year` (`rust/src/rates.rs`). The cache keeps one file for each
year, so the loader cuts the rows of the year from a range file. When the next year starts, read the manifest again: the
code expects the file `<name>-<year>.csv` for a new year, and the manifest has no entry for it until Treasury publishes it.
A 404 for a new year is then a site change, not a code error.

*Evidence:* Pages read 2026-12-02: `https://home.treasury.gov/resource-center/data-chart-center/interest-rates/TextView?type=daily_treasury_yield_curve&field_tdr_date_value=2026`
and `https://home.treasury.gov/api/rates/manifest.json` (the files are under `.../interest-rates/daily-treasury-rate-archives/`).
Tests `treasury_archive_addresses` and `treasury_archive_rows_of_one_year` (`rust/src/rates_tests.rs`); ticket
`PLANNING/board/T-20261202-treasury-url.md`.
