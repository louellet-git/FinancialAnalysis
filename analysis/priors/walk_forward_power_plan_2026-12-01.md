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
| Size check | strength 0.00 first, cell 340 x 7 and the real points. The check fails only if the binomial 95% interval of the V1 pass share (200 simulations) does not overlap 1% to 9% (condition 8 of the design); then stop and report (amendment 2, section 7) |
| Persistence of the signal | (a) new noise in each cut (a bound); (b) the noise of a company keeps the rank correlation of the real P50 / price of the same company between adjacent cuts, measured on the record points and printed. Variant (b) decides |
| V2 | the realised mean Spearman correlation with the 1-year excess is printed for each strength |
| V3 | the real values of each rival; the power for each rival; the realised correlation of each rival with the 3-year excess |
| Critical values | the frozen rule: 500 in-cut and 500 persistent placebo runs. The in-cut V1 and V2 values are reused (exact when no ties; the tie rule is printed). The in-cut V3 swap values are own for each strength (amendment 4, section 7). The persistent V1 values and the V3 swap values are NOT reused: each strength of each cell gets its own, from 500 + 500 placebo runs pooled over 10 independent signal draws of that strength (amendment 1, section 7). The run time is printed |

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

## 7. Amendments before any run on the real points (2026-12-01)

The Head of Technology built the command and ran it on a synthetic demo only (400 names, 7 cuts: not a cell of this plan,
not the real points). The demo showed two problems of the plan text and one open point. The amendments below are made
before any run on the real points and before any cell of section 3. They are disclosed here; the demo numbers are not
results of this plan.

1. **Reuse of the critical values.** The check of section 2 compared a reused value with the spread of 10 new values. A
   correct reused value is one more draw from the same distribution, so it falls inside the spread of 10 draws about 82% of
   the time each, and 9 values together pass about 15% of the time. The rule would almost always switch. Decision: no
   reuse for the persistent V1 values and the V3 swap values. Each strength of each cell gets its own values, from 500 +
   500 placebo runs pooled over 10 independent signal draws of that strength. The in-cut V1 and V2 values stay reused (exact); for V3 see amendment 4.
2. **The size check.** V1 is the AND of conservative conditions, so its null pass share is near 1% (the code gate of
   M2 measured 1.9% at 1,000 seeds). With 200 simulations, a correct test can show a share below 1% by chance. Decision:
   the check fails (STOP) only if the binomial 95% interval of the observed share lies wholly outside 1% to 9%. Otherwise
   the page prints the share and its interval and continues. The floor of 1% stays.
3. **The real points.** The command reads the store with the public functions that `fa dcf walkforward` uses (the same
   rows and points), so `fa dcf walkforward` does not change in its logic. A test shows that the counts for each cut (with
   a model, with a 1-year return, with a 3-year return) equal the counts of the record page
   (`analysis/priors/walkforward_record_2026-12-01.md`). No hand-made CSV of points. The page prints the store commit and
   the code commit. The real P50 / price is read only for its persistence statistic; a test shows that this is its only
   use.
4. **The in-cut V3 swap values (amendment of 2026-12-01, after the code gate of PR 408, before any run on the real
   points).** The in-cut null of V1 and V2 permutes the score inside each cut, so it does not depend on the score: the
   reuse is exact. The V3 swap exchanges the score and the rival at each point, so its null depends on the score and thus
   on the strength. Decision: the in-cut V1 and V2 values are reused (exact); the in-cut V3 swap values are own for each
   strength of each cell. The page must not say that the in-cut null does not depend on the score for V3. Found by the
   validator of Quality and Risk (MAJ-1).
5. **The seeds of the pooled runs (same date, MAJ-2 of the same code gate).** The 500 pooled placebo runs of a strength
   are 50 runs for each of the 10 signal draws. Each draw has its own seed range, so the 500 runs are 500 distinct
   permutations (not 50 permutations used 10 times).
6. **The calibration values of section 4 (same date, before any run on the real points).** The code gate of PR 408
   found that only the signal persistence was measured; the other inputs of the synthetic panel were defaults. Decision:
   each input is set by matching a statistic, computed by the code in the same way on the record points (the V1 sample,
   the 3-year excess returns) and on the synthetic panel of cell 340 x 7. A one-dimensional search sets each input so that
   the synthetic statistic equals the real one; the page prints the real value, the matched synthetic value and the input.
   The inputs are not the raw statistics, because the 3-year windows overlap and the statistic is not the parameter.
   - Presence: the mean over adjacent cut pairs of the share of the companies with a model in cut c that also have a model
     in cut c + 1.
   - Rank persistence: the mean Spearman correlation of the 3-year excess return of the same companies between adjacent
     cuts (the overlap of the windows is part of the statistic on both sides).
   - Date factor: the share of the variance of the 3-year excess return inside a cut that the means of the filing-month
     groups explain (between-group variance / total), the mean over the cuts.
   - Rival correlation: the Spearman correlation of each rival with the 3-year excess return, the mean over the cuts; each
     rival has its own value (the V3 power is printed for each rival).
   The calibration is done once, before any power number is read, and is not changed after.
   None of the four measures reads the real P50 / price: presence, rank persistence and the date factor use the companies
   and their returns; the rival correlation uses the rivals and the returns. A test shows that the inputs of the panel are
   the same with the real ratio and with the ratio set to NaN. The page prints, for each input: the definition, the
   measured real value, its source cuts, the matched synthetic value, the input, and the default value that it replaces.
   The search (fixed now): the four inputs interact, so the search runs in a fixed order (presence, date factor, rank
   persistence, then the rival correlation of each rival), each input with the others held, and then one second pass in
   the same order. Each synthetic statistic is the mean over 20 synthetic panels with the fixed seeds 1 to 20, so the
   search is deterministic. Each input is searched by bisection inside its range (presence 0.50 to 1.00; date factor 0
   to 0.90; rank persistence 0 to 0.95; rival correlation -0.20 to 0.20). A match is accepted when the absolute residual
   (synthetic statistic less real statistic) is at most 0.005. The page prints the final residual of each match. If a
   statistic cannot be matched inside the range (no bracket, or the residual stays above 0.005), the page says "not
   matched" with the closest synthetic value, and the input stays at the closest point inside its range.
