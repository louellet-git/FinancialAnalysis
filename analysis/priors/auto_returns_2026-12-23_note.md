# The value against the later returns: the run again after the share count fault (2026-12-23)

Head of Fundamental Research (`louellet-git`). Ticket `T-20261222-share-fault-follow-up`.
**In sample, not blind.** The 3-year windows overlap: their standard errors are too small, and this page makes no claim from them.

## Answer

- The result does not change: the mean rank correlation with the 1-year return is **+0.065** (standard error 0.040, t 1.6). The run of
  2026-11-30 gave +0.066 (0.042, t 1.6). This is not a significant result.
- **One wrong row made the lines "with dividends" of the old run too high.** ConocoPhillips (COP), model date 2019-04-10, had a share count
  1,000 times too small, and thus a dividend yield of 1,731%.
- The old file stays as it ran. Do not use its lines "with dividends".

## The run

- One run of `fa dcf returns --cache DATA_STORE --out FILE`, commit 16f3bc02, data store 385e6c48e. Full output: `auto_returns_2026-12-23.txt`.
- 5,918 observations of 708 companies (old run: 6,060 of 735).
- **Rows out for a dividend yield above 100%: 0, thus no names.** The largest yield is 44% (AM, 2020-04-09). The mapping corrected the share
  count on 2026-12-22 (pull request 587), before this run. The limit stays as a control for the next fault of this type.
- More than the fault changed between the two runs: the rules (for example the base year from the last four quarters, A-047), the companies
  and the data. So the difference between the columns "old" and "new" is not the effect of the fault. The next table gives that effect.

| Highest less lowest group (Q5 less Q1), mean over the years | Old run | New run |
|---|---|---|
| 1-year return, price only | +13.7% (se 10.7) | +13.3% (se 10.4) |
| 1-year return, with dividends | +16.2% (se 10.4) | +14.4% (se 10.5) |
| 3-year return, price only | +37.7% | +37.9% |
| 3-year return, with dividends | +46.3% | +40.8% |

## The effect of the one row

The fault goes back into the rows of the new run: the COP row of 2019 with its value and its yield 1,000 times too large. This is a
calculation on the output file and not a run of the old program. Quality and Risk made it with the quintile rule of the program, and their
split gives the values of the program exactly.

| With dividends, Q5 less Q1 | New rows | With the COP fault | Effect of the one row |
|---|---|---|---|
| 1-year return | +14.4% | +16.0% | +1.7 points (1.65) |
| 3-year return | +40.8% | +47.6% | +6.7 points (6.74) |

The lines "price only" change by less than 0.2 points (1 year: -0.07; 3 years: +0.12).

The fault also lifted the value of COP, so the row went into the highest group. In the old run, dividends added 8.6 points to the 3-year
difference; now they add 2.9 points.

## Limits

- The limits at the end of the output apply: companies of today only (survivorship), restated data, and parameters fitted on all years.
- The limit of 100% finds only a large fault. A share count that is 2 times wrong passes it.
