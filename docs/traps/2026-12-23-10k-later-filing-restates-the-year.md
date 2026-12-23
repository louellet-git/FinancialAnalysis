# A later 10-K gives a different number for the same fiscal year

*Trap:* Discontinued operations, a new accounting rule or a new layout change the numbers of old years. IBM net
income 2001 is 7,723 million in the 10-K for 2002 and 6,484 million in the 10-K for 2005. The year header and the label
are the same. The last filing is not the number that an investor saw then.

*What to do:* Keep the filing date of each number. The rule of `docs/research/sec-pre2009-tables.md` accepts a number
only when all filings that have it agree (two at least). This rule lowers the cover for companies that restate often.

*Evidence:* `mapcheck pre2009 tdump --dir D --cik 51143` (the values of each filing);
test `two_filings_must_agree_and_a_restated_value_is_left_out` in `rust/mapcheck/src/pre2009_tables_tests.rs` (branch `claude/f-pre2009-tables-1223`, commit a41fe45b; not on `main`).
