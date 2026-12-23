# A filer with share classes can have no share count at a past date

*Trap:* After the IPO, CrowdStrike and Datadog tag 0 in `CommonStockSharesOutstanding` with no share class, and
give the weighted count only in `WeightedAverageNumberOfShareOutstandingBasicAndDiluted`, which no variable
reads. The company facts do not hold the counts of one share class. So at 2020-04-17 the model refuses
"missing shares_diluted". Since 2026-12-23, `fa dcf auto --as-of` and `screen --as-of` cut the facts at the date and
refuse in the same way. Before, they gave the count of the latest filing (CRWD: 1044.5M of a filing of 2026, after a
4:1 split).

*What to do:* A refusal at a past date is correct. Do not fill the count from a later filing. Do not add
the combined tag alone: Datadog reports 140000 for 2019 (thousands), and the scale check needs `EarningsPerShareBasicAndDiluted` to correct it. Decision of 2026-12-22: the tag is not
added, because for TXG and APAM it replaces a right count by one that is too low (ticket `T-20261130-dual-class-shares`).

*Evidence:* `rust/tests/fixtures/dual_class/company_facts.json`, test
`a_dual_class_filer_with_no_count_at_the_date_is_refused_by_name` (`rust/src/dcf/auto_tests.rs`);
`map_inputs_pit` in `rust/src/dcf/auto_cli.rs`.
