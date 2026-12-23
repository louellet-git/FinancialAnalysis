# The New York Fed history file ends before today and has no row on a holiday

*Trap:* `fa rates nyfed --from D --out FILE` writes only the days that the New York Fed published. A weekend and a
holiday have no row. The rate of day T is published on the next business day, so the last row is before the day of
the run (run of 2026-12-23 01:12 UTC: the last row is 2026-12-21). `fa sync` does not update the file.

*What to do:* For "3 months ago" or "12 months ago", take the last row on or before that date, for the rate that you
need (`type`). Show the date of the row. Do not fill a day. Before you use the latest value, read the last date of the
file and run the command again if it is old. The rate is in percent, not a decimal.

*Evidence:* `rust/src/rates_nyfed.rs` (test `nyfed_file_makes_one_request_for_each_rate_and_holds_only_the_published_days_of_the_range` in `rates_tests.rs`).
