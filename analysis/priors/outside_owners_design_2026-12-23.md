# Outside owners: the design of the correction, before the code

Head of Fundamental Research, 2026-12-23. Ticket `T-20261223-outside-owners`. No run of the corrected model exists. The numbers of the examples are from the SEC facts of the store.

## 1. The rule in one line
Value for each share = equity value x (1 - h) / shares. Here h is the outside part: the part of the profit that belongs to the outside owners. If the diluted count already has the outside units in it, h = 0.

## 2. Why the part of the profit after tax is the correct part
- The model values the cash flow of all owners after the tax that the group pays. The profit of all owners (`net_income_incl_nci`) is the same thing in the accounts: after the tax of the group, before the split.
- The outside owners of a partnership pay their own tax, so the listed owners carry the tax of the group. The part after tax has this in it. The part before tax does not.
- So one rule is sufficient for partnership units (RYAN, VIRT) and for partners in subsidiaries (DVA). This corrects point 2 of the ticket.
- **Limit:** in the last years of the forecast, a model with a higher tax rate than today takes too much from the listed owners. The page gives the names where the model changes the tax rate.
- **Limit:** the part of the profit is not exactly the part of the value. Debt, growth and risk can be different in the subsidiary. The test in section 5 measures only if the part continues.

## 3. The outside part h
- For a fiscal year: outside profit N = `net_income_noncontrolling`; if it has no value, `net_income_incl_nci - net_income`. All profit A = `net_income + N`.
- Four candidates, from the fiscal years that were filed at the date: (a) the last year N / A; (b) sum of N / sum of A over 3 years; (c) the same over 5 years; (d) the median of N / A over 5 years, only years with A above 0.
- If the sum of A is 0 or less, or no year has N: h = 0 with the label `outside part not known`, when the balance sheet has a noncontrolling interest above 0.
- h is not below 0 and not above 0.95. Below 0.02, h = 0, and the value does not change at all.

## 4. Units that are already in the share count
The outside units are in the count when the diluted count is much larger than the basic count of the same period:
`shares_diluted / shares_basic - 1 >= 0.5 x h / (1 - h)`. Then h = 0 with the label `outside units in the count`.

| Company | h, last year | diluted / basic - 1 | Limit | Result |
|---|---|---|---|---|
| HESM 2025 | 0.48 | 0.72 | 0.46 | in the count, no cut |
| KNTK 2023 | 0.25 | 1.81 | 0.17 | in the count, no cut |
| KNTK 2025 | 0.66 | 0.01 | 0.97 | cut |
| RYAN 2025 | 0.70 | 0.09 | 1.17 | cut |
| VIRT 2025 | 0.49 | 0.00 | 0.48 | cut |

The check uses h of the last year, because the count is of the last year. A company with a small h can have a normal dilution above the limit (h = 0.05 gives a limit of 2.6%). So for h below 0.10 the check does not run, and the cut is made. The result page lists the names where the check changes the result.

## 5. The test, written before a run
**Question O1: which candidate gives the best forecast of the part in the next three years?**
- Company-years: all companies with a list in the store, template `standard`, 5 fiscal years before the date and 3 after it, sum of A above 0 in both. A company-year counts when one of the four candidates is 0.05 or more.
- Truth: sum of N / sum of A over the next 3 years, cut to 0 and 0.95.
- Choice on the cut years 2012 to 2017: the lowest mean absolute error. If two are within 0.005, the one with fewer years wins.
- Proof on the cut years 2018 to 2022, one run, for the chosen candidate only. Pass when all three are true:
  1. the mean absolute error is at least 40% below the error of h = 0 (the model today);
  2. the mean of (h - truth) is between -0.05 and +0.05;
  3. the lower end of the 95% interval of the gain (sampled again by company) is above 0.
- If O1 fails, no rule goes on main. The names with a part of 0.10 or more then get the label `outside owners, value too high`, and the lists leave them out.

**O2, fixed answers in the tests:** RYAN is cut, HESM is not cut, a negative N gives h = 0, IBM and each company with h below 0.02 are equal to the last digit.
**O3, point in time:** the poison test (a later filing with a different N does not change h).

**For information, no pass rule:** the values before and after for the S&P 500 list, for the 20 names of 2026-12-08 (without a statement about a trade) and for the implied premium. No test against stock returns.

## 6. Where the rule acts
- `fa dcf auto` and each command that uses the same value, with the option `--param outside_owners=0` or `1`. The default is 1 only after the pass and the gate.
- The frozen rules keep 0: the paper sleeve `dcf-sleeve-paper-v1` and `fa dcf premium-series`. A new id is necessary to change them.
- The equity weight (A-039): market value of the equity = price x shares / (1 - h). Else the weight of the equity is too low.
- The utility and bank models start from the equity of the listed owners, so they do not use the rule. The code agent confirms this in the code. The REIT model has its own rule for partnership units.
- New assumption record: the next free number after A-052. It contains the candidate, the limits 0.02, 0.10, 0.5 and 0.95, and the reason for each.

The limits are judgements. None was fitted on a value or a price.

## 7. Two additions (order of the Head of Staff, 2026-12-23)
**The paper sleeve again, with the correction.** After the pass of O1, one run of the selection for the date 2026-12-08, with the data of that date. The page gives the number of the 20 names that change, and which names have the label `outside units in the count`.
Then one run of the past result of S3b (+8.27%) with the correction. This is for information. It does not select a rule, and the record says that the fault was known before the run. If the run reads a registered window, Quality and Risk accepts the reason first.
The frozen rule v1 and its forward test do not change.

**Why no check found the fault, and the new check.**
- What I know now: the program printed the claim, but only as a memo line at book value. No test compared the claim with the profit of the outside owners. The model with a full review is IBM, and IBM has almost no outside owners.
- The result page completes this list from the code and from the review records.
- **New check in the program:** `outside owners` is a data check of each value. It compares the outside part of the profit with the part that the value takes out. A difference of 0.10 or more gives a warning in `fa dcf auto`, in the screen and in the target list of the sleeve.
- **New test:** a company with a part of 0.60 and the correction off must give the warning; with the correction on, it must not.
- **A second check for each list of names:** the share of the names with each label, in the list and in the universe. For the 20 names, 35% had the fault, against 4% in the S&P 500 list by the count of Quant. Such a difference is a sign that the list selects a fault.
