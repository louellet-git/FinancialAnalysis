# The DCF sleeve picks companies with large outside owners, and the model gives the outside part to the listed shares

Date: 2026-12-23. Author: quant. Not reviewed. No test, no trial, no order. Data: the SEC facts of the store (`data/raw/<TICKER>/`), filings up to 2026-12-07.

## The fault
Some listed companies own only a part of their operating company. Other owners hold the rest (partnership units, or a second class of shares). `fa dcf auto` takes the cash flow of the whole
operating company and divides the value by the listed diluted shares only. The claim of the other owners is a memo line at its book value ("not in the bridge: noncontrolling_interest"). It does not
change the value. So the value for each share is too high, and a sleeve that buys the highest value against price picks these companies.

Example, RYAN: the value uses 138.2 million shares (class A). In 2025 the outside owners had 70% of the profit.

## The 20 names of `targets-2026-12-08.csv`
Outside part = (profit of all owners - profit of the listed shares) / profit of all owners, last fiscal year (`ProfitLoss`, `NetIncomeLoss`).

| Name | Profit of all owners, million USD | Profit of the listed shares | Outside part |
|---|---|---|---|
| RYAN | 214.2 | 63.4 | 70% |
| VNOM | -206.0 | -68.0 | 67% (a loss year) |
| KNTK | 525.9 | 178.3 | 66% |
| MGM | 520.9 | 205.9 | 60% |
| VIRT | 912.3 | 468.4 | 49% |
| HESM | 684.6 | 352.9 | 48%, but the diluted count of the model (211.2 million) has the second class in it, so the fault is small or zero |
| DVA | 1,078.7 | 746.8 | 31% |
| CF | 1,798.0 | (outside 343.0) | 19% |
| PR | 1,098.9 | 935.2 | 15% |
| FNF | 679.0 | 602.0 | 11% |

The other ten have 2% or less, or no outside owners in the data (NXST has a negative outside part).
Seven names (RYAN, VNOM, KNTK, MGM, VIRT, DVA, CF) have an outside part of 19% or more that the model does not take out. That is 35% of the sleeve.
In the S&P 500 list, 20 of 503 names (4%) have an outside part of 15% or more by the same count. The universe of the sleeve is wider, so the two shares are not a strict comparison.

## What it means
- The value of the seven names is too high by a factor of about 1 / (1 - outside part): 1.2 times (CF) to 3.4 times (RYAN). This is an approximation: the part of the profit is not exactly the part of the value.
- It does not show that a name would leave the list: that needs a new run with the claim taken out.
- The forward record of `dcf-sleeve-paper-v1` tests a signal with this fault. The rule file fixes the engine, so v1 does not change. A correction is a new id.
- The measurements that use the same value (`fa dcf returns`, `fa dcf pit`, the implied premium) have the same fault for such names.
- The share scale: 17 of the 20 names agree with a second count (cover count, balance sheet count, or net income / EPS). ADT is a sum of two classes that agrees with net income / EPS. RYAN and HESM have
  no second count in the SEC facts of the store. No name shows a scale fault such as COP.

## Proposal
1. The head of the model (Fundamental Research) decides the treatment: value x (1 - outside part), or the share count of all owners, with a record and the effect on the panel.
2. No new version of the sleeve before that decision.
3. The sleeve v1 goes on as registered, on paper only.

## Addition, 2026-12-23: one year is not a safe base
Fundamental Research (the head of the model) agrees with the fault: ticket `T-20261223-outside-owners`. Its count uses sums of up to five years, and it is the better one: RYAN 60%, KNTK 53%, VIRT 46%,
VNOM 45%, DVA 26%, PR 26%, FNF 3%, MGM -12%. So MGM is not a clear case (60% in 2025 only), and PR is one. CF is not in that count (19% in 2025).
Seven of the 20 names of 2026-12-08 have a value that is too high by this fault. Thus the forward record of v1 is not evidence for or against a corrected model.

## Addition, 2026-12-23: the result of Fundamental Research (PR 656) replaces the count and the proposal of this page
Page: `analysis/priors/outside_owners_result_2026-12-23.md`.
- **The correction of proposal 1 failed.** A cut of the value by the past part of the profit was too large for the later years, in each band of the test. So the values do not change. `fa dcf auto` and `fa dcf screen` give a warning
  from a part of 10%.
- **Ten of the 20 names, not seven.** With three years of profit, the leave-out rule removes CF, DVA, FNF, HESM, KNTK, MGM, PR, RYAN, VIRT and VNOM. Nine of them get the warning (FNF does not). MGM shows how much the
  years matter: 60% for one year, 28% for three years, -12% for five years.
- **The factor of 1.2 to 3.4 times is not supported.** It used the part of one year, and the test shows that the past part is too high as a measure of the claim.
- Past list 2018 to 2026, after the fact: the yearly excess is 7.02% without these companies and 7.68% with them. So most of the past excess does not come from this fault. This is not evidence of an edge.
