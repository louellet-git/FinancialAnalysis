# The IEX daily close is not the official close, and it can move the nearest strike

*Trap:* The free stock feed of Alpaca is one exchange (IEX). Its month-end close of URA differs from the close of the price
cache (33 months, 2024-02 to 2026-10). In some months the strike nearest to the close is a different strike.
(Values removed 2026-12-23.)

*What to do:* Choose a strike with the official close (`<cache>/<T>/prices.json`). `fa macro option-bars` does this and marks a
month `iex` when the cache has no close. The strikes are not adjusted for a split: the command does not use a cache close that
differs from the IEX close by 3% or more.

*Evidence:* `month_stat` in `rust/src/macro_test/option_bars.rs`; comparison of 2026-12-22.
