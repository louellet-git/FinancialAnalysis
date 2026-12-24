# Model: automatic path model

Updated: 2026-12-23.

Changes of the defaults that move old numbers: 2026-11-30, A-038 (`band_q`, PR 277): the P50 of a screen moves by a
median +5.7% and the P10 to P90 width by -14% (S&P 500 list), because a narrower draw moves the median of the paths;
the value at the means does not change. 2026-11-30, A-039 (the equity weight, this change): the value at the means
moves by a median +0.05% (P10 -9.7%, P90 +14.3%), 28 companies with no positive model equity get no value (for
example AMZN and NEE), and the close of a stock no longer enters its own value. 2026-12-22, A-047 (the base, `base_roll`): the model
starts from the four quarters to the last 10-Q; the effect is in `analysis/priors/base_four_quarters_result_2026-12-22.md`.
2026-12-23, A-048 (`debt_market`): an option that puts the debt at market value; it is off, so no number moves.

Backtest: `fa dcf pit` (the point-in-time test of the projections, T1 of `T-20261121-blind-projection-test`) and `fa portfolio backtest --strategy value-rank` (pull request 136: no evidence of an edge on split-corrected prices).

## Purpose
`fa dcf auto TICKER` makes a Monte Carlo DCF model for one ticker with no hand input, and
runs it. `fa dcf screen` does this for many tickers. It is a screen. It is not a reviewed
valuation. Do not use it alone for a trade (`CLAUDE.md`, "Review of a valuation report").

## Inputs
| Input | Source | Note |
|---|---|---|
| Company facts | The standard variables from `mapcheck` (cache `data/raw`) | Models read standard names only |
| Parameter table | `analysis/priors/process_priors_2026-11-19.toml` | AR(1) cells by size bucket and fade cells |
| Yield curve | GSW file in the cache (`fa forwards`) | Else a fixed 4.2% with a warning |
| Price and beta | `data/raw/<T>/prices.json`, `SPY_1d.csv` | Else beta 1.0 and equity weight 1.0, with warnings |
| Model date | `--as-of` | Default: today. With a date, the facts (by filing date), the price close, the curve and the beta are those of the date. The parameter table, the default rules, the split table, the SIC codes and the member lists are those of today |

## Method (short)
1. Map the company facts. Refuse a ticker with mapping status FAIL, fewer than 3
   fiscal years, or a template other than `standard` (bank, insurer, REIT, fund, foreign). Refuse also a lender (rule `lender_refusal`, A-055: on in the live commands, off in the sleeve and the premium series).
   The years of the history then end at the quarter of the last 10-Q: fiscal year + year to date - the same period one year
   before (A-047). When this is not possible, the fiscal years stay, with a warning.
2. Growth: an AR(1) around a company mean that is shrunk to the cell mean. The mean fades
   by year 10 to L, the lower of the 10-year zero yield and 4.0% (A-001). A mean below L
   stays. L is also the mean of the terminal growth.
3. Margin: free cash flow before SBC and interest, shrunk the same way. SBC is a cost.
4. Discount rate: CAPM with the shrunk beta, the equity risk premium, and a Hull-White
   risk-free rate. Net debt and shares come from the latest balance sheet. For a company with a reported fair value of its debt and a
   maturity ladder in the last 10-K, with `--rules debt_market=1` the debt of the bridge is at market value (A-048, default off); the discount rate and the equity weight do not change. The model
   charges `w` times the expected ratio of the cash for businesses to revenue, 0.5226
   x the past 5-year mean ratio capped at 25%, through the origin: no past purchases, no charge (`acq_persist`, A-002; it applies to
   the `acq_w` charge only, not to `acq_charge`, `acq_f` or the `chain` cut). The charge falls to zero with the fade of the growth when the company mean is above L.
   The spend has the second line of the business purchases when its value differs from the
   first line (`acq_second`, default on). `acq_persist=off` gives the past ratio as the base.
   The option `acq_keep` is off (the charge keeps the share L / mean, with no step at a mean
   equal to L).
5. Write a model file (`engine = "paths"`) and run the path engine (`rust/src/dcf/paths.rs`).
6. Terminal value: Gordon form with the terminal growth. Its draw has the mean L (the same number as the fade level) and the standard deviation 0.75%.
   The engine then lowers it on a path: not above the growth target of the path, not above the risk-free rate, not above the cost of capital less 2% (A-057).
   The first limit does not add the drift of the fade. With `--rules tg_cap_fade=1` it does (the long-run level; default off).

## Outputs
The model numbers with their source (`--explain`), the P10, P50 and P90 of the value
for each share, the warnings, and with a price what the price implies. Exit code: 0 a
value, 3 no value, 2 an error. `fa dcf screen` gives one CSV row for each ticker.
`fa dcf implied` gives one CSV row for each ticker (what the price implies) and the group medians. It is a measurement: no input of the model reads it.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-001 | One long-run growth L | min(10-year zero yield, 4.0%); terminal std 0.75% | Fade level and terminal mean. 4.0% = FOMC SEP 2026-09-16 (2.0% + 2.0%). Decided 2026-11-20 |
| A-002 | Acquisition charge | `w` x mean spend / revenue, 5 years | `w` = weight of the history in the growth mean; fades with the growth above L; second line of the purchases added when it differs (`acq_second`, proposed 2026-11-21). Decided 2026-11-20 |
| A-003 | Floor on the growth of the base year | 0% | A base year with growth below 0% enters the company mean and the first step of the growth as 0% (`last_floor`) |
| A-010 | Acquisition charge as a draw | off (`--rules acq_cv=1`) | The charge has the spend variation of the company. Not adopted: the blind score of 2026-11-21 failed, and the gate of 2026-11-30 found that it moves the centre of the free cash flow (wrong scale of the draw) |
| A-038 | Widths of the growth draws | on (`--rules band_q=0` turns it off) | Each normal draw of the growth has its standard deviation times the shape ratio of its cell ((P90 - P10) / (2.563 x sd) of the calibration sample, `shape` in the table). The means do not change |
| A-022 | Equity risk premium | 4.41% (std 0.75%, lower bound 2%) | Kept 2026-11-30 (Head of Fundamental Research): inside the range 3.5% to 5.5% that non-price evidence supports (realised premium over the 10-year bond, SPF); checked each January; never set from the price |
| A-023 | Risk-free rate | 10-year zero yield of the GSW curve | Hull-White `a` 0.14, `sigma` 0.0075, `long_flat` (`HIDDEN-ASSUMPTIONS.md` #160) |
| A-024 | Horizon | 10 years | The code says "owner rule"; no dated source |
| A-025 | Beta | 2/3 regression beta + 1/3 | 260 weeks, at least 104, SPY with 520 rows or more: no source |
| A-026 | SBC | A cost of the model | IBM review F5 |
| A-011 | Cost of debt spread | 1.50% | Judgment; no source. Equity weight limited to 0.2 to 1.0 |
| A-039 | Equity weight | the fixed point of the model's own equity value at the means (`--rules ew_fixed_point=0`: the close x the shares) | The close of the stock does not set its own value; no positive model equity at the fixed point: no value (a refusal). Study `analysis/priors/equity_weight_study_2026-11-30.md` |
| A-047 | Base of the model | the four quarters to the last 10-Q (`--rules base_roll=0`: the last fiscal year) | Limits: 10 days, 1.0% of the revenue, 2 years. Score: `analysis/priors/base_four_quarters_score_2026-12-22.txt` |
| A-048 | Debt of the bridge | book value (the option `--rules debt_market=1`: market value, `R = F + M(d) - M(e)`; D2 passed, D3 not judged) | A reported fair value of the same scope and a maturity ladder are necessary. A note more than 1% above the balance sheet must be explained by the issue discount. Debt in other currencies moves with the US curve. Test D2: `fa dcf debt-check` |
| A-055 | No value for a lender | on in the live commands (`--rules lender_refusal=1`); off in the sleeve and the premium series | No current-assets total, claims of 25% of the assets or more, interest of 15% of revenue or more. The template does not change. Design: `analysis/priors/lender_refusal_design_2026-12-23.md` |
| A-053 | Outside owners of a part of the company | not in the value: test O1 failed (2026-12-23) | The value for each share is too high for such a company. `fa dcf auto`, `fa dcf screen` and the sleeve give a warning from a part of 0.10; `--explain` gives a row |
| A-012 | Age of a price | 10 days (curve flag: 3 days) | Conventions |
| A-013 | Design of the process table | 60% jump, buckets, 150 obs | `docs/models/process-calibration.md` |
| A-057 | Limits of the terminal growth | growth target; risk-free + 0; cost of capital less 2%; `tg_cap_fade` off | The target limit cut 57.5% of the IBM paths (2026-11-20 data). The drift of the fade in this limit is measured and not adopted. Study of 2026-12-23: not decided by data, the default stays |
| A-060 | Dependence between the draws | start with target only | Growth, margin, rate and premium are independent; no source |
| A-061 | Limits and short-history constants of the builder | 4 growth years and others | No `--rules` key; no source |
| A-020 | Smaller builder conventions | `min_years` 3, `own_sigma_nu` 4, others | One record for many rows |

The register of the code is `fa dcf assumptions` (`rust/src/dcf/assumptions.rs`): it lists each row with its default, its code place, its record and its state. The procedure of a study: skill `assumption-study`.
Other models: `docs/models/path-engine.md`, `process-calibration.md`, `implied-and-attribute.md`, `pit-and-returns-tests.md`,
`share-basis.md` (A-016, A-017), `driver-and-classic-engines.md`.

## Limits
- The low end of the free cash flow range is too high (V2, `T-20261130-fcf-low-side`). Point-in-time test, free cash
  flow below P10 at T+1 (target 10%): 16.6% to 19.5% in the periods 2014, 2017 and 2020. The cause is the years with a
  large deal: with a spend above 5% of revenue in the target year, 63% of the real values are below P10. The real free
  cash flow pays the whole spend; the model charges w times the mean spend (A-002). Against the like-for-like real value
  (less w times the real spend; a diagnostic row of the test) the low tail is 10.1% to 13.4%. This row flatters the
  result a little: a company with no charge in its history (f = 0) gets its whole later spend added back, so its first
  large deal is out of the row (220 of 4,243 company-years on half 0 of the cut 2015; 168, 159 and 199 in the periods
  2014, 2017 and 2020). The output says "large
  acquirer" for a company with a year above 5% of revenue in its history; that group has more real values below the
  P10 (half 0 of the cut 2015: 21.7% against 16.7% for the other companies), and no group is at 10%. The 5% is the
  existing bin of A-002 and A-010 (a convention, not fitted). The 63% uses the spend of the target year, which is known
  only later: it describes those years and is not a forecast of the warning, which uses the history only.
- Share basis (A-017, `docs/models/share-basis.md`). The price files are split-adjusted; the SEC share counts are not.
  The model multiplies each count by the split factors with `filing date < ex_date <= last date of the price file`
  (`share_basis.rs`, `splits.rs`; one place: `YearData::from_period`). A missing split table is a warning in `auto`,
  `screen`, `implied`, `attribute` and an error in `returns` and `fa portfolio backtest`. `fa dcf pit` and the classic
  engine (curated shares, post-split basis) have no factor.
- The model is a screen. With A-038, its P10 to P90 band covers 78% to 84% of real revenue in the periods 2014, 2017
  and 2020 of the point-in-time test (`fa dcf pit --cut Y --base-to Y+2`, not blind); the period 2020 fails the T1
  tails by a common effect of the years after 2020 in the centre. The free cash flow low tail fails (16% to 20% below
  P10 at T+1). T1 is not passed.
- After a year of decline the revenue P50 stays too low (T+2 and T+3), in a few base years with a common shock (2018 to 2021; A-003)
  (`docs/HIDDEN-ASSUMPTIONS.md`, #286). The bands for a stable margin are too wide; the rule `margin_sigma_nu` is
  measured and is not on by default (#286).
- The output gives the mean of the simulated value for each share, its standard error and the share of the sum that the
  largest 1% of the paths hold. The mean is a measurement of the distribution, not a better estimate than the P50 (the
  headline stays the P50). It is unstable when one tail holds a large share, and it is not tested against later returns.
  The screen CSV (last column `mean`), `fa dcf pit` and `fa dcf returns` leave a path with a value that is not finite out of the mean with no count; `fa dcf auto` prints the count.
- A company that lends to its own customers has two businesses, and one cash-flow model of the total does not fit it. The program gives no warning: two
  rules to find these companies failed their tests. `docs/research/captive-finance-label-2026-12.md` has 18 such names, confirmed in the 10-K text (for example DE, CAT, F, GM).
- No bank, insurer, REIT, fund or lender (A-055). No pension, lease or minority item in the net debt.
- The two defaults of 2026-11-20 (A-001, A-002) change every value. Data of 2026-11-19
  (data store commit 41116d0), `fa dcf screen` of `sp500.txt`, 4,000 paths, seed 7, 430
  tickers with a price; old = `--rules long_run=off,acq_w=0`. Median P50 / price 0.4895 to
  0.4745 (L alone 0.5605; the charge alone 0.4245; the two do not add). Stable set of 55:
  0.523 to 0.511. P50 at or below 0: 38 to 39. Median spread (P90 - P10) / P50 3.11 to 3.73.
  Median terminal value share 0.611 to 0.685. IBM `fa dcf auto` (10,000 paths): P10 13.09
  to -16.35, P50 $132.87 to $95.84 (IBM has no drift: the charge is constant).
- Point-in-time test, 6,030 company-years: revenue coverage P10 to P90 86.1 / 83.8 /
  86.9% at T+1 / T+2 / T+3 (unchanged). Free cash flow after acquisitions, coverage 76.3 /
  77.4 / 77.8% (old model, same definition: 77.3 / 78.0 / 78.4%). Files:
  `analysis/priors/auto_pit_new_2026-11-20.txt`, `auto_pit_old_afteracq_2026-11-20.txt`.
- The charge over-charges heavy buyers (spend above 5% of revenue): error of the free
  cash flow +1.8 / +1.8 / +2.4% of revenue at T+1 / T+2 / T+3 (old model -3.3 / -2.9 /
  -2.4%). A P50 at or below 0 of such a company (for example ILMN, WMB, whose growth has no
  drift, so the charge is constant) is an effect of the charge, not a value. A charge of
  exactly 0 for 34.1% of the tickers (the acquisition tag is missing).
- L is a typed constant. A new FOMC SEP changes it by a change of the code and of A-001.
- The median value is far below the market price for most tickers (median ratio 0.49 on
  2026-11-19 before the two defaults of 2026-11-20; 0.4745 after them). The investigation
  shows that no single defect causes this
  (`analysis/priors/dcf_investigation_2026-11-20.md`). Do not read the ratio as a signal
  without the review.

## Code and command
| What | Path or command |
|---|---|
| Builder and rules | `rust/src/dcf/auto.rs` (`Rules`, `build`) |
| Commands | `rust/src/dcf/auto_cli.rs`; `fa dcf auto IBM --cache data/raw --explain` |
| Point-in-time test | `rust/src/dcf/auto_pit.rs`; `fa dcf pit --cache data/raw` |
| Return test | `rust/src/dcf/auto_returns.rs`; `fa dcf returns --cache data/raw` |
| Implied by the price | `rust/src/dcf/auto_implied.rs`; `fa dcf implied --cache data/raw` (a measurement) |
| Tests | `rust/src/dcf/auto_tests.rs`, `rust/src/dcf/auto_implied_tests.rs` |
| Alternatives | `fa dcf auto --help` (`--rules K=V`) |

## Review status
Not reviewed as a valuation. Tested by the point-in-time test (2026-11-19, 2026-11-20)
and investigated on 2026-11-20 (four defects corrected). No skeptic, reviewer or auditor
looked at it.
