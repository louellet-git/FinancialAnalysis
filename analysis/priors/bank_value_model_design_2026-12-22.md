# Bank Value Model: Design

*An excess-return model on book equity for the deposit and custody banks: the set, the equations, the decisions and the
tests. Ticket `T-20261119-evaluator-bank` (story E3.S1). Nothing is built before the read of Quality and Risk.*

**Why.** The automatic model refuses each bank, because debt is the raw material of a bank and free cash flow has no clear
meaning. The study `analysis/priors/bank_utility_study_2026-11-20.md` (Part A) measured the data. The engine form exists
(`rust/src/dcf/excess_return.rs`, built for the utilities with a general form). This design adds one term to that form.

**What the utility model taught.** Its test U3 failed on book equity: the test compared book value a share with a model
that grows equity by net income less payout. These are different quantities (share issues and buybacks above book move
the first one only), and the model had no shock for other comprehensive income. Section 2 and test B3 correct both
points, before the first run.

## 1. The set

A company is in the class when all three are true on the date of the model:
- the template is `bank` (`filer_template`, the rule on main);
- the SIC code is 6021 or 6022 (commercial banks);
- net interest income / total assets of the last fiscal year is known and is not above 5%.

Seen on the store of 2026-12-22, before any value: the SIC rule keeps the 35 deposit banks and the 3 custody banks of the
study, and also COF and ALLY. It removes the brokers (6211), the lenders (6141, 6199) and the two false members, CNH
(3531) and FAF (6361). The third rule removes COF (5.4% to 6.4% in each year from 2016) and ALLY (its filings have no net
interest income under the tags of the registry). The highest share seen in the 11 banks that this head checked is 4.1% (HOMB, 2016).
Expected size: 38, the set of the study.

The SIC code is the code of today, not of the past date. The class is the names of today (survivor bias): banks that
failed or were bought are not in it. The page of the results says both.

The other companies of the template `bank` get no value: the ROE of the brokers has no persistence (study A4: phi -0.04), and
the lenders are 5 companies.

## 2. The model (version 1)

The form of the utilities, 10 explicit years, with the new term `x(t)`:
- ROE: `r(t) = mu + phi (r(t-1) - mu) + e(t)`, `e ~ N(0, sigma^2)`. ROE = net income to common / common equity at the start of the year.
- Book equity: `B(t) = B(t-1) (1 + r(t) (1 - pi) + x(t))`, with `x(t) ~ N(0, sigma_x^2)`: other comprehensive income to common /
  common equity at the start of the year. Its mean is 0 (unrealized gains and losses on securities return to par).
- Value: `V = B(0) + sum_t (r(t) + x(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`, `TV = B(10) (mu - k) / (k - g)`.
  `x(t)` is in the return and in the growth of equity. If it were only in the growth, equity would grow with no income, and
  the value would no longer be the value of the dividends. At the means `x = 0`: the value at the means does not change.
- `pi` = gross payout (dividends to common + buybacks) / net income to common: the own median of 5 years, cut to the class
  P10 and P90.
- `g = min(A-001, mu (1 - pi))`. A refusal when `k - g` is below 1 point.
- `k` = 10-year zero yield + beta x 4.41%, the rule of the automatic model. No floor.
- `B` = common equity (no preferred stock, no noncontrolling interests). `V` is divided by the diluted shares.
- The price is never an input.

**The class numbers** (`phi`, `sigma`, `sigma_x`, the class median of the ROE, the P10 and P90 of the payout, the weights) come from
the company-years filed before the date of the model or the cut. The code computes them. No study number is copied.

**The long-run ROE `mu`** = `w` x own mean + (1 - `w`) x class median. The study gives `w` = 0.77 inside one window of 11 years.
But the model uses `mu` for ever, and one window does not show that a good bank stays good. So the code takes the smaller of two
weights: the weight of the window (the rule of `auto.rs`), and the slope of the second-half mean on the first-half mean of the
ROE over the banks of the class (cut to 0 to 1; the halves split the fiscal years before the cut at the middle). With no
persistence the slope is 0, and each bank goes to the class median. This rule is fixed here; its value is not known to
this head at the time of writing.

## 3. Inputs

In the registry today: net income to common, equity, preferred equity, preferred dividends, dividends, buybacks, total assets,
net interest income, diluted shares. New: `comprehensive_income` (`ComprehensiveIncomeNetOfTax`; if absent,
`ComprehensiveIncomeNetOfTaxIncludingPortionAttributableToNoncontrollingInterest` less the income of the noncontrolling interests).
`x` = (comprehensive income - net income) / common equity at the start. Seen coverage: all 38 banks have it to fiscal 2025, 36 of
them for 14 years or more (CBC has 2 years and PNFP has 3).

## 4. Tests (pass rules written before the first run)

| Test | Pass rule |
|---|---|
| B1 Fixed answers | Shocks off: a hand calculation within 1e-9. `r = k` gives `V = B(0)`. With fixed shocks `e` and `x` for 10 years and `mu = k`, `V` equals the present value of the dividends and of `B(10)` within 1e-9 |
| B2 Set | The three rules give the 35 deposit banks and the 3 custody banks, and no other ticker of the two lists |
| B3 Point in time | `fa dcf pit --template bank`, cut 2017 and cut 2020, T+1 to T+3: inside P10 to P90 in 75% to 85% of the company-years, each tail 5% to 15%, for (a) the ROE and (b) the equity of the model, `B*(T+h) / B(T)` |
| B4 Use | At the same cuts, the mean absolute error of the median ROE at T+1 to T+3 is below that of two simple rules: the last ROE, and the class median. It must be below each rule at BOTH cuts, not only on the pooled mean; the output gives the mean of each cut and each horizon |
| B5 No price | Three times the closes of a bank give the same value |
| B6 Report (no pass rule, no tuning) | `V / B(0)`, the terminal share, the value at `k` - 1 and `k` + 1 point, and the value with a full fade (the ROE goes to `k` in a straight line over 10 years, `TV` = 0) |

`B*` is the quantity that the model describes: `B*(t) = B*(t-1) + net income to common + x(t) B(t-1) - dividends to common - buybacks`,
from the filings, `B*(T) = B(T)`. Share issues are not in it. The change of the common equity as filed is printed next to it, with no
pass rule.

**What is not blind.** The study saw the ROE bands on the same banks and years (77% to 79% inside, the real ROE above the median in 63%
to 67%), so B3(a) is a check and not evidence. B3(b), B4 and the slope of section 2 are new. The company-years of one year
move together (2022: the rate rise hit the securities of all banks), so the number of independent observations is close to the number
of years, not of company-years. A pass is weak evidence for this reason, and the page says so.

**After the run.** No number changes to make a test pass. B1, B2 and B5 must pass before the merge. If B3 or B4 fails, the model goes on main
only as a labelled screen (not for a decision), as the utility model did. If B3 and B4 pass, Quality and Risk decides the label.

## 5. Decisions of this head, and size

- The common-equity form is the value; the tangible form is not in version 1 (one form, one number).
- The terminal ROE is `mu` with the smaller weight; the full fade is printed as the second view (B6).
- The split of the ROE (margin, fees, cost, provisions) waits until version 1 shows its value.
- Assumption records: A-045 (the bank excess-return form and its class numbers), A-046 (the set).
- Where: a class-neutral evaluator from `auto_utility.rs`, not a copy of it. The utility values must not change (parity: the same
  output of `fa dcf utility` for each ticker before and after, on the same store).

Status: written 2026-12-22 on main 65c13ed, store 0b56999. Quality and Risk read it on 2026-12-22 (20add46): the design
may go to code. Its two additions are here: B4 must pass at both cuts, and the rule below.

**The mean of x.** The model sets the mean of the other comprehensive income x to 0. That is an assumption (pension, currency and hedge
items need not return to 0), and record A-045 says so. The code prints the class mean of x before the cut, with a t value on the year
means. If the t value is more than 2 from 0, the results page says so. The rule does not change after the run.

## Amendment 1 (2026-12-22, before the first run of B3 and B4)

The code showed points where this design has two readings or no rule. This head decided them after a read of the code. Seen at that time:
the counts of the test (35 banks and 210 base years at cut 2017; 36 and 108 at cut 2020), the class numbers of today (slope 0.283, class mean of `x` -0.43%, t -0.62) and the values of
JPM and PNFP. Not seen: a score, a coverage or an error of B3 or B4.
1. **B3 needs each horizon.** Pass: T+1, T+2 and T+3, for (a) the ROE and (b) `B*`, at both cuts (12 cells). This is the reading of test U3 of the
   utilities, and it is the stricter reading. The pooled rows are printed with no pass rule.
2. **The real ROE of the test has no limits.** The first code used the limits of the utilities (-30% to +40%) for the real values too, so an extreme outcome
   (FCNCA 2023, +130%) was not counted. This made the test easier.
3. **The estimates use the limits of the study of the banks, -50% to +60%.** They keep HBAN 2009 (-45%, a real credit loss).
4. **The banks do not enter the stored premium series** (`bank_model=0` in `fa dcf premium-series`) until its owner makes a new version.
5. All other choices are in record A-045. They follow the utility model.
6. **One information row** (asked by Quality and Risk before the run): B3 without the outcome FCNCA 2023. It has no pass rule.

Quality and Risk accepted this amendment on 2026-12-22, before the run.
