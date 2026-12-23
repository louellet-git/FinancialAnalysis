# Outside owners: the correction failed its test, so the value stays and a warning is given

Date: 2026-12-23. Author: Head of Fundamental Research. Ticket `T-20261223-outside-owners`. Design: `outside_owners_design_2026-12-23.md`. Record: A-053.

**Conclusion.** `fa dcf auto` divides the value of the whole company by the shares of the listed company, so the value for each share is too high when other persons own a part of it. The correction by the past part of the profit failed test O1 in each band.
No value changes. The programs now give a warning from a part of 10%. Do not use the value of such a company.

## Test O1 (one run, 535 company-years, 190 companies, cut years 2018 to 2022, SEC facts only)
h is the outside part of the profit in the 3 years before the date. The truth is the part in the 3 years after it. A band passes with the three rules, with and without the ten names that the head saw before.

| Band of h | Company-years, companies | 1. Median error of the value (limit 0.10) | 2. Mean of h less the truth, as a part of the truth (limit 0.25) | 3. Mean error, against 60% of the error of "no claim" | Result |
|---|---|---|---|---|---|
| 0.05 to 0.15 | 209, 96 | 0.045 | +2.1% (-12.0% to +20.5%) | 0.0550 against 0.0493 | FAIL (rule 3) |
| 0.15 to 0.35 | 145, 68 | 0.119 | +33.2% (+11.4% to +64.3%) | 0.1169 against 0.1012 | FAIL (all) |
| above 0.35 | 113, 53 | 0.313 | +52.1% (+33.4% to +82.2%) | 0.2581 against 0.2355 | FAIL (all) |

- Without the ten names, the result is the same in each band. Complete output: `outside_owners_proof_2026-12-23.txt`.
- In the two higher bands the past part is too high: a cut by it makes the value too low.
- Later years with a missing N do not explain it: without them the numbers of rule 2 are +31.5% and +47.9%.
- **A possible cause, not tested:** the owners of partnership units change them into listed shares. Then the later outside part falls and the share count rises. The truth of O1 does not correct for the higher count, so it can be below the claim of today.
  This is a reason for a different method, not for a different reading of this test. No second method runs on these years.

## What changed in the programs
- `fa dcf auto` and `fa dcf screen` print a data check on stderr when the outside part after the share count is 0.10 or more, or when the part is not known and the book part is 0.10 or more. `--explain` has a row.
- No value, no list, no log and no CSV file changes. The code of the cut is removed, because no band can use it.
- `fa dcf outside-check` makes the test numbers again.
- Check on the S&P 500 list, date 2026-12-15, seed 7, the program before and after: the CSV of `screen` and the CSV of `implied` are equal byte for byte. The screen gives the warning for 25 of the 503 names.
- `fa dcf sleeve` has the same check for the names of its list. It cannot run for `dcf-sleeve-paper-v1`: that list comes from the fixed engine of commit b6109ad, which does not have the check. For the names of v1, use `fa dcf screen NAMES --as-of D`.

## The 20 names of 2026-12-08 without the companies with outside owners
**After the fact, with a rule that is not part of v1.** No list, log, target or trade of v1 changes.

The fixed engine (b6109ad) with the data cut of 2026-12-04 gives the committed list again: 20 of 20 names and ranks. With the companies of the leave-out rule excluded, **10 of the 20 names change**:

| | Names |
|---|---|
| Leave | CF, DVA, FNF, HESM, KNTK, MGM, PR, RYAN, VIRT, VNOM |
| Come in | APTV, EOG, FCFS, GEN, IT, KNX, LULU, PBF, SJM, WEX |

| Name | Part of the profit, 3 years | After the share count |
|---|---|---|
| RYAN | 0.657 | 0.627 |
| KNTK | 0.526 | 0.522 |
| VIRT | 0.482 | 0.481 |
| VNOM | 0.454 | 0.454 |
| HESM | 0.644 | 0.389 |
| MGM | 0.278 | 0.271 |
| DVA | 0.277 | 0.259 |
| PR | 0.258 | 0.245 |
| CF | 0.179 | 0.178 |
| FNF | 0.077 | 0.073 |

- The rule leaves out 143 of the 803 companies of the universe that have data. So 18% of the companies are 50% of the list: a rank on value / price picks the companies with this fault.
- Nine of the ten have a part of 0.10 or more after the share count and get the warning. FNF (0.073) does not.

## The past list of 2018 to 2026 (S3b) without these companies
**After the fact, with a rule that is not part of v1. Not a test: the fault was known before the run, the years are not blind, and the universe is the list of today (survivor bias).**

| Price returns after the cost, 2018-03-20 to 2026-11-20 | Base | Without outside owners | Difference |
|---|---|---|---|
| Sleeve, a year | +22.45% | +21.94% | -0.51 points |
| Benchmark (equal weight of the eligible names), a year | +14.77% | +14.92% | +0.15 points |
| **Excess of the sleeve, a year** | **+7.68%** | **+7.02%** | **-0.66 points** |
| Newey-West t of the monthly excess | 2.12 | 1.87 | |
| Largest fall | -54.0% | -47.8% | |

- The excess falls by about one tenth. So most of the past excess does not come from this fault. This does not show that the rest is an edge.
- The page of S3b gives +8.27% (`sleeve_backtest_2026-11-30.md`). The base here is +7.68% because the engine and the store are newer. Compare only the two columns above.
- **The runs.** Two commands of the design, section 11, 2026-12-23 07:27:48 to 07:28:41 UTC. Program: commit b8a644fe (branch `claude/f-outside-owners-variant-1223`, a one-time variant, not for `main`), SHA-256 cf46603f93352e664f3c02c49512f7926c65953f9a85a510c59f098b81977591. Store 385e6c48e, stored prices only (Nasdaq).
- **Window reads,** accepted by Quality and Risk before the runs: `a009-weekly-hold-v1`, `value-rank-sp500-v1`, `value-rank-sp500-v2`. Reason: "Information only, order of the Head of Staff of 2026-12-23: the effect on the S3b past list of leaving out the companies with outside owners.
  The fault was known before the run; no rule, choice or verdict uses the result." The records are in `trading/runs/`.
- Two earlier starts (07:26:32 and 07:26:34 UTC) used a program that did not match the panels. The program refused them and gave no result. Their records are also in `trading/runs/`.

## Why no check found the fault before
| Check | What it looks at | Why it did not see the claim |
|---|---|---|
| Data check of the sleeve (`check_facts`) | Public float against close x cover count; the change of the cover count since the 10-K | Both sides use the listed shares. They agree with each other, and no side holds the outside owners |
| Point-in-time test (`fa dcf pit`) | Revenue and free cash flow of the whole company | The claim comes after the cash flow, so the forecasts are correct for the whole company |
| The memo "not in the bridge" of `--explain` | The noncontrolling interest at book value | The book value was small (RYAN 4.38 USD a share), and no program compared it with the profit |
| Tests with fixed answers | Companies with one class of shares | No case had an outside owner |

No check compared who owns the profit with who owns the shares of the count. The new data check does this. Its fixed cases: a part of 60% gives the warning; units that are all in the diluted count give none; an unknown part uses the book part.
HESM gets a warning although a part of its units is in the count: the 3-year sum holds years in which the outside part was higher (design, section 10, point 6).
**Limit:** the check finds this fault only. A claim with no tag in the SEC facts (for example a tax receivable agreement) stays hidden.
