# The fiscal year of a row is not the calendar year of its period end, and the SEC `fy` of one filing is often wrong

*Trap:* A 52/53-week year can end in the first days of January (Johnson & Johnson: 2023-01-01 and 2023-12-31),
so two rows get one calendar year and one of them is lost in a table by year. A filer can also name a year one
low (Home Depot: the year to January 2024 is "fiscal 2023"). The `fy` field of the SEC facts is the year of the
FILING that holds the fact, and it is wrong in many filings (more than 100 filers get one number for two years).

*What to do:* Read the label with `Period::fy()` (`rust/src/dcf/classic.rs`). `fa import` stores `fiscal_year`:
the year of the period end (an end on 1 to 10 January is of the year before) plus one offset for the whole filer
(0 or -1, `CompanyFacts::fiscal_year_offset`). Do not use `period_end[..4]` as a label and do not use `fy` of one
fact. Two limits: two year ends of a change of the fiscal calendar can still get one label (the later row is
used), and the panel of the calibration (`rust/src/dcf/panel.rs`) and `rust/src/dcf/auto_utility.rs` have a
different rule (the year of the end less 182 days), which this trap does not change.

*Evidence:* `rust/mapcheck/src/facts.rs` `fiscal_year_offset`, `rust/mapcheck/src/dates.rs` `fiscal_year_of_end`,
test `report::tests::the_two_jnj_year_ends_in_2023_are_two_fiscal_years`.
