# `--live-closes`: the overlap check does not see each difference

*Trap:* The overlap days of the run-time read are before the last store row. So the check cannot see an event after that row.

1. **A spin-off after the store stopped.** Alpaca (`adjustment=split`) does not adjust for a spin-off. The overlap agrees, and the
   new rows have the price drop. The store history before it is not adjusted. A return or a value over that date is then wrong.
2. **A split that the split table does not have.** The ratio goes to the closes. The share counts come from
   `_corporate/splits.csv`. Without the split there, a value for each share is wrong by the split factor. The run prints
   `LIVE CLOSES WARNING` for the ticker.
3. **The estimates and the SEC facts do not come with the closes.** The closes are new; the consensus estimates stay old until a new
   source exists. Each command that reads them prints their date.

*What to do:* Read each line `LIVE CLOSES` of the output before you use a number. After a warning, bring the split table up to date
(`fa splits`) or leave the ticker out. A new ticker list in the output is a data fault until you know its cause.

*Evidence:* `join` and `read_from` in `rust/src/market/live_closes.rs`; the tests in `live_closes_tests.rs`;
`PLANNING/board/T-20261222-price-source-stop.md`.
