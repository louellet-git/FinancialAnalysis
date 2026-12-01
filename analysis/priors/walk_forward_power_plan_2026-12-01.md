# Power of the M2 Walk-Forward Test: the Fixed Plan

*Author: the Head of Fundamental Research (design owner of M2), 2026-12-01. Written and pushed BEFORE any run of
`fa dcf walkforward-power`. Ticket `T-20261201-m2-power` (Head of Technology, branch `claude/m2-power`). Validation: Quality
and Risk. Design of the test: `analysis/priors/walk_forward_design_2026-11-30.md`, version 5, frozen (e954025).*

**Status.** This is a description of the power of the test. It is not a trial, it has no pass rule, it is not a variant,
and it does not change the record (`analysis/priors/walkforward_record_2026-12-01.md`). No value in this plan changes
after a result is seen. Nothing runs on the real points before the verdict of Quality and Risk on the record run.

## 1. What is measured

For a synthetic signal with a known Spearman rank correlation with the 3-year excess return inside each cut (the strength),
the share of simulations that pass:
- V1 (all its conditions),
- V1, V2 and V3 together (S and B are not about the signal; they are printed as they are).

Each share has its simulation count and a binomial 95% interval.

## 2. The fixed values

| Item | Value |
|---|---|
| Strengths | 0.00, 0.02, 0.03, 0.05, 0.08, 0.10, 0.15. After this grid, and only for the printed 80% strength: 4 more strengths, evenly spaced strictly between the two grid strengths that bracket 80% power of V1 (variant b, cell 340 x 7 only), 200 simulations each; the 80% strength is interpolated on these points. No other strength is added. If no pair of grid strengths brackets 80%, no strength is added and the page says "80% is not reached at 0.15" |
| Simulations | 200 for each strength and each cell |
| Size check | strength 0.00 first; its V1 pass share must be in 1% to 9% (condition 8 of the design); if it is outside, stop and report |
| Persistence of the signal | (a) new noise in each cut (a bound); (b) the noise of a company keeps the rank correlation of the real P50 / price of the same company between adjacent cuts, measured on the record points and printed. Variant (b) decides |
| V2 | the realised mean Spearman correlation with the 1-year excess is printed for each strength |
| V3 | the real values of each rival; the power for each rival; the realised correlation of each rival with the 3-year excess |
| Critical values | the frozen rule: 500 in-cut and 500 persistent placebo runs. The in-cut values are reused (exact when no ties; the tie rule is printed). The persistent V1 values and the V3 swap values are checked on 10 simulations with their own 500 + 500 runs, at strength 0 and at the 80% strength. If a reused value is outside the spread of the new values, each strength gets its own critical values |

## 3. The cells

Names with a model in each cut: 340 (the S&P 500 set of today), 1,500 and 2,500 (the low and the high estimate of the M1
universe: the M1 count of filers with facts times the 89% share that the model values for the standard class in the
record run; the page prints the source of each count).

Cuts: 3, 7 and 11. All nine cells are run.

| Cuts | What it is |
|---|---|
| 3 | the size of a table of the cuts 2014 to 2016. These cuts are NOT blind under the frozen design: their 3-year returns end in 2017 to 2019, inside the seen years. The page calls this case "a table of that size", a size scenario |
| 7 | the size of the seen table (2017 to 2023), for comparison |
| 11 | the size of a table with the cuts of the 2001-2008 parser (M3) and 2014 to 2016: a size scenario. The blind table of the design is the cuts before 2014 and the years after the design date |

The first XBRL cut is about 2014: the facts start in about 2009, and a cut needs 5 years of facts before its base year.

**Calibration.** The cell 340 x 7 is read first. Two powers are compared at each strength of the fixed grid, for variant
(b): the power of the synthetic panel in cell 340 x 7, and the power of the synthetic signal on the real record points
(section 1). If the two differ by more than their binomial 95% intervals allow (the intervals do not overlap), the page
says so, with the strengths where they differ, before the other cells are read. The panel is not calibrated again after
this result.

**A cell that cannot be computed.** With 3 cuts and 3-year windows, the windows overlap and the cluster t has very few
clusters. If a rule cannot be computed, or a placebo critical value is not finite, the cell reads "not computable". The rule
is not changed to make it compute. This is an input for design version 6, not a defect of the run.

## 4. The synthetic panel

Its critical values come from its own placebo runs (the frozen rule), not from the record run. Each calibration value is
printed with its source on the record points: the correlation of returns inside a cut (a common factor of the date), the
persistence of the return ranks of a company, the persistence of the signal (variant b), the overlap of the 3-year windows,
and the share of companies present in adjacent cuts.

## 5. After the result

If the planned test cannot see a strength of 0.03 to 0.05 with 80% power, the Head of Technology reports it to the Head of
Staff and to this head with a proposal for design version 6. Version 6 is decided at the design gate of this head and the
gate of Quality and Risk. A choice of version 6 may use power on synthetic data only. Nothing is tuned on the seen cuts,
and the blind table stays the table that decides. Counting the cuts 2014 to 2016 as blind is a question for both design
gates, not for this plan.

## 6. The code

`fa dcf walkforward-power` is a separate command. It changes nothing in `fa dcf walkforward`. A code gate of Quality and
Risk comes before its first run on the real points. Tests are written before the run: a planted strength is recovered
inside its interval; strength 0 gives the null rate on a small synthetic set; the command reads the real P50 / price only
for the persistence statistic.
