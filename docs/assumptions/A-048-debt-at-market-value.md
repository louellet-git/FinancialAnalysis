# A-048: the debt of the bridge at market value

Updated: 2026-12-23. Status: an option, off by default. Test D2 passed; test D3 cannot be judged (ruling of Quality and Risk, 2026-12-23).

## Choice
`debt_market` off (`--rules debt_market=0`): the model subtracts the book value of the debt. With `--rules debt_market=1`, the model subtracts the debt at market value for a company with a reported fair value and a maturity ladder.
`R = F + M(d) - M(e)`. `F` is the reported fair value over a book value of the same 10-K (date `e`; the book value rule is below). `M(date)` is the value of the ladder as bonds,
on the GSW zero curve of that date plus `kd_spread` (A-011), with the coupon "interest expense / mean book debt". `d` is the model date.
The correction in dollars is `(R - 1) x min(book value in F, total_debt)`. In all other cases `R = 1`.

## The book value in `F`
NB is the book value of the note (the registry pair). B is the long-term debt plus the short-term borrowings of the balance sheet of the same filing
(the long-term debt: its variable from a tag, else the noncurrent line plus the current part; with no short-term borrowings, the long-term debt alone).
D is the unamortized issue discount and cost of the same filing (`debt_discount_unamortized`).

| Case | When | Book value in `F` |
|---|---|---|
| 1 | NB is not more than 1% above B, or the filing has no B | NB |
| 2 | NB is more than 1% above B, D is above 0, and NB - D is within 1% of B or of the long-term debt alone | NB - D |
| 3 | each other filing | none: `R = 1` |

The 1% is a judgement: about one point of `F` moves the value of a company with normal debt by less than its P50 noise. It was not fitted on a value.

## Limits
- **Debt in other currencies moves with the US dollar curve.** The ladder and the fair value are totals in US dollars. The rule does not know the
  currency of each bond, so `M(d) - M(e)` uses the US curve also for euro or yen debt (for example TMO, which has much euro debt).
- The second tag of `debt_discount_unamortized` (`DebtInstrumentUnamortizedDiscountPremiumNet`) holds no issue costs, so the variable has two scopes. The effect is conservative: `NB - D` then does not agree with the balance sheet (case 3, `R = 1`).
- There is no split of fixed and floating debt. Floating debt has a value near its book value, so the correction is too large for it.
- A filer with no long-term debt that the variables can read is in case 1, also when its note has a larger scope than its balance sheet.

| Limit | Value | When the limit is broken |
|---|---|---|
| Scope of `F` | three tag pairs, one filing and one date (`[[pair]]` in `standard_variables.toml`) | `R = 1` |
| Gap between two book values of one scope | 1% | case 2 or 3 |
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
| Automatic path model | `rust/src/dcf/debt_market.rs`, `rust/src/dcf/auto.rs` | `debt_market` (`--rules debt_market=1`: market value) |

No effect, also with the option on: the paths with no 10-K note (`fa dcf pit`, `fa dcf returns`, value-rank). `fa dcf sleeve` always has the option off.
The utility and bank models do not use it.

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The book value of the note alone | It can be the principal before the issue discount (UNP 2025: 33.49 against 31.81 billion US$). The model takes the smaller amount off, so the value was too high |
| The smaller of the note and "long-term debt + short-term borrowings" (the first version) | It can bring back a pair of two scopes (TMO), and test D2 did not measure it |
| The long-term debt of the balance sheet alone | A note can also hold the commercial paper (MDLZ 2019: 18.43 against 15.88 billion US$). `F` was then too high |
| `M(d)` with no reported fair value | Test D1 failed: error 0.077 against 0.076 for the book value (second run) |
| Each tag of a fair value with each tag of a book value | A mixed pair can compare two scopes: `F` was 0.04 to 0.07 too high for some pairs (first run) |
| `R = F`, with no change for the curve | Test D2 passed: error 0.037 against 0.055 |

## Why this choice
Test D2 against reported fair values, with no stock price and no fitted number: error 0.037 against 0.055 for "no change" (33% lower). The pass is moderate: without 2022
the gain is 20.8%, and the pass rule is 20%. Test D3 cannot be judged for D2 as the design wrote it, because no year has 50 rows with the fixed rule; with years of 30 rows or more
(a limit that is not in the design) the estimate is better in 10 of 14.
The design says that a part goes on only if it passes its rows in all tests. D3 is not passed, so the option is off.
Sources: `analysis/priors/debt_market_value_design_2026-12-23.md`, `debt_market_value_result_2026-12-23.md`; command `fa dcf debt-check`.

## Effect on the result
`analysis/priors/debt_market_value_result_2026-12-23.md`, section "Effect on the values".

## Who decided and when
The Head of Fundamental Research, 2026-12-23. Quality and Risk, 2026-12-23: the strict reading of the design, off by default.

## When to examine it again
To turn the option on: a new design, written before the run, with D3 defined for the pairs of one scope, and a fresh test (the years of new 10-K notes, or companies that were not used). Not with these rows again.
