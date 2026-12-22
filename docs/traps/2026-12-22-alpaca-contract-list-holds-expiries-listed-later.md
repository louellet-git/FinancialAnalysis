# The Alpaca contract list of today holds expiries that did not exist on a past day

*Trap:* A request for the contracts that expire 1 to 75 days after a past day gives the contracts of today's list. It holds the
Monday to Thursday weeklies of GLD that were listed only about two weeks before their expiry. A rule such as "the first expiry
after 30 days" then picks a contract that did not exist on that day, and it has no bar. In GLD 2026-08, the expiry at 31 days
(a Thursday) has 140 listed contracts and no bar in the whole month.

*What to do:* For a past day, keep only the expiries with a bar on or before that day. `fa macro option-bars` prints the two
counts (`seen` and `listed`). GLD has all 4 legs with volume in 28 of 34 months by `seen`, and in 2 by `listed`. The `seen` rule also leaves out a listed expiry that had no trade in the whole month.

*Evidence:* `month_stat` in `rust/src/macro_test/option_bars.rs`; test
`the_legs_are_the_two_expiries_around_30_days_and_volume_zero_does_not_count`; `fa macro option-bars GLD` of 2026-12-22.
