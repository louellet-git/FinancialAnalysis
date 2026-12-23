# A-048: the debt of the bridge at market value

Updated: 2026-12-23. Status: decided 2026-12-23 by the pass rules of the design (test D2). On by default.

## Choice
`debt_market` on (`--rules debt_market=1`). The model subtracts the debt at market value for a company with a reported fair value and a maturity ladder.
`R = F + M(d) - M(e)`. `F` is the reported fair value over the book value of the same 10-K (date `e`). `M(date)` is the value of the ladder as bonds,
on the GSW zero curve of that date plus `kd_spread` (A-011), with the coupon "interest expense / mean book debt". `d` is the model date.
The correction in dollars is `(R - 1) x min(book value in F, total_debt)`. In all other cases `R = 1`.

| Limit | Value | When the limit is broken |
|---|---|---|
| Scope of `F` | three tag pairs, one filing and one date (`[[pair]]` in `standard_variables.toml`) | `R = 1` |
| Book value in `F` | the smaller of the book value of the note and "long-term debt + short-term borrowings" of the balance sheet of the same filing | - |
| `F` | 0.6 to 1.4 | `R = 1` |
| `M` | kept in 0.6 to 1.4 | the limit value |
| Coupon | 0.5% to 15% | `R = 1` |
| Ladder | 3 amounts or more above 0 | `R = 1` |
| Maturities of the six amounts | 0.5, 1.5, 2.5, 3.5, 4.5 and 15 years | convention |
| Age of the GSW row of date `e` | 10 days (as A-012) | `R = 1` |

The interest, the discount rate and the equity weight do not change: the fixed point of the weight (A-039) uses the book value of the debt.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/debt_market.rs`, `rust/src/dcf/auto.rs` | `debt_market` (`--rules debt_market=0`: the book value) |

Off: `fa dcf premium-series` (default `debt_market=0`), `fa dcf sleeve`, and the paths with no 10-K note: `fa dcf pit`, `fa dcf returns`, value-rank.
The utility and bank models do not use it.

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Book value (the default before 2026-12-23) | A rise of the yields lowers the value of old debt, and the model did not see it |
| The book value of the note alone | It can be the principal before the issue discount (UNP 2025: 33.49 against 31.81 billion US$). The model takes the smaller amount off, so the value was too high |
| The long-term debt of the balance sheet alone | A note can also hold the commercial paper (MDLZ 2019: 18.43 against 15.88 billion US$). `F` was then too high |
| `M(d)` with no reported fair value | Test D1 failed: error 0.083 against 0.081 for the book value |
| Each tag of a fair value with each tag of a book value | A mixed pair can compare two scopes: `F` is 0.04 to 0.07 too high for some pairs |
| `R = F`, with no change for the curve | Test D2 passed: error 0.038 against 0.054 |

## Why this choice
Test D2 against reported fair values, with no stock price and no fitted number. The pass is moderate: without 2022 the gain is 18%, below the pass rule of 20%.
Sources: `analysis/priors/debt_market_value_design_2026-12-23.md`, `debt_market_value_result_2026-12-23.md`; command `fa dcf debt-check`.

## Effect on the result
`analysis/priors/debt_market_value_result_2026-12-23.md`, section "Effect on the values".

## Who decided and when
The Head of Fundamental Research, 2026-12-23. The gate of the change is with Quality and Risk.

## When to examine it again
When the companies report the fixed and the floating debt apart, or after a year with a large move of the curve.
