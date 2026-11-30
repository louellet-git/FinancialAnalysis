# Model: utility excess return on book equity

Updated: 2026-11-30. Commit: the pull request of `T-20261120-evaluator-utility`.

## Purpose
It values a regulated utility (template `utility`) from its book equity and the return on it above the cost of equity. The
free-cash-flow model gives a utility no value, because a utility invests more than its operating cash flow for years and earns
a regulated return on the new rate base. The form is general ("excess return on book equity", `excess_return.rs`): the bank
model can fill it with its own class numbers. Ticket `T-20261120-evaluator-utility`; design
`analysis/priors/utility_value_model_design_2026-11-30.md`; study `analysis/priors/bank_utility_study_2026-11-20.md`, Part B.
A screen, not a reviewed valuation.

## Inputs
| Input | Source (variable, file or command) | Note |
|---|---|---|
| Common equity B(0) | `equity` less `preferred_equity` of the latest 10-K or 10-Q | no preferred stock, no noncontrolling interest |
| ROE history | `net_income_to_common` (else `net_income` less `preferred_dividends`) over the common equity of the year before | a ROE outside -30% to +40% is not used |
| Payout | (`dividends_paid` + `repurchases_common_stock`) / net income to common | gross: share issues are not counted; own median of the last 5 years |
| Shares | `shares_diluted` (the rule of the path model, `share_count`) | |
| Class numbers | the utilities of `sp500.txt` and `next500.txt`, fiscal years filed on or before the date | computed by the code; no number of the study is copied |
| Cost of equity k | GSW curve (10-year zero yield) + beta x ERP | the rule of the path model; no floor on the beta |
| Long-run growth L | record A-001 (the lower of the 10-year zero yield and 4.0%) | |

## Method (short)
1. Template: `is_regulated_utility` (record A-044). A company outside the template has the path model.
2. Class numbers: the median ROE; the P10 and P90 of the payout (dividends + buybacks); `phi`, `sigma` and `tau` from `fit_ar1` (within estimate with the
   Nickell correction) on the pairs of two ROE values in sequence; `w = tau^2 / (tau^2 + sigma^2 mvf(phi, n))`.
3. Company: `mu = w` x the own mean ROE + `(1 - w)` x the class median; `r(0)` = the last ROE; `pi` = the own median gross payout cut to the class P10 and P90.
4. Path: `r(t) = mu + phi (r(t-1) - mu) + e`, `e ~ N(0, sigma^2)`; `B(t) = B(t-1) (1 + r(t) (1 - pi))`; 10 years.
5. Value: `V = B(0) + sum (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`; `TV = B(10) (mu - k) / (k - g)`; `g = min(L, mu (1 - pi))`.
6. Refusal if `k - g` is below 1 point. The value at the means is the path with no shock; P10, P50 and P90 are from the ROE shocks only
   (one seed, 4,000 paths in the screen). The value at `k` - 1 point and `k` + 1 point is shown.
7. The price of the stock is never an input. The report shows it for comparison.

## Outputs
`fa dcf auto TICKER`: the value at the means, the parts (book, spreads, terminal value, terminal share), P10 to P90, the value at `k` +- 1
point, the flags (terminal share above 60%, `k - g` below 2 points). `fa dcf screen` and `fa dcf implied`: the row of the utility has
the value at the means as the value of the other commands. `fa dcf utility`: the class numbers (with a check against the study) and one
row for each utility. `fa dcf pit --template utility --cut YEAR`: the bands of the ROE and of the growth of the book value for each share (a second row: the total equity).

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-043 | Utility excess return | refusal 1 point, flags 60% and 2 points, terminal ROE = `mu`, no beta floor | the choices of the form |
| A-044 | Template rule | tags + regulatory item, or a regulatory share of 7% | the set |
| A-001 | Long-run growth | 4.0% | the cap of `g` |

## Limits
- **U3 FAILED: B(t) is not validated; about half of the value rests on it; a screen, not for a decision.** The first version
  has no shock of the clean-surplus gap (share issues above book, acquisitions that use shares, other comprehensive income,
  write-offs). `fa dcf pit --template utility`, store 48f0b33, 4000 paths, seed 7; below P10 / inside / above P90 in %, at
  T+1, T+2, T+3 (pass: inside 75 to 85, each tail 5 to 15):

  | Row | Cut 2017 (212 base years) | Cut 2020 (101 base years) |
  |---|---|---|
  | ROE | 9.5/80.5/10.0, 7.2/82.2/10.6, 7.2/84.2/8.6 (pass) | 7.9/81.2/10.9, 4.0/91.0/5.0, 4.0/91.9/4.0 (T+2, T+3 too wide) |
  | Book value per share (the row of record) | 24.5/38.5/37.0, 26.3/26.3/47.4, 27.4/22.1/50.5 (fail) | 22.0/44.0/34.0, 21.2/34.3/44.4, 19.2/30.3/50.5 (fail) |
  | Total equity (includes share issues; not the model's quantity) | 15.2/31.4/53.3, 15.7/22.4/61.9, 15.8/18.7/65.6 | 15.0/35.0/50.0, 13.1/26.3/60.6, 14.1/19.2/66.7 |

  The U3 quantity changed in the build commit from the growth of equity (the design) to book value per share, because the
  model values today's shares and share issues are not their growth (the gross payout correction). Both rows fail, so the
  change rescues nothing; both are shown. The cut is by fiscal-year label, not by filing date: the fiscal year of the cut
  is treated as known at the cut. The 2017 set has 37 members: EQT, KMI and OKE are `utility` in the old facts and are in
  the class numbers and in the U3 rows of that cut.
- The 34 utilities leave the template `standard`, so `fa dcf pit`, `fa dcf calibrate`, `fa dcf returns` and the paper sleeve rule (it uses
  `standard` only; its engine is frozen at the commit of its rule file) do not count them.
- False members in old facts: EQT, KMI and OKE are `utility` at the 2017 cut.
- `tau` is not stable (0.00 to 2.06 points by window or cut), so the weight of the own mean moves from 0 to 0.21.
- `fa dcf price` gives no P10-P90 band for a utility.
- A utility with an unregulated part (NEE, SRE, PEG, DTE, NFG, UGI) is valued as if the whole equity were regulated.
- One point of `k` moves the value by 12% to 62%: the cost of equity (raw betas 0.2 to 0.4) is the largest input. The P10-P90
  band covers the ROE shocks only (XEL about -15% to +15%); k + 1 and k - 1 point move XEL to 58.62 and 108.45 (-23% and
  +42%). The output prints the two bands next to each other.
- The rate base, the allowed return of each state and the equity share are not inputs (step 2 of the ticket).
- B(0) is the book value of the latest 10-K or 10-Q; the 10 years start at that date, with no stub of the discount.
- The class is today's members of the two lists (survivorship). The facts of the cache have restated values for earlier years.
- Own-history rule: the mapping reads 10 fiscal years, so a company has 9 ROE values; the class has all years that the facts have.

## Code and command
| What | Path or command |
|---|---|
| Form | `rust/src/dcf/excess_return.rs` |
| Evaluator, class numbers | `rust/src/dcf/auto_utility.rs`, `auto_utility_cli.rs` |
| Template rule, variables | `rust/mapcheck/src/checks.rs` (`is_regulated_utility`), `financial_analysis/standard_variables.toml` (`preferred_equity`, `preferred_dividends`) |
| Command | `fa dcf utility`, `fa dcf auto TICKER`, `fa dcf screen`, `fa dcf implied`, `fa dcf pit --template utility --cut YEAR` |
| Tests | `excess_return.rs` (U1), `auto_utility_tests.rs` (class, own numbers, closed formula, U5, point in time, screen), `mapcheck` `checks.rs` (U2 fixture) |

## Review status
Not reviewed. Gate: the model-change gate of the Head of Fundamental Research; read of Quality and Risk of the design: 2026-11-30.
