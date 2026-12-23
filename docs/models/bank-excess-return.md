# Model: bank excess return on book equity

Updated: 2026-12-22. Commit: the pull request of `T-20261119-evaluator-bank`.

## Purpose
It values a deposit or custody bank from its common equity and the return on it above the cost of equity. The free-cash-flow model
gives a bank no value, because debt is the raw material of a bank. **It FAILED its point-in-time tests: a screen, not for a decision. It is off by default (`--rules bank_model=1`).**

## Inputs
| Input | Source (variable, file or command) | Note |
|---|---|---|
| Common equity B(0) | `equity` less `preferred_equity` of the latest 10-K or 10-Q filed by the date | |
| ROE history | `net_income_to_common` over the common equity of the year before, last 10 fiscal years | |
| Payout | (dividends to common + `repurchases_common_stock`) / net income to common | dividends to common: `dividends_paid`, less `preferred_dividends` when the tag is `PaymentsOfDividends` |
| Other comprehensive income | `comprehensive_income` - `net_income` | `comprehensive_income`: the parent tag, else the total less the net income of the noncontrolling interests |
| Set | template, SIC code (`sec_8k_earnings.json`), `net_interest_income` / `total_assets` | record A-046 |
| Shares | `shares_diluted` (the rule of the path model) | |
| Cost of equity k | GSW curve (10-year zero yield) + beta x ERP | the rule of the path model; no floor |
| Long-run growth L | record A-001 | |

The price of the stock is never an input. All facts are cut at the date of the model (filing date).

## Method (short)
1. Set: the three rules (A-046). A company outside the set gets no value and a reason.
2. Class numbers from the members of the two universe lists: median ROE; P10, P50, P90 of the payout; `phi`, `sigma`, `tau`
   (`fit_ar1`); `sigma_x`; the class mean of `x` with its t value; the slope of the second-half mean ROE on the first-half mean.
3. Company: `w` = the smaller of the window weight and the slope; `mu = w` own mean + `(1 - w)` class median; `r(0)` = the last ROE.
4. Path, 10 years: `r(t) = mu + phi (r(t-1) - mu) + e`; `B(t) = B(t-1) (1 + r(t) (1 - pi) + x(t))`.
5. Value: `V = B(0) + sum (r(t) + x(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`; `TV = B(10) (mu - k) / (k - g)`.
6. No value when `k - g` is below 1 point. The value at the means has `e` = `x` = 0.

## Outputs
`fa dcf auto TICKER --rules bank_model=1`: the value at the means and its parts, P10, P50, P90 (ROE and `x` shocks), value over book, terminal share,
the value at `k` - 1 and `k` + 1 point, the value with a full fade, the class mean of `x`. `fa dcf screen` and `fa dcf implied` take
a bank as they take a utility. `fa dcf pit --template bank`: the tables of B3 and B4.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-045 | Bank excess return | mean of `x` = 0; `w` capped by the slope; refusal below 1 point | the form and its open choices |
| A-046 | Set | template `bank`, SIC 6021 or 6022, NII / assets up to 5% | who gets a value |
| A-001 | Long-run growth | 4.0% | the cap of `g` |

## Point-in-time tests
Pass rules (design section 4). B3: at the cuts 2017 and 2020, T+1 to T+3, the real value inside P10 to P90 in 75% to 85% of the
company-years, each tail 5% to 15%, for the ROE and for `B*(T+h) / B(T)`. `B*` is the equity plus net income to common plus other
comprehensive income less dividends to common and buybacks; share issues are not in it. B4: the mean absolute error of the median
ROE is below that of the last ROE and of the class median, at both cuts.

Result, one run on 2026-12-22 (`analysis/priors/bank_value_model_result_2026-12-22.md`): **B3 FAIL** (0 of 12 cells pass) and **B4 FAIL**
(the cut 2017 fails, the cut 2020 passes).
- ROE: the band is too low, and with that shift it is probably also too wide (78% to 85% inside): 1% to 2% of the real values are below P10 and 13% to 20% above P90.
- `B*`: the band is too narrow (45% to 66% inside).
- B4, mean error of the ROE in points: 3.42 against 3.37 for the last ROE (cut 2017); 4.07 against 4.20 (cut 2020).

## Limits
- The class is the names of today (survivor bias), and the SIC code is the code of today.
- The facts have restated values for earlier years. The cut of `fa dcf pit` is by fiscal-year label, not by filing date.
- The company-years of one year move together, so a pass is weak evidence. B3(a) is not blind (the study saw the ROE bands).
- One form only (common equity). No split of the ROE. No regulatory capital and no loan-loss input.
- The mean of `x` is set to 0 (A-045).
- A base year of the test needs the 3 later fiscal years in sequence.
- `fa dcf auto --as-of` chooses the bank model from the template of the facts filed on or before the date. The SIC code of a bank is that of today.
- The banks enter the list premium of `fa dcf implied` and `fa dcf price` only with `--rules bank_model=1`. They never enter
  `fa dcf returns`, the paper sleeve (`standard` only) or `fa dcf pit` of the standard template.

## Code and command
| What | Path or command |
|---|---|
| Form | `rust/src/dcf/excess_return.rs` |
| Evaluator | `rust/src/dcf/auto_utility.rs` (`build_excess`) |
| Set, class numbers | `rust/src/dcf/auto_bank.rs` |
| Point-in-time test | `rust/src/dcf/auto_bank_cli.rs` |
| Variable | `financial_analysis/standard_variables.toml` (`comprehensive_income`) |
| Command | `fa dcf auto TICKER --rules bank_model=1`, `fa dcf screen --rules bank_model=1`, `fa dcf pit --template bank [--cut YEAR] [--counts-only]` |
| Tests | `excess_return.rs` (B1), `auto_bank_tests.rs` (B2 to B5) |

## Review status
Design: read by Quality and Risk, 2026-12-22. Code: not reviewed.
