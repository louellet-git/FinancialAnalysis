# The fair value and the book value of the debt can have two scopes

*Trap:* A filer gives `LongTermDebtFairValue` for all long-term debt and can have `LongTermDebtNoncurrent` as the only near book tag.
The ratio is then 0.04 to 0.07 too high. A note can also give the principal before the issue discount (UNP: 33.49 against 31.81
billion US$ on the balance sheet), or hold the commercial paper too (MDLZ 2019).

*What to do:* Use the ratio only for the pairs of `[[pair]]` in `financial_analysis/standard_variables.toml` (record A-048). As book value
take the smaller one of two numbers: the book value of the note, and the long-term debt plus the short-term borrowings of the
balance sheet of the same filing.

*Evidence:* `fa dcf debt-check`, the table "level of F"; `rust/src/dcf/debt_market.rs` (the test
`only_a_pair_of_the_same_scope_from_one_filing_gives_f` in `debt_market_tests.rs`).
