# Design: the limit of the terminal growth by the growth target (limit 1 of A-057)

Ticket `T-20261223-terminal-growth-limit`. Written on 2026-12-23, before the first measurement. No growth result of the panel is
in this page, and no code changed. **Rule of the ticket:** no price, no value-to-price ratio and no later return decides.

**Question.** Is the default "the terminal growth of a path is not above the drawn growth target of the path" correct?

## 1. What the code does now

- The target of a path is one draw for each company: `N(mu, sd)`, clamped to the growth limits (`auto.rs:1828`, `paths.rs:767`, `:780`).
- `mu` is the **company mean**, not L. `sd = sqrt((1 - w) tau^2)`, then times the `band_q` ratio (`auto.rs:1032`, `:1494`).
  The ticket says that the target has the mean L for most companies. The code does not agree: only the fade level uses `min(mu, L)`.
- The terminal growth is a draw `N(L, 0.75%)` with no bounds (`auto.rs:1895`). It is independent of the target.
- Then `tg = min(tg, target)`, then `min(tg, rf(10))`, then `min(tg, k - 2%)` (`paths.rs:968-983`).
- The fade for `mu > L` is a fixed `drift` from 0 to `L - mu` (`auto.rs:1509`, `:1518`; `paths.rs:857`). The limit does not add the drift.
  So the long-run level of such a path is `target + drift`, and the limit compares `target`. A path can have year-10 growth
  below its terminal growth. `HIDDEN-ASSUMPTIONS.md` #161 gives the aim "not above the long-run growth"; this is not that.

**Permanent or not.** The model treats the company mean as a **permanent** property: the path never draws it again. Its spread is
**estimation error**. So the limit changes estimation error into a lower mean: a low draw stays forever, a high draw does not.
This is correct only if two statements are true. The company mean stays for ever. A true mean above L fades to L.

**Hand calculation** (limit 1 only; `X ~ N(L, sx)`, `Y ~ N(mu, sy)`, independent; `s = sqrt(sx^2 + sy^2)`; `z = (mu - L) / s`):
`E[min(X, Y)] = L F(z) + mu F(-z) - s f(z)` (F: normal distribution function, f: density). At `mu = L` it is `L - 0.399 s`.

| L = 4.0%, sx = 0.75%, sy = 3.5% (assumed) | mu = 3.3% | mu = 4.0% | mu = 8.0% |
|---|---|---|---|
| Mean terminal growth, limit 1 only | 2.2% | 2.6% | 3.8% |

`sy = 3.5%` comes from `tau = 6.8%`, ratio 0.775 (cell standard, 30B to 100B, table of 2026-11-19) and `w = 0.553` (IBM, study of
2026-11-20). With these values, the 57.5% cut share of IBM (A-057) gives `mu` near 3.3%. This is an inference, not a run.

## 2. Alternatives

`D` = the terminal draw. `Y` = the target draw. `m` = the company mean (not drawn). The limits by rf and by `k - 2%` stay in all.

| Id | Terminal growth before the two other limits | Agrees with A-001 |
|---|---|---|
| (a) now | `min(D, Y)` | Low company: yes in part (mean below `m`). Company at or above L: no, mean below L |
| (b) no limit | `D` | Mean L: yes. A low company goes from `m` in year 10 to L in year 11: the step that A-001 removed |
| (c) year 10 | `min(D, x10)`, `x10` = growth of year 10 with drift and yearly shock | No. It makes the shock of one year permanent. `s` is then above 10%, the cut about 4 points |
| (d) weight w | `D + w min(0, m - L)` | High: yes. Low: between `m` and L. `w = 0` is (b); `w = 1` keeps the company mean |
| (e) long-run level | `min(D, Y + drift10)` | Low: as (a). Above L: mean `L - 0.399 s`, below L. It does what #161 says |

(d) uses `m` and not the draw `Y`. The measurement of section 3 gives the expected growth for a given `m`. A minimum over draws adds
a second cut that the measurement does not contain. (e) is in the list because (a) omits the drift (section 1). It lowers values.
(c) is reported, but the rule cannot select it (logic, no data needed).

## 3. Evidence that decides: the weight w

**Predictor.** `m(i,T)`: the company mean of the builder at base year T, from the same function (`ar1_fit_w`, 4 growth values, the
floor of A-003), with facts of fiscal years up to T. `d = m - 4.0%`.
**Outcome.** Mean revenue growth of company i in three blocks after T: years 1-3 (B1), 4-6 (B2), 7-9 (B3).
**Estimate.** `outcome = base-year effect + w_low min(d, 0) + w_high max(d, 0) + error`, for each block. The base-year effect takes
out inflation, the economy and the average of the sample. Standard errors: cluster by company and by two-digit SIC code.
`w_low` of B3 is the **primary number**. Also report: all blocks, `w_high`, and the level (group growth less nominal GDP growth).
**Data.** The annual panel (`build_panel`, template `standard`) on two folders of the store: the ticker folders and `_cik`. `_cik` has the
10-K filers of 2010 to 2016 that have no ticker folder. Together they reduce the survivor bias. Frame: a 10-K filer of 2010 to 2016.
Primary sample: revenue at T of US$1B or more, nominal. A scratch program calls the panel code. It reads no price file.
**Base years.** 2016 and later. B1: 2016, 2019, 2022 (no overlap). B2: 2016, 2019. B3: 2016 only (fiscal years 2023 to 2025).
**Blind years.** `blind.rs` refuses scored base years 2012 to 2015. This measurement is a base rate, but it scores the company mean of
the builder. So base years 2012 to 2015 are **out**. Base year 2016 uses their revenue as history; that is not a score.
Base year 2011 (3 growth values, the 2009 recession in the history, years to 14) is a report only. It does not decide.

**Counts** (2026-12-23; a script of revenue tags on 10-K facts, not the `mapcheck` mapping, all templates; no growth computed).
Base year 2016 with 5 revenue years and US$1B or more: 1,250 companies. With revenue at year 3: 1,072. At year 6: 975. At year 9: 877.
Of the 500 companies from `_cik`, 136 (27%) have revenue at year 9. Of the 750 from the ticker folders, 741 have it.

**Companies that disappear.** 30% have no revenue at year 9: acquired, private, failed, or a tag that the script does not read. The
primary estimate weights each survivor by the inverse of its chance to survive (from `d` and size). Three more forms must agree:
survivors only; a gone company keeps its last excess growth; a gone company grows as the group at L after it leaves.
**Other forms, all reported:** without jumps that an acquisition made (`growth_organic`); without companies with acquisitions above 5%
of revenue in a year; without SIC 13 and 29 (the oil fall of 2015 and the rise of 2021 to 2022 can show a false reversion).

**Limits of the data.** B3 is one window of one cohort. The largest horizon is 9 years. The restated values of the latest filing are in
the panel. The table of `tau` and `sigma` was estimated in 2026 with these years. Spin-offs and sales look like low growth.
**After year 10 the data say nothing directly.** The terminal value weights years far after year 10: with growth 4% and cost 9%, the
mean weight is about 20 years after year 10. The study fits `w(h) = A rho^h` to B1, B2 and B3 (h = 2, 5, 8), with a bootstrap interval,
and shows `w` for years 11 to 30. Three points from one cohort make this a picture, not a test. It does not select the alternative.

## 4. Published evidence

| Source | What it says | Status |
|---|---|---|
| Chan, Karceski, Lakonishok, "The Level and Persistence of Growth Rates", NBER w8282 (May 2001), `https://www.nber.org/papers/w8282`, read 2026-12-23 | "There is scant persistence in growth beyond chance". Limited ability to find firms with high future long-term growth | Abstract only; the PDF gave HTTP 403. It speaks mostly of high growth and of earnings. Secondary |
| Koller, Goedhart, Wessels, *Valuation*, 5th ed., ch. 9 and 10 | The forecast must end when growth is at most that of the economy | From the study of 2026-11-20 (read then). It gives a ceiling, and no rule for a low company |
| Damodaran, slides "the terminal value implodes" | Stable growth at most the growth of the economy | As above |

Also tried on 2026-12-23: the LSV copy of the paper (connection reset) and a Damodaran growth page (nothing on persistence). No source
that was read gives `w` for low-growth companies. A low `w` from Chan et al. would favor (b) or (d), so the abstract does not decide.

## 5. Decision rule (fixed now)

**Step 1, strength gate.** First print only the standard error `se` of `w_low` in B3 (bootstrap). Do not print the estimate.
If `se > 0.18`, **the data cannot decide**. At 0.18 the test sees a difference of 0.5 between two values of w with 80% power
(two sides, 5%). No other sample, block or horizon replaces the primary number after this step.
My expectation, from assumed spreads (residual 9%, spread of `min(d, 0)` 3%, about 330 low companies): `se` 0.15 to 0.30. So a fail is likely.

**Step 2.** `I = w_low ± 1.96 se` (B3, primary estimate).

| Result | Selects |
|---|---|
| `I` contains 1, or `w_low > 1` | Keep (a). The data support that a low mean stays |
| `I` contains 0 and not 1, or `w_low < 0` | (b) |
| `I` excludes 0 and 1, `0 < w_low < 1` | (d) with `w` = `w_low` of B3 |

A change from (a) also needs the same row from each form for gone companies and from the form without SIC 13 and 29. If not, keep (a).
In (d), B3 is the value of `w` also for the years after 10. If `w` falls with the horizon, this overstates persistence: a low value, not a high one.
The first row does not prove (a) against (d) with `w = 1`. They differ in the fade of a true mean above L, and 9 years cannot test that.

**If the data cannot decide,** the default stays (a), and the record says "not decided by data". The open question then is logic only:
(a) against (e), because (a) omits the drift. The Head of Fundamental Research decides it, with the gate of Quality and Risk.
The reason must be the engine's own definition of long-run growth (section 1), written before an effect run. Logic alone does not select
(b) or (d): each of them needs a value of `w`, and (b) raises values.

## 6. Checks after a decision

- **No point-in-time test of the terminal growth exists here.** `fa dcf pit` tests revenue and free cash flow, not the terminal value.
  In its place: the B3 estimate (a predictor at T against growth 7 to 9 years later); a poison test (a changed fact after T does not
  change `m(i,T)`); and fixed-answer engine tests of the chosen form (the formula of section 1, or a closed case).
- If the default changes: `fa dcf pit` before and after (scored years outside 2012 to 2015, with `--cut`); A-057, the register, the model
  documents; the engine option in one implementation; `fa dcf drivers IBM` (seed 7) stays $83.84 / $151.84 / $258.03.
- **Effect on lists, after the decision, does not decide.** `sp500.txt` and `dcf_sleeve_universe.txt`, one as-of date, one store commit,
  4,000 paths, seed 7, each alternative alone: median P50, width P10 to P90, share of the terminal value, share of paths cut.
- **Effect on rank, also after the decision, does not decide** (condition of Quality and Risk). For each alternative against (a): the rank
  correlation of value / price, the number of names that enter and that leave the top fifth, and the change of the top 20 of the sleeve list.
- **The paper sleeve `dcf-sleeve-paper-v1` keeps its rules** and its pinned engine, whatever the study finds. A change for the sleeve is a
  version 2 with its own entry (condition of Quality and Risk).

## 7. What must not occur

- No score with base years 2012 to 2015. The program calls `guard_scored_years` for its base years before it reads the store.
- No read of a price, a value-to-price ratio or a return before the decision is written.
- No change of the sample, the blocks, the threshold 0.18 or the rule after the first estimate. A change is a new design with its own date.

## 8. Known results that can bias this design

The automatic values are low against the market (median about 0.59 to 0.71 of the price). The author knows that (b) raises the P50 of IBM
from US$131.11 to 175.54 and of JNJ from US$183.47 to 218.87 (A-057). So each form that raises values looks attractive.
**Protection:** the rule and the numbers are fixed now; the measurement has no price; the strength gate comes before the estimate; an
unclear result keeps (a); the list includes (e), which lowers values; effects come after the decision. The protection is not complete:
the same author knows the direction of each form, and `_cik` and these companies are not new data for this repository.

## 9. Addition of the Head of Fundamental Research (2026-12-23, before a line of code and before an effect run)

Quality and Risk accepted this design and permits `_cik` with these limits: no price, no return and no model value of any year is read; the guard runs before the read; the
revenue of 2012 to 2015 is history of the base year 2016 only; the register of the blind years gets one row.

**The correction of the drift comes first**, in its own commit, and the study then measures the corrected code.
- **Definition.** The limit becomes `min(D, Y + drift_end)`, with `drift_end = L - mu` (the end of the ramp), clamped to `lo` and `hi`. This is not `drift10` of alternative (e) in
  section 2. The fade can last up to 60 years, so the level in year 10 can be above the final level. #161 speaks of the long-run growth, and the terminal growth is for ever. The formula of
  section 2, "mean `L - 0.399 s`", is also the formula of the final level.
- **A conflict that stays open.** The correction makes the companies equal: a company with a mean above L gets the same limit as a company with a mean of L. But it also moves the mean terminal
  growth of a fast company from about 3.8% to about 2.6% (table of section 1), and A-001 decided a mean of L. So the correction agrees with #161 and moves away from A-001. The study decides
  between the limit and A-001 (forms (b) and (d)); the correction does not.
- **A switch.** The correction is a rule key of the builder (`tg_cap_fade`), so that a run of before can be repeated. The effect table has the two states, and also the form with
  `drift10`, for information.
- The sleeve `dcf-sleeve-paper-v1` does not change.
- **Decision of Quality and Risk (2026-12-23), after it read this section:** `tg_cap_fade` is off by default in each command, because
  #161 and A-001 are two written aims that disagree; this replaces "the correction comes first" above, the study measures both forms, and if it cannot decide, the default stays.

## 10. The effect of the switch `tg_cap_fade` (2026-12-23)

Information for the study. It decides nothing. It was measured after the code and its tests were complete, and before the measurement of `w`.
As of 2026-12-15, store 385e6c48e, seed 7,
US$ for each share. Off is the default. On is `tg_cap_fade=1`; "last year" is `tg_cap_fade=2`.
Tickers: `fa dcf auto T --rules tg_cap_fade=1 --write`, then `fa dcf drivers T --model FILE --no-attribution`, 10,000 paths.
The four fast companies, named before the run: the largest base revenue of `sp500.txt` with a company mean above 8%
(one row for one company).
| Ticker | Drift | Off: P10 / P50 / P90, cut | On: P10 / P50 / P90, cut | Last year: P50, cut |
|---|---|---|---|---|
| IBM | none | 13.74 / 131.69 / 406.91, 57.5% | the same | 131.69, 57.5% |
| JNJ | -0.2% | 61.72 / 185.45 / 446.23, 47.3% | 60.66 / 181.99 / 445.06, 49.5% | 182.59, 49.0% |
| GOOG | -7.5% | -0.52 / 89.61 / 223.70, 2.2% | 4.20 / 79.99 / 213.41, 49.4% | 83.53, 35.4% |
| UNH | -4.5% | 225.63 / 936.17 / 2141.79, 7.5% | 194.43 / 786.97 / 2005.72, 49.5% | 829.81, 38.9% |
| MCK | -6.2% | -2578.13 / 2511.40 / 9383.25, 2.5% | -2039.85 / 1964.92 / 8509.63, 49.6% | 2132.97, 35.6% |
| NVDA | -5.5% | 9.97 / 51.77 / 212.96, 22.7% | 9.50 / 48.90 / 204.44, 49.8% | 49.46, 44.6% |

List: `fa dcf screen --tickers-file rust/mapcheck/universe/sp500.txt --as-of 2026-12-15 --sims 4000 --seed 7`, on against off.
| Measure | Result |
|---|---|
| Companies with a value; values that change | 420; 284 (280 go down, 4 go up) |
| P50 on / P50 off, 416 companies with both above 0: P25 / median / P75 | 0.890 / 0.948 / 1.000 (range 0.534 to 1.210) |
| The same, the 280 of them that change | 0.871 / 0.911 / 0.949 |
| Median P50, off and on | 99.93 and 96.20 |
| Width P10 to P90, on / off: P25 / median / P75 | 0.967 / 0.991 / 1.000 |
| Median share of the terminal value, off and on | 66.3% and 65.0% |
| Rank correlation of value / price, off against on (418 with a price) | 0.995 |
| Top fifth (83 names): enter; leave | ADBE, BMY, ED, GPC; FDS, KDP, PAYX, ROP |

`fa dcf pit --cut 2016 --paths 200` gives equal numbers before the change, after it, and with the switch on: it does not test
the terminal value. The list of the sleeve was not run.

Known limits of the switch: `fa dcf implied` with the switch on also moves the terminal limit when it searches the end of the fade, and the half-life search can then find no value. For a company mean above 150%,
the drift uses the cut mean and the target does not. The study must examine both before the form of #161 becomes the default. The reason why 4 values go up was not examined.

## 11. Result of step 1, the strength gate (2026-12-23, 11:55 UTC)

**Decision: the data cannot decide.** The standard error of `w_low` for years 7 to 9 is **0.2838**. The limit of section 5 is 0.18.
The default stays. `tg_cap_fade` stays off. Step 2 did not run. No person printed or read an estimate of `w`.

**Data and command.** Store commit 385e6c48e. Repository code at 8717a050. A separate program, not on main:
`wstudy --store <store> --table analysis/priors/process_priors_2026-11-19.toml` (without `--step2`). The file-open trace of the run
has facts files, lists of earnings reports and SEC filing lists from the store. It has no price file. No request went to a source.

| Count, base year 2016, US$1B or more | All | Ticker folders | `_cik` |
|---|---|---|---|
| Companies in the primary sample | 1,113 | 674 | 439 |
| With `m` below 4% | 286 | 174 | 112 |
| With an outcome at years 7 to 9 | 779 | 663 | 116 |
| Below 4% and with an outcome | 201 | 170 | 31 |
| With no SIC code | 194 | 192 | 2 |
| Left out: no 4 growth values in sequence | 205 | 133 | 72 |
| Left out: the builder has no model (a variable is missing) | 21 | 12 | 9 |
| Left out: a second ticker of one company | 1 | 1 | 0 |

10,000 bootstrap samples, seed 7, none with no solution. 255 clusters: 61 two-digit SIC codes and 194 companies with no code.

**Tests on made data, before the run** (4 tests, all passed). 500 made samples for each case, 400 bootstrap samples each, 1,250
companies, residual 9%, 67% with an outcome. All cases use the same random numbers, so they are not independent.

| True `w_low` / `w_high` | Mean `w_low` | Spread of `w_low` | Mean bootstrap error | 95% interval holds the truth | Mean `w_high` |
|---|---|---|---|---|---|
| 1 / 1 and 1 / 0 | 0.986 | 0.176 | 0.170 | 93.4% | 1.003 and 0.003 |
| 0.5 / 0.5 | 0.486 | 0.176 | 0.170 | 93.4% | 0.503 |
| 0 / 0 and 0 / 1 | -0.014 | 0.176 | 0.170 | 93.4% | 0.003 and 1.003 |

The other tests: with no noise the weights come back exactly, also when companies disappear. A made store (120 companies, ticker
folders and `_cik`) gives 1, 0.5 and 0 back through the whole program. Absurd facts after 2016 do not change `m` (equal bits).
The output of step 1 has no estimate. The guard refuses base years 2012 to 2015.

**Choices that section 3 left open, made before the run.**
1. `m` is the target of the growth in the model of the builder (`model_at`, default rules), which calls `ar1_fit_w`. A company with no
   model (for example no operating cash flow in 2016) is out.
2. The sample needs 4 growth values in sequence up to 2016. Revenue is the panel revenue of 2016. The template is that of the latest year.
3. "A 10-K filer of 2010 to 2016" is: a fiscal year of 2010 to 2016 in the panel. One company is one SEC number; a ticker folder comes first.
4. The outcome is the arithmetic mean of 3 yearly growth values, with acquisition jumps. All 3 are necessary. A value outside the growth
   limits of the repository (-80% to 300%) is not a value.
5. The chance to survive is a logit on the base year, `min(d, 0)`, `max(d, 0)` and ln revenue, with a floor of 0.05. Each bootstrap sample fits it again.
6. The bootstrap draws two-digit SIC clusters (the codes of today). With one row for each company, a second cluster by company adds
   nothing. A company with no code is its own cluster. The error is the standard deviation of the samples.
7. `L` is 4.0% for `d`. The forms of step 2 are in the program and did not run.

**Differences from section 3.** 192 companies of the ticker folders have no SIC code in the files that the program reads. So the
cluster by industry is not complete. The effect on the error was not measured.
This gives more clusters than the truth, so the true error is more probably higher and not lower. The answer does not change (Quality and Risk, 2026-12-23). The other points above are additions, not changes.
The counts are not those of section 3, which came from a script of revenue tags.

**What could change the answer.** More independent information. If the error falls as one over the square root of the sample, 0.18
needs about 2.5 times the information of this run. The next window of years 7 to 9 that does not overlap is base year 2019 (fiscal years
2026 to 2028, filed in 2029). Two equal and independent windows give about 0.20, and three (the third ends in 2031, filed in 2032)
give about 0.16. This is a calculation with assumptions that are not tested: the windows share companies, and the samples can shrink.
The date when 0.18 is possible is therefore not known. The made data with the spreads of section 3 gave 0.17, so the real data are less favorable than
those assumptions. The reason was not examined. A new attempt is a new design.

**SHA-256 of the program** (the source files are on the branch `claude/f-tg-study-code-1223`, commit 7b475b62, and not on main).

| File | SHA-256 |
|---|---|
| `Cargo.toml` | `4cdba601f380f23d6a7648219471baf06ce37c8b9a3a25282d4e8cc36f7c6b1d` |
| `Cargo.lock` | `fb2ac50831c7ae8bab24717aef00f48d52bb7c78202e2a251fe32542d5720e33` |
| `src/data.rs` | `130268c002ad192e1beefe30f26c020d81899dc7316aa185908d964453c5b972` |
| `src/e2e.rs` | `7e12b99f6bc2cdc0442876cf8bdbf14504f737ff89f8c9b43aae2d45f880ef37` |
| `src/est.rs` | `4f09832da77f43274f437db6fed86f8a43473d1cec4006be448e116424ff1707` |
| `src/main.rs` | `8245a82a6702b603e00a5424b029d9d037ccecd3b71450379d6222ffbe7729d1` |
| `src/study.rs` | `97262248e91f718760196bbe09449f8d35ccf9b0a24129ca4cb837a8b4660e08` |
| `target/release/wstudy` | `e644721cb484b500893fac113651868591786cb42c66a7f803a5c798af800e73` |
