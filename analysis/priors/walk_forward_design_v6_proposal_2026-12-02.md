# Walk-Forward Test, Design Version 6: Proposal

*Author: the Head of Fundamental Research (design owner of M2), 2026-12-02. A proposal for the two design gates (this
head and Quality and Risk). It changes nothing in the frozen design version 5 (`analysis/priors/walk_forward_design_2026-11-30.md`,
e954025) until both gates pass it. The basis is the validated power page `analysis/priors/walkforward_power_2026-12-02.md`
(PR 422, Quality and Risk PASS-WITH-NOTES). It uses the synthetic rows of that page only. No value of a seen cut
(2017 to 2023) chooses anything here, and no new run was made for it.*

## 1. The facts from the power page

Variant b (the noise of a company persists from cut to cut, as the real P50 / price does) decides. The strength is the
Spearman correlation of the signal with the 3-year excess return inside a cut. The 80% strength is the strength at which
80% of the simulations pass.

| Table | V1 alone: 80% strength | V1 + V2 + V3: 80% strength |
|---|---:|---:|
| Real points (S&P 500, 7 cuts) | 0.127 | not reached at 0.15 |
| 340 names x 11 cuts | 0.098 | not reached |
| 1,500 names x 7 cuts | 0.073 | 0.098 |
| 1,500 names x 11 cuts | 0.047 | 0.078 |
| 2,500 names x 7 cuts | 0.047 | 0.071 |
| 2,500 names x 11 cuts | 0.040 | 0.070 |
| 3 cuts (any size) | not computable | not computable |

The size measured on the real points is about 0.03. No table that the data can give (at most about 2,500 names and 11
cuts) sees 0.03 with 80% power, with any rule of version 5. Version 5 asks for V1, V2 and V3 together; that joint rule
needs a strength of 0.07 or more even at the largest size.

## 2. The proposal

1. **V1 alone decides "the signal has information".** The TOTAL of the blind table is S, P, H, B and V1. With 1,500 to
   2,500 names and 11 cuts, V1 sees 0.047 to 0.040 with 80% power.
2. **V2 and V3 get their own verdict lines, outside the TOTAL.** V2 (the top quintile against the equal weight) and V3
   (the signal against each simple rival) stay on the page with their frozen rules and their own PASS or FAIL. Each line
   prints its power at the M1 size from the power page. A PASS of V3 is the claim "the model adds information over the
   rival"; a FAIL of V3 with a PASS of V1 is the claim "the signal has information, and a simple ratio may carry it".
3. **A floor of size for the blind table.** The blind table decides only when it has at least 1,500 names with a model in
   each cut and at least 7 cuts with a 3-year return. A smaller blind table prints its result as "under the size floor;
   it does not decide". So 3 cuts (2014 to 2016, which are not blind under version 5 anyway) can never decide.
4. **No other change.** The statistics, the placebo rules, the critical values, condition 8 and the stop rule of H stay
   as frozen in version 5. Version 6 makes no new trial on the seen cuts: the seen table keeps its verdicts of record.

## 3. What this means for the data work (M1 and M3)

The M1 universe (every listed company of each date, with the companies that left) and the M3 cuts are worth their cost
only if the blind table reaches the size floor. With about 1,500 to 2,500 standard filers a cut and 7 to 11 blind cuts,
version 6 sees a strength of 0.04 to 0.05 with 80% power. It does not see 0.03: if the true strength is near the measured
0.03, the blind table will most likely fail V1 even with the full data, and that FAIL will not show that the signal has
no information. The owner should know this before the data work is bought or built.

## 4. What the gates must check

- The table of section 1 equals the power page (variant b rows).
- The removal of V2 and V3 from the TOTAL keeps condition 8 (the false pass rate of V1 alone is 1% to 9%; the code gate
  of M2 measured 4.4% for the Newey-West condition, 3.6% for the cluster condition and 1.9% for the joint V1 at 1,000
  seeds).
- The size floor is set from the power page only, not from any seen result.
- Limits: the cells with 1,500 and 2,500 names are matched to the S&P 500 survivors of 2017 to 2023, not to the M3 cuts
  (with the 2008 crash and a lower presence); the V3 columns of the cells are rough (one rival draw for each panel;
  MAJ-1 of the power page). So the power of V3 at the M1 size is printed as rough.
