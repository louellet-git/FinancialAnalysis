# A 10-K holds the same labels in tables that are not the consolidated statement

*Trap:* A search for "Total assets" or "Net income" in a 10-K finds more than the consolidated statement. There are
the parent company only (schedule I), a segment (IBM: the balance sheet of Global Financing), a subsidiary or a plan in
exhibit 99 (Nextel: the 10-K for fiscal year 2002), quarterly data with five columns (four quarters and the year), and
a block of percentages of sales with the labels of the amounts.

*What to do:* Take a value only from a table with the title of a statement or of the selected financial data. Refuse
the parent, condensed, consolidating and segment titles. Put a title with "consolidated" first. Read exhibit 99 only
when the report and exhibit 13 have no balance sheet. Two different numbers in one filing give no value.

*Evidence:* `rust/mapcheck/src/pre2009_tables.rs` (`tables`, `filing_values`, `filing_lines`; test
`the_parent_company_table_is_refused`) (branch `claude/f-pre2009-tables-1223`, commit a41fe45b; not on `main`).
