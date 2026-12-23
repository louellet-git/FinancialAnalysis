# The fair value and the book value of the debt can have two scopes

*Trap:* A filer gives `LongTermDebtFairValue` for all long-term debt and can have `LongTermDebtNoncurrent` as the only near book tag.
The ratio was then 0.04 to 0.07 too high (first run of the test, 2026-12-23). A note can also give the principal before the issue discount (UNP: 33.49 against 31.81
billion US$ on the balance sheet), or hold the commercial paper too (MDLZ 2019).

*What to do:* Use the ratio only for the pairs of `[[pair]]` in `financial_analysis/standard_variables.toml` (record A-048). Compare the
book value of the note with the long-term debt plus the short-term borrowings of the balance sheet of the same filing. When the note is
more than 1% above, accept it only if the unamortized issue discount of that filing explains the gap (then use the note less the
discount). Else do not use the ratio. Do not take the smaller of the two numbers: that can make a pair of two scopes again (TMO).

*Evidence:* `fa dcf debt-check` (the counts of the three cases); `rust/src/dcf/debt_market.rs` (`DebtNote::book_in_f`; the tests in
`debt_market_tests.rs`).
