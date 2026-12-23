# Base of the automatic model: the last four quarters. Result

Date: 2026-12-22. Author: Head of Fundamental Research. Ticket: `T-20261222-base-revenue-four-quarters`. Record: A-047.
Design and pass rules: `base_four_quarters_design_2026-12-22.md`. Output of the one score run: `base_four_quarters_score_2026-12-22.txt`
(engine e664d2ad, data store 385e6c48e).

**Result: all tests of the design pass. The rule is now the default (`base_roll`).** It makes the forecast of the revenue better. It does
not show an edge against the price.

## 1. The score

**Table 1: 1847 companies, 27,020 bases from 2017. Error of the revenue: absolute value of ln(P50 / actual).**

| Test | New | Old or level moved | Difference, mean of the years | t (limit) | Result |
|---|---:|---:|---:|---|---|
| Q4, 1 year | 0.144 | 0.186 | -0.046 | -8.2 (2.26) | PASS |
| Q4, 2 years | 0.220 | 0.248 | -0.030 | -4.8 (2.31) | PASS |
| Q4b, 1 year, against the level moved | 0.144 | 0.149 | -0.005 | -4.6 (2.26) | PASS |
| Q4b, 2 years, against the level moved | 0.220 | 0.224 | -0.005 | -2.9 (2.31) | PASS |
| Q5 free cash flow, 1 year | 1.80 | 2.03 | -0.21 | -1.2 (2.26) | PASS (not worse) |
| Q5 free cash flow, 2 years | 2.15 | 2.48 | -0.29 | -1.1 (2.31) | PASS (not worse) |

How to read it:
- Q4 is almost sure to pass, because the new model reads later facts. Q4b is the test of the method. Most of the gain comes from the new level;
  the rolled history adds a small part (0.005).
- **Q5 is a weak pass.** A small number of companies with a revenue near zero set the mean error. The median error at 1 year is 0.052 new and
  0.056 old; at 2 years, 0.062 and 0.064. The medians have no pass rule and were made after the run.
- Q6: all six rows pass. The band of the free cash flow is too narrow with both bases: 73% of the actuals are inside, not 80%. This
  weakness is older than this change. The rule makes it up to 1 point worse.
- 6701 bases have a factor on an older year. On the 20,319 bases with no factor, Q4 and Q4b have the same sign and about the same size.
- 5395 bases do not roll: 2592 have too short a history, 1473 have two scopes, 1322 miss a flow, 5 have two lengths, 3 have no later 10-Q.
- The bases of one company overlap. The t values use one number for each year, for this reason.
- The companies are the companies of today (survivorship). It has the same effect on both arms.

## 2. Before and after, 2026-12-15

**Table 2: Ten companies, fixed before the run (`fa dcf screen --as-of 2026-12-15`, seed 7). Revenue in billion USD, values in USD for each share.**

| Company | Base revenue, old -> new | Growth of year 1, old -> new | P10, old -> new | P50, old -> new | P90, old -> new |
|---|---|---|---|---|---|
| IBM | 67.5 -> 69.9 | 4.6% -> 4.2% | 17 -> 15 | 143 -> 130 | 437 -> 408 |
| NVDA | 215.9 -> 361.8 | 19.4% -> 23.0% | 3 -> 10 | 19 -> 51 | 92 -> 209 |
| MSFT | 331.8 -> 346.4 | 13.1% -> 13.5% | 162 -> 155 | 275 -> 270 | 473 -> 475 |
| AAPL | 478.8 (no later 10-Q) | 6.5% | 80 | 146 | 257 |
| JNJ | 94.2 -> 99.3 | 4.4% -> 5.1% | 48 -> 62 | 152 -> 185 | 389 -> 449 |
| WMT | 713.2 -> 745.2 | 5.2% -> 5.4% | -31 -> -34 | 46 -> 43 | 164 -> 161 |
| MU | 133.2 -> 183.2 | 45.9% -> 7.8% | -155 -> -192 | 151 -> 228 | 1137 -> 1083 |
| DUOL | 1.04 -> 1.18 | 18.9% -> 16.1% | -12 -> 34 | 55 -> 92 | 154 -> 206 |
| T | 125.6 -> 128.9 | -0.1% -> 2.2% | 1 -> 10 | 22 -> 46 | 93 -> 139 |
| CAT | 67.6 -> 77.8 | 4.9% -> 9.2% | 172 -> 204 | 383 -> 453 | 812 -> 997 |

MU: the growth of the four quarters is +333%. That is a jump above 60%, so the rule of the calibration table removes it from the history and the
growth of year 1 falls. The base has the new level.

**Note, 2026-12-23.** The MU row used a 10-Q that was filed on 2026-12-18, after the date 2026-12-15. With the public facts only (PR 654, store 7834827ff), the P50 of MU
on that date is 118 and not 228. The programs now cut the facts at the date. The score of the base (`fa dcf pit`) always did this, so it does not change.

**The S&P 500 list (503 lines):** 330 companies roll. 63 of the standard model keep the fiscal year: 35 have no later 10-Q (the
10-K is the last report), 16 miss a flow, 8 have two scopes, 4 have too short a history. 110 have no row: a different template, no value, or the utility model.
- Base revenue of the companies that roll and have a value with both bases (327): +6.0% (median), +1.0% (P10), +19.9% (P90).
- P50 of the 415 companies with a value with both bases and an old P50 above 0: 0.0% (median), -19.7% (P10), +42.4% (P90). **For 114 of them the
  P50 moves by more than 25%.** A P50 near zero, or a large debt, makes a small change of the inputs large (T: +105% from 2.3 points of growth).
- MRNA loses its value (no positive model equity). CEG, HOOD and OKTA get a value.

**Table 3: Each limit halved and doubled: companies that change between roll and return.**

| Limit | Halved | Doubled |
|---|---|---|
| Length, 10 days | 18 return to the fiscal year (for example ADBE, KO, LMT) | 0 |
| Scope, 1% | 2 return (GPN, NDAQ) | 0 |
| Shorter history, 2 years | 11 return (AMCR, BG, CRH, DASH, FOX, FOXA, LIN, MRNA, NXPI, STE, VTRS) | 0 |

The halved length limit is too small: a normal 52-week or 53-week calendar moves a quarter by 7 days.

## 3. The regime dates (section 5 of the standards)

**Table 4: S&P 500 list, store 385e6c48e. "Old" is this branch with `base_roll=0`; its screen and implied files are byte-equal to those of the engine of main on each
date. 2019-01-11 uses the cut-2016 table.**

| Date | Screen: with a value, old -> new | Implied: with a value / refused, old -> new | No fixed point, old -> new | Not monotone, old -> new | List premium, old -> new |
|---|---|---|---|---|---|
| 2019-01-11 | 384 -> 386 | 347 / 156 -> 352 / 151 | 19 -> 14 | 0 -> 1 (VRTX) | 4.84% -> 5.18% |
| 2020-04-17 | 389 -> 390 | 370 / 133 -> 371 / 132 | 13 -> 12 | 0 -> 0 | 6.43% -> 6.42% |
| 2023-10-20 | 418 -> 420 | 382 / 121 -> 384 / 119 | 20 -> 18 | 0 -> 1 (ABNB) | 3.89% -> 3.64% |
| 2026-12-15 | 418 -> 420 | 418 / 85 -> 420 / 83 | 13 -> 11 | 3 -> 2 | 3.47% -> 3.65% |

- All other reasons of a refusal have the same count with both bases, on each date. No count of refusals rises.
- The two rises of "not monotone" have one reason: VRTX and ABNB had no value with the old base, so they had no search. With the new base they
  have a value near zero (2% and 9% of the price), and the searches for the premium and the growth are not monotone there. They have no number in the quartiles.
- The screen uses the facts of today with the curve of the date. `fa dcf implied` uses the facts of the date.
- Data fault: on 2020-04-17 the share count of COP is 1,000 times too small in the SEC facts, so its value / price is 1,979 with both bases (about 2 when
  corrected). It is above 1 in both cases, so the list premium does not change. The score has no share count and no price.
- Refused companies are not in the list premium: the size of the list is the count with a value and a price (346 -> 350, 367 -> 368,
  382 -> 384, 416 -> 418).

## 4. What follows

- **The market premium moves with the base.** The row of 2026-12-18 of the weekly series is 3.57% with the old base and 3.78% with the new base.
  The series keeps the old base (`fa dcf premium-series` has `base_roll=0` as its default) until the Head of Economics makes a new version.
- `fa dcf price` and `fa dcf attribute` make their premium in the same run with the same rule. The price page and the attribution page name the base. `fa dcf attribute
  --premium-history` stops when the base of the run is not the base of the series.
- 43 companies had no last 10-Q in the SEC facts file on 2026-12-22. Their four quarters end one quarter earlier. `--explain` prints the date.
- The paper sleeve and the frozen forecasts of T1 do not change: they run on pinned engines.
