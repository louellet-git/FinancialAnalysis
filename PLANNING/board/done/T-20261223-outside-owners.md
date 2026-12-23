---
id: T-20261223-outside-owners
title: "Outside owners of a part of the company: take their claim out of the value for each share"
area: engine
status: done
owner: louellet-git
head: fundamental
story: E3.S1
order: 1
branch: claude/f-outside-owners-1223
created: 2026-12-23
requested_by: louellet-git
merged: PR 656
acceptance: "One rule takes the claim of the outside owners (noncontrolling interests, partnership units) out of the value of `fa dcf auto`. The design is written before the code. HESM (units already in the diluted count) and MGM (a profit part that changes sign) are fixed cases. The rule is point in time, has an assumption record and tests with fixed answers, and leaves a company with no outside owners unchanged. The page gives the values before and after for the S&P 500 list, the 20 sleeve names of 2026-12-08 and the implied premium. Gate: Quality and Risk."
---
Reported by the Head of Quant on 2026-12-23 (`trading/research/2026-12-23-dcf-outside-owners.md`). Checked by the Head of Fundamental Research on the same day: the fault is real.

**The fault.** The model values the cash flow of the whole operating company and divides by the listed diluted shares. The claim of the outside owners is only a memo line at book value. For RYAN the memo is 4.38 USD a share, but the outside owners had 60% of the profit of five years.
The value for each share is too high. A list that buys the highest value against the price picks these companies.

**The size** (outside part of the profit, SEC facts of the store, sums of up to five fiscal years):

| Name | Last year | Up to five years | Five years, before tax |
|---|---|---|---|
| RYAN | 70% | 60% | 49% |
| KNTK (3 years) | 66% | 53% | 61% |
| VIRT | 49% | 46% | 38% |
| VNOM (3 years) | loss | 45% | 49% |
| DVA | 31% | 26% | 21% |
| PR | 15% | 26% | 21% |
| FNF | 11% | 3% | 2% |
| MGM | 60% | -12% | -10% |
| HESM | 48% | 74% | 68% |

CF has no result in my script; the note of Quant gives 19%. In the S&P 500 list, 446 of 503 names have data: 22 have a part of 10% or more over up to five years, and 16 have 15% or more.

**Points for the design.**
1. The last year alone is not safe (MGM: 60% in one year, -12% over five years).
2. The outside owners of a partnership pay their own tax, and the listed company pays its tax alone. So the part after tax is too high for them (RYAN 60% after tax, 49% before tax). The two kinds of outside owners can need two rules.
3. The diluted count has the outside units in it for some companies (HESM). Then a cut of the value counts the claim two times. A check: diluted EPS x diluted shares against the profit of the parent. The facts of RYAN and HESM do not have these variables, so a second check is necessary.
4. The claim is on the equity after debt.
5. The equity weight (A-039) uses price x listed shares, so it is also too low for these names.
6. A part from the price is not permitted. No model input comes from the price.

**Until the rule is on main:** do not use the value of `fa dcf auto` for a name with a part of 10% or more. The paper rule `dcf-sleeve-paper-v1` does not change (its engine is fixed); a correction gets a new id.

**Result, 2026-12-23: the correction failed its test (O1), so no value changes. The programs give a warning from a part of 10%** (record A-053, page `analysis/priors/outside_owners_result_2026-12-23.md`).
- The past part of the profit is too high for the later part in the two higher bands (+33% and +52%), so a cut by it makes the value too low.
- Paper list of 2026-12-08 without these companies: 10 of 20 names change. Past list 2018 to 2026: the yearly excess is +7.02% and not +7.68%. Both are after the fact, and v1 does not change.
- No check compared who owns the profit with who owns the shares. This check is now in `fa dcf auto` and `fa dcf screen`, with fixed cases.
- The acceptance asked for the values before and after: they are equal, because no band can use the correction.
- A different method is a new ticket: count the units that can become shares from the 10-K. It is an identity and not a forecast.
