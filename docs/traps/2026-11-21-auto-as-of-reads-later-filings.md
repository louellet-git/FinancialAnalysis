# `--as-of` does not give a full point-in-time value: some commands and inputs are not cut at the date

*Trap:* Before 2026-12-23, `--as-of D` of `fa dcf auto` and `fa dcf screen` set the model date and the curve, but it
did not remove the facts that were filed after D, and it did not take the close of D. A number that such a run gave
for a past date can use a later 10-Q, 10-K or restatement (look-ahead). Since 2026-12-23 (ticket
`T-20261222-auto-as-of-facts`) the two commands cut the facts by filing date and take the close on or before D. Some
inputs stay as they are today: the parameter table, the default rules (equity risk premium, long-run growth), the split
table, the SIC codes, the ticker list and the member lists of the utility and bank classes. `fa dcf utility --as-of`
and the screen part of `fa dcf assumptions --effect --as-of` still read the facts of all filings.

*What to do:* Do not read a value of `--as-of D` as the value that a person could calculate on D: the parameter table
and the rules use later data. A record that was made with `screen --as-of` at a past date, on a store with later
filings, gives other numbers now. The cut uses the filing date of each fact: a fact with no filing date is not read,
and the 10-K of the cache fills an input only if its filing date is D or earlier (trap #4 of
`docs/HIDDEN-ASSUMPTIONS.md`).

*Evidence:* `rust/tests/auto_as_of.rs` (a later filing and a later close change nothing);
`rust/src/dcf/auto_cli.rs` (`map_inputs_pit`, `screen_rows_at`, `as_of_note`), `rust/src/dcf/auto_cmd.rs`,
`rust/mapcheck/src/facts.rs` (`filed_up_to`). The first fault was seen by the work on the attribution
(`T-20261120-valuation-move-attribution`): a poison test on 2026-11-21 (NVDA facts filed after 2026-05-01 times 1000)
did not change the row of `fa dcf implied NVDA --price-date 2026-05-01`.
