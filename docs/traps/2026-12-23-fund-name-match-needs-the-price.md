# A name match between N-PORT and the SEC ticker file needs a price check

*Trap:* N-PORT has a name and a CUSIP, and no ticker. The repo has no CUSIP table. The SEC ticker file writes some
names with the surname first ("HORTON D R INC", "PRICE T ROWE GROUP INC"), adds the state ("US BANCORP \DE\") and
keeps an old or a new name. Two share classes have one title, so a name can give the wrong class or the wrong company.

*What to do:* Accept a name match only if the close at the report date (with the splits after it) is near valUSD /
balance. Count a line with no match as "no model". Do not add a match by hand without this check.

*Evidence:* `rust/src/dcf/fund_value.rs` (`map_line`, `name_key`; tests `a_ticker_needs_the_price_of_the_line`,
`names_of_a_report_match_the_names_of_the_sec_ticker_file`).
