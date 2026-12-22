# A-045: The value of a deposit or custody bank is an excess return on common equity

Updated: 2026-12-22. Commit: the pull request of `T-20261119-evaluator-bank`.
Status: the design was read by Quality and Risk on 2026-12-22. The point-in-time tests B3 and B4 are not run.

## Choice
The model of `docs/models/bank-excess-return.md` (10 explicit years). Values of the rules:
- ROE: `r(t) = mu + phi (r(t-1) - mu) + e`, ROE = net income to common / common equity at the start of the year.
- Book equity: `B(t) = B(t-1) (1 + r(t) (1 - pi) + x(t))`; `x ~ N(0, sigma_x^2)` = other comprehensive income / common equity at the start.
- The mean of `x` is 0. This is an assumption: pension, currency and hedge items need not return to 0. The code prints the class mean
  of `x` with a t value on the year means; above 2 from 0 the output says so. The rule does not change after a run.
- `mu` = `w` x own mean + `(1 - w)` x class median; `w` = the smaller of `tau^2 / (tau^2 + sigma^2 mvf)` and the slope of the second-half
  mean of the ROE on the first-half mean over the banks, cut to 0 to 1.
- Payout `pi` = (dividends to common + buybacks) / net income to common, own median of 5 years, cut to the class P10 and P90.
- `g = min(A-001, mu (1 - pi))`; no value when `k - g` is below 1 point. `k` = 10-year zero yield + beta x 4.41%; no floor.
- Full fade (second view): the ROE goes from the ROE of year 1 to `k` in year 10 in a straight line; no terminal value.

Choices of the build where the design has two readings or no rule (open):

| Point | Choice in the code |
|---|---|
| Limits of a ROE value | -30% to +40%, the limits of the shared evaluator (the utility rule; the design names none) |
| Middle year of the slope halves (odd number of years) | second half; one value in each half is enough for a bank |
| `sigma_x` | sample standard deviation around the mean of `x` (not around 0) |
| "Filed before the cut" in `fa dcf pit` | fiscal-year label up to the cut (the rule of `--cut`), not the filing date |
| No own payout value | the class median (the rule of the utility model) |
| Dividends to common | `dividends_paid` less `preferred_dividends` only when the tag is `PaymentsOfDividends` (all classes) |
| Start of the full fade | the ROE of year 1 at the means; `k` in year 10 |
| B3: pass rule | printed for each horizon and for T+1 to T+3 pooled; the design does not say which decides |
| Base year of B3 and B4 | needs the 3 later fiscal years (the rule of the utility test) |

The ROE limits remove 2 company-years of the set (raw 10-K facts, store of 2026-12-22): HBAN 2009 (-45%) and FCNCA 2023 (+130%).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Form | `rust/src/dcf/excess_return.rs` | `Excess::sigma_x`, `MIN_K_MINUS_G` |
| Class numbers | `rust/src/dcf/auto_bank.rs` | `bank_class`, `half_slope`, `full_fade` |
| Evaluator | `rust/src/dcf/auto_utility.rs` | `build_excess`, `own_fit_capped`, `ROE_LIMITS`, `PAYOUT_YEARS` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Tangible form (return on tangible equity) | One form, one number in version 1 (design section 5) |
| Grow book equity by retention only | The study: the equity band has 18% of the cases inside without the second term |
| Put `x` in the growth only | Equity then grows with no income, and the value is not the value of the dividends |
| The weight of the window alone | One window of years does not show that a good bank stays good (design section 2) |
| Split of the ROE (margin, fees, cost, provisions) | It waits until version 1 shows its value |

## Why this choice
The design `analysis/priors/bank_value_model_design_2026-12-22.md` and the study of 2026-11-20 (Part A). No reason uses the price.

## Effect on the result
Not known as a sensitivity table. `fa dcf auto TICKER` prints the measures of B6.

## Who decided and when
The Head of Fundamental Research, 2026-12-22, after the read of Quality and Risk (design). The open choices: not decided.

## When to examine it again
After the result of B3 and B4.
