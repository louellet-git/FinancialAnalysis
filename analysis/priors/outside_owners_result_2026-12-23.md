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
- `fa dcf auto`, `fa dcf screen` and `fa dcf sleeve` print a data check on stderr when the outside part after the share count is 0.10 or more, or when the part is not known and the book part is 0.10 or more. `--explain` has a row.
- No value, no list, no log and no CSV file changes. The code of the cut is removed, because no band can use it.
- `fa dcf outside-check` makes the test numbers again.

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
