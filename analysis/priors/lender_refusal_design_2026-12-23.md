# Refusal of a lender: design

Ticket `T-20261223-mortgage-reit-class`. Written before the code. Data: store `/home/user/fa-data`, commit 385e6c48e.
Lists: `sp500`, `next500` and `next1000` of `rust/mapcheck/universe/` (2,003 tickers).

## Question

Which rule on the SEC facts finds the companies for which a free-cash-flow value has no clear meaning, because
they are lenders?

## What a lender is

Two facts together:
1. **Its assets are claims that earn interest:** loans, debt securities, mortgage securities and servicing rights.
2. **Debt is its raw material:** interest is a large cost against its revenue.

One fact alone is not sufficient. Fact 1 alone finds title insurers, asset managers and timeshare sellers. Fact 2
alone finds brokers and lessors with a large debt.

## The rule

A company gets the new template `lender` when all of these are true for its last fiscal year:
1. No earlier template rule applies (bank, insurer, fund, reit, utility). Only a company that was `standard` can change.
2. It has no current-assets total (the same condition as the bank rule for lenders).
3. Claims / total assets is 25% or more. Claims = the largest loan tag + the largest debt-securities or
   mortgage-securities tag + the largest servicing-rights tag. The largest of each group, so that one item does not
   count two times. The tags are in `rust/mapcheck/src/checks.rs`.
4. Interest expense (`interest_expense`, or `interest_paid`) / revenue is 15% or more. A year with no revenue
   above 0 passes this test when it has an interest expense above 0.

The rule reads the loan and securities tags from the facts, as the bank and REIT rules do. It needs no new tag in
`standard_variables.toml`. The SIC code is not in the rule: many names in the store have none.

Point in time: the rule reads one fiscal year. With facts cut at a filing date, only facts filed by that date count.

## The limits and their reasons

| Limit | Reason |
|---|---|
| Claims 25% | A quarter of the assets. It is below the REIT property limit (30%) on purpose: a lender does not tag all its loans (RITM gives its loans with company tags, which the company facts do not have). |
| Interest 15% | Of 1,510 `standard` names with the two numbers, the median is 1.5%, the 90th percentile 7% and the 95th 11%. Thus 15% is not a level that a normal company has. |

No price and no value was used. The limits were set after the counts below, with the fixed cases known.

## Fixed cases

- Must get no value: STWD, RITM, ARR.
- Must keep their value: SPG, PLD, O (`reit`), IBM, GM, F, DE, CAT (`standard`), AXP (`bank`), and each other name
  with a value now that the rule does not find. DE has no current-assets total, and it fails test 4 (interest 6% of
  revenue).

## Counts

`standard` names with no current-assets total: 82.

| Claims limit | Interest limit | Names | Which |
|---|---|---|---|
| 25% | none | 17 | AGM APO ARR EFC FMCC FNF HASI HGV KKR PFSI PGY RITM RKT STWD TNL UPST VAC |
| 25% | 10% | 9 | AGM ARR EFC FMCC HASI KKR PFSI RITM STWD |
| **25%** | **15%** | **8** | **AGM ARR EFC FMCC HASI PFSI RITM STWD** |
| 25% | 35% | 8 | the same 8 |
| 20% or 30% | 15% to 35% | 8 | the same 8 |
| 25% | 50% | 6 | AGM ARR EFC FMCC HASI STWD |

The set is the same for claims limits of 20% to 30% and interest limits of 15% to 35%. Thus the result does not
depend on the exact limit today.

Interest alone (15% or more) is true for 47 `standard` names. Claims alone (no interest test) is not sufficient,
as the first row shows.

All 8 names are in `next1000`. None is in the sleeve universe or in a target or benchmark list of
`trading/runs/dcf-sleeve-paper-v1/`.

## Limits of the rule

- **A lender that gives its loans only with company tags, segments or a consolidated trust is not found.** STWD
  consolidated securitization trusts: in fiscal years 2013 to 2021 its loan tags are below 25% of its assets. Thus a
  test with a date in those years keeps STWD as `standard`.
- **Low interest rates lower the interest share.** RITM had 13% in fiscal year 2021. A date in 2022 keeps it as
  `standard`.
- The rule reads the last fiscal year only, so a company can change its class from one year to the next.
- Mortgage originators with less interest cost or fewer claims keep their value: RKT (interest 9%), UWMC (claims
  24%, interest 16%). UWMC is near the limit.

## Result (added after the code, the same day)

Commands: `fa dcf screen --tickers-file FILE --cache /home/user/fa-data --sims 200 --seed 7` with FILE = the 2,003 tickers of the
three lists, one run with the build before the change and one with the build after it. Store 385e6c48e.

8 of 2,003 rows are different. All other rows are equal in each column. All 8 are in `next1000`.

| Ticker | Before: template, status, P50 a share (US$) or reason | After |
|---|---|---|
| AGM | standard, WARN, -1.20 | lender, no value |
| ARR | standard, FAIL, no value (status) | lender, FAIL, no value (template) |
| EFC | standard, WARN, 23.56 | lender, no value |
| FMCC | standard, WARN, 76.56 | lender, no value |
| HASI | standard, FAIL, no value (status) | lender, WARN, no value (template) |
| PFSI | standard, WARN, 206.22 | lender, no value |
| RITM | standard, WARN, 37.82 | lender, no value |
| STWD | standard, WARN, 84.66 | lender, no value |

Names with a value: S&P 500 420 before and after; next 500 319 before and after; next 1000 548 before, 542 after.

HASI changes its status from FAIL to WARN: a lender does not need capital expenditure as an input.
