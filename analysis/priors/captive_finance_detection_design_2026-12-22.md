# Design: find a company with a captive finance arm, and label its value

2026-12-22, Head of Fundamental Research. Ticket `T-20261121-evaluator-captive-finance`, part (1). Written before a run on the lists.

**Why.** A company that lends to its own customers (Deere, for example) has two businesses. Its loans are paid with debt, so a cash-flow model
of the total takes the debt of the lender away from the value of the maker, and it counts the growth of the loans wrongly. The value is not reliable. The label
says this. No value changes.

## The rule
A company has a captive finance arm on a date when all of these are true for the last fiscal year filed by that date:
1. Its template is `standard` (a bank, a REIT and the other templates have their own rule).
2. Total assets are known and above 0.
3. At least one of the two shares is 10% or more:
   - **balance:** finance receivables / total assets;
   - **flow:** cash paid in the year for new finance receivables / total assets. Some companies (Deere, Ford) give the balance only by
     segment, and our facts have no segments. The flow is then the only sign.

| New standard variable | Tags (us-gaap), in this order |
|---|---|
| `finance_receivables` (balance) | `NotesReceivableNet`, `FinancingReceivableExcludingAccruedInterestAfterAllowanceForCreditLoss`, `NotesReceivableGross`, `FinancingReceivableExcludingAccruedInterestBeforeAllowanceForCreditLoss`, `FinancingReceivableBeforeAllowanceForCreditLossAndFee`, `SalesTypeAndDirectFinancingLeasesLeaseReceivable` |
| `purchases_of_finance_receivables` (flow, a payment) | `PaymentsToAcquireFinanceReceivables`, `PaymentsToAcquireLoansAndLeasesHeldForInvestment` |

A missing variable is not a zero: when both are missing, the company has no label, and the output does not say "no finance arm".

**The 10% is a convention.** The arm must be large enough that its debt changes the value of the total. The equipment that a company leases to
customers is not in the rule, because rental companies would then enter.

## What I saw before I wrote the rule
The tags of the last fiscal year of 19 names that I chose: DE CAT F GM PCAR CNH HOG TXT AGCO IBM HPE KMX CVNA CMI PII SNA XRX DELL CSCO (XRX has no file).
From these numbers I expect a label for DE, CAT, F, GM, PCAR, HOG, HPE, KMX, SNA and DELL, and no label for TXT, AGCO, IBM (its balance is given by
segment), CMI, CVNA, PII and CSCO (6%). CNH has the template `bank`. No other name was read.

## Where the label shows
- `fa dcf auto`: a warning with the two shares and the sentence "captive finance arm: one cash-flow model of the total does not fit this company".
- `fa dcf screen` and `fa dcf implied`: a flag in the row of the company.
- `fa dcf price`: the page has the same sentence.

## Tests, written before the run
- C1: a fixed-answer test of each part of the rule (balance only, flow only, both below 10%, both missing, a different template, exactly 10%).
- C2: point in time: a filing after the date does not change the label.
- C3: no value changes. The value columns of the screen and of the implied file of the S&P 500 list are equal before and after, on 2019-01-11,
  2020-04-17, 2023-10-20 and 2026-12-15.
- C4: the list. One run on the S&P 500 list and the next 500, on 2026-12-15. **I read each name that gets a label and each `standard` name with a share between 5%
  and 10%**, against the business text of its 10-K. The result page gives the wrong labels as a number. The rule does not change after the
  run without a new date and a reason in this file. If more than 1 label in 5 is wrong, the label does not go on main.

## Limits
- A company that tags neither variable has no label. IBM is a known case.
- Part (2), the value of the two businesses, waits: it needs a value for the lender, and the bank model failed its tests.
