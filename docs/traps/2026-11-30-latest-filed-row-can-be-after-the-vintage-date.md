# Backtest: the row filed last for a fiscal year can be filed after the vintage date

*Trap:* `clean_annuals` kept one row for each fiscal year: the row filed last. `vintage_periods` then dropped the rows with `filed_date` after `as_of`. When the row filed last was a 10-K/A (or another row of the same year label) filed after `as_of`, the vintage lost the year, although the 10-K was public. Example: IBM FY2012, 10-K filed 2013-02-15, 10-K/A filed 2013-09-01. The vintage of 2013-03-31 had FY2011 as its base, not FY2012. The error is not look-ahead. It is a loss of data: the vintage was too poor, and the scores of the backtest were for a wrong base year.

*What to do:* Filter the rows by `filed_date <= as_of` BEFORE the choice of the row filed last (`annuals_filed_by` in `rust/src/dcf/backtest.rs`). Do the same in each new code that picks "the latest" row of a group and then filters by date. The order of the two steps changes the result.

*Related, open:* The year label is the calendar year of the period end. A 52/53-week filer (JNJ: periods ending 2017-01-01 and 2017-12-31) can get one label for two fiscal years. A base can then be labeled one year late. This is not corrected here.

*Evidence:* The tests `ibm_vintage_before_the_10ka_uses_the_10k_of_that_year`, `no_vintage_of_ibm_or_jnj_uses_a_row_filed_after_its_date` (`rust/src/dcf/tests.rs`, module `backtest_parity`) and `a_vintage_before_the_10ka_keeps_the_10k_and_a_10ka_before_the_date_wins` (module `backtest_behavior`). The changed reference values: `docs/models/vintage-backtest.md`.
