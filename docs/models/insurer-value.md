# Model: insurer excess return on book equity without AOCI

Updated: 2026-12-23. Commit: the pull request of `T-20261119-evaluator-insurer`.

## Purpose
It values an insurer from its common equity without accumulated other comprehensive income (AOCI) and the return on it above the
cost of equity. The free-cash-flow model gives an insurer no value. **It FAILED its point-in-time test: a screen, not for a
decision. The model is off by default (`--rules insurer_model=1`). No page, list, premium or sleeve uses it.**
Design: `analysis/priors/insurer_value_model_design_2026-12-23.md` (sections 10 to 12 win).

## Inputs
| Input | Source (variable or file) | Note |
|---|---|---|
| Base B | `equity` - `preferred_equity` - AOCI | AOCI: `accumulated_oci`; else the year before + `comprehensive_income` - `net_income`; else the year has no row. Never zero |
| ROE history | `net_income_to_common` / B of the year before, last 10 fiscal years with a row | |
| Payout yield d | (dividends to common + `repurchases_common_stock`) / B of the year before | dividends to common: `dividends_paid`, less `preferred_dividends` when the tag is `PaymentsOfDividends`. No value is 0 |
| Set | template, SIC code | record A-050 |
| Shares | `shares_diluted` | the rule of the path model |
| Cost of equity k | 10-year zero yield + beta x ERP | the rule of the path model; no floor |
| Long-run growth L | record A-001 | |

The price of the stock is never an input. All facts are cut at the date of the model (filing date).

## Method
1. Set (A-050). A company outside the set gets no value and a reason.
2. Class numbers from the members in `sp500.txt`, `next500.txt` and `next1000.txt`: mean ROE; P10, P50, P90 of d; `phi`, `sigma`,
   `tau` (`fit_ar1`); the pool of pairs `(e, u)` of past company-years. With fewer than 150 pairs or 25 companies there is no value.
3. Company: `mu = w` own mean ROE + `(1 - w)` class mean ROE; `d` = own median of 5 years, cut to the class P10 and P90.
4. Path, 10 years: `r(t) = mu + phi (r(t-1) - mu) + e`; `B(t) = B(t-1) (1 + r(t) - max(0, d + u))`; `(e, u)` is one pair, drawn
   with replacement.
5. Value: `V = B(0) + sum (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`; `TV = B(10) (mu - k) / (k - g)`; `g = min(L, mu - d)`.
6. No value when `k - g` is below 1 point.

## Outputs
`fa dcf auto TICKER --rules insurer_model=1`: the value at the means and its parts, P10, P50, P90, value over book, terminal share,
the value at `k` - 1 and `k` + 1 point, the value with a full fade, the value with AOCI in `B(0)`. `fa dcf screen` and
`fa dcf implied` take an insurer as they take a utility.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-049 | Insurer excess return | one ROE process; `w` with no slope cap; pairs of past shocks | the form and its numbers |
| A-050 | Set and AOCI rule | template `insurer`, SIC 6300 to 6499 or no code | who gets a value, and the base |
| A-001 | Long-run growth | 4.0% | the cap of `g` |

## Point-in-time test
It has separate steps. Design sections 10 to 12 have the pass rules. P1 and P2: cuts 2016 to 2024. P3 and P4: cuts 2016 to 2022.
The base years 2012 to 2015 are blind years of the repo. The class of the first cut uses facts filed on or before 30 June 2017.

| Step | Command |
|---|---|
| Counts | `fa dcf pit --template insurer --counts-only` |
| Strength of the test (reads no value of a test year) | `fa dcf pit --template insurer --simulate --out FILE` |
| Score | `fa dcf pit --template insurer --score --simulation FILE` |

**Result, one run on 2026-12-23: FAIL** (`analysis/priors/insurer_value_model_result_2026-12-23.md`). P1, P2 and P3 fail, P4 passes: 71% to 75% of the real values are inside the band,
and 15% to 18% are above P90. C5 passes for 1 year and fails for 3 years. The table of the parts of AOCI (currency, pension) comes from a one-time script, not from the program.

## Limits
- The base has no AOCI: it does not show the loss from a rise of the interest rates. This is the largest risk of an insurer.
- No underwriting or investment drivers: the facts give no one definition of the combined ratio.
- The class is the names of today (survivor bias), and the SIC code is the code of today. One class for all insurers.
- L holds CNA, so the class counts CNA two times.
- The simulation reads later values into memory to see if an outcome exists. It prints none of them.
- The filings of 2023 changed the basis of long-duration contracts.
- The residual of a short series is too small (the mean of the company is in it). The simulation uses the model as the truth and
  cannot show this.

## Code and command
| What | Path |
|---|---|
| Form | `rust/src/dcf/excess_return.rs` (`Excess::payout_yield`, `simulate_pool`) |
| Evaluator | `rust/src/dcf/auto_utility.rs` (`build_excess`) |
| Set, class numbers | `rust/src/dcf/auto_insurer.rs` |
| Point-in-time test | `rust/src/dcf/auto_insurer_cli.rs` |
| Variable | `financial_analysis/standard_variables.toml` (`accumulated_oci`) |
| Tests | `excess_return.rs` (C1), `auto_insurer_tests.rs` (C2 to C4, the test of the model) |

## Review status
Design: read by Quality and Risk, 2026-12-23. Record of the simulation: PASS by Quality and Risk, before the score. Code: at the gate.
