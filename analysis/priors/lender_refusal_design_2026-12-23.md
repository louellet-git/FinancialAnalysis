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

The first version of this page made a template `lender`. The gate returned it: the template also changed the point-in-time
paths (names left past dates, fitted cells moved) and it had no switch. The rule is now a flag and a refusal; the template
does not change.

A company is a lender when all of these are true for its last fiscal year, and the automatic model gives it no value when
`lender_refusal` is on:
1. Its template is `standard`. A bank, an insurer, a fund, a utility, a REIT or a company with no revenue keeps its own result.
2. It has no current-assets total (the same condition as the bank rule for lenders).
3. Claims / total assets is 25% or more. Claims = the largest loan tag + the largest debt-securities or
   mortgage-securities tag + the largest servicing-rights tag. The largest of each group, so that one item does not
   count two times. The tags are in `rust/mapcheck/src/checks.rs`.
4. Interest expense (`interest_expense`, or `interest_paid`) / revenue is 15% or more. A year with no revenue
   above 0 passes this test when it has an interest expense above 0.

The rule reads the loan and securities tags from the facts, as the bank and REIT rules do. It needs no new tag in
`standard_variables.toml`. The SIC code is not in the rule: many names in the store have none.

Point in time: the rule reads one fiscal year. With facts cut at a filing date, only facts filed by that date count.
`fa dcf auto --as-of` and `screen --as-of` do not cut the facts (as before); `implied --price-date` cuts them.

**Switch and default** (`Rules::lender_refusal`, record A-055). On in the live commands (`auto`, `screen`, `implied`, and the
other commands with the default rules on a mapping report): a value with no clear meaning must not show. Off in the sleeve and
the premium series: they are registered or recorded runs, and a name near the limits could leave them with no change of a
rule. `pit`, `returns`, value-rank, the panel, calibrate and the walk-forward have no flag in their inputs.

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

Names in a band near a limit (claims 20% to 30%, or interest 12% to 18%; `standard`, no current-assets total, last fiscal year):

| Ticker | Claims / assets | Interest / revenue | List |
|---|---|---|---|
| KKR | 35.2% | 14.3% | sp500 |
| UWMC | 24.1% | 15.7% | next1000 |
| HGV | 27.0% | 6.2% | next1000 |
| VAC | 26.3% | 4.7% | next1000 |
| LPLA | 20.4% | 2.4% | next500 |
| ARES | 0.0% | 14.2% | sp500 |
| ATLC | 1.1% | 15.3% | next1000 |
| JCAP | 0.0% | 17.2% | next1000 |
| MRP | 0.0% | 15.3% | next1000 |
| TRN | 0.0% | 12.6% | next1000 |

KKR and UWMC are near in both numbers, so a next 10-K can move them. KKR had 19% interest in fiscal year 2023 and 27% in
fiscal year 2022, with claims of 34% and 35%. KKR is in the sleeve universe, in `a009_list.txt` and in the benchmark files
of `dcf-sleeve-paper-v1` (not in its target files).

## Limits of the rule

- **A lender that gives its loans only with company tags, segments or a consolidated trust is not found.** STWD
  consolidated securitization trusts: in fiscal years 2013 to 2021 its loan tags are below 25% of its assets. Thus a
  test with a date in those years does not find STWD.
- **Low interest rates lower the interest share.** RITM had 13% in fiscal year 2021. A date in 2022 does not find it.
- The rule reads the last fiscal year only, so the result for a company can change from one year to the next.
- Mortgage originators with less interest cost or fewer claims keep their value: RKT (interest 9%), UWMC (claims
  24%, interest 16%). UWMC is near the limit.

## Result (added after the code, the same day)

Store 385e6c48e. "Main" is a build of commit 34217248.

### Screen, latest data

`fa dcf screen --tickers-file FILE --cache <store> --sims 200 --seed 7`, FILE = the 2,003 tickers, main against this build.
8 of 2,003 rows are different. All other rows are equal in each column. This count is for the latest date only.

| Ticker | Main: status, P50 a share (US$) or reason | This build (template and status as main) |
|---|---|---|
| AGM | WARN, -1.20 | no value: lender |
| EFC | WARN, 23.56 | no value: lender |
| FMCC | WARN, 76.56 | no value: lender |
| PFSI | WARN, 206.22 | no value: lender |
| RITM | WARN, 37.82 | no value: lender |
| STWD | WARN, 84.66 | no value: lender |
| ARR | FAIL, no value (status) | no value: lender |
| HASI | FAIL, no value (status) | no value: lender |

Names with a value: S&P 500 420 and 420; next 500 319 and 319; next 1000 548 and 542. The S&P 500 file is equal in each byte.

### Implied, the four dates of the debt page

`fa dcf implied --price-date D --tickers-file FILE --cache <store> --rules lender_refusal=1` against `=0`, one build, FILE =
`sp500`, then `next500` and `next1000` together.

| Date | Names that lose a value | Only the reason changes (status FAIL also with the rule off) |
|---|---|---|
| 2019-01-11 | none | AGM, AGNC, ARR, FMCC, HASI |
| 2020-04-17 | EFC | AGM, AGNC, FMCC |
| 2023-10-20 | EFC, PFSI, STWD | AGM, FMCC, HASI, RITM, TSLX |
| 2026-12-15 | AGM, EFC, FMCC, PFSI, RITM, STWD | ARR, HASI |

- No name of the S&P 500 changes on any date. All other rows are equal in each column.
- The premium of each list and its median value / price are equal with the rule on and off, on each date. The names that
  lose a value were not in the premium list (no price).
- **On a date between about 2024-02-29 and 2025-02-27 the rule refuses KKR**, a name of the S&P 500 (found by the model validator of the gate). In FY2023 KKR has claims of 34.2%
  and interest of 19.1% of revenue. `fa dcf implied --price-date 2024-06-28` on `sp500.txt`, rule on against off: KKR is the only name that changes (value at the means US$5.87 against a price of
  US$105.24 with the rule off). 390 values and not 391. The premium of the list is 4.08% and not 4.06%. The sleeve and the premium series have the rule off, so they do not change.
- **The lender rule refuses KKR on none of the four dates.** KKR has no value on the first three for its own reasons (mapping
  status FAIL on 2019-01-11 and 2020-04-17; template `insurer` on 2023-10-20). UWMC is never refused by this rule.

### Point-in-time paths

`fa dcf pit` (without `--cut` and with `--cut 2017`) and `fa dcf returns`, each with `--paths 200 --seed 7`, main against this
build: each number is equal. The lines that differ are the path of the table file, the line that prints the rules (two new
fields) and the line with the run times.
