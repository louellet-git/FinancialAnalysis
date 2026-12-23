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
- A company that tags neither variable has no label. (Correction of 2026-12-23: IBM is not such a case. It tags its lease receivable, 2.5% of total assets.)
- Part (2), the value of the two businesses, waits: it needs a value for the lender, and the bank model failed its tests.

## Result of version 1 (2026-12-23): C4 FAIL
One run on 1,003 names, prices of 2026-12-15, code 99e3739c, data store 385e6c48e. C1, C2 and C3 pass. 16 names have the label. I read the last 10-K of
each name. **4 of 16 labels are wrong (25%; the limit is 20%).** Version 1 does not go on main.

| Names | What the 10-K says | Label |
|---|---|---|
| CAT, DE, F, GM, PCAR, SNA, DELL, HPE, KMX | A finance business that lends to the buyers of the products of the company | right |
| XYZ, MELI | Loans to its own sellers and consumers, paid in part with loan facilities or securitizations | right |
| SHOP | Loans to its own merchants, 10.7% of total assets; it reports no debt | right, with a doubt |
| KKR | Mortgages and other loans that its insurance business holds as investments | wrong |
| LPLA | Loans to financial advisors when they join; many are not paid back in cash | wrong |
| CHYM | Pay advances that a bank makes and CHYM buys; they are paid back in days, so the flow is 252% of assets and the balance is 4% | wrong |
| RPRX | Bought drug royalties, which the accounting rules treat as loans | wrong |

I made the decision on CHYM: with CHYM as right, the result is 3 of 16 (19%), a pass. A doubt counts against the label.

| Names with a share of 5% to 10%, no label | What the 10-K says |
|---|---|
| CSCO (6.4%) | Cisco Capital lends to customers: a finance arm below the limit |
| VZ (7.7%) | Phones that customers pay in parts: no separate finance business |
| FNF (7.2%), GLXY (5.7%) | An insurer and a digital-asset broker: no finance arm |

## Version 2, written on 2026-12-23 before its run
**Reason.** Three of the four wrong names are finance companies. A captive finance arm is a lender inside a company whose main business is not finance.

**One change.** A company of the sector `Money` (the Fama-French 12 sector of its SIC code, as in `fa dcf implied`) has no label. A company with no SIC code
is not in `Money`. All other parts of the rule stay, also the 10%. On the 1,003 names, version 2 gives 13 labels, and 1 is wrong (RPRX). This
number is not a test, because I made the change after I saw these names.

**The test (C5), on names that I did not see.** One run on `rust/mapcheck/universe/next1000.txt`, prices of 2026-12-15. HOG and PII do not count, because
I saw their tags before version 1. I read the last 10-K of each name with a label.
- A label is right when the 10-K says that the company lends to its own customers, or finances what they buy from it, and holds these loans. A doubt is a wrong label.
- Pass: 5 labels or more, and not more than 1 in 5 wrong. In all other cases the label does not go on main.
- There is no version 3 on these names.

C1 gets one more case (the sector `Money`), and C3 runs again.

**Limit.** The SIC code is the code of today, not the code on a past date (trap #170 of `docs/HIDDEN-ASSUMPTIONS.md`).
